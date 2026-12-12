#[derive(Debug, Clone)]
pub struct IncomingMessage {
    pub platform: String,
    pub account_id: String,
    pub conversation_id: String,
    pub sender_id: String,
    pub message_id: String,
    pub text: String,
    pub timestamp_ms: i64,
}

#[derive(Debug, Clone)]
pub struct OutgoingMessage {
    pub platform: String,
    pub account_id: String,
    pub conversation_id: String,
    pub recipient_id: String,
    pub text: String,
}
