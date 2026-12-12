use std::{collections::HashMap, sync::Arc};

use anyhow::Result;

use crate::core::message::OutgoingMessage;

use super::sender::PlatformSender;

#[derive(Default)]
pub struct SenderRegistry {
    senders: HashMap<String, Arc<dyn PlatformSender>>,
}

impl SenderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, sender: Arc<dyn PlatformSender>) {
        self.senders
            .insert(sender.platform_name().to_string(), sender);
    }

    pub async fn send(&self, message: &OutgoingMessage) -> Result<()> {
        let sender = self.senders.get(&message.platform).ok_or_else(|| {
            anyhow::anyhow!("No sender registered for platform: {}", message.platform)
        })?;

        sender.send(message).await
    }

    pub fn contains(&self, platform: &str) -> bool {
        self.senders.contains_key(platform)
    }

    pub fn len(&self) -> usize {
        self.senders.len()
    }

    pub fn is_empty(&self) -> bool {
        self.senders.is_empty()
    }
}
