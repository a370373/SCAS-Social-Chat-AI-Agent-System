use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use tokio::sync::Semaphore;

use super::{provider::AIProvider, request::AIRequest, response::AIResponse};

/// Wraps an AI provider with a shared inference concurrency limit.
pub struct LimitedAIProvider {
    inner: Arc<dyn AIProvider>,
    permits: Arc<Semaphore>,
}

impl LimitedAIProvider {
    pub fn new(inner: Arc<dyn AIProvider>, max_concurrent_requests: usize) -> Result<Self> {
        ensure!(
            max_concurrent_requests > 0,
            "max_concurrent_requests must be greater than zero"
        );
        ensure!(
            max_concurrent_requests <= Semaphore::MAX_PERMITS,
            "max_concurrent_requests exceeds Tokio Semaphore::MAX_PERMITS"
        );

        Ok(Self {
            inner,
            permits: Arc::new(Semaphore::new(max_concurrent_requests)),
        })
    }
}

#[async_trait]
impl AIProvider for LimitedAIProvider {
    fn provider_name(&self) -> &'static str {
        self.inner.provider_name()
    }

    async fn health_check(&self) -> Result<()> {
        self.inner.health_check().await
    }

    async fn generate(&self, request: AIRequest) -> Result<AIResponse> {
        let _permit = self
            .permits
            .acquire()
            .await
            .context("AI inference limiter is closed")?;

        self.inner.generate(request).await
    }
}
