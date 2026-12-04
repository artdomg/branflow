use std::collections::HashMap;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use super::{enriched_path, resolve_executable};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "inputSchema")]
    pub input_schema: Value,
}

enum Transport {
    Stdio {
        child: Child,
        stdin: ChildStdin,
        stdout: BufReader<ChildStdout>,
        stderr_buf: std::sync::Arc<tokio::sync::Mutex<String>>,
    },
    Http {
        client: reqwest::Client,
        url: String,
        session_id: Option<String>,
        extra_headers: HashMap<String, String>,
    },
}

pub struct McpClient {
    transport: Transport,
    next_id: u64,
}

impl McpClient {
    /// Connects to an MCP server using either Streamable HTTP (if `spec` starts with http:// or https://)
    /// or stdio subprocess (e.g. `npx -y mcp-remote https://mcp.linear.app/mcp` or `github-mcp-server stdio`).
    pub async fn connect(spec: &str, init_timeout_secs: u64) -> Result<Self> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(anyhow!("Comando o URL del servidor MCP vacío."));
        }

        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            Self::connect_http(trimmed, HashMap::new(), init_timeout_secs).await
        } else {
            Self::connect_stdio(trimmed, init_timeout_secs).await
        }
    }

    pub async fn connect_stdio(command_line: &str, init_timeout_secs: u64) -> Result<Self> {
        let parts = split_command_line(command_line);
        if parts.is_empty() {
            return Err(anyhow!("Comando MCP inválido."));
        }

        let bin = resolve_executable(&parts[0]).ok_or_else(|| {
            anyhow!(
                "No se encontró el ejecutable '{}' en el sistema. Verifica que esté instalado.",
                parts[0]
            )
        })?;

        let mut cmd = Command::new(&bin);
        cmd.args(&parts[1..])
            .env("PATH", enriched_path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .with_context(|| format!("No se pudo iniciar el servidor MCP: {}", command_line))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("No se pudo abrir stdin del servidor MCP"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("No se pudo abrir stdout del servidor MCP"))?;
        let stderr = child.stderr.take();

        let stderr_buf = std::sync::Arc::new(tokio::sync::Mutex::new(String::new()));
        if let Some(err_pipe) = stderr {
            let buf_clone = stderr_buf.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(err_pipe);
                let mut line = String::new();
                while let Ok(n) = reader.read_line(&mut line).await {
                    if n == 0 {
                        break;
                    }
                    let mut guard = buf_clone.lock().await;
                    if guard.len() < 4000 {
                        guard.push_str(&line);
                    }
                    line.clear();
                }
            });
        }

        let mut client = Self {
            transport: Transport::Stdio {
                child,
                stdin,
                stdout: BufReader::new(stdout),
                stderr_buf,
            },
            next_id: 1,
        };

        client.initialize(init_timeout_secs).await?;
        Ok(client)
    }

    pub async fn connect_http(
        url: &str,
        extra_headers: HashMap<String, String>,
        init_timeout_secs: u64,
    ) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent("BranFlow/0.1")
            .timeout(Duration::from_secs(init_timeout_secs.max(30)))
            .build()?;

        let mut client = Self {
            transport: Transport::Http {
                client: http,
                url: url.to_string(),
                session_id: None,
                extra_headers,
            },
            next_id: 1,
        };

        client.initialize(init_timeout_secs).await?;
        Ok(client)
    }

    async fn initialize(&mut self, timeout_secs: u64) -> Result<()> {
        let params = json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "BranFlow",
                "version": "0.1.0"
            }
        });

        let _ = self
            .request("initialize", params, Duration::from_secs(timeout_secs))
            .await
            .context("Error al inicializar sesión MCP")?;

        let _ = self
            .notify("notifications/initialized", json!({}))
            .await;

        Ok(())
    }

    pub async fn list_tools(&mut self) -> Result<Vec<McpTool>> {
        let result = self
            .request("tools/list", json!({}), Duration::from_secs(25))
            .await?;
        let tools_val = result.get("tools").cloned().unwrap_or_else(|| json!([]));
        let tools: Vec<McpTool> = serde_json::from_value(tools_val).unwrap_or_default();
        Ok(tools)
    }

    pub async fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value> {
        let result = self
            .request(
                "tools/call",
                json!({
                    "name": name,
                    "arguments": arguments
                }),
                Duration::from_secs(35),
            )
            .await?;

        if result
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let msg = extract_text_from_mcp_result(&result);
            return Err(anyhow!(
                "El servidor MCP devolvió un error en '{}': {}",
                name,
                if msg.is_empty() {
                    result.to_string()
                } else {
                    msg
                }
            ));
        }

        Ok(result)
    }

    async fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        let msg = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });

        match &mut self.transport {
            Transport::Stdio { stdin, .. } => {
                let mut line = serde_json::to_string(&msg)?;
                line.push('\n');
                stdin.write_all(line.as_bytes()).await?;
                stdin.flush().await?;
                Ok(())
            }
            Transport::Http {
                client,
                url,
                session_id,
                extra_headers,
            } => {
                let mut req = client
                    .post(url.as_str())
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json, text/event-stream");
                if let Some(sid) = session_id {
                    req = req.header("Mcp-Session-Id", sid.as_str());
                }
                for (k, v) in extra_headers.iter() {
                    req = req.header(k, v);
                }
                let _ = req.json(&msg).send().await;
                Ok(())
            }
        }
    }

    async fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;

        let req_payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        match &mut self.transport {
            Transport::Stdio {
                stdin,
                stdout,
                stderr_buf,
                ..
            } => {
                let mut line = serde_json::to_string(&req_payload)?;
                line.push('\n');
                stdin.write_all(line.as_bytes()).await?;
                stdin.flush().await?;

                let read_fut = async {
                    let mut buf = String::new();
                    loop {
                        buf.clear();
                        let n = stdout.read_line(&mut buf).await?;
                        if n == 0 {
                            let err_tail = stderr_buf.lock().await.clone();
                            return Err(anyhow!(
                                "El servidor MCP cerró la conexión inesperadamente. {}",
                                err_tail.trim()
                            ));
                        }
                        let trimmed = buf.trim();
                        if trimmed.is_empty() || !trimmed.starts_with('{') {
                            continue;
                        }
                        let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                            continue;
                        };
                        if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                            if let Some(err) = val.get("error") {
                                let msg = err
                                    .get("message")
                                    .and_then(|m| m.as_str())
                                    .unwrap_or("Error JSON-RPC MCP");
                                return Err(anyhow!("{}", msg));
                            }
                            return Ok(val.get("result").cloned().unwrap_or(Value::Null));
                        }
                    }
                };

                tokio::time::timeout(timeout, read_fut).await.map_err(|_| {
                    anyhow!(
                        "Tiempo de espera agotado comunicando con el servidor MCP en '{}'.",
                        method
                    )
                })?
            }
            Transport::Http {
                client,
                url,
                session_id,
                extra_headers,
            } => {
                let mut req = client
                    .post(url.as_str())
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json, text/event-stream");
                if let Some(sid) = session_id {
                    req = req.header("Mcp-Session-Id", sid.as_str());
                }
                for (k, v) in extra_headers.iter() {
                    req = req.header(k, v);
                }

                let resp = tokio::time::timeout(timeout, req.json(&req_payload).send())
                    .await
                    .map_err(|_| anyhow!("Timeout conectando al servidor MCP HTTP"))?
                    .context("No se pudo conectar al servidor MCP HTTP")?;

                if let Some(sid) = resp
                    .headers()
                    .get("mcp-session-id")
                    .and_then(|v| v.to_str().ok())
                {
                    *session_id = Some(sid.to_string());
                }

                if !resp.status().is_success() {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    return Err(anyhow!("MCP HTTP error {}: {}", status, body));
                }

                let content_type = resp
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let body = resp.text().await?;

                let parsed: Value = if content_type.contains("text/event-stream") {
                    parse_sse_json_rpc(&body, id)?
                } else {
                    serde_json::from_str(&body).context("Respuesta JSON inválida del servidor MCP")?
                };

                if let Some(err) = parsed.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("Error JSON-RPC MCP");
                    return Err(anyhow!("{}", msg));
                }

                Ok(parsed.get("result").cloned().unwrap_or(Value::Null))
            }
        }
    }

    pub async fn close(mut self) {
        if let Transport::Stdio { ref mut child, .. } = self.transport {
            let _ = child.kill().await;
        }
    }
}

fn parse_sse_json_rpc(body: &str, expected_id: u64) -> Result<Value> {
    let mut last_json: Option<Value> = None;
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(data) = trimmed.strip_prefix("data:") {
            let payload = data.trim();
            if let Ok(val) = serde_json::from_str::<Value>(payload) {
                if val.get("id").and_then(|v| v.as_u64()) == Some(expected_id) {
                    return Ok(val);
                }
                last_json = Some(val);
            }
        }
    }
    last_json.ok_or_else(|| anyhow!("No se recibió respuesta JSON-RPC en el stream SSE del servidor MCP"))
}

/// Extracts concatenated text content from an MCP `tools/call` response.
pub fn extract_text_from_mcp_result(result: &Value) -> String {
    if let Some(arr) = result.get("content").and_then(|c| c.as_array()) {
        let mut out = Vec::new();
        for block in arr {
            if let Some(txt) = block.get("text").and_then(|t| t.as_str()) {
                out.push(txt.to_string());
            }
        }
        return out.join("\n");
    }
    if let Some(s) = result.as_str() {
        return s.to_string();
    }
    String::new()
}

/// Attempts to parse structured JSON embedded inside an MCP tool's `content[].text` or `structuredContent`.
pub fn extract_json_from_mcp_result(result: &Value) -> Option<Value> {
    if let Some(sc) = result.get("structuredContent") {
        if !sc.is_null() {
            return Some(sc.clone());
        }
    }
    let text = extract_text_from_mcp_result(result);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return Some(v);
    }
    // Sometimes MCP tools return a preamble line before a JSON array/object
    if let (Some(start), Some(end)) = (trimmed.find('['), trimmed.rfind(']')) {
        if end > start {
            if let Ok(v) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
                return Some(v);
            }
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            if let Ok(v) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
                return Some(v);
            }
        }
    }
    None
}

pub fn split_command_line(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;

    for ch in input.chars() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}
