pub mod manager;
pub mod profile;
pub mod resolver;

pub use manager::{PersonaCatalog, PersonaManager};
pub use profile::{OpeningMessage, PersonaProfile, ResolvedPersona};
pub use resolver::PersonaResolver;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_default_persona() {
        let manager = PersonaManager::load("config/personas.toml").unwrap();

        let persona = manager.resolve(None, None).unwrap();

        assert_eq!(persona.name, "個人 AI 助理");
        assert!(persona.disclose_ai_identity);
    }

    #[test]
    fn chat_persona_override_has_highest_priority() {
        let manager = PersonaManager::load("config/personas.toml").unwrap();

        let persona = manager
            .resolve(Some("nova"), Some("personal-assistant"))
            .unwrap();

        assert_eq!(persona.name, "NOVA");
    }

    #[test]
    fn account_persona_is_used_without_chat_override() {
        let manager = PersonaManager::load("config/personas.toml").unwrap();

        let persona = manager.resolve(None, Some("nova")).unwrap();

        assert_eq!(persona.name, "NOVA");
    }

    #[test]
    fn builds_system_prompt() {
        let manager = PersonaManager::load("config/personas.toml").unwrap();

        let persona = manager.resolve(None, None).unwrap();
        let prompt = persona.build_system_prompt();

        assert!(prompt.contains("AI 助理"));
        assert!(prompt.contains("Never impersonate"));
    }

    #[test]
    fn reloads_configuration() {
        let manager = PersonaManager::load("config/personas.toml").unwrap();

        manager.reload().unwrap();

        assert_eq!(manager.default_id().unwrap(), "personal-assistant");
    }
}
