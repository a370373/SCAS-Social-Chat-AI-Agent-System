use std::collections::HashMap;

use serde_json::Value;

use crate::core::message::IncomingMessage;

use super::adapter::PlatformAdapter;
use super::instagram::adapter::InstagramAdapter;
use super::mock::MockAdapter;

pub struct PlatformRegistry {
    adapters: HashMap<String, Box<dyn PlatformAdapter>>,
}

impl PlatformRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            adapters: HashMap::new(),
        };

        registry.register(Box::new(InstagramAdapter));
        registry.register(Box::new(MockAdapter));

        registry
    }

    pub fn register(&mut self, adapter: Box<dyn PlatformAdapter>) {
        self.adapters
            .insert(adapter.platform_name().to_string(), adapter);
    }

    pub fn parse(&self, platform: &str, payload: &Value) -> Result<Vec<IncomingMessage>, String> {
        let adapter = self
            .adapters
            .get(platform)
            .ok_or_else(|| format!("Unsupported platform: {platform}"))?;

        adapter.parse_incoming(payload)
    }
}
