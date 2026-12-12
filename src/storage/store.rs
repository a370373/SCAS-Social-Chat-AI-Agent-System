use anyhow::Result;

use super::{ClaimedOutboxMessage, ConversationKey, NewOutboxMessage, StoredMessage};

pub trait ConversationStore: Send + Sync {
    fn claim_message(&self, key: &ConversationKey, message_id: &str) -> Result<Option<i64>>;

    fn renew_lease(&self, key: &ConversationKey, message_id: &str, claim_token: i64) -> Result<()>;

    fn set_message_status(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        status: &str,
    ) -> Result<()>;

    fn append_user_message_once(
        &self,
        key: &ConversationKey,
        message_id: &str,
        message: &StoredMessage,
    ) -> Result<bool>;

    fn complete_message(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        assistant_message: &StoredMessage,
    ) -> Result<()>;

    fn complete_message_with_outbox(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        assistant_message: &StoredMessage,
        outbox_message: &NewOutboxMessage,
    ) -> Result<()>;

    fn complete_message_with_opening_and_outbox(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        assistant_message: &StoredMessage,
        opening_message: Option<&NewOutboxMessage>,
        reply_outbox: &NewOutboxMessage,
    ) -> Result<()>;

    fn claim_outbox(&self) -> Result<Option<ClaimedOutboxMessage>>;

    fn renew_outbox_lease(&self, id: i64, claim_token: i64) -> Result<()>;

    fn mark_outbox_sent(&self, id: i64, claim_token: i64) -> Result<()>;

    fn mark_outbox_failed(&self, id: i64, claim_token: i64, error: &str) -> Result<()>;

    fn append_message(&self, key: &ConversationKey, message: &StoredMessage) -> Result<()>;

    fn load_recent(&self, key: &ConversationKey, limit: usize) -> Result<Vec<StoredMessage>>;
}
