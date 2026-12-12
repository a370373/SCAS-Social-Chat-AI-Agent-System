use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use super::{ConversationKey, StoredMessage, store::ConversationStore};

const LEASE_DURATION_MS: i64 = 60_000;
const MAX_ATTEMPTS: i64 = 5;

pub struct SqliteStore {
    connection: Mutex<Connection>,
}

impl SqliteStore {
    #[cfg(test)]
    pub(crate) fn insert_assistant_conflict_for_test(
        &self,
        key: &ConversationKey,
        message_id: &str,
    ) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        connection.execute(
            "
            INSERT INTO conversation_messages (
                platform, account_id, conversation_id,
                role, content, timestamp_ms, source_message_id
            )
            VALUES (?1, ?2, ?3, 'assistant', 'conflict', ?4, ?5)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                current_timestamp_ms(),
                message_id,
            ],
        )?;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn remove_assistant_conflict_for_test(
        &self,
        key: &ConversationKey,
        message_id: &str,
    ) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        connection.execute(
            "
            DELETE FROM conversation_messages
            WHERE platform = ?1
              AND account_id = ?2
              AND conversation_id = ?3
              AND source_message_id = ?4
              AND role = 'assistant'
              AND content = 'conflict'
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                message_id,
            ],
        )?;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn expire_lease_for_test(
        &self,
        key: &ConversationKey,
        message_id: &str,
    ) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let now = current_timestamp_ms();

        connection.execute(
            "
            UPDATE incoming_events
            SET lease_until_ms = ?1
            WHERE platform = ?2
              AND account_id = ?3
              AND message_id = ?4
            ",
            params![now - 1, key.platform, key.account_id, message_id],
        )?;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn set_outbox_next_attempt_for_test(
        &self,
        id: i64,
        timestamp_ms: i64,
    ) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let changed = connection.execute(
            "UPDATE outgoing_messages
             SET next_attempt_at_ms = ?1
             WHERE id = ?2 AND status = 'pending'",
            params![timestamp_ms, id],
        )?;

        if changed != 1 {
            bail!("Could not update pending Outbox test row: {id}");
        }

        Ok(())
    }

    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let connection = Connection::open(path).context("Failed to open SQLite database")?;

        let store = Self {
            connection: Mutex::new(connection),
        };

        store.initialize()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let connection =
            Connection::open_in_memory().context("Failed to open in-memory SQLite database")?;

        let store = Self {
            connection: Mutex::new(connection),
        };

        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        connection
            .execute_batch(
                "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;

            CREATE TABLE IF NOT EXISTS conversation_messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                platform TEXT NOT NULL,
                account_id TEXT NOT NULL,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                timestamp_ms INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_conversation_messages
            ON conversation_messages (
                platform, account_id, conversation_id, id
            );

            CREATE TABLE IF NOT EXISTS outgoing_messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                platform TEXT NOT NULL,
                account_id TEXT NOT NULL,
                conversation_id TEXT NOT NULL,
                recipient_id TEXT NOT NULL,
                text TEXT NOT NULL,
                source_message_id TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending'
                    CHECK(status IN ('pending', 'processing', 'sent', 'failed')),
                attempts INTEGER NOT NULL DEFAULT 0,
                next_attempt_at_ms INTEGER NOT NULL,
                lease_until_ms INTEGER,
                last_error TEXT,
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );

            CREATE UNIQUE INDEX IF NOT EXISTS idx_outbox_source_once
            ON outgoing_messages(platform, account_id, source_message_id);

            CREATE INDEX IF NOT EXISTS idx_outbox_pending
            ON outgoing_messages(status, next_attempt_at_ms, lease_until_ms);

            CREATE TABLE IF NOT EXISTS incoming_events (
                platform TEXT NOT NULL,
                account_id TEXT NOT NULL,
                message_id TEXT NOT NULL,
                conversation_id TEXT NOT NULL,
                status TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL,
                attempts INTEGER NOT NULL DEFAULT 1,
                lease_until_ms INTEGER,
                PRIMARY KEY (platform, account_id, message_id)
            );

            CREATE TABLE IF NOT EXISTS conversation_initializations (
                platform TEXT NOT NULL,
                account_id TEXT NOT NULL,
                conversation_id TEXT NOT NULL,
                initialized_at_ms INTEGER NOT NULL,
                opening_message_id TEXT,
                PRIMARY KEY (platform, account_id, conversation_id)
            );
            ",
            )
            .context("Failed to initialize SQLite schema")?;

        if !column_exists(&connection, "incoming_events", "attempts")? {
            connection.execute(
                "ALTER TABLE incoming_events
                 ADD COLUMN attempts INTEGER NOT NULL DEFAULT 1",
                [],
            )?;
        }

        if !column_exists(&connection, "incoming_events", "lease_until_ms")? {
            connection.execute(
                "ALTER TABLE incoming_events
                 ADD COLUMN lease_until_ms INTEGER",
                [],
            )?;
        }

        if !column_exists(&connection, "conversation_messages", "source_message_id")? {
            connection.execute(
                "
        UPDATE incoming_events
        SET lease_until_ms = updated_at_ms
        WHERE status = 'processing'
          AND lease_until_ms IS NULL
        ",
                [],
            )?;

            connection.execute(
                "ALTER TABLE conversation_messages
                 ADD COLUMN source_message_id TEXT",
                [],
            )?;
        }

        connection.execute(
            "
            UPDATE incoming_events
            SET lease_until_ms = updated_at_ms
            WHERE status = 'processing'
              AND lease_until_ms IS NULL
            ",
            [],
        )?;

        connection.execute_batch(
            "
            CREATE UNIQUE INDEX IF NOT EXISTS idx_event_message_once
            ON conversation_messages (
                platform, account_id, source_message_id, role
            )
            WHERE source_message_id IS NOT NULL;
            ",
        )?;

        connection.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS long_term_memories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                platform TEXT NOT NULL,
                account_id TEXT NOT NULL,
                conversation_id TEXT NOT NULL,
                persona_id TEXT NOT NULL,
                category TEXT NOT NULL,
                content TEXT NOT NULL,
                importance INTEGER NOT NULL CHECK(importance BETWEEN 0 AND 100),
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL,
                expires_at_ms INTEGER
            );

            CREATE INDEX IF NOT EXISTS idx_long_term_memories_scope
            ON long_term_memories (
                platform,
                account_id,
                conversation_id,
                persona_id,
                importance DESC,
                updated_at_ms DESC
            );

            CREATE INDEX IF NOT EXISTS idx_long_term_memories_expiry
            ON long_term_memories (expires_at_ms);
            ",
        )?;

        Ok(())
    }
}

impl ConversationStore for SqliteStore {
    fn renew_lease(&self, key: &ConversationKey, message_id: &str, claim_token: i64) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let now = current_timestamp_ms();
        let lease_until = now.saturating_add(LEASE_DURATION_MS);

        let changed = connection.execute(
            "
            UPDATE incoming_events
            SET updated_at_ms = ?1,
                lease_until_ms = ?2
            WHERE platform = ?3
              AND account_id = ?4
              AND message_id = ?5
              AND attempts = ?6
              AND status = 'processing'
              AND lease_until_ms > ?1
            ",
            params![
                now,
                lease_until,
                key.platform,
                key.account_id,
                message_id,
                claim_token,
            ],
        )?;

        if changed == 0 {
            bail!("Cannot renew lease: claim is expired or no longer valid");
        }

        Ok(())
    }

    fn claim_message(&self, key: &ConversationKey, message_id: &str) -> Result<Option<i64>> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let tx = connection.transaction()?;
        let now = current_timestamp_ms();
        let lease_until = now.saturating_add(LEASE_DURATION_MS);

        let inserted = tx.execute(
            "
            INSERT OR IGNORE INTO incoming_events (
                platform, account_id, message_id, conversation_id,
                status, created_at_ms, updated_at_ms,
                attempts, lease_until_ms
            )
            VALUES (?1, ?2, ?3, ?4, 'processing', ?5, ?5, 1, ?6)
            ",
            params![
                key.platform,
                key.account_id,
                message_id,
                key.conversation_id,
                now,
                lease_until,
            ],
        )?;

        if inserted == 1 {
            tx.commit()?;
            return Ok(Some(1));
        }

        tx.execute(
            "
            UPDATE incoming_events
            SET status = 'failed',
                updated_at_ms = ?1,
                lease_until_ms = NULL
            WHERE platform = ?2
              AND account_id = ?3
              AND message_id = ?4
              AND status = 'processing'
              AND lease_until_ms <= ?1
              AND attempts >= ?5
            ",
            params![now, key.platform, key.account_id, message_id, MAX_ATTEMPTS],
        )?;

        let reclaimed = tx.execute(
            "
            UPDATE incoming_events
            SET status = 'processing',
                attempts = attempts + 1,
                updated_at_ms = ?1,
                lease_until_ms = ?2
            WHERE platform = ?3
              AND account_id = ?4
              AND message_id = ?5
              AND status = 'processing'
              AND lease_until_ms <= ?1
              AND attempts < ?6
            ",
            params![
                now,
                lease_until,
                key.platform,
                key.account_id,
                message_id,
                MAX_ATTEMPTS,
            ],
        )?;

        let token = if reclaimed == 1 {
            Some(tx.query_row(
                "
                    SELECT attempts
                    FROM incoming_events
                    WHERE platform = ?1
                      AND account_id = ?2
                      AND message_id = ?3
                    ",
                params![key.platform, key.account_id, message_id],
                |row| row.get::<_, i64>(0),
            )?)
        } else {
            None
        };

        tx.commit()?;
        Ok(token)
    }

    fn set_message_status(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        status: &str,
    ) -> Result<()> {
        if !matches!(status, "processing" | "completed" | "failed") {
            bail!("Invalid incoming event status: {status}");
        }

        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let now = current_timestamp_ms();
        let lease_until = now.saturating_add(LEASE_DURATION_MS);

        let changed = connection.execute(
            "
            UPDATE incoming_events
            SET status = ?1,
                updated_at_ms = ?2,
                lease_until_ms = CASE
                    WHEN ?1 = 'processing' THEN ?3
                    ELSE NULL
                END
            WHERE platform = ?4
              AND account_id = ?5
              AND message_id = ?6
              AND attempts = ?7
              AND status = 'processing'
              AND lease_until_ms > ?8
            ",
            params![
                status,
                now,
                lease_until,
                key.platform,
                key.account_id,
                message_id,
                claim_token,
                now,
            ],
        )?;

        if changed == 0 {
            bail!("Event claim is no longer valid: {message_id}");
        }

        Ok(())
    }

    fn append_user_message_once(
        &self,
        key: &ConversationKey,
        message_id: &str,
        message: &StoredMessage,
    ) -> Result<bool> {
        if message.role != "user" {
            bail!("append_user_message_once only accepts user messages");
        }

        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let changed = connection.execute(
            "
            INSERT OR IGNORE INTO conversation_messages (
                platform, account_id, conversation_id,
                role, content, timestamp_ms, source_message_id
            )
            VALUES (?1, ?2, ?3, 'user', ?4, ?5, ?6)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                message.content,
                message.timestamp_ms,
                message_id,
            ],
        )?;

        Ok(changed == 1)
    }

    fn complete_message(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        assistant_message: &StoredMessage,
    ) -> Result<()> {
        if assistant_message.role != "assistant" {
            bail!("complete_message only accepts assistant messages");
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let tx = connection.transaction()?;
        let now = current_timestamp_ms();

        let changed = tx.execute(
            "
            UPDATE incoming_events
            SET status = 'completed',
                updated_at_ms = ?1,
                lease_until_ms = NULL
            WHERE platform = ?2
              AND account_id = ?3
              AND message_id = ?4
              AND attempts = ?5
              AND status = 'processing'
              AND lease_until_ms > ?6
            ",
            params![
                now,
                key.platform,
                key.account_id,
                message_id,
                claim_token,
                now,
            ],
        )?;

        if changed != 1 {
            bail!("Cannot complete event: claim is no longer valid");
        }

        let inserted = tx.execute(
            "
            INSERT INTO conversation_messages (
                platform, account_id, conversation_id,
                role, content, timestamp_ms, source_message_id
            )
            VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                assistant_message.content,
                assistant_message.timestamp_ms,
                message_id,
            ],
        )?;

        if inserted != 1 {
            bail!("Cannot complete event: assistant message was not inserted");
        }

        tx.commit()?;
        Ok(())
    }

    fn complete_message_with_outbox(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        assistant_message: &StoredMessage,
        outbox_message: &super::NewOutboxMessage,
    ) -> Result<()> {
        if assistant_message.role != "assistant" {
            bail!("complete_message_with_outbox only accepts assistant messages");
        }

        if outbox_message.platform != key.platform
            || outbox_message.account_id != key.account_id
            || outbox_message.conversation_id != key.conversation_id
            || outbox_message.source_message_id != message_id
        {
            bail!("Outbox message does not match the incoming conversation event");
        }

        if outbox_message.recipient_id.trim().is_empty() {
            bail!("Outbox recipient_id cannot be empty");
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;
        let tx = connection.transaction()?;
        let now = current_timestamp_ms();

        // Verify the incoming worker still owns a valid lease.
        let valid: i64 = tx.query_row(
            "
            SELECT COUNT(*) FROM incoming_events
            WHERE platform = ?1
              AND account_id = ?2
              AND message_id = ?3
              AND attempts = ?4
              AND status = 'processing'
              AND lease_until_ms > ?5
            ",
            params![key.platform, key.account_id, message_id, claim_token, now],
            |row| row.get(0),
        )?;

        if valid != 1 {
            bail!("Cannot complete event: incoming claim is no longer valid");
        }

        tx.execute(
            "
            INSERT INTO conversation_messages (
                platform, account_id, conversation_id,
                role, content, timestamp_ms, source_message_id
            )
            VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                assistant_message.content,
                assistant_message.timestamp_ms,
                message_id,
            ],
        )
        .context("Failed to insert assistant conversation message")?;

        tx.execute(
            "
            INSERT INTO outgoing_messages (
                platform, account_id, conversation_id,
                recipient_id, text, source_message_id,
                status, attempts, next_attempt_at_ms,
                lease_until_ms, last_error, created_at_ms, updated_at_ms
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', 0, ?7, NULL, NULL, ?7, ?7)
            ",
            params![
                outbox_message.platform,
                outbox_message.account_id,
                outbox_message.conversation_id,
                outbox_message.recipient_id,
                outbox_message.text,
                outbox_message.source_message_id,
                now,
            ],
        )
        .context("Failed to insert Outbox message")?;

        let changed = tx.execute(
            "
            UPDATE incoming_events
            SET status = 'completed',
                updated_at_ms = ?1,
                lease_until_ms = NULL
            WHERE platform = ?2
              AND account_id = ?3
              AND message_id = ?4
              AND attempts = ?5
              AND status = 'processing'
              AND lease_until_ms > ?1
            ",
            params![now, key.platform, key.account_id, message_id, claim_token],
        )?;

        if changed != 1 {
            bail!("Incoming event changed before transaction completion");
        }

        tx.commit()?;
        Ok(())
    }

    fn complete_message_with_opening_and_outbox(
        &self,
        key: &ConversationKey,
        message_id: &str,
        claim_token: i64,
        assistant_message: &StoredMessage,
        opening_message: Option<&super::NewOutboxMessage>,
        reply_outbox: &super::NewOutboxMessage,
    ) -> Result<()> {
        if assistant_message.role != "assistant" {
            bail!("Opening completion only accepts assistant messages");
        }

        if reply_outbox.platform != key.platform
            || reply_outbox.account_id != key.account_id
            || reply_outbox.conversation_id != key.conversation_id
            || reply_outbox.source_message_id != message_id
            || reply_outbox.recipient_id.trim().is_empty()
        {
            bail!("Reply Outbox message does not match the incoming event");
        }

        if let Some(opening) = opening_message {
            if opening.platform != key.platform
                || opening.account_id != key.account_id
                || opening.conversation_id != key.conversation_id
                || opening.recipient_id.trim().is_empty()
                || opening.text.trim().is_empty()
            {
                bail!("Opening Outbox message does not match the conversation");
            }
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let tx = connection.transaction()?;
        let now = current_timestamp_ms();

        let valid: i64 = tx.query_row(
            "
            SELECT COUNT(*) FROM incoming_events
            WHERE platform = ?1
              AND account_id = ?2
              AND message_id = ?3
              AND attempts = ?4
              AND status = 'processing'
              AND lease_until_ms > ?5
            ",
            params![key.platform, key.account_id, message_id, claim_token, now],
            |row| row.get(0),
        )?;

        if valid != 1 {
            bail!("Cannot complete event: incoming claim is no longer valid");
        }

        // Only one transaction can initialize this conversation.
        let initialized = tx.execute(
            "
            INSERT OR IGNORE INTO conversation_initializations (
                platform, account_id, conversation_id,
                initialized_at_ms, opening_message_id
            )
            VALUES (?1, ?2, ?3, ?4, ?5)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                now,
                opening_message.map(|_| format!("__opening__:{}", key.conversation_id)),
            ],
        )?;

        // The first successful initializer may enqueue the opening message.
        if initialized == 1 {
            if let Some(opening) = opening_message {
                let opening_id = format!("__opening__:{}", key.conversation_id);

                tx.execute(
                    "
                    INSERT INTO conversation_messages (
                        platform, account_id, conversation_id,
                        role, content, timestamp_ms, source_message_id
                    )
                    VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6)
                    ",
                    params![
                        key.platform,
                        key.account_id,
                        key.conversation_id,
                        opening.text,
                        now,
                        opening_id,
                    ],
                )
                .context("Failed to insert opening conversation message")?;

                tx.execute(
                    "
                    INSERT INTO outgoing_messages (
                        platform, account_id, conversation_id,
                        recipient_id, text, source_message_id,
                        status, attempts, next_attempt_at_ms,
                        lease_until_ms, last_error, created_at_ms, updated_at_ms
                    )
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', 0, ?7, NULL, NULL, ?7, ?7)
                    ",
                    params![
                        opening.platform,
                        opening.account_id,
                        opening.conversation_id,
                        opening.recipient_id,
                        opening.text,
                        opening_id,
                        now,
                    ],
                )
                .context("Failed to enqueue opening Outbox message")?;
            }
        }

        tx.execute(
            "
            INSERT INTO conversation_messages (
                platform, account_id, conversation_id,
                role, content, timestamp_ms, source_message_id
            )
            VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                assistant_message.content,
                assistant_message.timestamp_ms,
                message_id,
            ],
        )
        .context("Failed to insert assistant conversation message")?;

        tx.execute(
            "
            INSERT INTO outgoing_messages (
                platform, account_id, conversation_id,
                recipient_id, text, source_message_id,
                status, attempts, next_attempt_at_ms,
                lease_until_ms, last_error, created_at_ms, updated_at_ms
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', 0, ?7, NULL, NULL, ?7, ?7)
            ",
            params![
                reply_outbox.platform,
                reply_outbox.account_id,
                reply_outbox.conversation_id,
                reply_outbox.recipient_id,
                reply_outbox.text,
                reply_outbox.source_message_id,
                now,
            ],
        )
        .context("Failed to enqueue assistant reply Outbox message")?;

        let changed = tx.execute(
            "
            UPDATE incoming_events
            SET status = 'completed',
                updated_at_ms = ?1,
                lease_until_ms = NULL
            WHERE platform = ?2
              AND account_id = ?3
              AND message_id = ?4
              AND attempts = ?5
              AND status = 'processing'
              AND lease_until_ms > ?1
            ",
            params![now, key.platform, key.account_id, message_id, claim_token],
        )?;

        if changed != 1 {
            bail!("Incoming event changed before transaction completion");
        }

        tx.commit()?;
        Ok(())
    }

    fn claim_outbox(&self) -> Result<Option<super::ClaimedOutboxMessage>> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;
        let tx = connection.transaction()?;
        let now = current_timestamp_ms();

        // Expired jobs that have exhausted their retry budget become terminal.
        tx.execute(
            "
            UPDATE outgoing_messages
            SET status = 'failed',
                lease_until_ms = NULL,
                updated_at_ms = ?1,
                last_error = COALESCE(last_error, 'Maximum delivery attempts reached')
            WHERE attempts >= ?2
              AND (
                    (status = 'pending' AND next_attempt_at_ms <= ?1)
                 OR (status = 'processing' AND lease_until_ms <= ?1)
              )
            ",
            params![now, MAX_ATTEMPTS],
        )?;

        let candidate: Option<i64> = tx
            .query_row(
                "
            SELECT id
            FROM outgoing_messages
            WHERE attempts < ?1
              AND (
                    (status = 'pending' AND next_attempt_at_ms <= ?2)
                 OR (status = 'processing' AND lease_until_ms <= ?2)
              )
            ORDER BY next_attempt_at_ms ASC, id ASC
            LIMIT 1
            ",
                params![MAX_ATTEMPTS, now],
                |row| row.get(0),
            )
            .optional()?;

        let Some(id) = candidate else {
            tx.commit()?;
            return Ok(None);
        };

        let lease_until = now.saturating_add(LEASE_DURATION_MS);

        let changed = tx.execute(
            "
            UPDATE outgoing_messages
            SET status = 'processing',
                attempts = attempts + 1,
                lease_until_ms = ?1,
                updated_at_ms = ?2
            WHERE id = ?3
              AND attempts < ?4
              AND (
                    (status = 'pending' AND next_attempt_at_ms <= ?2)
                 OR (status = 'processing' AND lease_until_ms <= ?2)
              )
            ",
            params![lease_until, now, id, MAX_ATTEMPTS],
        )?;

        if changed != 1 {
            bail!("Outbox job was claimed concurrently");
        }

        let message = tx.query_row(
            "
            SELECT id, platform, account_id, conversation_id,
                   recipient_id, text, source_message_id,
                   attempts, created_at_ms
            FROM outgoing_messages
            WHERE id = ?1 AND status = 'processing'
            ",
            params![id],
            |row| {
                Ok(super::OutboxMessage {
                    id: row.get(0)?,
                    platform: row.get(1)?,
                    account_id: row.get(2)?,
                    conversation_id: row.get(3)?,
                    recipient_id: row.get(4)?,
                    text: row.get(5)?,
                    source_message_id: row.get(6)?,
                    attempts: row.get(7)?,
                    created_at_ms: row.get(8)?,
                })
            },
        )?;

        let claim_token = message.attempts;
        tx.commit()?;

        Ok(Some(super::ClaimedOutboxMessage {
            message,
            claim_token,
        }))
    }

    fn renew_outbox_lease(&self, id: i64, claim_token: i64) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;
        let now = current_timestamp_ms();
        let lease_until = now.saturating_add(LEASE_DURATION_MS);

        let changed = connection.execute(
            "
            UPDATE outgoing_messages
            SET lease_until_ms = ?1, updated_at_ms = ?2
            WHERE id = ?3
              AND attempts = ?4
              AND status = 'processing'
              AND lease_until_ms > ?2
            ",
            params![lease_until, now, id, claim_token],
        )?;

        if changed != 1 {
            bail!("Cannot renew Outbox lease: claim is expired or no longer valid");
        }
        Ok(())
    }

    fn mark_outbox_sent(&self, id: i64, claim_token: i64) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;
        let now = current_timestamp_ms();

        let changed = connection.execute(
            "
            UPDATE outgoing_messages
            SET status = 'sent',
                lease_until_ms = NULL,
                last_error = NULL,
                updated_at_ms = ?1
            WHERE id = ?2
              AND attempts = ?3
              AND status = 'processing'
              AND lease_until_ms > ?1
            ",
            params![now, id, claim_token],
        )?;

        if changed != 1 {
            bail!("Cannot mark Outbox message sent: claim is expired or no longer valid");
        }
        Ok(())
    }

    fn mark_outbox_failed(&self, id: i64, claim_token: i64, error: &str) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;
        let now = current_timestamp_ms();

        // Delay: 2, 4, 8, 16 seconds; capped at 5 minutes.
        let exponent = claim_token.clamp(1, 8) as u32;
        let delay_seconds = (1_i64 << exponent).min(300);
        let next_attempt = now.saturating_add(delay_seconds * 1_000);

        let (status, next_attempt_at, lease_until): (&str, i64, Option<i64>) =
            if claim_token >= MAX_ATTEMPTS {
                ("failed", now, None)
            } else {
                ("pending", next_attempt, None)
            };

        let changed = connection.execute(
            "
            UPDATE outgoing_messages
            SET status = ?1,
                next_attempt_at_ms = ?2,
                lease_until_ms = ?3,
                last_error = ?4,
                updated_at_ms = ?5
            WHERE id = ?6
              AND attempts = ?7
              AND status = 'processing'
              AND lease_until_ms > ?5
            ",
            params![
                status,
                next_attempt_at,
                lease_until,
                error,
                now,
                id,
                claim_token,
            ],
        )?;

        if changed != 1 {
            bail!("Cannot mark Outbox message failed: claim is expired or no longer valid");
        }
        Ok(())
    }

    fn append_message(&self, key: &ConversationKey, message: &StoredMessage) -> Result<()> {
        if !matches!(message.role.as_str(), "user" | "assistant") {
            bail!("Invalid conversation message role: {}", message.role);
        }

        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        connection.execute(
            "
            INSERT INTO conversation_messages (
                platform, account_id, conversation_id,
                role, content, timestamp_ms
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                message.role,
                message.content,
                message.timestamp_ms,
            ],
        )?;

        Ok(())
    }

    fn load_recent(&self, key: &ConversationKey, limit: usize) -> Result<Vec<StoredMessage>> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let mut statement = connection.prepare(
            "
            SELECT role, content, timestamp_ms
            FROM conversation_messages
            WHERE platform = ?1
              AND account_id = ?2
              AND conversation_id = ?3
            ORDER BY id DESC
            LIMIT ?4
            ",
        )?;

        let rows = statement.query_map(
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                limit as i64,
            ],
            |row| {
                Ok(StoredMessage {
                    role: row.get(0)?,
                    content: row.get(1)?,
                    timestamp_ms: row.get(2)?,
                })
            },
        )?;

        let mut messages = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        messages.reverse();
        Ok(messages)
    }
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = statement.query_map([], |row| row.get::<_, String>(1))?;

    for name in rows {
        if name? == column {
            return Ok(true);
        }
    }

    Ok(false)
}

fn current_timestamp_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

impl super::MemoryStore for SqliteStore {
    fn upsert_memory(
        &self,
        key: &super::MemoryKey,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<i64> {
        super::memory::validate_memory(category, content, importance)?;

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        // Reserve the write transaction before checking for an existing row.
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let existing_id = transaction
            .query_row(
                "
                SELECT id
                FROM long_term_memories
                WHERE platform = ?1
                  AND account_id = ?2
                  AND conversation_id = ?3
                  AND persona_id = ?4
                  AND category = ?5
                  AND content = ?6
                ORDER BY id
                LIMIT 1
                ",
                params![
                    key.platform,
                    key.account_id,
                    key.conversation_id,
                    key.persona_id,
                    category,
                    content,
                ],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;

        let now = current_timestamp_ms();

        let id = if let Some(id) = existing_id {
            transaction.execute(
                "
                UPDATE long_term_memories
                SET importance = ?1,
                    updated_at_ms = ?2,
                    expires_at_ms = ?3
                WHERE id = ?4
                  AND platform = ?5
                  AND account_id = ?6
                  AND conversation_id = ?7
                  AND persona_id = ?8
                ",
                params![
                    importance,
                    now,
                    expires_at_ms,
                    id,
                    key.platform,
                    key.account_id,
                    key.conversation_id,
                    key.persona_id,
                ],
            )?;
            id
        } else {
            transaction.execute(
                "
                INSERT INTO long_term_memories (
                    platform, account_id, conversation_id, persona_id,
                    category, content, importance,
                    created_at_ms, updated_at_ms, expires_at_ms
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)
                ",
                params![
                    key.platform,
                    key.account_id,
                    key.conversation_id,
                    key.persona_id,
                    category,
                    content,
                    importance,
                    now,
                    expires_at_ms,
                ],
            )?;
            transaction.last_insert_rowid()
        };

        transaction.commit()?;
        Ok(id)
    }

    fn save_memory(
        &self,
        key: &super::MemoryKey,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<i64> {
        super::memory::validate_memory(category, content, importance)?;

        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let now = current_timestamp_ms();

        connection.execute(
            "
            INSERT INTO long_term_memories (
                platform, account_id, conversation_id, persona_id,
                category, content, importance,
                created_at_ms, updated_at_ms, expires_at_ms
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)
            ",
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                key.persona_id,
                category,
                content,
                importance,
                now,
                expires_at_ms,
            ],
        )?;

        Ok(connection.last_insert_rowid())
    }

    fn update_memory(
        &self,
        key: &super::MemoryKey,
        id: i64,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<bool> {
        super::memory::validate_memory(category, content, importance)?;

        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let changed = connection.execute(
            "
            UPDATE long_term_memories
            SET category = ?1,
                content = ?2,
                importance = ?3,
                updated_at_ms = ?4,
                expires_at_ms = ?5
            WHERE id = ?6
              AND platform = ?7
              AND account_id = ?8
              AND conversation_id = ?9
              AND persona_id = ?10
            ",
            params![
                category,
                content,
                importance,
                current_timestamp_ms(),
                expires_at_ms,
                id,
                key.platform,
                key.account_id,
                key.conversation_id,
                key.persona_id,
            ],
        )?;

        Ok(changed > 0)
    }

    fn delete_memory(&self, key: &super::MemoryKey, id: i64) -> Result<bool> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let changed = connection.execute(
            "
            DELETE FROM long_term_memories
            WHERE id = ?1
              AND platform = ?2
              AND account_id = ?3
              AND conversation_id = ?4
              AND persona_id = ?5
            ",
            params![
                id,
                key.platform,
                key.account_id,
                key.conversation_id,
                key.persona_id,
            ],
        )?;

        Ok(changed > 0)
    }

    fn list_memories(
        &self,
        key: &super::MemoryKey,
        limit: usize,
    ) -> Result<Vec<super::StoredMemory>> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let mut statement = connection.prepare(
            "
            SELECT id, category, content, importance,
                   created_at_ms, updated_at_ms, expires_at_ms
            FROM long_term_memories
            WHERE platform = ?1
              AND account_id = ?2
              AND conversation_id = ?3
              AND persona_id = ?4
              AND (expires_at_ms IS NULL OR expires_at_ms > ?5)
            ORDER BY importance DESC, updated_at_ms DESC
            LIMIT ?6
            ",
        )?;

        let rows = statement.query_map(
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                key.persona_id,
                current_timestamp_ms(),
                limit.min(i64::MAX as usize) as i64,
            ],
            |row| {
                Ok(super::StoredMemory {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    content: row.get(2)?,
                    importance: row.get(3)?,
                    created_at_ms: row.get(4)?,
                    updated_at_ms: row.get(5)?,
                    expires_at_ms: row.get(6)?,
                })
            },
        )?;

        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Into::into)
    }

    fn search_memories(
        &self,
        key: &super::MemoryKey,
        query: &str,
        limit: usize,
    ) -> Result<Vec<super::StoredMemory>> {
        if query.trim().is_empty() {
            return self.list_memories(key, limit);
        }

        let connection = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite lock poisoned"))?;

        let mut statement = connection.prepare(
            "
            SELECT id, category, content, importance,
                   created_at_ms, updated_at_ms, expires_at_ms
            FROM long_term_memories
            WHERE platform = ?1
              AND account_id = ?2
              AND conversation_id = ?3
              AND persona_id = ?4
              AND (expires_at_ms IS NULL OR expires_at_ms > ?5)
              AND instr(lower(category || ' ' || content), lower(?6)) > 0
            ORDER BY importance DESC, updated_at_ms DESC
            LIMIT ?7
            ",
        )?;

        let rows = statement.query_map(
            params![
                key.platform,
                key.account_id,
                key.conversation_id,
                key.persona_id,
                current_timestamp_ms(),
                query,
                limit.min(i64::MAX as usize) as i64,
            ],
            |row| {
                Ok(super::StoredMemory {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    content: row.get(2)?,
                    importance: row.get(3)?,
                    created_at_ms: row.get(4)?,
                    updated_at_ms: row.get(5)?,
                    expires_at_ms: row.get(6)?,
                })
            },
        )?;

        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Into::into)
    }
}
