use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::{
    manager::PersonaManager,
    profile::{PersonaProfile, ResolvedPersona},
};

#[derive(Debug, Deserialize)]
struct AccountPersonaConfig {
    #[serde(default)]
    accounts: HashMap<String, String>,
}

pub struct PersonaResolver {
    path: PathBuf,
    personas: Arc<PersonaManager>,
    bindings: RwLock<HashMap<String, String>>,
}

impl PersonaResolver {
    pub fn load(path: impl AsRef<Path>, personas: Arc<PersonaManager>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let bindings = Self::read_config(&path)?;

        Ok(Self {
            path,
            personas,
            bindings: RwLock::new(bindings),
        })
    }

    fn read_config(path: &Path) -> Result<HashMap<String, String>> {
        let content = std::fs::read_to_string(path).with_context(|| {
            format!("Failed to read account Persona config: {}", path.display())
        })?;

        let config: AccountPersonaConfig =
            toml::from_str(&content).context("Failed to parse account Persona TOML")?;

        Ok(config.accounts)
    }

    fn account_key(platform: &str, account_id: &str) -> String {
        format!("{platform}:{account_id}")
    }

    pub fn validate_persona_id(&self, id: &str) -> Result<()> {
        self.personas.get(id)?;
        Ok(())
    }

    pub fn resolve(
        &self,
        platform: &str,
        account_id: &str,
        chat_override: Option<&str>,
    ) -> Result<PersonaProfile> {
        Ok(self
            .resolve_with_id(platform, account_id, chat_override)?
            .profile)
    }

    pub fn resolve_with_id(
        &self,
        platform: &str,
        account_id: &str,
        chat_override: Option<&str>,
    ) -> Result<ResolvedPersona> {
        self.resolve_with_account_config_and_id(platform, account_id, chat_override, None, None)
    }

    pub fn resolve_with_account_config(
        &self,
        platform: &str,
        account_id: &str,
        chat_override: Option<&str>,
        account_persona: Option<&str>,
        account_mode: Option<&str>,
    ) -> Result<PersonaProfile> {
        Ok(self
            .resolve_with_account_config_and_id(
                platform,
                account_id,
                chat_override,
                account_persona,
                account_mode,
            )?
            .profile)
    }

    pub fn resolve_with_account_config_and_id(
        &self,
        platform: &str,
        account_id: &str,
        chat_override: Option<&str>,
        account_persona: Option<&str>,
        account_mode: Option<&str>,
    ) -> Result<ResolvedPersona> {
        let key = Self::account_key(platform, account_id);
        let bindings = self
            .bindings
            .read()
            .map_err(|_| anyhow::anyhow!("Persona binding lock poisoned"))?;

        let configured_persona = account_persona.or_else(|| bindings.get(&key).map(String::as_str));

        let (id, mut profile) = self
            .personas
            .resolve_with_id(chat_override, configured_persona)?;

        if let Some(mode) = account_mode {
            if mode != "proxy" && mode != "independent" {
                bail!("Invalid account mode: {mode}");
            }
            profile.mode = mode.to_string();
        }

        Ok(ResolvedPersona { id, profile })
    }

    pub fn reload(&self) -> Result<()> {
        let new_bindings = Self::read_config(&self.path)?;

        let mut current = self
            .bindings
            .write()
            .map_err(|_| anyhow::anyhow!("Persona binding lock poisoned"))?;

        *current = new_bindings;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_resolver() -> PersonaResolver {
        let personas = Arc::new(PersonaManager::load("config/personas.toml").unwrap());

        PersonaResolver::load("config/account_personas.toml", personas).unwrap()
    }

    #[test]
    fn resolves_proxy_account() {
        let resolver = create_resolver();
        let persona = resolver.resolve("mock", "account-001", None).unwrap();

        assert_eq!(persona.name, "個人 AI 助理");
        assert_eq!(persona.mode, "proxy");
    }

    #[test]
    fn resolves_independent_account() {
        let resolver = create_resolver();
        let persona = resolver.resolve("mock", "nova-001", None).unwrap();

        assert_eq!(persona.name, "NOVA");
        assert_eq!(persona.mode, "independent");
    }

    #[test]
    fn chat_override_has_highest_priority() {
        let resolver = create_resolver();

        let persona = resolver
            .resolve("mock", "account-001", Some("nova"))
            .unwrap();

        assert_eq!(persona.name, "NOVA");
    }

    #[test]
    fn unknown_account_uses_default_persona() {
        let resolver = create_resolver();
        let persona = resolver.resolve("mock", "unknown-account", None).unwrap();

        assert_eq!(persona.name, "個人 AI 助理");
    }

    #[test]
    fn account_config_overrides_persona_and_mode() {
        let resolver = create_resolver();

        let persona = resolver
            .resolve_with_account_config(
                "instagram",
                "test-account",
                None,
                Some("nova"),
                Some("proxy"),
            )
            .unwrap();

        assert_eq!(persona.name, "NOVA");
        assert_eq!(persona.mode, "proxy");
    }

    #[test]
    fn chat_override_still_has_highest_persona_priority() {
        let resolver = create_resolver();

        let persona = resolver
            .resolve_with_account_config(
                "instagram",
                "test-account",
                Some("nova"),
                Some("personal-assistant"),
                Some("independent"),
            )
            .unwrap();

        assert_eq!(persona.name, "NOVA");
        assert_eq!(persona.mode, "independent");
    }

    #[test]
    fn rejects_invalid_account_mode() {
        let resolver = create_resolver();

        let result = resolver.resolve_with_account_config(
            "instagram",
            "test-account",
            None,
            Some("nova"),
            Some("invalid"),
        );

        assert!(result.is_err());
    }

    #[test]
    fn rejects_unknown_account_persona() {
        let resolver = create_resolver();

        let result = resolver.resolve_with_account_config(
            "instagram",
            "test-account",
            None,
            Some("unknown-persona"),
            Some("proxy"),
        );

        assert!(result.is_err());
    }

    #[test]
    fn reloads_account_bindings() {
        let resolver = create_resolver();
        resolver.reload().unwrap();

        let persona = resolver.resolve("mock", "nova-001", None).unwrap();
        assert_eq!(persona.name, "NOVA");
    }
}
