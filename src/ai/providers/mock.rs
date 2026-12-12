use anyhow::Result;
use async_trait::async_trait;

use crate::ai::{provider::AIProvider, request::AIRequest, response::AIResponse};

pub struct MockAIProvider;

#[async_trait]
impl AIProvider for MockAIProvider {
    fn provider_name(&self) -> &'static str {
        "mock"
    }

    async fn health_check(&self) -> Result<()> {
        // Mock provider has no external service dependency.
        Ok(())
    }

    async fn generate(&self, request: AIRequest) -> Result<AIResponse> {
        let input = request
            .messages
            .iter()
            .rev()
            .find(|message| message.role == "user")
            .map(|message| message.content.as_str())
            .unwrap_or("");

        Ok(AIResponse {
            content: format!("[Mock AI] 收到訊息：{input}"),
        })
    }
}
