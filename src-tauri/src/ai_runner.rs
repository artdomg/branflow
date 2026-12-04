use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::integrations::{enriched_path, resolve_executable};
use crate::models::{
    AiCliConfig, AiCliProviderInfo, AiCliVerifyResult, AppSettings, ChatMessage,
};

struct CliCatalogSpec {
    id: &'static str,
    name: &'static str,
    default_binary: &'static str,
    description_es: &'static str,
    description_en: &'static str,
    model_placeholder: &'static str,
    extra_args_placeholder: &'static str,
}

const CLI_CATALOG: &[CliCatalogSpec] = &[
    CliCatalogSpec {
        id: "claude_cli",
        name: "Claude Code",
        default_binary: "claude",
        description_es: "Usa tu sesión local de Claude Code CLI en modo headless sin API key.",
        description_en: "Uses your local Claude Code CLI session in headless mode with no API key.",
        model_placeholder: "sonnet, opus o haiku (opcional)",
        extra_args_placeholder: "--effort low",
    },
    CliCatalogSpec {
        id: "codex_cli",
        name: "Codex CLI",
        default_binary: "codex",
        description_es: "Usa tu sesión local de OpenAI Codex CLI en modo solo lectura efímero.",
        description_en: "Uses your local OpenAI Codex CLI session in ephemeral read-only mode.",
        model_placeholder: "gpt-5, o4-mini (opcional)",
        extra_args_placeholder: "-c model_reasoning_effort=low",
    },
    CliCatalogSpec {
        id: "agy_cli",
        name: "Antigravity (agy)",
        default_binary: "agy",
        description_es: "Usa Antigravity CLI (agy -p) con tu cuenta local de Google Antigravity.",
        description_en: "Uses Antigravity CLI (agy -p) with your local Google Antigravity account.",
        model_placeholder: "Modelo de agy (opcional)",
        extra_args_placeholder: "--effort low",
    },
    CliCatalogSpec {
        id: "opencode_cli",
        name: "OpenCode",
        default_binary: "opencode",
        description_es: "Usa OpenCode CLI (opencode run) con el proveedor configurado en tu equipo.",
        description_en: "Uses OpenCode CLI (opencode run) with your locally configured provider.",
        model_placeholder: "provider/model (opcional)",
        extra_args_placeholder: "--agent build",
    },
    CliCatalogSpec {
        id: "gemini_cli",
        name: "Gemini CLI",
        default_binary: "gemini",
        description_es: "Usa Google Gemini CLI (gemini -p) en modo texto no interactivo.",
        description_en: "Uses Google Gemini CLI (gemini -p) in non-interactive text mode.",
        model_placeholder: "gemini-2.5-pro, gemini-2.5-flash (opcional)",
        extra_args_placeholder: "",
    },
];

pub fn has_claude_cli() -> bool {
    resolve_executable("claude").is_some()
}

pub fn has_codex_cli() -> bool {
    resolve_executable("codex").is_some()
}

pub fn is_external_ai_provider(provider: &str) -> bool {
    matches!(
        provider,
        "claude_cli"
            | "codex_cli"
            | "agy_cli"
            | "opencode_cli"
            | "gemini_cli"
            | "ollama"
            | "openai_compatible"
    )
}

fn find_spec(provider_id: &str) -> Option<&'static CliCatalogSpec> {
    CLI_CATALOG.iter().find(|s| s.id == provider_id)
}

fn resolve_cli_binary(spec: &CliCatalogSpec, cfg: Option<&AiCliConfig>) -> Option<PathBuf> {
    let custom = cfg.map(|c| c.command.trim()).unwrap_or("");
    let target = if custom.is_empty() {
        spec.default_binary
    } else {
        custom
    };
    resolve_executable(target)
}

async fn probe_cli_version(bin: &PathBuf) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.env("PATH", enriched_path())
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let output = tokio::time::timeout(Duration::from_secs(4), cmd.output())
        .await
        .ok()?
        .ok()?;

    let raw = if !output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else {
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let first_line = raw
        .lines()
        .map(|l| strip_ansi(l).trim().to_string())
        .find(|l| !l.is_empty())?;
    Some(truncate_chars(&first_line, 64))
}

/// Lists all supported AI CLIs with live detection status, resolved executable path, and version.
pub async fn list_ai_cli_providers(settings: &AppSettings) -> Vec<AiCliProviderInfo> {
    let futs = CLI_CATALOG.iter().map(|spec| {
        let cfg = settings.ai_cli_configs.get(spec.id).cloned();
        async move {
            let resolved = resolve_cli_binary(spec, cfg.as_ref());
            let version = match &resolved {
                Some(path) => probe_cli_version(path).await,
                None => None,
            };
            AiCliProviderInfo {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                default_binary: spec.default_binary.to_string(),
                description_es: spec.description_es.to_string(),
                description_en: spec.description_en.to_string(),
                model_placeholder: spec.model_placeholder.to_string(),
                extra_args_placeholder: spec.extra_args_placeholder.to_string(),
                installed: resolved.is_some(),
                resolved_path: resolved.map(|p| p.to_string_lossy().into_owned()),
                version,
            }
        }
    });

    join_all(futs).await
}

/// Runs a real end-to-end verification prompt against an AI CLI and measures response latency.
pub async fn verify_ai_cli(provider_id: &str, config: &AiCliConfig) -> AiCliVerifyResult {
    let started = Instant::now();
    let Some(spec) = find_spec(provider_id) else {
        return AiCliVerifyResult {
            ok: false,
            provider_id: provider_id.to_string(),
            resolved_path: None,
            version: None,
            latency_ms: 0,
            sample_reply: String::new(),
            error: Some(format!("CLI de IA desconocido: {}", provider_id)),
        };
    };

    let resolved = resolve_cli_binary(spec, Some(config));
    let Some(bin_path) = resolved else {
        let binary_name = if config.command.trim().is_empty() {
            spec.default_binary
        } else {
            config.command.trim()
        };
        return AiCliVerifyResult {
            ok: false,
            provider_id: provider_id.to_string(),
            resolved_path: None,
            version: None,
            latency_ms: started.elapsed().as_millis() as u64,
            sample_reply: String::new(),
            error: Some(format!(
                "No se encontró `{}` en el PATH. Instálalo o indica la ruta completa al ejecutable.",
                binary_name
            )),
        };
    };

    let resolved_str = bin_path.to_string_lossy().into_owned();
    let version = probe_cli_version(&bin_path).await;

    let system = "Reply with only the single word: OK";
    let user = "Health check. Reply with OK.";

    let res = run_cli_by_id(provider_id, &bin_path, config, system, user, &[], 45).await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match res {
        Ok(reply) => AiCliVerifyResult {
            ok: true,
            provider_id: provider_id.to_string(),
            resolved_path: Some(resolved_str),
            version,
            latency_ms,
            sample_reply: truncate_chars(reply.trim(), 80),
            error: None,
        },
        Err(err) => AiCliVerifyResult {
            ok: false,
            provider_id: provider_id.to_string(),
            resolved_path: Some(resolved_str),
            version,
            latency_ms,
            sample_reply: String::new(),
            error: Some(err.to_string()),
        },
    }
}

/// Runs a text completion against whichever AI backend is configured:
/// - Local AI CLIs: `claude_cli`, `codex_cli`, `agy_cli`, `opencode_cli`, `gemini_cli`
/// - Local/remote HTTP: `ollama`, `openai_compatible`
pub async fn run_ai_prompt(
    settings: &AppSettings,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    temperature: f32,
) -> Result<String> {
    if let Some(spec) = find_spec(&settings.llm_provider) {
        let cfg = settings
            .ai_cli_configs
            .get(spec.id)
            .cloned()
            .unwrap_or_default();
        let bin = resolve_cli_binary(spec, Some(&cfg)).ok_or_else(|| {
            anyhow!(
                "No se encontró `{}` ({}) en tu equipo. Configúralo o elige otro motor en Ajustes > IA.",
                if cfg.command.trim().is_empty() {
                    spec.default_binary
                } else {
                    cfg.command.trim()
                },
                spec.name
            )
        })?;
        return run_cli_by_id(spec.id, &bin, &cfg, system_prompt, user_prompt, history, 110).await;
    }

    match settings.llm_provider.as_str() {
        "ollama" | "openai_compatible" => {
            run_openai_compatible(settings, system_prompt, user_prompt, history, temperature).await
        }
        other => Err(anyhow!("Proveedor IA no soporta prompts externos: {}", other)),
    }
}

async fn run_cli_by_id(
    provider_id: &str,
    bin: &PathBuf,
    cfg: &AiCliConfig,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    timeout_secs: u64,
) -> Result<String> {
    match provider_id {
        "claude_cli" => {
            run_claude_cli(bin, cfg, system_prompt, user_prompt, history, timeout_secs).await
        }
        "codex_cli" => {
            run_codex_cli(bin, cfg, system_prompt, user_prompt, history, timeout_secs).await
        }
        "agy_cli" => {
            run_agy_cli(bin, cfg, system_prompt, user_prompt, history, timeout_secs).await
        }
        "opencode_cli" => {
            run_opencode_cli(bin, cfg, system_prompt, user_prompt, history, timeout_secs).await
        }
        "gemini_cli" => {
            run_gemini_cli(bin, cfg, system_prompt, user_prompt, history, timeout_secs).await
        }
        other => Err(anyhow!("CLI de IA no soportado: {}", other)),
    }
}

fn compose_single_prompt(
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
) -> String {
    let mut full = String::new();
    if !system_prompt.trim().is_empty() {
        full.push_str("<instructions>\n");
        full.push_str(system_prompt.trim());
        full.push_str("\n</instructions>\n\n");
    }
    if !history.is_empty() {
        full.push_str("<conversation_history>\n");
        for msg in history.iter().rev().take(6).rev() {
            full.push_str(&format!("{}: {}\n", msg.role, msg.content));
        }
        full.push_str("</conversation_history>\n\n");
    }
    full.push_str(user_prompt.trim());
    full
}

async fn run_claude_cli(
    bin: &PathBuf,
    cfg: &AiCliConfig,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    timeout_secs: u64,
) -> Result<String> {
    let prompt = compose_single_prompt(system_prompt, user_prompt, history);

    let mut cmd = Command::new(bin);
    cmd.env("PATH", enriched_path()).args([
        "-p",
        "--output-format",
        "text",
        "--tools",
        "",
        "--no-session-persistence",
    ]);

    if !cfg.model.trim().is_empty() {
        cmd.args(["--model", cfg.model.trim()]);
    }
    for arg in split_extra_args(&cfg.extra_args) {
        cmd.arg(arg);
    }

    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().context("No se pudo iniciar `claude` CLI")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(prompt.as_bytes()).await?;
        drop(stdin);
    }

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait_with_output())
        .await
        .map_err(|_| anyhow!("Tiempo de espera agotado ejecutando `claude` CLI."))?
        .context("Error esperando respuesta de `claude` CLI")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(anyhow!("Claude Code devolvió un error: {}", detail));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Err(anyhow!("Claude Code no devolvió texto."));
    }
    Ok(text)
}

async fn run_codex_cli(
    bin: &PathBuf,
    cfg: &AiCliConfig,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    timeout_secs: u64,
) -> Result<String> {
    let prompt = compose_single_prompt(system_prompt, user_prompt, history);
    let out_file = std::env::temp_dir().join(format!("branflow_codex_{}.txt", uuid::Uuid::new_v4()));

    let mut cmd = Command::new(bin);
    cmd.env("PATH", enriched_path())
        .args([
            "exec",
            "--ephemeral",
            "--skip-git-repo-check",
            "-s",
            "read-only",
            "-o",
        ])
        .arg(&out_file);

    if !cfg.model.trim().is_empty() {
        cmd.args(["-m", cfg.model.trim()]);
    }
    for arg in split_extra_args(&cfg.extra_args) {
        cmd.arg(arg);
    }

    cmd.arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().context("No se pudo iniciar `codex` CLI")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(prompt.as_bytes()).await?;
        drop(stdin);
    }

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait_with_output())
        .await
        .map_err(|_| {
            let _ = std::fs::remove_file(&out_file);
            anyhow!("Tiempo de espera agotado ejecutando `codex` CLI.")
        })?
        .context("Error esperando respuesta de `codex` CLI")?;

    let file_text = std::fs::read_to_string(&out_file).ok();
    let _ = std::fs::remove_file(&out_file);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(anyhow!("Codex CLI devolvió un error: {}", detail));
    }

    let text = file_text
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| String::from_utf8_lossy(&output.stdout).to_string())
        .trim()
        .to_string();

    if text.is_empty() {
        return Err(anyhow!("Codex CLI no devolvió texto."));
    }
    Ok(text)
}

async fn run_agy_cli(
    bin: &PathBuf,
    cfg: &AiCliConfig,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    timeout_secs: u64,
) -> Result<String> {
    let mut prompt = compose_single_prompt(system_prompt, user_prompt, history);
    // Keep argv well under macOS ARG_MAX even for very long meetings
    if prompt.len() > 140_000 {
        prompt.truncate(140_000);
    }

    let mut cmd = Command::new(bin);
    cmd.env("PATH", enriched_path()).args([
        "--output-format",
        "text",
        "--disable-slash-commands",
        "--print-timeout",
        &format!("{}s", timeout_secs.saturating_sub(5).max(15)),
    ]);

    if !cfg.model.trim().is_empty() {
        cmd.args(["--model", cfg.model.trim()]);
    }
    for arg in split_extra_args(&cfg.extra_args) {
        cmd.arg(arg);
    }

    cmd.arg("-p")
        .arg(&prompt)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), cmd.output())
        .await
        .map_err(|_| anyhow!("Tiempo de espera agotado ejecutando `agy` (Antigravity)."))?
        .context("No se pudo iniciar `agy` CLI")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(anyhow!("Antigravity (agy) devolvió un error: {}", detail));
    }

    let text = strip_ansi(&String::from_utf8_lossy(&output.stdout))
        .trim()
        .to_string();
    if text.is_empty() {
        return Err(anyhow!("Antigravity (agy) no devolvió texto."));
    }
    Ok(text)
}

async fn run_opencode_cli(
    bin: &PathBuf,
    cfg: &AiCliConfig,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    timeout_secs: u64,
) -> Result<String> {
    let prompt = compose_single_prompt(system_prompt, user_prompt, history);

    let mut cmd = Command::new(bin);
    cmd.env("PATH", enriched_path())
        .args(["run", "--archived", "--format", "json"]);

    if !cfg.model.trim().is_empty() {
        cmd.args(["--model", cfg.model.trim()]);
    }
    for arg in split_extra_args(&cfg.extra_args) {
        cmd.arg(arg);
    }

    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().context("No se pudo iniciar `opencode` CLI")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(prompt.as_bytes()).await?;
        drop(stdin);
    }

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait_with_output())
        .await
        .map_err(|_| anyhow!("Tiempo de espera agotado ejecutando `opencode` CLI."))?
        .context("Error esperando respuesta de `opencode` CLI")?;

    let stdout_raw = String::from_utf8_lossy(&output.stdout).into_owned();

    if !output.status.success() {
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr))
            .trim()
            .to_string();
        let detail = if !stderr.is_empty() {
            stderr
        } else {
            strip_ansi(&stdout_raw).trim().to_string()
        };
        return Err(anyhow!("OpenCode devolvió un error: {}", detail));
    }

    let text = extract_opencode_json_text(&stdout_raw)
        .unwrap_or_else(|| strip_ansi(&stdout_raw).trim().to_string());

    if text.trim().is_empty() {
        return Err(anyhow!("OpenCode no devolvió texto."));
    }
    Ok(text.trim().to_string())
}

async fn run_gemini_cli(
    bin: &PathBuf,
    cfg: &AiCliConfig,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    timeout_secs: u64,
) -> Result<String> {
    let prompt = compose_single_prompt(system_prompt, user_prompt, history);

    let mut cmd = Command::new(bin);
    cmd.env("PATH", enriched_path())
        .args(["--output-format", "text"]);

    if !cfg.model.trim().is_empty() {
        cmd.args(["-m", cfg.model.trim()]);
    }
    for arg in split_extra_args(&cfg.extra_args) {
        cmd.arg(arg);
    }

    cmd.args(["-p", ""])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().context("No se pudo iniciar `gemini` CLI")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(prompt.as_bytes()).await?;
        drop(stdin);
    }

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait_with_output())
        .await
        .map_err(|_| anyhow!("Tiempo de espera agotado ejecutando `gemini` CLI."))?
        .context("Error esperando respuesta de `gemini` CLI")?;

    if !output.status.success() {
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr))
            .trim()
            .to_string();
        let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout))
            .trim()
            .to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(anyhow!("Gemini CLI devolvió un error: {}", detail));
    }

    let text = strip_ansi(&String::from_utf8_lossy(&output.stdout))
        .trim()
        .to_string();
    if text.is_empty() {
        return Err(anyhow!("Gemini CLI no devolvió texto."));
    }
    Ok(text)
}

fn extract_opencode_json_text(raw: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        if val.get("type").and_then(|t| t.as_str()) == Some("text") {
            if let Some(txt) = val
                .get("part")
                .and_then(|p| p.get("text"))
                .and_then(|t| t.as_str())
            {
                if !txt.is_empty() {
                    parts.push(txt.to_string());
                }
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(""))
    }
}

fn split_extra_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in raw.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for ch in chars.by_ref() {
                    if ch.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

async fn run_openai_compatible(
    settings: &AppSettings,
    system_prompt: &str,
    user_prompt: &str,
    history: &[ChatMessage],
    temperature: f32,
) -> Result<String> {
    #[derive(Serialize)]
    struct OpenAiChatRequest {
        model: String,
        messages: Vec<OpenAiMessage>,
        temperature: f32,
    }

    #[derive(Serialize, Deserialize)]
    struct OpenAiMessage {
        role: String,
        content: String,
    }

    #[derive(Deserialize)]
    struct OpenAiChatResponse {
        choices: Vec<OpenAiChoice>,
    }

    #[derive(Deserialize)]
    struct OpenAiChoice {
        message: OpenAiMessage,
    }

    let base = settings.llm_base_url.trim_end_matches('/');
    let url = format!("{}/chat/completions", base);

    let mut messages = vec![OpenAiMessage {
        role: "system".to_string(),
        content: system_prompt.to_string(),
    }];
    for h in history.iter().rev().take(6).rev() {
        messages.push(OpenAiMessage {
            role: h.role.clone(),
            content: h.content.clone(),
        });
    }
    messages.push(OpenAiMessage {
        role: "user".to_string(),
        content: user_prompt.to_string(),
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

    let mut req = client.post(&url).json(&OpenAiChatRequest {
        model: settings.llm_model.clone(),
        messages,
        temperature,
    });

    if !settings.llm_api_key.trim().is_empty() {
        req = req.bearer_auth(settings.llm_api_key.trim());
    }

    let resp = req.send().await.with_context(|| {
        format!(
            "No se pudo conectar con el servidor LLM en {}. Verifica que Ollama/LM Studio esté activo o selecciona un CLI de IA en Ajustes > IA.",
            url
        )
    })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "El servidor LLM devolvió error HTTP {}: {}",
            status,
            body
        ));
    }

    let parsed: OpenAiChatResponse = resp
        .json()
        .await
        .context("Respuesta inválida del servidor LLM")?;

    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content.trim().to_string())
        .ok_or_else(|| anyhow!("El servidor LLM no devolvió ningún contenido"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opencode_ndjson_text_events() {
        let ndjson = r#"{"type":"step_start","part":{"type":"step-start"}}
{"type":"text","part":{"type":"text","text":"Hola "}}
{"type":"text","part":{"type":"text","text":"mundo"}}
{"type":"step_finish","part":{"type":"step-finish"}}"#;
        assert_eq!(
            extract_opencode_json_text(ndjson).as_deref(),
            Some("Hola mundo")
        );
    }

    #[test]
    fn splits_quoted_extra_args_cleanly() {
        assert_eq!(
            split_extra_args("--effort low --agent \"fast writer\""),
            vec!["--effort", "low", "--agent", "fast writer"]
        );
    }
}
