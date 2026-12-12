use serde_json::Value;

use crate::core::message::IncomingMessage;
use crate::platforms::adapter::PlatformAdapter;

pub struct InstagramAdapter;

impl PlatformAdapter for InstagramAdapter {
    fn platform_name(&self) -> &'static str {
        "instagram"
    }

    fn parse_incoming(&self, payload: &Value) -> Result<Vec<IncomingMessage>, String> {
        let mut messages = Vec::new();

        let entries = payload
            .get("entry")
            .and_then(Value::as_array)
            .ok_or("Missing entry array")?;

        for entry in entries {
            let account_id = entry
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();

            let Some(events) = entry.get("messaging").and_then(Value::as_array) else {
                continue;
            };

            for event in events {
                let Some(message) = event.get("message") else {
                    continue;
                };

                let Some(text) = message.get("text").and_then(Value::as_str) else {
                    continue;
                };

                let sender_id = event
                    .get("sender")
                    .and_then(|v| v.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();

                let message_id = message
                    .get("mid")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();

                let timestamp_ms = event
                    .get("timestamp")
                    .and_then(Value::as_i64)
                    .unwrap_or_default();

                if account_id.is_empty() || sender_id.is_empty() || message_id.is_empty() {
                    continue;
                }

                messages.push(IncomingMessage {
                    platform: "instagram".to_string(),
                    account_id: account_id.clone(),
                    conversation_id: sender_id.clone(),
                    sender_id,
                    message_id,
                    text: text.to_string(),
                    timestamp_ms,
                });
            }
        }

        Ok(messages)
    }
}
