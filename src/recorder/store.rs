use std::sync::RwLock;

use super::model::*;

pub struct Store {
    entries: RwLock<Vec<RecordedEntry>>,
    capacity: usize,
    started_at: String,
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        let capacity = if capacity == 0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(id: &str) -> RecordedEntry {
        RecordedEntry {
            id: id.into(),
            timestamp: "2024-01-01T00:00:00Z".into(),
            request: RecordedRequest {
                method: "GET".into(),
                path: "/test".into(),
                headers: None,
                body: None,
            },
            response: RecordedResponse {
                status_code: 200,
                headers: None,
                body: None,
            },
            duration_ms: 10,
        }
    }

    #[test]
    fn test_store_new() {
        let store = Store::new(100);
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_store_new_zero_capacity_uses_default() {
        let store = Store::new(0);
        assert_eq!(store.capacity, DEFAULT_STORE_CAPACITY);
    }

    #[test]
    fn test_store_add_and_list() {
        let store = Store::new(100);
        store.add(make_entry("1"));
        store.add(make_entry("2"));

        let entries = store.list();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, "1");
        assert_eq!(entries[1].id, "2");
    }

    #[test]
    fn test_store_capacity_eviction() {
        let store = Store::new(3);
        store.add(make_entry("1"));
        store.add(make_entry("2"));
        store.add(make_entry("3"));
        store.add(make_entry("4"));

        let entries = store.list();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].id, "2");
        assert_eq!(entries[2].id, "4");
    }

    #[test]
    fn test_store_session() {
        let store = Store::new(100);
        store.add(make_entry("1"));
        store.add(make_entry("2"));

        let session = store.session();
        assert_eq!(session.entry_count, 2);
        assert_eq!(session.entries.len(), 2);
        assert!(!session.started_at.is_empty());
    }

    #[test]
    fn test_store_clear() {
        let store = Store::new(100);
        store.add(make_entry("1"));
        store.add(make_entry("2"));
        store.clear();

        assert_eq!(store.len(), 0);
        assert!(store.list().is_empty());
    }

    #[test]
    fn test_store_len() {
        let store = Store::new(100);
        assert_eq!(store.len(), 0);
        store.add(make_entry("1"));
        assert_eq!(store.len(), 1);
        store.add(make_entry("2"));
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn test_store_session_empty() {
        let store = Store::new(100);
        let session = store.session();
        assert_eq!(session.entry_count, 0);
        assert!(session.entries.is_empty());
    }
}
