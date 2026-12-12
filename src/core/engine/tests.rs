use std::sync::Arc;

use crate::{
    ai::providers::mock::MockAIProvider,
    core::{engine::ConversationEngine, message::IncomingMessage, persona::PersonaManager},
    storage::{ConversationKey, ConversationStore, SqliteStore},
};

fn incoming(message_id: &str, text: &str) -> IncomingMessage {
    IncomingMessage {
        platform: "mock".into(),
        account_id: "account-001".into(),
        conversation_id: "chat-001".into(),
        sender_id: "user-001".into(),
        message_id: message_id.into(),
        text: text.into(),
        timestamp_ms: 1796800000000,
    }
}

#[tokio::test]
async fn processes_message_and_stores_both_sides() {
    let provider = Arc::new(MockAIProvider);
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let engine = ConversationEngine::new(provider, store.clone());

    let manager = PersonaManager::load("config/personas.toml").unwrap();
    let persona = manager.resolve(None, None).unwrap();
    let opening_message = persona.opening.message.clone();

    let reply = engine
        .process(incoming("msg-001", "你好！"), persona)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(reply.text, "[Mock AI] 收到訊息：你好！");

    let key = ConversationKey::new("mock", "account-001", "chat-001");
    let history = store.load_recent(&key, 20).unwrap();

    assert_eq!(history.len(), 3);
    assert_eq!(history[0].role, "user");
    assert_eq!(history[1].role, "assistant");
    assert_eq!(history[1].content, opening_message);
    assert_eq!(history[2].role, "assistant");
    assert_eq!(history[2].content, reply.text);
}

#[tokio::test]
async fn duplicate_message_is_not_processed_twice() {
    let provider = Arc::new(MockAIProvider);
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let engine = ConversationEngine::new(provider, store.clone());

    let manager = PersonaManager::load("config/personas.toml").unwrap();
    let persona = manager.resolve(None, None).unwrap();
    let opening_message = persona.opening.message.clone();

    let first = engine
        .process(incoming("same-message", "你好"), persona.clone())
        .await
        .unwrap();

    let second = engine
        .process(incoming("same-message", "你好"), persona)
        .await
        .unwrap();

    assert!(first.is_some());
    assert!(second.is_none());

    let key = ConversationKey::new("mock", "account-001", "chat-001");
    let history = store.load_recent(&key, 20).unwrap();

    assert_eq!(history.len(), 3);
    assert_eq!(history[0].role, "user");
    assert_eq!(history[1].role, "assistant");
    assert_eq!(history[1].content, opening_message);
    assert_eq!(history[2].role, "assistant");
}

#[tokio::test]
async fn message_ids_are_scoped_to_account() {
    let store = SqliteStore::open_in_memory().unwrap();

    let first = ConversationKey::new("mock", "account-001", "chat-001");
    let second = ConversationKey::new("mock", "account-002", "chat-001");

    assert!(store.claim_message(&first, "same-id").unwrap().is_some());
    assert!(store.claim_message(&first, "same-id").unwrap().is_none());

    // 不同帳號可以有相同的 message_id。
    assert!(store.claim_message(&second, "same-id").unwrap().is_some());
}

#[test]
fn invalid_message_roles_are_rejected() {
    let store = SqliteStore::open_in_memory().unwrap();
    let key = ConversationKey::new("mock", "account-001", "chat-001");

    let message = crate::storage::StoredMessage::new("system", "這個角色不允許直接寫入對話紀錄");

    assert!(store.append_message(&key, &message).is_err());
}

#[tokio::test]
async fn heartbeat_runs_during_slow_ai_generation() {
    use std::time::Duration;

    use crate::ai::{AIMessage, AIProvider, AIRequest, AIResponse};

    struct SlowAIProvider;

    #[async_trait::async_trait]
    impl AIProvider for SlowAIProvider {
        fn provider_name(&self) -> &'static str {
            "slow-test-provider"
        }

        async fn generate(&self, _request: AIRequest) -> anyhow::Result<AIResponse> {
            tokio::time::sleep(Duration::from_millis(80)).await;

            Ok(AIResponse {
                content: "Heartbeat 測試成功".into(),
            })
        }
    }

    let provider = Arc::new(SlowAIProvider);
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());

    let engine = ConversationEngine::new(provider, store.clone())
        .with_heartbeat_interval(Duration::from_millis(10));

    let manager = PersonaManager::load("config/personas.toml").unwrap();
    let persona = manager.resolve(None, None).unwrap();
    let opening_message = persona.opening.message.clone();

    let reply = engine
        .process(incoming("heartbeat-engine-test", "測試長時間推理"), persona)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(reply.text, "Heartbeat 測試成功");

    let key = ConversationKey::new("mock", "account-001", "chat-001");

    let history = store.load_recent(&key, 20).unwrap();

    assert_eq!(history.len(), 3);
    assert_eq!(history[0].role, "user");
    assert_eq!(history[1].role, "assistant");
    assert_eq!(history[1].content, opening_message);
    assert_eq!(history[2].role, "assistant");
    assert_eq!(history[2].content, "Heartbeat 測試成功");
}

#[tokio::test]
async fn heartbeat_failure_cancels_generation_and_prevents_completion() {
    use std::{
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
        time::Duration,
    };

    use anyhow::{Result, bail};

    use crate::{
        ai::{AIProvider, AIRequest, AIResponse},
        storage::StoredMessage,
    };

    struct FailingHeartbeatStore {
        inner: Arc<SqliteStore>,
        complete_calls: AtomicUsize,
    }

    impl ConversationStore for FailingHeartbeatStore {
        fn claim_message(&self, key: &ConversationKey, message_id: &str) -> Result<Option<i64>> {
            self.inner.claim_message(key, message_id)
        }

        fn renew_lease(
            &self,
            _key: &ConversationKey,
            _message_id: &str,
            _claim_token: i64,
        ) -> Result<()> {
            bail!("simulated heartbeat renewal failure")
        }

        fn set_message_status(
            &self,
            key: &ConversationKey,
            message_id: &str,
            claim_token: i64,
            status: &str,
        ) -> Result<()> {
            self.inner
                .set_message_status(key, message_id, claim_token, status)
        }

        fn append_user_message_once(
            &self,
            key: &ConversationKey,
            message_id: &str,
            message: &StoredMessage,
        ) -> Result<bool> {
            self.inner
                .append_user_message_once(key, message_id, message)
        }

        fn complete_message(
            &self,
            key: &ConversationKey,
            message_id: &str,
            claim_token: i64,
            assistant_message: &StoredMessage,
        ) -> Result<()> {
            self.complete_calls.fetch_add(1, Ordering::SeqCst);

            self.inner
                .complete_message(key, message_id, claim_token, assistant_message)
        }

        fn complete_message_with_outbox(
            &self,
            key: &ConversationKey,
            message_id: &str,
            claim_token: i64,
            assistant_message: &StoredMessage,
            outbox_message: &crate::storage::NewOutboxMessage,
        ) -> Result<()> {
            self.complete_calls.fetch_add(1, Ordering::SeqCst);
            self.inner.complete_message_with_outbox(
                key,
                message_id,
                claim_token,
                assistant_message,
                outbox_message,
            )
        }

        fn complete_message_with_opening_and_outbox(
            &self,
            key: &ConversationKey,
            message_id: &str,
            claim_token: i64,
            assistant_message: &StoredMessage,
            opening_message: Option<&crate::storage::NewOutboxMessage>,
            reply_outbox: &crate::storage::NewOutboxMessage,
        ) -> Result<()> {
            self.complete_calls.fetch_add(1, Ordering::SeqCst);
            self.inner.complete_message_with_opening_and_outbox(
                key,
                message_id,
                claim_token,
                assistant_message,
                opening_message,
                reply_outbox,
            )
        }

        fn claim_outbox(&self) -> Result<Option<crate::storage::ClaimedOutboxMessage>> {
            self.inner.claim_outbox()
        }

        fn renew_outbox_lease(&self, id: i64, claim_token: i64) -> Result<()> {
            self.inner.renew_outbox_lease(id, claim_token)
        }

        fn mark_outbox_sent(&self, id: i64, claim_token: i64) -> Result<()> {
            self.inner.mark_outbox_sent(id, claim_token)
        }

        fn mark_outbox_failed(&self, id: i64, claim_token: i64, error: &str) -> Result<()> {
            self.inner.mark_outbox_failed(id, claim_token, error)
        }

        fn append_message(&self, key: &ConversationKey, message: &StoredMessage) -> Result<()> {
            self.inner.append_message(key, message)
        }

        fn load_recent(&self, key: &ConversationKey, limit: usize) -> Result<Vec<StoredMessage>> {
            self.inner.load_recent(key, limit)
        }
    }

    struct SlowAIProvider {
        generation_finished: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl AIProvider for SlowAIProvider {
        fn provider_name(&self) -> &'static str {
            "slow-cancellable-test-provider"
        }

        async fn generate(&self, _request: AIRequest) -> Result<AIResponse> {
            tokio::time::sleep(Duration::from_millis(200)).await;

            self.generation_finished.store(true, Ordering::SeqCst);

            Ok(AIResponse {
                content: "這個結果不應該被提交".into(),
            })
        }
    }

    let sqlite = Arc::new(SqliteStore::open_in_memory().unwrap());

    let store = Arc::new(FailingHeartbeatStore {
        inner: sqlite,
        complete_calls: AtomicUsize::new(0),
    });

    let generation_finished = Arc::new(AtomicBool::new(false));

    let provider = Arc::new(SlowAIProvider {
        generation_finished: generation_finished.clone(),
    });

    let engine = ConversationEngine::new(provider, store.clone())
        .with_heartbeat_interval(Duration::from_millis(10));

    let manager = PersonaManager::load("config/personas.toml").unwrap();
    let persona = manager.resolve(None, None).unwrap();

    let result = engine
        .process(incoming("heartbeat-failure-test", "測試續約失敗"), persona)
        .await;

    assert!(result.is_err(), "Heartbeat 續約失敗時，process 應回傳錯誤");

    assert_eq!(
        store.complete_calls.load(Ordering::SeqCst),
        0,
        "Heartbeat 失敗後，不應提交 AI 回覆"
    );

    assert!(
        !generation_finished.load(Ordering::SeqCst),
        "AI generation Future 應在 Heartbeat 失敗後被取消"
    );
}
