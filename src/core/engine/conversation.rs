use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{
    ai::{AIMessage, AIProvider, AIRequest},
    core::{
        memory::MemoryManager,
        message::{IncomingMessage, OutgoingMessage},
        persona::PersonaProfile,
    },
    storage::{ConversationKey, ConversationStore, MemoryKey, NewOutboxMessage, StoredMessage},
};
use anyhow::Result;

const DEFAULT_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(20);

fn memory_search_terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut latin_word = String::new();
    let mut cjk_run = Vec::new();

    fn flush_latin(word: &mut String, terms: &mut Vec<String>) {
        if word.chars().count() >= 2 {
            terms.push(word.to_lowercase());
        }
        word.clear();
    }

    fn flush_cjk(chars: &mut Vec<char>, terms: &mut Vec<String>) {
        if chars.len() >= 2 {
            for pair in chars.windows(2) {
                terms.push(pair.iter().collect());
            }
        }
        chars.clear();
    }

    for ch in text.chars() {
        let code = ch as u32;
        let is_cjk = matches!(
            code,
            0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0x20000..=0x2FA1F
        );

        if is_cjk {
            flush_latin(&mut latin_word, &mut terms);
            cjk_run.push(ch);
        } else {
            flush_cjk(&mut cjk_run, &mut terms);

            if ch.is_ascii_alphanumeric() {
                latin_word.push(ch);
            } else {
                flush_latin(&mut latin_word, &mut terms);
            }
        }
    }

    flush_latin(&mut latin_word, &mut terms);
    flush_cjk(&mut cjk_run, &mut terms);

    let mut unique = Vec::new();
    for term in terms {
        if !unique.contains(&term) {
            unique.push(term);
        }
        if unique.len() >= 8 {
            break;
        }
    }

    unique
}

/// Controls background memory extraction admission.
struct MemoryExtractionLimiter {
    permits: Arc<Semaphore>,
    last_started: Mutex<HashMap<String, Instant>>,
    cooldown: Duration,
}

impl MemoryExtractionLimiter {
    fn new(max_concurrent: usize, cooldown: Duration) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(max_concurrent)),
            last_started: Mutex::new(HashMap::new()),
            cooldown,
        }
    }

    fn try_start(&self, key: String) -> Option<OwnedSemaphorePermit> {
        // Never wait here: memory extraction must not delay chat replies.
        let permit = Arc::clone(&self.permits).try_acquire_owned().ok()?;

        let mut last_started = match self.last_started.lock() {
            Ok(guard) => guard,
            Err(error) => {
                tracing::warn!(%error, "Memory extraction limiter lock poisoned");
                return None;
            }
        };

        let now = Instant::now();

        if last_started
            .get(&key)
            .is_some_and(|last| now.duration_since(*last) < self.cooldown)
        {
            return None;
        }

        // Keep the per-conversation bookkeeping bounded over time.
        last_started.retain(|_, last| now.duration_since(*last) < Duration::from_secs(3600));
        last_started.insert(key, now);

        Some(permit)
    }
}

pub struct ConversationEngine {
    provider: Arc<dyn AIProvider>,
    store: Arc<dyn ConversationStore>,
    memory_manager: Option<Arc<MemoryManager>>,
    memory_extraction_limiter: MemoryExtractionLimiter,
    context_limit: usize,
    heartbeat_interval: Duration,
}

impl ConversationEngine {
    pub fn new(provider: Arc<dyn AIProvider>, store: Arc<dyn ConversationStore>) -> Self {
        Self {
            provider,
            store,
            memory_manager: None,
            memory_extraction_limiter: MemoryExtractionLimiter::new(1, Duration::from_secs(30)),
            context_limit: 50,
            heartbeat_interval: DEFAULT_HEARTBEAT_INTERVAL,
        }
    }

    pub fn with_memory_manager(mut self, manager: Arc<MemoryManager>) -> Self {
        self.memory_manager = Some(manager);
        self
    }

    pub fn with_context_limit(mut self, limit: usize) -> Self {
        self.context_limit = limit;
        self
    }

    pub fn with_heartbeat_interval(mut self, interval: Duration) -> Self {
        self.heartbeat_interval = interval.max(Duration::from_millis(1));
        self
    }

    async fn generate_with_heartbeat(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        request: AIRequest,
    ) -> Result<crate::ai::AIResponse> {
        let generation = self.provider.generate(request);
        tokio::pin!(generation);

        let interval = self.heartbeat_interval;
        let start = tokio::time::Instant::now() + interval;
        let mut heartbeat = tokio::time::interval_at(start, interval);

        loop {
            tokio::select! {
                result = &mut generation => {
                    return result;
                }

                _ = heartbeat.tick() => {
                    self.store.renew_lease(
                        key,
                        message_id,
                        claim_token,
                    )?;

                    tracing::debug!(
                        message_id = %message_id,
                        claim_token,
                        "Conversation worker lease renewed"
                    );
                }
            }
        }
    }

    pub async fn process(
        &self,
        incoming: IncomingMessage,
        persona: PersonaProfile,
    ) -> Result<Option<OutgoingMessage>> {
        self.process_with_persona_id(incoming, "legacy-default", persona)
            .await
    }

    pub async fn process_resolved(
        &self,
        incoming: IncomingMessage,
        persona: crate::core::persona::ResolvedPersona,
    ) -> Result<Option<OutgoingMessage>> {
        self.process_with_persona_id(incoming, &persona.id, persona.profile)
            .await
    }

    async fn process_with_persona_id(
        &self,
        incoming: IncomingMessage,
        persona_id: &str,
        persona: PersonaProfile,
    ) -> Result<Option<OutgoingMessage>> {
        let key = ConversationKey::new(
            incoming.platform.clone(),
            incoming.account_id.clone(),
            incoming.conversation_id.clone(),
        );

        let message_id = incoming.message_id.clone();

        let Some(claim_token) = self.store.claim_message(&key, &message_id)? else {
            tracing::info!(
                platform = %incoming.platform,
                account_id = %incoming.account_id,
                message_id = %message_id,
                "Duplicate or unavailable incoming event skipped"
            );

            return Ok(None);
        };

        let result = async {
            self.store.append_user_message_once(
                &key,
                &message_id,
                &StoredMessage::with_timestamp(
                    "user",
                    incoming.text.clone(),
                    incoming.timestamp_ms,
                ),
            )?;

            let history = self.store.load_recent(&key, self.context_limit)?;

            let mut system_prompt = persona.build_system_prompt();

            if let Some(manager) = &self.memory_manager {
                let memory_key = MemoryKey::new(
                    incoming.platform.clone(),
                    incoming.account_id.clone(),
                    incoming.conversation_id.clone(),
                    persona_id.to_owned(),
                );

                let search_terms = memory_search_terms(&incoming.text);
                let mut memories = Vec::new();

                for term in search_terms {
                    match manager.recall(&memory_key, &term, 5) {
                        Ok(found) => {
                            for memory in found {
                                if !memories.iter().any(
                                    |existing: &crate::storage::StoredMemory| {
                                        existing.id == memory.id
                                    },
                                ) {
                                    memories.push(memory);
                                }
                            }
                        }
                        Err(error) => {
                            tracing::warn!(
                                %error,
                                persona_id,
                                "Memory retrieval failed; continuing without that search term"
                            );
                        }
                    }
                }

                memories.sort_by(|a, b| {
                    b.importance
                        .cmp(&a.importance)
                        .then_with(|| b.updated_at_ms.cmp(&a.updated_at_ms))
                });
                memories.truncate(5);

                if !memories.is_empty() {
                    system_prompt.push_str(
                        "

Relevant long-term memory (use only when relevant; these notes may be incomplete):
",
                    );

                    for memory in memories {
                        system_prompt.push_str(&format!(
                            "- [{}] {}
",
                            memory.category, memory.content,
                        ));
                    }
                }
            }

            let mut request = AIRequest::new(system_prompt);

            request.temperature = persona.temperature;
            request.max_tokens = persona.max_tokens;

            for message in history {
                request
                    .messages
                    .push(AIMessage::new(message.role, message.content));
            }

            let response = self
                .generate_with_heartbeat(&key, &message_id, claim_token, request)
                .await?;

            if response.content.trim().is_empty() {
                anyhow::bail!("AI provider returned an empty assistant response");
            }

            let assistant_message = StoredMessage::new("assistant", response.content.clone());

            let outbox_message = NewOutboxMessage {
                platform: incoming.platform.clone(),
                account_id: incoming.account_id.clone(),
                conversation_id: incoming.conversation_id.clone(),
                recipient_id: incoming.sender_id.clone(),
                text: response.content.clone(),
                source_message_id: message_id.clone(),
            };

            let opening_outbox =
                if persona.opening.enabled && !persona.opening.message.trim().is_empty() {
                    Some(NewOutboxMessage {
                        platform: incoming.platform.clone(),
                        account_id: incoming.account_id.clone(),
                        conversation_id: incoming.conversation_id.clone(),
                        recipient_id: incoming.sender_id.clone(),
                        text: persona.opening.message.clone(),
                        source_message_id: format!("__opening__:{}", incoming.conversation_id),
                    })
                } else {
                    None
                };

            self.store.complete_message_with_opening_and_outbox(
                &key,
                &message_id,
                claim_token,
                &assistant_message,
                opening_outbox.as_ref(),
                &outbox_message,
            )?;

            // Start memory extraction only after the conversation transaction commits.
            // Admission is non-blocking: skip when busy or recently triggered.
            if let Some(manager) = self.memory_manager.clone() {
                let extraction_text = incoming.text.clone();

                if extraction_text.chars().count() >= 12 {
                    let limiter_key = format!(
                        "{}:{}:{}:{}",
                        incoming.platform,
                        incoming.account_id,
                        incoming.conversation_id,
                        persona_id,
                    );

                    if let Some(permit) = self.memory_extraction_limiter.try_start(limiter_key) {
                        let provider = Arc::clone(&self.provider);
                        let memory_key = MemoryKey::new(
                            incoming.platform.clone(),
                            incoming.account_id.clone(),
                            incoming.conversation_id.clone(),
                            persona_id.to_owned(),
                        );
                        let conversation_id = incoming.conversation_id.clone();

                        tokio::spawn(async move {
                            let _permit = permit;

                            if let Err(error) = crate::core::memory::extract_and_store(
                                provider,
                                manager,
                                memory_key,
                                extraction_text,
                            )
                            .await
                            {
                                tracing::warn!(
                                    %error,
                                    %conversation_id,
                                    "Background memory extraction failed"
                                );
                            }
                        });
                    } else {
                        tracing::debug!(
                            conversation_id = %incoming.conversation_id,
                            "Memory extraction skipped by admission control"
                        );
                    }
                }
            }

            Ok::<String, anyhow::Error>(response.content)
        }
        .await;

        match result {
            Ok(reply_text) => Ok(Some(OutgoingMessage {
                platform: incoming.platform,
                account_id: incoming.account_id,
                conversation_id: incoming.conversation_id,
                recipient_id: incoming.sender_id,
                text: reply_text,
            })),

            Err(error) => {
                if let Err(status_error) =
                    self.store
                        .set_message_status(&key, &message_id, claim_token, "failed")
                {
                    tracing::error!("Failed to mark incoming event as failed: {status_error:#}");
                }

                Err(error)
            }
        }
    }

    pub fn provider_name(&self) -> &'static str {
        self.provider.provider_name()
    }

    pub async fn health_check(&self) -> anyhow::Result<()> {
        self.provider.health_check().await
    }
}
