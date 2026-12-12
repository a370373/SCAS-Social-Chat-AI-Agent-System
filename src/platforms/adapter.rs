use serde_json::Value;

use crate::core::message::IncomingMessage;

pub trait PlatformAdapter: Send + Sync {
    fn platform_name(&self) -> &'static str;

    fn parse_incoming(&self, payload: &Value) -> Result<Vec<IncomingMessage>, String>;
}
