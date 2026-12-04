use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use super::{
    BoxFuture, CreatedTicket, ProviderConfig, ProviderConnectionInfo, ProviderFieldDef,
    ProviderMetadata, ProviderTarget, TicketDraft, TicketProvider,
};

const LINEAR_GRAPHQL_URL: &str = "https://api.linear.app/graphql";

pub struct LinearProvider;

impl LinearProvider {
    pub fn new() -> Self {
        Self
    }

    fn auth_header(config: &ProviderConfig) -> Result<String> {
        let key = config.credential("apiKey");
        if key.is_empty() {
            return Err(anyhow!(
                "Falta la API Key de Linear en Ajustes > Integraciones."
            ));
        }
        // Linear Personal API keys (lin_api_...) are sent directly without "Bearer ".
        Ok(key)
    }

    fn client() -> Result<reqwest::Client> {
        reqwest::Client::builder()
            .user_agent("BranFlow/0.1")
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .context("No se pudo inicializar el cliente HTTP para Linear")
    }

    async fn graphql<T: for<'de> Deserialize<'de>>(
        api_key: &str,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<T> {
        #[derive(Serialize)]
        struct GqlReq<'a> {
            query: &'a str,
            variables: serde_json::Value,
        }

        #[derive(Deserialize)]
        struct GqlError {
            message: String,
        }

        #[derive(Deserialize)]
        struct GqlResp<D> {
            data: Option<D>,
            errors: Option<Vec<GqlError>>,
        }

        let client = Self::client()?;
        let resp = client
            .post(LINEAR_GRAPHQL_URL)
            .header("Authorization", api_key)
            .header("Content-Type", "application/json")
            .json(&GqlReq { query, variables })
            .send()
            .await
            .context("No se pudo conectar con la API de Linear")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!(
                "Linear devolvió error HTTP {}: {}",
                status,
                body
            ));
        }

        let parsed: GqlResp<T> = resp
            .json()
            .await
            .context("Respuesta GraphQL inválida de Linear")?;

        if let Some(errs) = parsed.errors {
            if !errs.is_empty() {
                let msg = errs
                    .into_iter()
                    .map(|e| e.message)
                    .collect::<Vec<_>>()
                    .join("; ");
                return Err(anyhow!("Error de Linear: {}", msg));
            }
        }

        parsed
            .data
            .ok_or_else(|| anyhow!("Linear no devolvió datos en la respuesta"))
    }
}

fn map_priority_to_linear(priority: Option<&str>) -> Option<i32> {
    match priority {
        Some("urgent") => Some(1),
        Some("high") => Some(2),
        Some("medium") => Some(3),
        Some("low") => Some(4),
        _ => None,
    }
}

#[derive(Deserialize)]
struct ViewerData {
    viewer: LinearViewer,
}

#[derive(Deserialize)]
struct LinearViewer {
    name: String,
    email: Option<String>,
}

#[derive(Deserialize)]
struct TeamsData {
    teams: LinearTeamConnection,
}

#[derive(Deserialize)]
struct LinearTeamConnection {
    nodes: Vec<LinearTeam>,
}

#[derive(Deserialize)]
struct LinearTeam {
    id: String,
    name: String,
    key: String,
}

#[derive(Deserialize)]
struct IssueLabelsData {
    #[serde(rename = "issueLabels")]
    issue_labels: LinearLabelConnection,
}

#[derive(Deserialize)]
struct LinearLabelConnection {
    nodes: Vec<LinearLabel>,
}

#[derive(Deserialize)]
struct LinearLabel {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct IssueCreateData {
    #[serde(rename = "issueCreate")]
    issue_create: IssueCreatePayload,
}

#[derive(Deserialize)]
struct IssueCreatePayload {
    success: bool,
    issue: Option<LinearCreatedIssue>,
}

#[derive(Deserialize)]
struct LinearCreatedIssue {
    identifier: String,
    url: String,
}

impl TicketProvider for LinearProvider {
    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            id: "linear".to_string(),
            name: "Linear".to_string(),
            description_es: "Crea issues en tus equipos de Linear con prioridad y etiquetas."
                .to_string(),
            description_en: "Create issues in your Linear teams with priority and labels."
                .to_string(),
            supports_priority: true,
            supports_labels: true,
            target_label_es: "Equipo de Linear".to_string(),
            target_label_en: "Linear Team".to_string(),
            target_placeholder: "Team ID".to_string(),
            fields: vec![ProviderFieldDef {
                key: "apiKey".to_string(),
                label_es: "Personal API Key".to_string(),
                label_en: "Personal API Key".to_string(),
                placeholder: "lin_api_...".to_string(),
                secret: true,
                required: true,
                help_es: "Genera tu clave en Linear > Settings > Security & access > Personal API keys."
                    .to_string(),
                help_en: "Create your key in Linear > Settings > Security & access > Personal API keys."
                    .to_string(),
            }],
        }
    }

    fn test_connection<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<ProviderConnectionInfo>> {
        Box::pin(async move {
            let api_key = Self::auth_header(config)?;
            let data: ViewerData = Self::graphql(
                &api_key,
                "query { viewer { name email } }",
                serde_json::json!({}),
            )
            .await?;

            Ok(ProviderConnectionInfo {
                connected: true,
                account_name: data.viewer.name,
                account_detail: data.viewer.email.unwrap_or_default(),
            })
        })
    }

    fn list_targets<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<Vec<ProviderTarget>>> {
        Box::pin(async move {
            let api_key = Self::auth_header(config)?;
            let data: TeamsData = Self::graphql(
                &api_key,
                "query { teams(first: 100) { nodes { id name key } } }",
                serde_json::json!({}),
            )
            .await?;

            Ok(data
                .teams
                .nodes
                .into_iter()
                .map(|team| ProviderTarget {
                    id: team.id,
                    name: format!("{} ({})", team.name, team.key),
                    key: Some(team.key),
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
            let api_key = Self::auth_header(config)?;
            let team_id = draft.target_id.trim();
            if team_id.is_empty() {
                return Err(anyhow!(
                    "Selecciona un equipo de Linear antes de crear el ticket."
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

            // Optionally resolve label names against workspace labels
            let wanted_labels: Vec<String> = if !draft.labels.is_empty() {
                draft.labels.clone()
            } else {
                config.default_labels.clone()
            };
            let mut label_ids: Vec<String> = Vec::new();
            if !wanted_labels.is_empty() {
                if let Ok(lbl_data) = Self::graphql::<IssueLabelsData>(
                    &api_key,
                    "query { issueLabels(first: 100) { nodes { id name } } }",
                    serde_json::json!({}),
                )
                .await
                {
                    for wanted in &wanted_labels {
                        let w = wanted.trim().to_lowercase();
                        if let Some(found) = lbl_data
                            .issue_labels
                            .nodes
                            .iter()
                            .find(|l| l.name.to_lowercase() == w)
                        {
                            label_ids.push(found.id.clone());
                        }
                    }
                }
            }

            let mut input = serde_json::json!({
                "teamId": team_id,
                "title": draft.title.trim(),
                "description": desc_md,
            });

            if let Some(prio) = map_priority_to_linear(draft.priority.as_deref()) {
                input["priority"] = serde_json::json!(prio);
            }
            if !label_ids.is_empty() {
                input["labelIds"] = serde_json::json!(label_ids);
            }

            let data: IssueCreateData = Self::graphql(
                &api_key,
                "mutation IssueCreate($input: IssueCreateInput!) { issueCreate(input: $input) { success issue { identifier url } } }",
                serde_json::json!({ "input": input }),
            )
            .await?;

            if !data.issue_create.success {
                return Err(anyhow!("Linear no confirmó la creación del ticket."));
            }

            let issue = data
                .issue_create
                .issue
                .ok_or_else(|| anyhow!("Linear no devolvió los datos del issue creado."))?;

            Ok(CreatedTicket {
                provider_id: "linear".to_string(),
                external_id: issue.identifier,
                external_url: issue.url,
                target_id: team_id.to_string(),
            })
        })
    }
}
