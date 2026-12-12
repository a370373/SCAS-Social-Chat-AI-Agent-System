#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOutboxMessage {
    pub platform: String,
    pub account_id: String,
    pub conversation_id: String,
    pub recipient_id: String,
    pub text: String,
    pub source_message_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxMessage {
    pub id: i64,
    pub platform: String,
    pub account_id: String,
    pub conversation_id: String,
    pub recipient_id: String,
    pub text: String,
    pub source_message_id: String,
    pub attempts: i64,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimedOutboxMessage {
    pub message: OutboxMessage,
    pub claim_token: i64,
}
