#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConversationKey {
    pub platform: String,
    pub account_id: String,
    pub conversation_id: String,
}

impl ConversationKey {
    pub fn new(
        platform: impl Into<String>,
        account_id: impl Into<String>,
        conversation_id: impl Into<String>,
    ) -> Self {
        Self {
            platform: platform.into(),
            account_id: account_id.into(),
            conversation_id: conversation_id.into(),
        }
    }
}
