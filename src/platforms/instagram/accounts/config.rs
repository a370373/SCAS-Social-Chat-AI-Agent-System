use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Deserialize)]
pub struct InstagramAccountsConfig {
    pub accounts: HashMap<String, InstagramAccountConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InstagramAccountConfig {
    pub account_id: String,
    pub token_env: String,
    pub persona: String,
    pub mode: String,
}

impl InstagramAccountsConfig {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let content = fs::read_to_string(path.as_ref()).with_context(|| {
            format!(
                "Failed to read Instagram account config: {}",
                path.as_ref().display()
            )
        })?;

        let config: Self =
            toml::from_str(&content).context("Failed to parse Instagram account config")?;

        if config.accounts.is_empty() {
            bail!("No Instagram accounts configured");
        }

        Ok(config)
    }
}
