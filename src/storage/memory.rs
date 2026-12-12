use anyhow::{Result, bail};

/// Identifies the owner and scope of a long-term memory.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MemoryKey {
    pub platform: String,
    pub account_id: String,
    pub conversation_id: String,
    pub persona_id: String,
}

impl MemoryKey {
    pub fn new(
        platform: impl Into<String>,
        account_id: impl Into<String>,
        conversation_id: impl Into<String>,
        persona_id: impl Into<String>,
    ) -> Self {
        Self {
            platform: platform.into(),
            account_id: account_id.into(),
            conversation_id: conversation_id.into(),
            persona_id: persona_id.into(),
        }
    }
}

/// A persisted long-term memory.
#[derive(Debug, Clone)]
pub struct StoredMemory {
    pub id: i64,
    pub category: String,
    pub content: String,
    pub importance: i32,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub expires_at_ms: Option<i64>,
}

pub trait MemoryStore: Send + Sync {
    /// Atomically insert or update an exact memory match within its scope.
    fn upsert_memory(
        &self,
        key: &MemoryKey,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<i64>;

    fn save_memory(
        &self,
        key: &MemoryKey,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<i64>;

    fn update_memory(
        &self,
        key: &MemoryKey,
        id: i64,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<bool>;

    fn delete_memory(&self, key: &MemoryKey, id: i64) -> Result<bool>;

    fn list_memories(&self, key: &MemoryKey, limit: usize) -> Result<Vec<StoredMemory>>;

    fn search_memories(
        &self,
        key: &MemoryKey,
        query: &str,
        limit: usize,
    ) -> Result<Vec<StoredMemory>>;
}

pub(crate) fn validate_memory(category: &str, content: &str, importance: i32) -> Result<()> {
    if category.trim().is_empty() {
        bail!("Memory category cannot be empty");
    }
    if content.trim().is_empty() {
        bail!("Memory content cannot be empty");
    }
    if !(0..=100).contains(&importance) {
        bail!("Memory importance must be between 0 and 100");
    }
    Ok(())
}
