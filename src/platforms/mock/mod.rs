pub mod sender;
pub mod webhook;

use serde_json::Value;

use crate::core::message::IncomingMessage;
use crate::platforms::adapter::PlatformAdapter;

pub struct MockAdapter;

impl PlatformAdapter for MockAdapter {
    fn platform_name(&self) -> &'static str {
        "mock"
    }

    fn parse_incoming(&self, payload: &Value) -> Result<Vec<IncomingMessage>, String> {
        let messages = payload
            .get("messages")
            .and_then(Value::as_array)
            .ok_or("Missing messages array")?;

        let mut result = Vec::new();

        for message in messages {
            let account_id = message
                .get("account_id")
                .and_then(Value::as_str)
                .ok_or("Missing account_id")?;

            let sender_id = message
                .get("sender_id")
                .and_then(Value::as_str)
                .ok_or("Missing sender_id")?;

            let message_id = message
                .get("message_id")
                .and_then(Value::as_str)
                .ok_or("Missing message_id")?;

            let text = message
                .get("text")
                .and_then(Value::as_str)
                .ok_or("Missing text")?;

            let conversation_id = message
                .get("conversation_id")
                .and_then(Value::as_str)
                .unwrap_or(sender_id);

            result.push(IncomingMessage {
                platform: "mock".to_string(),
                account_id: account_id.to_string(),
                conversation_id: conversation_id.to_string(),
                sender_id: sender_id.to_string(),
                message_id: message_id.to_string(),
                text: text.to_string(),
                timestamp_ms: message
                    .get("timestamp_ms")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
            });
        }

        Ok(result)
    }
}
