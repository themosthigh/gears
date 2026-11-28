// DUMMY
//! In-memory UID lists of recent searches, so paging does not search again.
//! Nothing is written to disk.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Searches kept; the whole cache is dropped when it grows past this.
const MAX_ENTRIES: usize = 24;

#[derive(Default)]
pub struct UidCache {
    lists: Mutex<HashMap<String, Arc<Vec<u32>>>>,
}

/// Cache key of one listing: account, view, filter and search text.
pub fn key(email: &str, view: &str, filter: &str, text: &str) -> String {
    // NOTE: \u{1f} cannot occur in an address or view id and is stripped from the text.
    let text: String = text.trim().chars().filter(|c| *c != '\u{1f}').collect();
    format!("{email}\u{1f}{view}\u{1f}{filter}\u{1f}{text}")
}

impl UidCache {
    pub fn get(&self, key: &str) -> Option<Arc<Vec<u32>>> {
        self.lists.lock().expect("uid cache poisoned").get(key).cloned()
    }

    pub fn put(&self, key: String, uids: Arc<Vec<u32>>) {
        let mut lists = self.lists.lock().expect("uid cache poisoned");
        if lists.len() >= MAX_ENTRIES {
            lists.clear();
        }
        lists.insert(key, uids);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_tell_listings_apart() {
        let a = key("a@x.io", "inbox", "All", "");
        assert_ne!(a, key("a@x.io", "inbox", "Unread", ""));
        assert_ne!(a, key("a@x.io", "inbox", "All", "invoice"));
        assert_ne!(a, key("b@x.io", "inbox", "All", ""));
        assert_eq!(key("a@x.io", "inbox", "All", " q "), key("a@x.io", "inbox", "All", "q"));
    }

    #[test]
    fn stores_and_evicts() {
        let c = UidCache::default();
        c.put("k".into(), Arc::new(vec![3, 2, 1]));
        assert_eq!(c.get("k").as_deref(), Some(&vec![3, 2, 1]));
        assert!(c.get("other").is_none());

        for i in 0..MAX_ENTRIES {
            c.put(format!("k{i}"), Arc::default());
        }
        assert!(c.get("k").is_none());
    }
}
