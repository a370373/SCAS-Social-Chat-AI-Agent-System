use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::RwLock,
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::profile::PersonaProfile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaCatalog {
    pub default_persona: String,
    pub profiles: HashMap<String, PersonaProfile>,
}

pub struct PersonaManager {
    path: PathBuf,
    catalog: RwLock<PersonaCatalog>,
}

impl PersonaManager {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let catalog = Self::read_catalog(&path)?;

        Ok(Self {
            path,
            catalog: RwLock::new(catalog),
        })
    }

    fn read_catalog(path: &Path) -> Result<PersonaCatalog> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read Persona config: {}", path.display()))?;

        let catalog: PersonaCatalog =
            toml::from_str(&content).context("Failed to parse Persona TOML")?;

        Self::validate(&catalog)?;

        Ok(catalog)
    }

    fn validate(catalog: &PersonaCatalog) -> Result<()> {
        if catalog.profiles.is_empty() {
            bail!("Persona catalog must contain at least one profile");
        }

        if !catalog.profiles.contains_key(&catalog.default_persona) {
            bail!(
                "Default Persona '{}' does not exist",
                catalog.default_persona
            );
        }

        for (id, profile) in &catalog.profiles {
            if profile.name.trim().is_empty() {
                bail!("Persona '{id}' has an empty name");
            }

            if profile.identity.trim().is_empty() {
                bail!("Persona '{id}' has an empty identity");
            }

            if !(0.0..=2.0).contains(&profile.temperature) {
                bail!("Persona '{id}' has invalid temperature");
            }

            if profile.max_tokens == 0 {
                bail!("Persona '{id}' max_tokens must be greater than zero");
            }
        }

        Ok(())
    }

    pub fn reload(&self) -> Result<()> {
        let new_catalog = Self::read_catalog(&self.path)?;

        let mut current = self
            .catalog
            .write()
            .map_err(|_| anyhow::anyhow!("Persona lock poisoned"))?;

        *current = new_catalog;

        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<PersonaProfile> {
        let catalog = self
            .catalog
            .read()
            .map_err(|_| anyhow::anyhow!("Persona lock poisoned"))?;

        catalog
            .profiles
            .get(id)
            .cloned()
            .with_context(|| format!("Persona not found: {id}"))
    }

    pub fn resolve(
        &self,
        chat_override: Option<&str>,
        account_default: Option<&str>,
    ) -> Result<PersonaProfile> {
        let (_, profile) = self.resolve_with_id(chat_override, account_default)?;
        Ok(profile)
    }

    pub fn resolve_with_id(
        &self,
        chat_override: Option<&str>,
        account_default: Option<&str>,
    ) -> Result<(String, PersonaProfile)> {
        let catalog = self
            .catalog
            .read()
            .map_err(|_| anyhow::anyhow!("Persona lock poisoned"))?;

        let id = chat_override
            .or(account_default)
            .unwrap_or(&catalog.default_persona);

        let profile = catalog
            .profiles
            .get(id)
            .cloned()
            .with_context(|| format!("Persona not found: {id}"))?;

        Ok((id.to_string(), profile))
    }

    pub fn default_id(&self) -> Result<String> {
        let catalog = self
            .catalog
            .read()
            .map_err(|_| anyhow::anyhow!("Persona lock poisoned"))?;

        Ok(catalog.default_persona.clone())
    }
}
