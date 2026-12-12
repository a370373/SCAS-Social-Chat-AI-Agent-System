use anyhow::{Result, bail};
use async_trait::async_trait;

use crate::core::message::OutgoingMessage;
use crate::platforms::sender::PlatformSender;

pub struct MockSender;

#[async_trait]
impl PlatformSender for MockSender {
    fn platform_name(&self) -> &'static str {
        "mock"
    }

    async fn send(&self, message: &OutgoingMessage) -> Result<()> {
        if message.platform != "mock" {
            bail!("MockSender cannot send platform: {}", message.platform);
        }

        if message.recipient_id.trim().is_empty() {
            bail!("Mock recipient ID is empty");
        }

        if message.text.trim().is_empty() {
            bail!("Mock message text is empty");
        }

        println!(
            "[MockSender] account={} recipient={} message accepted",
            message.account_id, message.recipient_id
        );

        Ok(())
    }
}
