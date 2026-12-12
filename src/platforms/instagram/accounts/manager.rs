use anyhow::{Context, Result, bail};
use std::collections::HashMap;

use super::config::InstagramAccountsConfig;

pub struct InstagramAccount {
    pub key: String,
    pub account_id: String,
    pub persona: String,
    pub mode: String,
    access_token: String,
}

impl InstagramAccount {
    pub(crate) fn access_token(&self) -> &str {
        &self.access_token
    }
}

pub struct InstagramAccountManager {
    accounts: HashMap<String, InstagramAccount>,
}

impl InstagramAccountManager {
    pub fn from_config(
        config: InstagramAccountsConfig,
        tokens: &HashMap<String, String>,
    ) -> Result<Self> {
        let mut accounts = HashMap::new();

        for (key, entry) in config.accounts {
            let account_id = entry.account_id.trim().to_string();

            if account_id.is_empty() || !account_id.chars().all(|c| c.is_ascii_digit()) {
                bail!("Invalid Instagram account ID in account '{}'", key);
            }

            if entry.token_env.trim().is_empty() {
                bail!("Missing token_env for Instagram account '{}'", key);
            }

            if entry.persona.trim().is_empty() {
                bail!("Missing persona for Instagram account '{}'", key);
            }

            if entry.mode != "proxy" && entry.mode != "independent" {
                bail!("Invalid mode for Instagram account '{}'", key);
            }

            let access_token = tokens.get(&entry.token_env).cloned().with_context(|| {
                format!(
                    "Missing environment variable '{}' for Instagram account '{}'",
                    entry.token_env, key
                )
            })?;

            if access_token.trim().is_empty() {
                bail!("Empty access token for Instagram account '{}'", key);
            }

            let account = InstagramAccount {
                key: key.clone(),
                account_id: account_id.clone(),
                persona: entry.persona,
                mode: entry.mode,
                access_token,
            };

            if accounts.insert(account_id.clone(), account).is_some() {
                bail!("Duplicate Instagram account ID: {}", account_id);
            }
        }

        if accounts.is_empty() {
            bail!("No Instagram accounts configured");
        }

        tracing::info!(account_count = accounts.len(), "Instagram accounts loaded");

        Ok(Self { accounts })
    }

    pub fn get(&self, account_id: &str) -> Result<&InstagramAccount> {
        self.accounts.get(account_id).ok_or_else(|| {
            anyhow::anyhow!("No registered Instagram account for ID '{}'", account_id)
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &InstagramAccount> {
        self.accounts.values()
    }

    pub fn len(&self) -> usize {
        self.accounts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }
}
