use std::sync::Arc;

use anyhow::{Result, bail};

use crate::storage::{MemoryKey, MemoryStore, StoredMemory};

const DEDUP_SCAN_LIMIT: usize = 1000;
const DEFAULT_RECALL_LIMIT: usize = 10;
const DEFAULT_LIST_LIMIT: usize = 100;

/// High-level memory operations, independent of the storage backend.
pub struct MemoryManager {
    store: Arc<dyn MemoryStore>,
}

impl MemoryManager {
    pub fn new(store: Arc<dyn MemoryStore>) -> Self {
        Self { store }
    }

    /// Save a memory, updating an exact existing match instead of duplicating it.
    pub fn remember(
        &self,
        key: &MemoryKey,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<i64> {
        self.store
            .upsert_memory(key, category, content, importance, expires_at_ms)
    }

    pub fn update(
        &self,
        key: &MemoryKey,
        id: i64,
        category: &str,
        content: &str,
        importance: i32,
        expires_at_ms: Option<i64>,
    ) -> Result<bool> {
        self.store
            .update_memory(key, id, category, content, importance, expires_at_ms)
    }

    pub fn forget(&self, key: &MemoryKey, id: i64) -> Result<bool> {
        self.store.delete_memory(key, id)
    }

    pub fn recall(&self, key: &MemoryKey, query: &str, limit: usize) -> Result<Vec<StoredMemory>> {
        if query.trim().is_empty() {
            bail!("Memory search query cannot be empty");
        }

        self.store
            .search_memories(key, query, limit.min(DEDUP_SCAN_LIMIT))
    }

    pub fn list(&self, key: &MemoryKey, limit: usize) -> Result<Vec<StoredMemory>> {
        self.store.list_memories(key, limit.min(DEFAULT_LIST_LIMIT))
    }

    pub fn recall_default(&self, key: &MemoryKey, query: &str) -> Result<Vec<StoredMemory>> {
        self.recall(key, query, DEFAULT_RECALL_LIMIT)
    }
}
