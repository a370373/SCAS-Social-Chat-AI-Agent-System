use std::sync::Arc;

use anyhow::{Result, bail};

use super::{
    limited::LimitedAIProvider,
    provider::AIProvider,
    providers::{
        llama_cpp::{LlamaCppConfig, LlamaCppProvider},
        mock::MockAIProvider,
    },
};
use crate::config::ai::AIConfig;

pub fn build_provider(config: &AIConfig) -> Result<Arc<dyn AIProvider>> {
    let inner: Arc<dyn AIProvider> = match config.provider.kind.as_str() {
        "mock" => {
            tracing::info!("Using Mock AI Provider");
            Arc::new(MockAIProvider)
        }
        "llama_cpp" => {
            let settings = &config.llama_cpp;
            let api_key = if settings.api_key.trim().is_empty() {
                None
            } else {
                Some(settings.api_key.clone())
            };

            let provider_config = LlamaCppConfig {
                base_url: settings.base_url.clone(),
                model: settings.model.clone(),
                api_key,
                system_prompt_suffix: settings.system_prompt_suffix.clone(),
                timeout: config.llama_cpp_timeout(),
            };

            let provider = LlamaCppProvider::new(provider_config)?;

            tracing::info!(
                provider = "llama.cpp",
                base_url = %settings.base_url,
                model = %settings.model,
                "Using llama.cpp AI Provider"
            );

            Arc::new(provider)
        }
        other => bail!("Unsupported AI provider type: {other}"),
    };

    let limited = LimitedAIProvider::new(inner, config.max_concurrent_requests)?;

    tracing::info!(
        max_concurrent_requests = config.max_concurrent_requests,
        "AI inference concurrency limiter initialized"
    );

    Ok(Arc::new(limited))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ai::{AIConfig, LlamaCppSettings, ProviderSelection};

    fn test_config(provider_type: &str) -> AIConfig {
        AIConfig {
            provider: ProviderSelection {
                kind: provider_type.to_string(),
            },
            llama_cpp: LlamaCppSettings {
                base_url: "http://127.0.0.1:8081".to_string(),
                model: "local-model".to_string(),
                timeout_seconds: 120,
                api_key: String::new(),
                system_prompt_suffix: String::new(),
            },
            max_concurrent_requests: 1,
        }
    }

    #[tokio::test]
    async fn mock_provider_health_check_succeeds() {
        let provider = build_provider(&test_config("mock")).unwrap();
        assert!(provider.health_check().await.is_ok());
    }

    #[test]
    fn builds_mock_provider() {
        let config = test_config("mock");
        let provider = build_provider(&config).unwrap();
        assert_eq!(provider.provider_name(), "mock");
    }

    #[test]
    fn rejects_unknown_provider() {
        let config = test_config("unknown");
        assert!(build_provider(&config).is_err());
    }

    #[test]
    fn builds_llama_cpp_provider() {
        let config = test_config("llama_cpp");
        let provider = build_provider(&config).unwrap();
        assert_eq!(provider.provider_name(), "llama.cpp");
    }
}
