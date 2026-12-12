use std::time::Duration;

use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::ai::{provider::AIProvider, request::AIRequest, response::AIResponse};

/// llama.cpp Server connection settings.
#[derive(Debug, Clone)]
pub struct LlamaCppConfig {
    /// Base URL, for example: http://127.0.0.1:8081
    pub base_url: String,

    /// Model identifier sent to the OpenAI-compatible API.
    pub model: String,

    /// Optional Bearer token.
    pub api_key: Option<String>,

    /// Optional provider-specific suffix appended to the system prompt.
    pub system_prompt_suffix: String,

    /// HTTP request timeout.
    pub timeout: Duration,
}

impl Default for LlamaCppConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8081".to_string(),
            model: "local-model".to_string(),
            api_key: None,
            system_prompt_suffix: String::new(),
            timeout: Duration::from_secs(120),
        }
    }
}

pub struct LlamaCppProvider {
    client: Client,
    config: LlamaCppConfig,
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
    temperature: f32,
    stream: bool,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: String,
}

impl LlamaCppProvider {
    pub fn new(config: LlamaCppConfig) -> Result<Self> {
        if config.base_url.trim().is_empty() {
            bail!("llama.cpp base_url cannot be empty");
        }

        if config.model.trim().is_empty() {
            bail!("llama.cpp model cannot be empty");
        }

        if config.timeout.is_zero() {
            bail!("llama.cpp timeout must be greater than zero");
        }

        let client = Client::builder()
            .timeout(config.timeout)
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self { client, config })
    }

    fn endpoint(&self) -> String {
        format!(
            "{}/v1/chat/completions",
            self.config.base_url.trim_end_matches('/')
        )
    }

    fn health_endpoint(&self) -> String {
        format!("{}/health", self.config.base_url.trim_end_matches('/'))
    }

    fn build_request(&self, request: AIRequest) -> Result<ChatCompletionRequest> {
        let mut messages = Vec::with_capacity(request.messages.len() + 1);

        // The system prompt always comes first.
        let mut system_prompt = request.system_prompt;
        if !self.config.system_prompt_suffix.trim().is_empty() {
            system_prompt.push_str("\n\n");
            system_prompt.push_str(&self.config.system_prompt_suffix);
        }

        messages.push(ChatMessage {
            role: "system".to_string(),
            content: system_prompt,
        });

        for message in request.messages {
            match message.role.as_str() {
                "user" | "assistant" => {}
                role => bail!("Unsupported AI message role: {role}"),
            }

            messages.push(ChatMessage {
                role: message.role,
                content: message.content,
            });
        }

        if !request.temperature.is_finite() || !(0.0..=2.0).contains(&request.temperature) {
            bail!("AI temperature must be between 0.0 and 2.0");
        }

        if request.max_tokens == 0 {
            bail!("AI max_tokens must be greater than zero");
        }

        Ok(ChatCompletionRequest {
            model: self.config.model.clone(),
            messages,
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream: false,
        })
    }
}

#[async_trait]
impl AIProvider for LlamaCppProvider {
    fn provider_name(&self) -> &'static str {
        "llama.cpp"
    }

    async fn health_check(&self) -> Result<()> {
        let mut request = self.client.get(self.health_endpoint());

        if let Some(api_key) = &self.config.api_key {
            if !api_key.trim().is_empty() {
                request = request.bearer_auth(api_key);
            }
        }

        let response = request
            .send()
            .await
            .context("Failed to connect to llama.cpp health endpoint")?;

        let status = response.status();

        if !status.is_success() {
            bail!("llama.cpp health check failed with HTTP {status}");
        }

        Ok(())
    }

    async fn generate(&self, request: AIRequest) -> Result<AIResponse> {
        let body = self.build_request(request)?;

        let mut http_request = self.client.post(self.endpoint()).json(&body);

        if let Some(api_key) = &self.config.api_key {
            if !api_key.trim().is_empty() {
                http_request = http_request.bearer_auth(api_key);
            }
        }

        let response = http_request
            .send()
            .await
            .context("Failed to connect to llama.cpp Server")?;

        let status = response.status();
        let response_body = response
            .text()
            .await
            .context("Failed to read llama.cpp response")?;

        if !status.is_success() {
            let body_preview: String = response_body.chars().take(1000).collect();

            bail!(
                "llama.cpp Server returned HTTP {}: {}",
                status,
                body_preview
            );
        }

        let parsed: ChatCompletionResponse = serde_json::from_str(&response_body)
            .context("Invalid llama.cpp chat completion response")?;

        let choice = parsed
            .choices
            .into_iter()
            .next()
            .context("llama.cpp returned no completion choices")?;

        let content = choice.message.content;
        if content.trim().is_empty() {
            bail!("llama.cpp returned an empty assistant message");
        }

        Ok(AIResponse { content })
    }
}
