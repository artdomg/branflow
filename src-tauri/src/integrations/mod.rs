pub mod github;
pub mod linear;

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderFieldDef {
    pub key: String,
    pub label_es: String,
    pub label_en: String,
    pub placeholder: String,
    pub secret: bool,
    pub required: bool,
    pub help_es: String,
    pub help_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderMetadata {
    pub id: String,
    pub name: String,
    pub description_es: String,
    pub description_en: String,
    pub supports_priority: bool,
    pub supports_labels: bool,
    pub target_label_es: String,
    pub target_label_en: String,
    pub target_placeholder: String,
    pub fields: Vec<ProviderFieldDef>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub provider_id: String,
    pub enabled: bool,
    #[serde(default)]
    pub credentials: HashMap<String, String>,
    #[serde(default)]
    pub default_target_id: String,
    #[serde(default)]
    pub default_target_name: String,
    #[serde(default)]
    pub default_labels: Vec<String>,
}

impl ProviderConfig {
    pub fn credential(&self, key: &str) -> String {
        self.credentials
            .get(key)
            .map(|v| v.trim().to_string())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnectionInfo {
    pub connected: bool,
    pub account_name: String,
    pub account_detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTarget {
    pub id: String,
    pub name: String,
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketDraft {
    pub title: String,
    pub description: String,
    pub target_id: String,
    pub priority: Option<String>, // "urgent" | "high" | "medium" | "low"
    pub labels: Vec<String>,
    pub assignee_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedTicket {
    pub provider_id: String,
    pub external_id: String,
    pub external_url: String,
    pub target_id: String,
}

/// Extensible trait for any issue tracker integration (GitHub, Linear, Jira, Notion, Asana, etc.).
/// Adding a new provider only requires implementing this trait and registering it in ProviderRegistry::with_defaults().
pub trait TicketProvider: Send + Sync {
    fn metadata(&self) -> ProviderMetadata;

    fn test_connection<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<ProviderConnectionInfo>>;

    fn list_targets<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> BoxFuture<'a, Result<Vec<ProviderTarget>>>;

    fn create_ticket<'a>(
        &'a self,
        config: &'a ProviderConfig,
        draft: &'a TicketDraft,
    ) -> BoxFuture<'a, Result<CreatedTicket>>;
}

pub struct ProviderRegistry {
    providers: Vec<Arc<dyn TicketProvider>>,
}

impl ProviderRegistry {
    pub fn with_defaults() -> Self {
        let mut reg = Self {
            providers: Vec::new(),
        };
        reg.register(Arc::new(github::GitHubProvider::new()));
        reg.register(Arc::new(linear::LinearProvider::new()));
        reg
    }

    pub fn register(&mut self, provider: Arc<dyn TicketProvider>) {
        self.providers.push(provider);
    }

    pub fn list_metadata(&self) -> Vec<ProviderMetadata> {
        self.providers.iter().map(|p| p.metadata()).collect()
    }

    pub fn get(&self, provider_id: &str) -> Result<Arc<dyn TicketProvider>> {
        self.providers
            .iter()
            .find(|p| p.metadata().id == provider_id)
            .cloned()
            .ok_or_else(|| anyhow!("Proveedor de tickets no encontrado: {}", provider_id))
    }
}
