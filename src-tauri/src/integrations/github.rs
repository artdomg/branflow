use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use super::{
    BoxFuture, CreatedTicket, ProviderConfig, ProviderConnectionInfo, ProviderFieldDef,
    ProviderMetadata, ProviderTarget, TicketDraft, TicketProvider,
};

pub struct GitHubProvider;

impl GitHubProvider {
    pub fn new() -> Self {
        Self
    }

    fn base_url(config: &ProviderConfig) -> String {
        let raw = config.credential("baseUrl");
        if raw.is_empty() {
            "https://api.github.com".to_string()
        } else {
            raw.trim_end_matches('/').to_string()
        }
    }

    fn client(token: &str) -> Result<reqwest::Client> {
        if token.is_empty() {
            return Err(anyhow!(
                "Falta el Personal Access Token de GitHub en Ajustes > Integraciones."
            ));
        }
        reqwest::Client::builder()
            .user_agent("BranFlow/0.1")
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .context("No se pudo inicializar el cliente HTTP para GitHub")
    }
}

#[derive(Deserialize)]
struct GitHubUser {
    login: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRepo {
    full_name: String,
    private: bool,
}

#[derive(Serialize)]
struct GitHubCreateIssueBody {
    title: String,
    body: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    labels: Vec<String>,
}

#[derive(Deserialize)]
struct GitHubCreatedIssue {
    number: u64,
    html_url: String,
}

impl TicketProvider for GitHubProvider {
    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            id: "github".to_string(),
            name: "GitHub Issues".to_string(),
            description_es: "Crea issues directamente en cualquier repositorio de GitHub."
                .to_string(),
            description_en: "Create issues directly in any GitHub repository.".to_string(),
            supports_priority: false,
            supports_labels: true,
            target_label_es: "Repositorio (owner/repo)".to_string(),
            target_label_en: "Repository (owner/repo)".to_string(),
            target_placeholder: "owner/repo".to_string(),
            fields: vec![
                ProviderFieldDef {
                    key: "token".to_string(),
                    label_es: "Personal Access Token".to_string(),
                    label_en: "Personal Access Token".to_string(),
                    placeholder: "ghp_... o github_pat_...".to_string(),
                    secret: true,
                    required: true,
                    help_es: "Genera un token en GitHub > Settings > Developer settings con permiso Issues (Read & Write)."
                        .to_string(),
                    help_en: "Create a token in GitHub > Settings > Developer settings with Issues (Read & Write) permission."
                        .to_string(),
                },
                ProviderFieldDef {
                    key: "baseUrl".to_string(),
                    label_es: "API Base URL (opcional, solo GitHub Enterprise)".to_string(),
                    label_en: "API Base URL (optional, GitHub Enterprise only)".to_string(),
                    placeholder: "https://api.github.com".to_string(),
                    secret: false,
                    required: false,
                    help_es: "Déjalo vacío para github.com.".to_string(),
                    help_en: "Leave blank for github.com.".to_string(),
                },
            ],
        }
    }

    fn test_connection<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<ProviderConnectionInfo>> {
        Box::pin(async move {
            let token = config.credential("token");
            let client = Self::client(&token)?;
            let url = format!("{}/user", Self::base_url(config));

            let resp = client
                .get(&url)
                .bearer_auth(&token)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .send()
                .await
                .context("No se pudo conectar con GitHub")?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("GitHub rechazó la conexión (HTTP {}): {}", status, body));
            }

            let user: GitHubUser = resp.json().await.context("Respuesta inesperada de GitHub")?;
            Ok(ProviderConnectionInfo {
                connected: true,
                account_name: user.name.unwrap_or_else(|| user.login.clone()),
                account_detail: format!("@{}", user.login),
            })
        })
    }

    fn list_targets<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<Vec<ProviderTarget>>> {
        Box::pin(async move {
            let token = config.credential("token");
            let client = Self::client(&token)?;
            let url = format!(
                "{}/user/repos?sort=updated&per_page=100&affiliation=owner,collaborator,organization_member",
                Self::base_url(config)
            );

            let resp = client
                .get(&url)
                .bearer_auth(&token)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .send()
                .await
                .context("No se pudieron cargar los repositorios de GitHub")?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!(
                    "No se pudieron listar los repositorios (HTTP {}): {}",
                    status,
                    body
                ));
            }

            let repos: Vec<GitHubRepo> = resp
                .json()
                .await
                .context("Respuesta de repositorios de GitHub inválida")?;

            Ok(repos
                .into_iter()
                .map(|r| ProviderTarget {
                    id: r.full_name.clone(),
                    name: if r.private {
                        format!("{} (privado)", r.full_name)
                    } else {
                        r.full_name
                    },
                    key: None,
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
            let token = config.credential("token");
            let client = Self::client(&token)?;
            let repo = draft.target_id.trim();
            if !repo.contains('/') {
                return Err(anyhow!(
                    "El repositorio de GitHub debe tener el formato owner/repo (recibido: '{}').",
                    repo
                ));
            }

            let mut body_md = draft.description.trim().to_string();
            if let Some(ref owner) = draft.assignee_hint {
                if !owner.trim().is_empty() && !body_md.contains(owner.trim()) {
                    if !body_md.is_empty() {
                        body_md.push_str("\n\n");
                    }
                    body_md.push_str(&format!("**Responsable / Owner:** {}", owner.trim()));
                }
            }

            let mut labels: Vec<String> = draft
                .labels
                .iter()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if labels.is_empty() {
                labels = config.default_labels.clone();
            }

            let url = format!("{}/repos/{}/issues", Self::base_url(config), repo);
            let resp = client
                .post(&url)
                .bearer_auth(&token)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .json(&GitHubCreateIssueBody {
                    title: draft.title.trim().to_string(),
                    body: body_md,
                    labels,
                })
                .send()
                .await
                .context("Error al enviar el issue a GitHub")?;

            if !resp.status().is_success() {
                let status = resp.status();
                let err_body = resp.text().await.unwrap_or_default();
                return Err(anyhow!(
                    "GitHub no pudo crear el issue (HTTP {}): {}",
                    status,
                    err_body
                ));
            }

            let created: GitHubCreatedIssue = resp
                .json()
                .await
                .context("Respuesta inesperada al crear issue en GitHub")?;

            Ok(CreatedTicket {
                provider_id: "github".to_string(),
                external_id: format!("#{}", created.number),
                external_url: created.html_url,
                target_id: repo.to_string(),
            })
        })
    }
}
