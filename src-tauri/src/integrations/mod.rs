pub mod github;
pub mod linear;
pub mod mcp;

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTransportDef {
    pub id: String, // "cli" | "mcp"
    pub label_es: String,
    pub label_en: String,
    pub description_es: String,
    pub description_en: String,
    pub command_label_es: String,
    pub command_label_en: String,
    pub default_command: String,
    pub available: bool,
    pub detected_hint_es: String,
    pub detected_hint_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderMetadata {
    pub id: String, // "github" | "linear" | ...
    pub name: String,
    pub description_es: String,
    pub description_en: String,
    pub supports_priority: bool,
    pub supports_labels: bool,
    pub target_label_es: String,
    pub target_label_en: String,
    pub target_placeholder: String,
    pub default_transport: String, // "cli" | "mcp"
    pub transports: Vec<ProviderTransportDef>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub provider_id: String,
    pub enabled: bool,
    #[serde(default)]
    pub transport: String, // "cli" | "mcp"
    #[serde(default)]
    pub cli_command: String, // Optional custom CLI binary/command override
    #[serde(default)]
    pub mcp_command: String, // MCP stdio command or Streamable HTTP URL
    #[serde(default)]
    pub default_labels: Vec<String>,
    // Legacy/optional extra settings map for future providers if needed
    #[serde(default)]
    pub credentials: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnectionInfo {
    pub connected: bool,
    pub transport_used: String,
    pub account_name: String,
    pub account_detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTarget {
    pub id: String,          // GitHub: "owner/repo", Linear: "teamKey" or "teamKey::projectId"
    pub name: String,        // Display label e.g. "artdomg/branflow" or "Engineering · Mobile App"
    pub kind: String,        // "repo" | "team" | "project"
    pub group: Option<String>, // Optional team/org grouping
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

/// Extensible trait for any issue tracker integration (GitHub, Linear, Jira, Notion, Asana, etc.)
/// supporting native CLIs and MCP servers without requiring manual access tokens.
pub trait TicketProvider: Send + Sync {
    fn metadata(&self) -> ProviderMetadata;

    fn default_config(&self) -> ProviderConfig;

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

    pub fn default_configs(&self) -> Vec<ProviderConfig> {
        self.providers.iter().map(|p| p.default_config()).collect()
    }

    pub fn get(&self, provider_id: &str) -> Result<Arc<dyn TicketProvider>> {
        self.providers
            .iter()
            .find(|p| p.metadata().id == provider_id)
            .cloned()
            .ok_or_else(|| anyhow!("Proveedor de tickets no encontrado: {}", provider_id))
    }
}

/// Builds an enriched PATH including Homebrew, nvm, Cargo, ~/.local/bin, and Orca CLI
/// so macOS GUI apps can cleanly spawn `gh`, `npx`, `orca`, `linear`, `github-mcp-server`, etc.
pub fn enriched_path() -> String {
    let mut dirs: Vec<String> = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        // Add newest nvm node bin if installed
        let nvm_versions = PathBuf::from(&home).join(".nvm/versions/node");
        if let Ok(entries) = std::fs::read_dir(&nvm_versions) {
            let mut versions: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            versions.sort();
            if let Some(latest) = versions.last() {
                let bin = latest.join("bin");
                if bin.exists() {
                    dirs.push(bin.to_string_lossy().into_owned());
                }
            }
        }
        for rel in [
            ".local/bin",
            ".opencode/bin",
            ".bun/bin",
            ".volta/bin",
            ".asdf/shims",
            ".npm-global/bin",
            ".cargo/bin",
            "bin",
        ] {
            let p = PathBuf::from(&home).join(rel);
            if p.exists() {
                dirs.push(p.to_string_lossy().into_owned());
            }
        }
    }

    for sys in [
        "/opt/homebrew/bin",
        "/opt/homebrew/sbin",
        "/usr/local/bin",
        "/Applications/Orca.app/Contents/Resources/bin",
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
    ] {
        dirs.push(sys.to_string());
    }

    if let Ok(existing) = std::env::var("PATH") {
        for part in existing.split(':') {
            if !part.is_empty() && !dirs.iter().any(|d| d == part) {
                dirs.push(part.to_string());
            }
        }
    }

    dirs.join(":")
}

pub fn resolve_executable(name: &str) -> Option<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let direct = PathBuf::from(trimmed);
    if direct.is_absolute() && direct.is_file() {
        return Some(direct);
    }

    for dir in enriched_path().split(':') {
        let candidate = PathBuf::from(dir).join(trimmed);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
