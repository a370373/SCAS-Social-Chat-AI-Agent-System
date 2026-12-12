use std::sync::Arc;

use anyhow::Result;
use serde_json::Value;

use crate::{
    core::{engine::ConversationEngine, message::OutgoingMessage, persona::PersonaResolver},
    platforms::{
        instagram::{accounts::InstagramAccountManager, config::InstagramRuntimeConfig},
        registry::PlatformRegistry,
        sender_registry::SenderRegistry,
    },
    storage::SqliteStore,
};

pub struct ProcessedReply {
    pub persona_name: String,
    pub reply: OutgoingMessage,
}

pub struct AppState {
    registry: PlatformRegistry,
    pub(crate) sender_registry: Arc<SenderRegistry>,
    pub(crate) store: Arc<SqliteStore>,
    resolver: PersonaResolver,
    engine: ConversationEngine,
    instagram_accounts: Arc<InstagramAccountManager>,
    instagram_runtime_config: InstagramRuntimeConfig,
}

impl AppState {
    pub(crate) fn from_components(
        registry: PlatformRegistry,
        sender_registry: Arc<SenderRegistry>,
        store: Arc<SqliteStore>,
        resolver: PersonaResolver,
        engine: ConversationEngine,
        instagram_accounts: Arc<InstagramAccountManager>,
        instagram_runtime_config: InstagramRuntimeConfig,
    ) -> Self {
        Self {
            registry,
            sender_registry,
            store,
            resolver,
            engine,
            instagram_accounts,
            instagram_runtime_config,
        }
    }

    pub(crate) fn instagram_runtime_config(&self) -> &InstagramRuntimeConfig {
        &self.instagram_runtime_config
    }

    pub fn provider_name(&self) -> &'static str {
        self.engine.provider_name()
    }

    pub async fn check_ai_health(&self) -> Result<()> {
        self.engine.health_check().await
    }

    pub async fn process_payload(
        &self,
        platform: &str,
        payload: &Value,
    ) -> Result<Vec<ProcessedReply>> {
        let messages = self
            .registry
            .parse(platform, payload)
            .map_err(anyhow::Error::msg)?;

        let mut replies = Vec::new();

        for incoming in messages {
            let persona = if incoming.platform == "instagram" {
                let account = self.instagram_accounts.get(&incoming.account_id)?;

                self.resolver.resolve_with_account_config_and_id(
                    &incoming.platform,
                    &incoming.account_id,
                    None,
                    Some(&account.persona),
                    Some(&account.mode),
                )?
            } else {
                self.resolver
                    .resolve_with_id(&incoming.platform, &incoming.account_id, None)?
            };

            let persona_name = persona.profile.name.clone();

            if let Some(reply) = self.engine.process_resolved(incoming, persona).await? {
                replies.push(ProcessedReply {
                    persona_name,
                    reply,
                });
            }
        }

        Ok(replies)
    }
}
