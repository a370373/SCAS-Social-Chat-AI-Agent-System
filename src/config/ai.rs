use std::{fs, path::Path, time::Duration};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AIConfig {
    pub provider: ProviderSelection,
    pub llama_cpp: LlamaCppSettings,
    #[serde(default = "default_max_concurrent_requests")]
    pub max_concurrent_requests: usize,
}

fn default_max_concurrent_requests() -> usize {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProviderSelection {
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LlamaCppSettings {
    pub base_url: String,
    pub model: String,
    pub timeout_seconds: u64,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub system_prompt_suffix: String,
}

impl AIConfig {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();

        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read AI config: {}", path.display()))?;

        let config: Self = toml::from_str(&content)
            .with_context(|| format!("Failed to parse AI config: {}", path.display()))?;

        Ok(config)
    }

    pub fn llama_cpp_timeout(&self) -> Duration {
        Duration::from_secs(self.llama_cpp.timeout_seconds)
    }
}
