use std::{sync::Arc, time::Duration};

use tokio::{
    sync::watch,
    time::{self, MissedTickBehavior},
};

use crate::{
    config::dispatcher::DispatcherConfig,
    core::message::OutgoingMessage,
    platforms::sender_registry::SenderRegistry,
    storage::{ConversationStore, SqliteStore},
};

pub struct OutboxDispatcher {
    store: Arc<SqliteStore>,
    senders: Arc<SenderRegistry>,
    config: DispatcherConfig,
}

impl OutboxDispatcher {
    pub fn new(
        store: Arc<SqliteStore>,
        senders: Arc<SenderRegistry>,
        config: DispatcherConfig,
    ) -> Self {
        Self {
            store,
            senders,
            config,
        }
    }

    pub async fn run(self, mut shutdown: watch::Receiver<bool>) {
        tracing::info!("Outbox Dispatcher started");

        loop {
            if *shutdown.borrow() {
                break;
            }

            let claimed = match self.store.claim_outbox() {
                Ok(claimed) => claimed,
                Err(error) => {
                    tracing::error!(%error, "Failed to claim Outbox job");

                    tokio::select! {
                        _ = time::sleep(self.config.poll_interval()) => {},
                        changed = shutdown.changed() => {
                            if changed.is_err() || *shutdown.borrow() {
                                break;
                            }
                        }
                    }

                    continue;
                }
            };

            let Some(claimed) = claimed else {
                tokio::select! {
                    _ = time::sleep(self.config.poll_interval()) => {},
                    changed = shutdown.changed() => {
                        if changed.is_err() || *shutdown.borrow() {
                            break;
                        }
                    }
                }

                continue;
            };

            self.deliver(claimed).await;
        }

        tracing::info!("Outbox Dispatcher stopped");
    }

    async fn deliver(&self, claimed: crate::storage::outbox::ClaimedOutboxMessage) {
        let job = claimed.message;
        let id = job.id;
        let claim_token = claimed.claim_token;

        let outgoing = OutgoingMessage {
            platform: job.platform.clone(),
            account_id: job.account_id,
            conversation_id: job.conversation_id,
            recipient_id: job.recipient_id,
            text: job.text,
        };

        tracing::debug!(
            outbox_id = id,
            attempt = job.attempts,
            "Delivering Outbox message"
        );

        let send_future = self.senders.send(&outgoing);
        tokio::pin!(send_future);

        let start = time::Instant::now() + self.config.heartbeat_interval();
        let mut heartbeat = time::interval_at(start, self.config.heartbeat_interval());
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                result = &mut send_future => {
                    match result {
                        Ok(()) => {
                            match self.store.mark_outbox_sent(id, claim_token) {
                                Ok(()) => {
                                    tracing::info!(
                                        outbox_id = id,
                                        "Outbox message delivered"
                                    );
                                }
                                Err(error) => {
                                    tracing::warn!(
                                        outbox_id = id,
                                        %error,
                                        "Delivery succeeded but Outbox confirmation failed"
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            tracing::warn!(
                                outbox_id = id,
                                error = ?error,
                                "Platform delivery failed"
                            );

                            if let Err(store_error) = self.store.mark_outbox_failed(
                                id,
                                claim_token,
                                "Platform delivery failed",
                            ) {
                                tracing::warn!(
                                    outbox_id = id,
                                    %store_error,
                                    "Failed to record Outbox delivery failure"
                                );
                            } else {
                                tracing::warn!(
                                    outbox_id = id,
                                    "Outbox retry policy applied"
                                );
                            }
                        }
                    }

                    return;
                }

                _ = heartbeat.tick() => {
                    if let Err(error) = self.store.renew_outbox_lease(id, claim_token) {
                        tracing::warn!(
                            outbox_id = id,
                            %error,
                            "Outbox lease renewal failed; abandoning delivery attempt"
                        );
                        return;
                    }
                }
            }
        }
    }
}
