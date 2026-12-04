use std::process::Stdio;

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::process::Command;

use super::mcp::{
    extract_json_from_mcp_result, extract_text_from_mcp_result, split_command_line, McpClient,
};
use super::{
    enriched_path, resolve_executable, BoxFuture, CreatedTicket, ProviderConfig,
    ProviderConnectionInfo, ProviderMetadata, ProviderTarget, ProviderTransportDef, TicketDraft,
    TicketProvider,
};

const DEFAULT_GH_CLI: &str = "gh";
const DEFAULT_GH_MCP: &str = "github-mcp-server stdio";

pub struct GitHubProvider;

impl GitHubProvider {
    pub fn new() -> Self {
        Self
    }

    fn effective_transport(config: &ProviderConfig) -> &str {
        if config.transport == "mcp" {
            "mcp"
        } else {
            "cli"
        }
    }

    fn effective_cli_bin(config: &ProviderConfig) -> String {
        let raw = config.cli_command.trim();
        if raw.is_empty() {
            DEFAULT_GH_CLI.to_string()
        } else {
            raw.to_string()
        }
    }

    fn effective_mcp_spec(config: &ProviderConfig) -> String {
        let raw = config.mcp_command.trim();
        if raw.is_empty() {
            DEFAULT_GH_MCP.to_string()
        } else {
            raw.to_string()
        }
    }

    async fn run_gh(config: &ProviderConfig, args: &[&str]) -> Result<String> {
        let cli_spec = Self::effective_cli_bin(config);
        let parts = split_command_line(&cli_spec);
        let bin_name = parts.first().map(|s| s.as_str()).unwrap_or(DEFAULT_GH_CLI);
        let bin = resolve_executable(bin_name).ok_or_else(|| {
            anyhow!(
                "No se encontró GitHub CLI ('{}'). Instálalo con `brew install gh` y ejecuta `gh auth login`.",
                bin_name
            )
        })?;

        let mut cmd = Command::new(bin);
        cmd.env("PATH", enriched_path())
            .args(&parts[1..])
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = cmd
            .output()
            .await
            .context("Error al ejecutar GitHub CLI (`gh`)")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            return Err(anyhow!("GitHub CLI error: {}", detail));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

#[derive(Deserialize)]
struct GhUser {
    login: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct GhApiRepo {
    full_name: String,
    private: bool,
}

#[derive(Deserialize)]
struct GhRepoListItem {
    #[serde(rename = "nameWithOwner")]
    name_with_owner: String,
    #[serde(rename = "isPrivate")]
    is_private: bool,
}

impl TicketProvider for GitHubProvider {
    fn metadata(&self) -> ProviderMetadata {
        let gh_found = resolve_executable(DEFAULT_GH_CLI).is_some();
        let mcp_found = resolve_executable("github-mcp-server").is_some()
            || resolve_executable("npx").is_some();

        ProviderMetadata {
            id: "github".to_string(),
            name: "GitHub".to_string(),
            description_es:
                "Vincula conversaciones a cualquier repositorio y crea issues usando tu sesión local de GitHub CLI o MCP."
                    .to_string(),
            description_en:
                "Link conversations to any repository and create issues using your local GitHub CLI or MCP session."
                    .to_string(),
            supports_priority: false,
            supports_labels: true,
            target_label_es: "Repositorio".to_string(),
            target_label_en: "Repository".to_string(),
            target_placeholder: "owner/repo".to_string(),
            default_transport: "cli".to_string(),
            transports: vec![
                ProviderTransportDef {
                    id: "cli".to_string(),
                    label_es: "GitHub CLI (gh)".to_string(),
                    label_en: "GitHub CLI (gh)".to_string(),
                    description_es:
                        "Usa tu sesión autenticada en `gh` (sin copiar tokens manuales)."
                            .to_string(),
                    description_en:
                        "Uses your authenticated `gh` session (no manual tokens needed)."
                            .to_string(),
                    command_label_es: "Comando CLI".to_string(),
                    command_label_en: "CLI command".to_string(),
                    default_command: DEFAULT_GH_CLI.to_string(),
                    available: gh_found,
                    detected_hint_es: if gh_found {
                        "`gh` detectado en tu equipo".to_string()
                    } else {
                        "Instala con `brew install gh` y ejecuta `gh auth login`".to_string()
                    },
                    detected_hint_en: if gh_found {
                        "`gh` detected on your Mac".to_string()
                    } else {
                        "Install via `brew install gh` and run `gh auth login`".to_string()
                    },
                },
                ProviderTransportDef {
                    id: "mcp".to_string(),
                    label_es: "GitHub MCP".to_string(),
                    label_en: "GitHub MCP".to_string(),
                    description_es:
                        "Conecta a un servidor GitHub MCP (comando stdio o URL Streamable HTTP)."
                            .to_string(),
                    description_en:
                        "Connect to a GitHub MCP server (stdio command or Streamable HTTP URL)."
                            .to_string(),
                    command_label_es: "Comando o URL MCP".to_string(),
                    command_label_en: "MCP command or URL".to_string(),
                    default_command: DEFAULT_GH_MCP.to_string(),
                    available: mcp_found,
                    detected_hint_es: "Ej. `github-mcp-server stdio` o URL de servidor MCP"
                        .to_string(),
                    detected_hint_en: "E.g. `github-mcp-server stdio` or an MCP server URL"
                        .to_string(),
                },
            ],
        }
    }

    fn default_config(&self) -> ProviderConfig {
        let gh_found = resolve_executable(DEFAULT_GH_CLI).is_some();
        ProviderConfig {
            provider_id: "github".to_string(),
            enabled: gh_found,
            transport: "cli".to_string(),
            cli_command: DEFAULT_GH_CLI.to_string(),
            mcp_command: DEFAULT_GH_MCP.to_string(),
            default_labels: Vec::new(),
            credentials: Default::default(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<ProviderConnectionInfo>> {
        Box::pin(async move {
            if Self::effective_transport(config) == "mcp" {
                let spec = Self::effective_mcp_spec(config);
                let mut client = McpClient::connect(&spec, 45).await?;
                let tools = client.list_tools().await?;
                let mut account_name = "GitHub MCP".to_string();
                let mut account_detail = format!("{} tools", tools.len());

                if let Some(me_tool) = tools
                    .iter()
                    .find(|t| t.name == "get_me" || t.name.ends_with("get_me"))
                {
                    if let Ok(res) = client.call_tool(&me_tool.name, json!({})).await {
                        if let Some(v) = extract_json_from_mcp_result(&res) {
                            if let Some(login) = v.get("login").and_then(|x| x.as_str()) {
                                account_detail = format!("@{}", login);
                                account_name = v
                                    .get("name")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or(login)
                                    .to_string();
                            }
                        }
                    }
                }

                client.close().await;
                return Ok(ProviderConnectionInfo {
                    connected: true,
                    transport_used: "mcp".to_string(),
                    account_name,
                    account_detail,
                });
            }

            // CLI mode via `gh`
            let out = Self::run_gh(config, &["api", "user"]).await?;
            let user: GhUser = serde_json::from_str(&out)
                .context("No se pudo interpretar el usuario de GitHub CLI. Ejecuta `gh auth login`.")?;

            Ok(ProviderConnectionInfo {
                connected: true,
                transport_used: "cli".to_string(),
                account_name: user.name.unwrap_or_else(|| user.login.clone()),
                account_detail: format!("@{} (gh CLI)", user.login),
            })
        })
    }

    fn list_targets<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<Vec<ProviderTarget>>> {
        Box::pin(async move {
            if Self::effective_transport(config) == "mcp" {
                let spec = Self::effective_mcp_spec(config);
                let mut client = McpClient::connect(&spec, 45).await?;
                let tools = client.list_tools().await?;
                let mut targets = Vec::new();

                if let Some(search_tool) = tools.iter().find(|t| {
                    t.name == "search_repositories"
                        || t.name == "list_repositories"
                        || t.name.contains("repositories")
                }) {
                    let args = if search_tool.name.contains("search") {
                        json!({ "query": "sort:updated-desc", "perPage": 50 })
                    } else {
                        json!({ "perPage": 50 })
                    };
                    if let Ok(res) = client.call_tool(&search_tool.name, args).await {
                        if let Some(v) = extract_json_from_mcp_result(&res) {
                            let items = v
                                .get("items")
                                .and_then(|x| x.as_array())
                                .or_else(|| v.as_array());
                            if let Some(arr) = items {
                                for repo in arr {
                                    if let Some(full) = repo
                                        .get("full_name")
                                        .or_else(|| repo.get("nameWithOwner"))
                                        .and_then(|x| x.as_str())
                                    {
                                        let owner = full.split('/').next().map(|s| s.to_string());
                                        targets.push(ProviderTarget {
                                            id: full.to_string(),
                                            name: full.to_string(),
                                            kind: "repo".to_string(),
                                            group: owner,
                                            key: None,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }

                client.close().await;
                return Ok(targets);
            }

            // CLI mode via `gh`: list both personal & org repos sorted by recent updates
            if let Ok(out) = Self::run_gh(
                config,
                &[
                    "api",
                    "user/repos?sort=updated&per_page=100&affiliation=owner,collaborator,organization_member",
                ],
            )
            .await
            {
                if let Ok(repos) = serde_json::from_str::<Vec<GhApiRepo>>(&out) {
                    return Ok(repos
                        .into_iter()
                        .map(|r| {
                            let owner = r.full_name.split('/').next().map(|s| s.to_string());
                            ProviderTarget {
                                id: r.full_name.clone(),
                                name: if r.private {
                                    format!("{} (private)", r.full_name)
                                } else {
                                    r.full_name
                                },
                                kind: "repo".to_string(),
                                group: owner,
                                key: None,
                            }
                        })
                        .collect());
                }
            }

            // Fallback to `gh repo list`
            let out = Self::run_gh(
                config,
                &["repo", "list", "--limit", "100", "--json", "nameWithOwner,isPrivate"],
            )
            .await?;
            let repos: Vec<GhRepoListItem> = serde_json::from_str(&out)?;
            Ok(repos
                .into_iter()
                .map(|r| {
                    let owner = r.name_with_owner.split('/').next().map(|s| s.to_string());
                    ProviderTarget {
                        id: r.name_with_owner.clone(),
                        name: if r.is_private {
                            format!("{} (private)", r.name_with_owner)
                        } else {
                            r.name_with_owner
                        },
                        kind: "repo".to_string(),
                        group: owner,
                        key: None,
                    }
                })
                .collect())
        })
    }

    fn create_ticket<'a>(
        &'a self,
        config: &'a ProviderConfig,
        draft: &'a TicketDraft,
    ) -> BoxFuture<'a, Result<CreatedTicket>> {
        Box::pin(async move {
            let repo = draft.target_id.trim();
            if !repo.contains('/') {
                return Err(anyhow!(
                    "Selecciona un repositorio de GitHub con formato owner/repo (recibido: '{}').",
                    repo
                ));
            }

            let mut body_md = draft.description.trim().to_string();
            if let Some(ref owner_hint) = draft.assignee_hint {
                if !owner_hint.trim().is_empty() && !body_md.contains(owner_hint.trim()) {
                    if !body_md.is_empty() {
                        body_md.push_str("\n\n");
                    }
                    body_md.push_str(&format!("**Responsable / Owner:** {}", owner_hint.trim()));
                }
            }

            let labels: Vec<String> = if !draft.labels.is_empty() {
                draft.labels.clone()
            } else {
                config.default_labels.clone()
            };

            if Self::effective_transport(config) == "mcp" {
                let mut parts = repo.splitn(2, '/');
                let owner = parts.next().unwrap_or("");
                let repo_name = parts.next().unwrap_or("");

                let spec = Self::effective_mcp_spec(config);
                let mut client = McpClient::connect(&spec, 45).await?;
                let tools = client.list_tools().await?;
                let create_tool = tools
                    .iter()
                    .find(|t| t.name == "create_issue" || t.name.ends_with("create_issue"))
                    .ok_or_else(|| {
                        anyhow!("El servidor GitHub MCP no expone la herramienta `create_issue`.")
                    })?;

                let mut args = json!({
                    "owner": owner,
                    "repo": repo_name,
                    "title": draft.title.trim(),
                    "body": body_md,
                });
                if !labels.is_empty() {
                    args["labels"] = json!(labels);
                }

                let res = client.call_tool(&create_tool.name, args).await?;
                client.close().await;

                let (ext_id, ext_url) = extract_github_issue_ref(&res, repo);
                return Ok(CreatedTicket {
                    provider_id: "github".to_string(),
                    external_id: ext_id,
                    external_url: ext_url,
                    target_id: repo.to_string(),
                });
            }

            // CLI mode via `gh issue create`
            let title_str = draft.title.trim().to_string();
            let mut args: Vec<String> = vec![
                "issue".into(),
                "create".into(),
                "--repo".into(),
                repo.to_string(),
                "--title".into(),
                title_str.clone(),
                "--body".into(),
                body_md.clone(),
            ];
            for lbl in &labels {
                if !lbl.trim().is_empty() {
                    args.push("--label".into());
                    args.push(lbl.trim().to_string());
                }
            }

            let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            let out = match Self::run_gh(config, &arg_refs).await {
                Ok(o) => o,
                Err(first_err) if !labels.is_empty() => {
                    // Retry without labels if a requested label doesn't exist in that repository
                    let retry_args = [
                        "issue",
                        "create",
                        "--repo",
                        repo,
                        "--title",
                        &title_str,
                        "--body",
                        &body_md,
                    ];
                    Self::run_gh(config, &retry_args).await.map_err(|_| first_err)?
                }
                Err(e) => return Err(e),
            };

            let url = out
                .lines()
                .rev()
                .map(|l| l.trim())
                .find(|l| l.starts_with("http://") || l.starts_with("https://"))
                .unwrap_or(out.trim())
                .to_string();

            let number = url
                .rsplit('/')
                .next()
                .filter(|seg| seg.chars().all(|c| c.is_ascii_digit()) && !seg.is_empty())
                .map(|n| format!("#{}", n))
                .unwrap_or_else(|| "Issue".to_string());

            Ok(CreatedTicket {
                provider_id: "github".to_string(),
                external_id: number,
                external_url: url,
                target_id: repo.to_string(),
            })
        })
    }
}

fn extract_github_issue_ref(res: &Value, repo: &str) -> (String, String) {
    if let Some(v) = extract_json_from_mcp_result(res) {
        let url = v
            .get("html_url")
            .or_else(|| v.get("url"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let num = v
            .get("number")
            .and_then(|x| x.as_u64())
            .map(|n| format!("#{}", n))
            .unwrap_or_else(|| "Issue".to_string());
        if !url.is_empty() {
            return (num, url);
        }
    }
    let text = extract_text_from_mcp_result(res);
    let url = text
        .split_whitespace()
        .find(|w| w.starts_with("https://github.com/"))
        .map(|w| w.trim_end_matches([')', '.', ',', '"']).to_string())
        .unwrap_or_else(|| format!("https://github.com/{}/issues", repo));
    let num = url
        .rsplit('/')
        .next()
        .filter(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty())
        .map(|n| format!("#{}", n))
        .unwrap_or_else(|| "Issue".to_string());
    (num, url)
}
