use std::process::Stdio;

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::mcp::{
    extract_json_from_mcp_result, extract_text_from_mcp_result, split_command_line, McpClient,
};
use super::{
    enriched_path, resolve_executable, BoxFuture, CreatedTicket, ProviderConfig,
    ProviderConnectionInfo, ProviderMetadata, ProviderTarget, ProviderTransportDef, TicketDraft,
    TicketProvider,
};

const DEFAULT_LINEAR_MCP: &str = "npx -y mcp-remote https://mcp.linear.app/mcp";
const DEFAULT_LINEAR_CLI: &str = "orca linear";

pub struct LinearProvider;

impl LinearProvider {
    pub fn new() -> Self {
        Self
    }

    fn effective_transport(config: &ProviderConfig) -> &str {
        if config.transport == "cli" {
            "cli"
        } else {
            "mcp"
        }
    }

    fn effective_mcp_spec(config: &ProviderConfig) -> String {
        let raw = config.mcp_command.trim();
        if raw.is_empty() {
            DEFAULT_LINEAR_MCP.to_string()
        } else {
            raw.to_string()
        }
    }

    fn effective_cli_spec(config: &ProviderConfig) -> String {
        let raw = config.cli_command.trim();
        if raw.is_empty() {
            if resolve_executable("orca").is_some() {
                DEFAULT_LINEAR_CLI.to_string()
            } else {
                "linear".to_string()
            }
        } else {
            raw.to_string()
        }
    }

    async fn run_cli(
        config: &ProviderConfig,
        extra_args: &[String],
        stdin_body: Option<&str>,
    ) -> Result<String> {
        let spec = Self::effective_cli_spec(config);
        let parts = split_command_line(&spec);
        let bin_name = parts.first().map(|s| s.as_str()).unwrap_or("orca");
        let bin = resolve_executable(bin_name).ok_or_else(|| {
            anyhow!(
                "No se encontró Linear CLI ('{}'). Puedes usar Linear MCP (OAuth sin token) o instalar un CLI de Linear.",
                bin_name
            )
        })?;

        let mut cmd = Command::new(bin);
        cmd.env("PATH", enriched_path())
            .args(&parts[1..])
            .args(extra_args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if stdin_body.is_some() {
            cmd.stdin(Stdio::piped());
        }

        let mut child = cmd
            .spawn()
            .with_context(|| format!("Error al ejecutar Linear CLI (`{}`)", spec))?;

        if let Some(body) = stdin_body {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(body.as_bytes()).await?;
                drop(stdin);
            }
        }

        let output = child.wait_with_output().await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            return Err(anyhow!("Linear CLI error: {}", detail));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Decodes a target_id into (team, optional_project).
/// Formats supported:
/// - "team::<team>"
/// - "project::<team>::<project>"
/// - "<raw_team>"
fn parse_linear_target(target_id: &str) -> (String, Option<String>) {
    let trimmed = target_id.trim();
    if let Some(rest) = trimmed.strip_prefix("project::") {
        let mut parts = rest.splitn(2, "::");
        let team = parts.next().unwrap_or("").trim().to_string();
        let proj = parts.next().unwrap_or("").trim().to_string();
        return (team, if proj.is_empty() { None } else { Some(proj) });
    }
    if let Some(team) = trimmed.strip_prefix("team::") {
        return (team.trim().to_string(), None);
    }
    (trimmed.to_string(), None)
}

fn map_priority_to_linear_num(priority: Option<&str>) -> Option<i32> {
    match priority {
        Some("urgent") => Some(1),
        Some("high") => Some(2),
        Some("medium") => Some(3),
        Some("low") => Some(4),
        _ => None,
    }
}

impl TicketProvider for LinearProvider {
    fn metadata(&self) -> ProviderMetadata {
        let npx_found = resolve_executable("npx").is_some();
        let cli_found =
            resolve_executable("orca").is_some() || resolve_executable("linear").is_some();

        ProviderMetadata {
            id: "linear".to_string(),
            name: "Linear".to_string(),
            description_es:
                "Vincula conversaciones a cualquier equipo o proyecto de Linear usando Linear MCP (OAuth) o Linear CLI."
                    .to_string(),
            description_en:
                "Link conversations to any Linear team or project using Linear MCP (OAuth) or Linear CLI."
                    .to_string(),
            supports_priority: true,
            supports_labels: true,
            target_label_es: "Equipo o proyecto".to_string(),
            target_label_en: "Team or project".to_string(),
            target_placeholder: "ENG".to_string(),
            default_transport: "mcp".to_string(),
            transports: vec![
                ProviderTransportDef {
                    id: "mcp".to_string(),
                    label_es: "Linear MCP (OAuth)".to_string(),
                    label_en: "Linear MCP (OAuth)".to_string(),
                    description_es:
                        "Usa el servidor oficial Linear MCP con inicio de sesión OAuth en navegador (sin copiar API keys)."
                            .to_string(),
                    description_en:
                        "Uses Linear's official MCP server with browser OAuth sign-in (no API keys to copy)."
                            .to_string(),
                    command_label_es: "Comando o URL MCP".to_string(),
                    command_label_en: "MCP command or URL".to_string(),
                    default_command: DEFAULT_LINEAR_MCP.to_string(),
                    available: npx_found,
                    detected_hint_es: if npx_found {
                        "`npx` listo para Linear MCP oficial (`mcp.linear.app/mcp`)".to_string()
                    } else {
                        "Requiere Node.js / `npx` o una URL MCP HTTP".to_string()
                    },
                    detected_hint_en: if npx_found {
                        "`npx` ready for official Linear MCP (`mcp.linear.app/mcp`)".to_string()
                    } else {
                        "Requires Node.js / `npx` or an HTTP MCP URL".to_string()
                    },
                },
                ProviderTransportDef {
                    id: "cli".to_string(),
                    label_es: "Linear CLI".to_string(),
                    label_en: "Linear CLI".to_string(),
                    description_es:
                        "Ejecuta `orca linear` o tu CLI local de Linear sin tokens dentro de BranFlow."
                            .to_string(),
                    description_en:
                        "Runs `orca linear` or your local Linear CLI without storing tokens inside BranFlow."
                            .to_string(),
                    command_label_es: "Comando CLI".to_string(),
                    command_label_en: "CLI command".to_string(),
                    default_command: DEFAULT_LINEAR_CLI.to_string(),
                    available: cli_found,
                    detected_hint_es: if resolve_executable("orca").is_some() {
                        "`orca linear` detectado en tu equipo".to_string()
                    } else if resolve_executable("linear").is_some() {
                        "`linear` CLI detectado en tu equipo".to_string()
                    } else {
                        "Configura `orca linear` o instala un CLI de Linear".to_string()
                    },
                    detected_hint_en: if resolve_executable("orca").is_some() {
                        "`orca linear` detected on your Mac".to_string()
                    } else if resolve_executable("linear").is_some() {
                        "`linear` CLI detected on your Mac".to_string()
                    } else {
                        "Configure `orca linear` or install a Linear CLI".to_string()
                    },
                },
            ],
        }
    }

    fn default_config(&self) -> ProviderConfig {
        ProviderConfig {
            provider_id: "linear".to_string(),
            enabled: false,
            transport: "mcp".to_string(),
            cli_command: DEFAULT_LINEAR_CLI.to_string(),
            mcp_command: DEFAULT_LINEAR_MCP.to_string(),
            default_labels: Vec::new(),
            credentials: Default::default(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<ProviderConnectionInfo>> {
        Box::pin(async move {
            if Self::effective_transport(config) == "cli" {
                let out = Self::run_cli(
                    config,
                    &["team".into(), "list".into(), "--json".into()],
                    None,
                )
                .await?;
                let val: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
                let teams = val
                    .pointer("/result/teams")
                    .and_then(|t| t.as_array())
                    .or_else(|| val.as_array());
                let count = teams.map(|t| t.len()).unwrap_or(0);
                if count == 0 {
                    return Err(anyhow!(
                        "Linear CLI respondió pero no hay workspaces conectados aún. Conecta tu cuenta en `orca linear connect` o usa Linear MCP (OAuth)."
                    ));
                }
                return Ok(ProviderConnectionInfo {
                    connected: true,
                    transport_used: "cli".to_string(),
                    account_name: "Linear CLI".to_string(),
                    account_detail: format!("{} teams", count),
                });
            }

            // MCP mode (generous 90s init timeout for first-time browser OAuth via mcp-remote)
            let spec = Self::effective_mcp_spec(config);
            let mut client = McpClient::connect(&spec, 90).await?;
            let tools = client.list_tools().await?;

            let mut account_name = "Linear MCP".to_string();
            let mut account_detail = format!("{} tools", tools.len());

            if let Some(user_tool) = tools
                .iter()
                .find(|t| t.name == "get_user" || t.name.ends_with("get_user"))
            {
                if let Ok(res) = client
                    .call_tool(&user_tool.name, json!({ "query": "me" }))
                    .await
                {
                    if let Some(v) = extract_json_from_mcp_result(&res) {
                        if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
                            account_name = name.to_string();
                        }
                        if let Some(email) = v.get("email").and_then(|x| x.as_str()) {
                            account_detail = email.to_string();
                        }
                    }
                }
            }

            client.close().await;
            Ok(ProviderConnectionInfo {
                connected: true,
                transport_used: "mcp".to_string(),
                account_name,
                account_detail,
            })
        })
    }

    fn list_targets<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<Vec<ProviderTarget>>> {
        Box::pin(async move {
            if Self::effective_transport(config) == "cli" {
                let mut targets = Vec::new();
                let mut team_names: std::collections::HashMap<String, String> =
                    std::collections::HashMap::new();

                if let Ok(out) = Self::run_cli(
                    config,
                    &["team".into(), "list".into(), "--json".into()],
                    None,
                )
                .await
                {
                    if let Ok(val) = serde_json::from_str::<Value>(&out) {
                        let teams = val
                            .pointer("/result/teams")
                            .and_then(|t| t.as_array())
                            .or_else(|| val.as_array());
                        if let Some(arr) = teams {
                            for team in arr {
                                let id = team
                                    .get("key")
                                    .or_else(|| team.get("id"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let name = team
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(&id)
                                    .to_string();
                                let key = team
                                    .get("key")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                if !id.is_empty() {
                                    if let Some(tid) = team.get("id").and_then(|v| v.as_str()) {
                                        team_names.insert(tid.to_string(), id.clone());
                                    }
                                    targets.push(ProviderTarget {
                                        id: format!("team::{}", id),
                                        name: match &key {
                                            Some(k) => format!("{} ({})", name, k),
                                            None => name,
                                        },
                                        kind: "team".to_string(),
                                        group: None,
                                        key,
                                    });
                                }
                            }
                        }
                    }
                }

                if let Ok(out) = Self::run_cli(
                    config,
                    &["project".into(), "list".into(), "--json".into()],
                    None,
                )
                .await
                {
                    if let Ok(val) = serde_json::from_str::<Value>(&out) {
                        let projects = val
                            .pointer("/result/projects")
                            .and_then(|p| p.as_array())
                            .or_else(|| val.as_array());
                        if let Some(arr) = projects {
                            for proj in arr {
                                let p_name = proj
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let p_id = proj
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(&p_name)
                                    .to_string();
                                let team_key = proj
                                    .pointer("/teams/0/key")
                                    .or_else(|| proj.get("teamKey"))
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                                    .or_else(|| {
                                        proj.get("teamId")
                                            .and_then(|v| v.as_str())
                                            .and_then(|tid| team_names.get(tid).cloned())
                                    })
                                    .or_else(|| {
                                        targets.first().and_then(|t| {
                                            t.id.strip_prefix("team::").map(|s| s.to_string())
                                        })
                                    })
                                    .unwrap_or_default();
                                if !p_name.is_empty() && !team_key.is_empty() {
                                    targets.push(ProviderTarget {
                                        id: format!("project::{}::{}", team_key, p_id),
                                        name: format!("{} · {}", team_key, p_name),
                                        kind: "project".to_string(),
                                        group: Some(team_key),
                                        key: None,
                                    });
                                }
                            }
                        }
                    }
                }

                return Ok(targets);
            }

            // MCP mode: fetch Teams AND Projects from Linear MCP
            let spec = Self::effective_mcp_spec(config);
            let mut client = McpClient::connect(&spec, 90).await?;
            let tools = client.list_tools().await?;
            let mut targets = Vec::new();
            let mut first_team_name = String::new();

            if let Some(teams_tool) = tools
                .iter()
                .find(|t| t.name == "list_teams" || t.name.ends_with("list_teams"))
            {
                if let Ok(res) = client.call_tool(&teams_tool.name, json!({})).await {
                    if let Some(val) = extract_json_from_mcp_result(&res) {
                        let arr = val
                            .as_array()
                            .or_else(|| val.get("teams").and_then(|v| v.as_array()))
                            .or_else(|| val.get("nodes").and_then(|v| v.as_array()));
                        if let Some(teams) = arr {
                            for team in teams {
                                let name = team
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let key = team
                                    .get("key")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                let tid = team
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| name.clone());
                                let ref_val = if !name.is_empty() { name.clone() } else { tid };
                                if first_team_name.is_empty() {
                                    first_team_name = ref_val.clone();
                                }
                                if !ref_val.is_empty() {
                                    targets.push(ProviderTarget {
                                        id: format!("team::{}", ref_val),
                                        name: match &key {
                                            Some(k) => format!("{} ({})", ref_val, k),
                                            None => ref_val,
                                        },
                                        kind: "team".to_string(),
                                        group: None,
                                        key,
                                    });
                                }
                            }
                        }
                    }
                }
            }

            if let Some(proj_tool) = tools
                .iter()
                .find(|t| t.name == "list_projects" || t.name.ends_with("list_projects"))
            {
                if let Ok(res) = client
                    .call_tool(&proj_tool.name, json!({ "limit": 100 }))
                    .await
                {
                    if let Some(val) = extract_json_from_mcp_result(&res) {
                        let arr = val
                            .as_array()
                            .or_else(|| val.get("projects").and_then(|v| v.as_array()))
                            .or_else(|| val.get("nodes").and_then(|v| v.as_array()));
                        if let Some(projects) = arr {
                            for proj in projects {
                                let p_name = proj
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let team_ref = proj
                                    .pointer("/teams/0/name")
                                    .or_else(|| proj.pointer("/teams/0"))
                                    .or_else(|| proj.get("team"))
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| first_team_name.clone());
                                if !p_name.is_empty() && !team_ref.is_empty() {
                                    targets.push(ProviderTarget {
                                        id: format!("project::{}::{}", team_ref, p_name),
                                        name: format!("{} · {}", team_ref, p_name),
                                        kind: "project".to_string(),
                                        group: Some(team_ref),
                                        key: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }

            client.close().await;
            Ok(targets)
        })
    }

    fn create_ticket<'a>(
        &'a self,
        config: &'a ProviderConfig,
        draft: &'a TicketDraft,
    ) -> BoxFuture<'a, Result<CreatedTicket>> {
        Box::pin(async move {
            let (team_ref, project_ref) = parse_linear_target(&draft.target_id);
            if team_ref.is_empty() {
                return Err(anyhow!(
                    "Selecciona un equipo o proyecto de Linear antes de crear el ticket."
                ));
            }

            let mut desc_md = draft.description.trim().to_string();
            if let Some(ref owner) = draft.assignee_hint {
                if !owner.trim().is_empty() && !desc_md.contains(owner.trim()) {
                    if !desc_md.is_empty() {
                        desc_md.push_str("\n\n");
                    }
                    desc_md.push_str(&format!("**Responsable / Owner:** {}", owner.trim()));
                }
            }

            let labels: Vec<String> = if !draft.labels.is_empty() {
                draft.labels.clone()
            } else {
                config.default_labels.clone()
            };

            if Self::effective_transport(config) == "cli" {
                let mut args: Vec<String> = vec![
                    "create".into(),
                    "--title".into(),
                    draft.title.trim().to_string(),
                    "--team".into(),
                    team_ref.clone(),
                    "--body-file".into(),
                    "-".into(),
                    "--json".into(),
                ];
                if let Some(ref proj) = project_ref {
                    args.push("--project".into());
                    args.push(proj.clone());
                }
                if let Some(prio) = draft.priority.as_deref() {
                    if matches!(prio, "urgent" | "high" | "medium" | "low") {
                        args.push("--priority".into());
                        args.push(prio.to_string());
                    }
                }
                for lbl in &labels {
                    if !lbl.trim().is_empty() {
                        args.push("--label".into());
                        args.push(lbl.trim().to_string());
                    }
                }

                let out = Self::run_cli(config, &args, Some(&desc_md)).await?;
                let val: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
                let identifier = val
                    .pointer("/result/issue/identifier")
                    .or_else(|| val.pointer("/result/identifier"))
                    .or_else(|| val.get("identifier"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Linear")
                    .to_string();
                let url = val
                    .pointer("/result/issue/url")
                    .or_else(|| val.pointer("/result/url"))
                    .or_else(|| val.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("https://linear.app")
                    .to_string();

                return Ok(CreatedTicket {
                    provider_id: "linear".to_string(),
                    external_id: identifier,
                    external_url: url,
                    target_id: draft.target_id.clone(),
                });
            }

            // MCP mode: call `save_issue` or `create_issue` on Linear MCP
            let spec = Self::effective_mcp_spec(config);
            let mut client = McpClient::connect(&spec, 90).await?;
            let tools = client.list_tools().await?;
            let issue_tool = tools
                .iter()
                .find(|t| {
                    t.name == "save_issue"
                        || t.name == "create_issue"
                        || t.name.ends_with("save_issue")
                        || t.name.ends_with("create_issue")
                })
                .ok_or_else(|| {
                    anyhow!(
                        "El servidor Linear MCP no expone `save_issue` ni `create_issue`."
                    )
                })?;

            // Adapt team argument name based on the tool's JSON inputSchema (`team` vs `teamId`)
            let props = issue_tool.input_schema.get("properties");
            let team_key = if props.and_then(|p| p.get("team")).is_some() {
                "team"
            } else {
                "teamId"
            };

            let mut args = json!({
                "title": draft.title.trim(),
                "description": desc_md,
            });
            args[team_key] = json!(team_ref);

            if let Some(proj) = project_ref {
                let proj_key = if props.and_then(|p| p.get("project")).is_some() {
                    "project"
                } else {
                    "projectId"
                };
                args[proj_key] = json!(proj);
            }
            if let Some(prio) = map_priority_to_linear_num(draft.priority.as_deref()) {
                args["priority"] = json!(prio);
            }
            if !labels.is_empty() && props.and_then(|p| p.get("labels")).is_some() {
                args["labels"] = json!(labels);
            }

            let res = client.call_tool(&issue_tool.name, args).await?;
            client.close().await;

            let (identifier, url) = extract_linear_issue_ref(&res);
            Ok(CreatedTicket {
                provider_id: "linear".to_string(),
                external_id: identifier,
                external_url: url,
                target_id: draft.target_id.clone(),
            })
        })
    }
}

fn extract_linear_issue_ref(res: &Value) -> (String, String) {
    if let Some(v) = extract_json_from_mcp_result(res) {
        let obj = v.get("issue").unwrap_or(&v);
        let id = obj
            .get("identifier")
            .and_then(|x| x.as_str())
            .unwrap_or("Linear")
            .to_string();
        let url = obj
            .get("url")
            .and_then(|x| x.as_str())
            .unwrap_or("https://linear.app")
            .to_string();
        if url.starts_with("http") {
            return (id, url);
        }
    }
    let text = extract_text_from_mcp_result(res);
    let url = text
        .split_whitespace()
        .find(|w| w.starts_with("https://linear.app/"))
        .map(|w| w.trim_end_matches([')', '.', ',', '"']).to_string())
        .unwrap_or_else(|| "https://linear.app".to_string());
    let id = url
        .split("/issue/")
        .nth(1)
        .and_then(|s| s.split('/').next())
        .unwrap_or("Linear")
        .to_string();
    (id, url)
}
