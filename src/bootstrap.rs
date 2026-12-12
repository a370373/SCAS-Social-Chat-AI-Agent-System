use anyhow::{Context, Result};
use std::{collections::HashMap, path::Path, sync::Arc};

use crate::{
    ai::factory::build_provider,
    config::{ai::AIConfig, app::AppConfig},
    core::{
        engine::ConversationEngine,
        memory::MemoryManager,
        persona::{PersonaManager, PersonaResolver},
    },
    platforms::{
        instagram::{
            accounts::{InstagramAccountManager, config::InstagramAccountsConfig},
            config::InstagramRuntimeConfig,
            sender::InstagramSender,
        },
        mock::sender::MockSender,
        registry::PlatformRegistry,
        sender::PlatformSender,
        sender_registry::SenderRegistry,
    },
    server::state::AppState,
    storage::{ConversationStore, MemoryStore, SqliteStore},
};

fn required_env(name: &str) -> Result<String> {
    let value =
        std::env::var(name).with_context(|| format!("Missing environment variable '{}'", name))?;

    if value.trim().is_empty() {
        anyhow::bail!("Environment variable '{}' cannot be empty", name);
    }

    Ok(value)
}

pub fn build_app_state(config: &AppConfig) -> Result<AppState> {
    let database_path = Path::new(&config.storage.database_path);

    if let Some(parent) = database_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    // AI configuration remains file-based.
    let ai_config = AIConfig::load(&config.paths.ai)?;
    let provider = build_provider(&ai_config)?;

    // Persona configuration remains file-based.
    let personas = Arc::new(PersonaManager::load(&config.paths.personas)?);
    let resolver = PersonaResolver::load(&config.paths.account_personas, personas)?;

    // Storage.
    let store = Arc::new(SqliteStore::open(&config.storage.database_path)?);
    let engine_store: Arc<dyn ConversationStore> = store.clone();
    let memory_store: Arc<dyn MemoryStore> = store.clone();
    let memory_manager = Arc::new(MemoryManager::new(memory_store));
    let engine =
        ConversationEngine::new(provider, engine_store).with_memory_manager(memory_manager);

    // Load Instagram account definitions from TOML.
    let instagram_config = InstagramAccountsConfig::load(&config.paths.instagram_accounts)?;

    // Resolve account tokens centrally in Bootstrap.
    let mut tokens = HashMap::new();

    for entry in instagram_config.accounts.values() {
        if !tokens.contains_key(&entry.token_env) {
            tokens.insert(entry.token_env.clone(), required_env(&entry.token_env)?);
        }
    }

    let instagram_accounts = Arc::new(InstagramAccountManager::from_config(
        instagram_config,
        &tokens,
    )?);

    for account in instagram_accounts.iter() {
        resolver.validate_persona_id(&account.persona)?;

        if account.mode != "proxy" && account.mode != "independent" {
            anyhow::bail!(
                "Invalid mode '{}' for Instagram account '{}'",
                account.mode,
                account.key
            );
        }
    }

    // Instagram runtime secrets and API version are injected.
    let instagram_runtime_config = InstagramRuntimeConfig::new(
        required_env("INSTAGRAM_API_VERSION")?,
        required_env("INSTAGRAM_WEBHOOK_VERIFY_TOKEN")?,
        required_env("INSTAGRAM_APP_SECRET")?,
    )?;

    let instagram_sender = Arc::new(InstagramSender::new(
        Arc::clone(&instagram_accounts),
        &instagram_runtime_config,
    )?);

    let mut sender_registry = SenderRegistry::new();
    let instagram_platform_sender: Arc<dyn PlatformSender> = instagram_sender;

    sender_registry.register(instagram_platform_sender);
    sender_registry.register(Arc::new(MockSender));

    Ok(AppState::from_components(
        PlatformRegistry::new(),
        Arc::new(sender_registry),
        store,
        resolver,
        engine,
        instagram_accounts,
        instagram_runtime_config,
    ))
}
