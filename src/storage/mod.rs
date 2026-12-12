pub mod key;
pub mod memory;
pub mod message;
pub mod outbox;
pub mod sqlite;
pub mod store;

pub use key::ConversationKey;
pub use memory::{MemoryKey, MemoryStore, StoredMemory};
pub use message::StoredMessage;
pub use sqlite::SqliteStore;
pub use store::ConversationStore;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_and_loads_messages_in_order() {
        let store = SqliteStore::open_in_memory().unwrap();

        let key = ConversationKey::new("mock", "account-001", "chat-001");

        store
            .append_message(&key, &StoredMessage::new("user", "你好"))
            .unwrap();

        store
            .append_message(&key, &StoredMessage::new("assistant", "你好！"))
            .unwrap();

        let messages = store.load_recent(&key, 10).unwrap();

        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "你好");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "你好！");
    }

    #[test]
    fn conversations_are_isolated() {
        let store = SqliteStore::open_in_memory().unwrap();

        let first = ConversationKey::new("mock", "account-001", "chat-001");

        let second = ConversationKey::new("mock", "account-002", "chat-001");

        store
            .append_message(&first, &StoredMessage::new("user", "第一個帳號"))
            .unwrap();

        store
            .append_message(&second, &StoredMessage::new("user", "第二個帳號"))
            .unwrap();

        let first_messages = store.load_recent(&first, 10).unwrap();
        let second_messages = store.load_recent(&second, 10).unwrap();

        assert_eq!(first_messages[0].content, "第一個帳號");
        assert_eq!(second_messages[0].content, "第二個帳號");
    }

    #[test]
    fn loads_only_the_most_recent_messages() {
        let store = SqliteStore::open_in_memory().unwrap();

        let key = ConversationKey::new("mock", "account-001", "chat-001");

        for index in 1..=5 {
            store
                .append_message(&key, &StoredMessage::new("user", format!("訊息 {index}")))
                .unwrap();
        }

        let messages = store.load_recent(&key, 2).unwrap();

        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].content, "訊息 4");
        assert_eq!(messages[1].content, "訊息 5");
    }

    #[test]
    fn user_message_is_inserted_only_once_per_event() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");
        let message = StoredMessage::new("user", "你好");

        assert!(
            store
                .append_user_message_once(&key, "event-001", &message)
                .unwrap()
        );
        assert!(
            !store
                .append_user_message_once(&key, "event-001", &message)
                .unwrap()
        );

        assert_eq!(store.load_recent(&key, 10).unwrap().len(), 1);
    }

    #[test]
    fn completed_event_cannot_be_modified_by_old_claim() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");

        let token = store.claim_message(&key, "event-001").unwrap().unwrap();
        let reply = StoredMessage::new("assistant", "你好！");

        store
            .complete_message(&key, "event-001", token, &reply)
            .unwrap();

        assert!(
            store
                .set_message_status(&key, "event-001", token, "failed")
                .is_err()
        );

        let history = store.load_recent(&key, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].role, "assistant");
    }

    #[test]
    fn lease_heartbeat_and_fencing_token_work() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");

        // Worker A claims the event.
        let token_a = store
            .claim_message(&key, "event-heartbeat")
            .unwrap()
            .unwrap();
        assert_eq!(token_a, 1);

        // Worker A can renew its active lease.
        assert!(store.renew_lease(&key, "event-heartbeat", token_a).is_ok());

        // Simulate lease expiration.
        store
            .expire_lease_for_test(&key, "event-heartbeat")
            .unwrap();

        // Worker B reclaims the event and receives a new fencing token.
        let token_b = store
            .claim_message(&key, "event-heartbeat")
            .unwrap()
            .unwrap();
        assert_eq!(token_b, 2);

        // The stale worker can no longer renew or complete the event.
        assert!(store.renew_lease(&key, "event-heartbeat", token_a).is_err());

        let stale_reply = StoredMessage::new("assistant", "舊 Worker 的回覆");
        assert!(
            store
                .complete_message(&key, "event-heartbeat", token_a, &stale_reply)
                .is_err()
        );

        // The current worker can renew and complete successfully.
        assert!(store.renew_lease(&key, "event-heartbeat", token_b).is_ok());

        let current_reply = StoredMessage::new("assistant", "新 Worker 的回覆");
        store
            .complete_message(&key, "event-heartbeat", token_b, &current_reply)
            .unwrap();

        let history = store.load_recent(&key, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].content, "新 Worker 的回覆");
    }

    #[test]
    fn expired_lease_cannot_be_renewed_without_reclaim() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");

        let token = store.claim_message(&key, "event-expired").unwrap().unwrap();

        store.expire_lease_for_test(&key, "event-expired").unwrap();

        assert!(store.renew_lease(&key, "event-expired", token).is_err());
    }

    #[test]
    fn expired_lease_cannot_complete_even_with_current_token() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");

        let token_a = store
            .claim_message(&key, "event-expired-complete")
            .unwrap()
            .unwrap();

        store
            .expire_lease_for_test(&key, "event-expired-complete")
            .unwrap();

        let reply = StoredMessage::new("assistant", "過期 Worker 的回覆");

        assert!(
            store
                .complete_message(&key, "event-expired-complete", token_a, &reply,)
                .is_err()
        );

        // 過期事件仍可由另一個 Worker 重新認領。
        let token_b = store
            .claim_message(&key, "event-expired-complete")
            .unwrap()
            .unwrap();

        assert_eq!(token_b, token_a + 1);

        let current_reply = StoredMessage::new("assistant", "新 Worker 的回覆");

        store
            .complete_message(&key, "event-expired-complete", token_b, &current_reply)
            .unwrap();

        let history = store.load_recent(&key, 10).unwrap();

        assert_eq!(history.len(), 1);
        assert_eq!(history[0].content, "新 Worker 的回覆");
    }

    #[test]
    fn assistant_insert_conflict_rolls_back_event_completion() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");
        let message_id = "event-assistant-conflict";

        let token_a = store.claim_message(&key, message_id).unwrap().unwrap();

        // 預先插入相同事件的 assistant 訊息，製造唯一索引衝突。
        store
            .insert_assistant_conflict_for_test(&key, message_id)
            .unwrap();

        let reply = StoredMessage::new("assistant", "這筆訊息應該無法插入");

        // assistant INSERT 失敗，整個 transaction 必須回滾。
        assert!(
            store
                .complete_message(&key, message_id, token_a, &reply)
                .is_err()
        );

        // 事件仍處於 processing，尚未完成。
        assert!(store.claim_message(&key, message_id).unwrap().is_none());

        // 移除測試用衝突資料，讓下一個 Worker 能正常寫入。
        store
            .remove_assistant_conflict_for_test(&key, message_id)
            .unwrap();

        // Lease 到期後，事件仍然可以重新認領。
        store.expire_lease_for_test(&key, message_id).unwrap();

        let token_b = store.claim_message(&key, message_id).unwrap().unwrap();
        assert_eq!(token_b, token_a + 1);

        // 新 Worker 可以正常完成事件。
        let current_reply = StoredMessage::new("assistant", "新 Worker 的回覆");
        store
            .complete_message(&key, message_id, token_b, &current_reply)
            .unwrap();

        // 衝突測試資料已清除，只留下新 Worker 的成功回覆。
        let history = store.load_recent(&key, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].role, "assistant");
        assert_eq!(history[0].content, "新 Worker 的回覆");
    }

    #[test]
    fn expired_worker_cannot_mark_event_failed() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");

        let token_a = store
            .claim_message(&key, "event-expired-status")
            .unwrap()
            .unwrap();

        store
            .expire_lease_for_test(&key, "event-expired-status")
            .unwrap();

        assert!(
            store
                .set_message_status(&key, "event-expired-status", token_a, "failed",)
                .is_err()
        );

        // 舊 Worker 不能阻止新 Worker 重新認領。
        let token_b = store
            .claim_message(&key, "event-expired-status")
            .unwrap()
            .unwrap();

        assert_eq!(token_b, token_a + 1);
    }

    fn new_outbox(key: &ConversationKey, message_id: &str) -> NewOutboxMessage {
        NewOutboxMessage {
            platform: key.platform.clone(),
            account_id: key.account_id.clone(),
            conversation_id: key.conversation_id.clone(),
            recipient_id: "recipient-001".into(),
            text: "AI reply".into(),
            source_message_id: message_id.into(),
        }
    }

    #[test]
    fn outbox_transaction_commits_assistant_and_job_together() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");
        let message_id = "outbox-atomic-001";
        let token = store.claim_message(&key, message_id).unwrap().unwrap();

        store
            .complete_message_with_outbox(
                &key,
                message_id,
                token,
                &StoredMessage::new("assistant", "AI reply"),
                &new_outbox(&key, message_id),
            )
            .unwrap();

        let history = store.load_recent(&key, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].content, "AI reply");

        let claimed = store.claim_outbox().unwrap().unwrap();
        assert_eq!(claimed.message.text, "AI reply");
        assert_eq!(claimed.message.source_message_id, message_id);
        assert_eq!(claimed.claim_token, 1);
    }

    #[test]
    fn outbox_duplicate_source_rolls_back_assistant_and_event_completion() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");
        let message_id = "outbox-duplicate-001";

        let first_token = store.claim_message(&key, message_id).unwrap().unwrap();
        store
            .complete_message_with_outbox(
                &key,
                message_id,
                first_token,
                &StoredMessage::new("assistant", "first"),
                &new_outbox(&key, message_id),
            )
            .unwrap();

        let second_id = "outbox-duplicate-002";
        let second_token = store.claim_message(&key, second_id).unwrap().unwrap();
        let mut duplicate = new_outbox(&key, second_id);
        duplicate.source_message_id = message_id.into();

        assert!(
            store
                .complete_message_with_outbox(
                    &key,
                    second_id,
                    second_token,
                    &StoredMessage::new("assistant", "must rollback"),
                    &duplicate,
                )
                .is_err()
        );

        assert!(store.claim_message(&key, second_id).unwrap().is_none());
        let history = store.load_recent(&key, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].content, "first");
    }

    #[test]
    fn outbox_claim_uses_fencing_tokens_and_sent_status() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-001");
        let message_id = "outbox-fencing-001";
        let incoming_token = store.claim_message(&key, message_id).unwrap().unwrap();

        store
            .complete_message_with_outbox(
                &key,
                message_id,
                incoming_token,
                &StoredMessage::new("assistant", "reply"),
                &new_outbox(&key, message_id),
            )
            .unwrap();

        let claimed = store.claim_outbox().unwrap().unwrap();
        assert_eq!(claimed.claim_token, 1);
        store
            .mark_outbox_sent(claimed.message.id, claimed.claim_token)
            .unwrap();

        assert!(
            store
                .renew_outbox_lease(claimed.message.id, claimed.claim_token)
                .is_err()
        );
        assert!(
            store
                .mark_outbox_sent(claimed.message.id, claimed.claim_token)
                .is_err()
        );
        assert!(store.claim_outbox().unwrap().is_none());
    }

    #[test]
    fn failed_opening_does_not_block_assistant_reply() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-opening-best-effort");
        let message_id = "outbox-opening-best-effort-001";
        let incoming_token = store.claim_message(&key, message_id).unwrap().unwrap();

        let opening = NewOutboxMessage {
            platform: key.platform.clone(),
            account_id: key.account_id.clone(),
            conversation_id: key.conversation_id.clone(),
            recipient_id: "recipient-001".into(),
            text: "Opening message".into(),
            source_message_id: format!("__opening__:{}", key.conversation_id),
        };

        let reply = new_outbox(&key, message_id);

        store
            .complete_message_with_opening_and_outbox(
                &key,
                message_id,
                incoming_token,
                &StoredMessage::new("assistant", "AI reply"),
                Some(&opening),
                &reply,
            )
            .unwrap();

        // Opening is attempted five times and eventually becomes terminally failed.
        for expected_attempt in 1..=5 {
            let claimed = store
                .claim_outbox()
                .unwrap()
                .expect("Opening should be claimable");

            assert_eq!(claimed.message.text, "Opening message");
            assert_eq!(claimed.claim_token, expected_attempt);

            store
                .mark_outbox_failed(
                    claimed.message.id,
                    claimed.claim_token,
                    "simulated Opening delivery failure",
                )
                .unwrap();

            if expected_attempt < 5 {
                store
                    .set_outbox_next_attempt_for_test(claimed.message.id, 0)
                    .unwrap();
            }
        }

        // A failed Opening must not prevent the actual AI reply from being sent.
        let reply_claim = store
            .claim_outbox()
            .unwrap()
            .expect("AI reply must remain claimable after Opening fails");

        assert_eq!(reply_claim.message.text, "AI reply");
        assert_eq!(reply_claim.message.source_message_id, message_id);
        assert_eq!(reply_claim.claim_token, 1);
    }

    #[test]
    fn outbox_retry_backoff_and_max_attempts_work() {
        let store = SqliteStore::open_in_memory().unwrap();
        let key = ConversationKey::new("mock", "account-001", "chat-retry");
        let message_id = "outbox-retry-001";

        let incoming_token = store.claim_message(&key, message_id).unwrap().unwrap();

        store
            .complete_message_with_outbox(
                &key,
                message_id,
                incoming_token,
                &StoredMessage::new("assistant", "AI reply"),
                &new_outbox(&key, message_id),
            )
            .unwrap();

        let first = store.claim_outbox().unwrap().unwrap();
        let id = first.message.id;

        assert_eq!(first.claim_token, 1);

        store
            .mark_outbox_failed(id, first.claim_token, "attempt 1 failed")
            .unwrap();

        // The retry must not be claimable before its scheduled time.
        assert!(store.claim_outbox().unwrap().is_none());

        // Move the pending retry into the due window without sleeping.
        store.set_outbox_next_attempt_for_test(id, 0).unwrap();

        for expected_attempt in 2..=5 {
            let claimed = store
                .claim_outbox()
                .unwrap()
                .expect("retry should become claimable");

            assert_eq!(claimed.message.id, id);
            assert_eq!(claimed.claim_token, expected_attempt);

            store
                .mark_outbox_failed(id, claimed.claim_token, "simulated delivery failure")
                .unwrap();

            if expected_attempt < 5 {
                assert!(store.claim_outbox().unwrap().is_none());
                store.set_outbox_next_attempt_for_test(id, 0).unwrap();
            }
        }

        // The fifth failure is terminal.
        assert!(store.claim_outbox().unwrap().is_none());
    }
}

pub use outbox::{ClaimedOutboxMessage, NewOutboxMessage, OutboxMessage};
