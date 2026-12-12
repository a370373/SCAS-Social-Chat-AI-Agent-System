use anyhow::Result;
use async_trait::async_trait;

use crate::core::message::OutgoingMessage;

#[async_trait]
pub trait PlatformSender: Send + Sync {
    fn platform_name(&self) -> &'static str;

    async fn send(&self, message: &OutgoingMessage) -> Result<()>;
}
