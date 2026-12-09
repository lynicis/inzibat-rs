use std::sync::RwLock;

use super::model::*;

pub struct Store {
    entries: RwLock<Vec<RecordedEntry>>,
    capacity: usize,
    started_at: String,
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        let capacity = if capacity <= 0 {
            DEFAULT_STORE_CAPACITY
        } else {
            capacity
        };

        Self {
            entries: RwLock::new(Vec::with_capacity(capacity.min(1024))),
            capacity,
            started_at: chrono::Utc::now().to_rfc3339(),
        }
    }

    pub fn add(&self, entry: RecordedEntry) {
        let mut entries = self.entries.write().unwrap();
        if entries.len() >= self.capacity {
            entries.remove(0);
        }
        entries.push(entry);
    }

    pub fn list(&self) -> Vec<RecordedEntry> {
        self.entries.read().unwrap().clone()
    }

    pub fn session(&self) -> RecordedSession {
        let entries = self.list();
        RecordedSession {
            started_at: self.started_at.clone(),
            entry_count: entries.len(),
            entries,
        }
    }

    pub fn clear(&self) {
        let mut entries = self.entries.write().unwrap();
        entries.clear();
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.entries.read().unwrap().len()
    }
}
