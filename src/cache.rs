//! Per-message translation cache on top of the plugin's private KV store,
//! with a small cap and oldest-first eviction (pure over a [`Store`]).

use serde::{Deserialize, Serialize};

/// Entries kept (each is at most ~32 KiB; the host allows 1 MiB / 1024 keys).
pub const CAP: usize = 64;
/// Longest translation stored, in characters.
pub const MAX_TEXT_CHARS: usize = 8000;
const INDEX_KEY: &str = "idx";

/// Where the cache lives: the host's KV in the plugin, a map in tests.
pub trait Store {
    fn get(&mut self, key: &str) -> Option<Vec<u8>>;
    fn set(&mut self, key: &str, value: &[u8]);
    fn delete(&mut self, key: &str);
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub text: String,
    pub src: Option<String>,
    pub target: String,
    /// [`fnv1a`] of the source text, so an edited message is translated again.
    pub hash: u64,
}

/// FNV-1a 64-bit.
pub fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn key(id: u64) -> String {
    format!("m{id}")
}

pub struct Cache<S: Store> {
    store: S,
    cap: usize,
}

impl<S: Store> Cache<S> {
    pub fn new(store: S) -> Self {
        Self::with_cap(store, CAP)
    }

    pub fn with_cap(store: S, cap: usize) -> Self {
        Self {
            store,
            cap: cap.max(1),
        }
    }

    fn index(&mut self) -> Vec<u64> {
        self.store
            .get(INDEX_KEY)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn save_index(&mut self, ids: &[u64]) {
        if let Ok(b) = serde_json::to_vec(ids) {
            self.store.set(INDEX_KEY, &b);
        }
    }

    /// The entry for message `id`, if its source text still hashes to `hash`.
    pub fn get(&mut self, id: u64, hash: u64) -> Option<Entry> {
        let e: Entry = serde_json::from_slice(&self.store.get(&key(id))?).ok()?;
        (e.hash == hash).then_some(e)
    }

    /// Stores an entry (replacing the message's old one) and evicts the
    /// oldest ones beyond the cap. Returns the evicted message ids.
    pub fn put(&mut self, id: u64, mut entry: Entry) -> Vec<u64> {
        entry.text = entry.text.chars().take(MAX_TEXT_CHARS).collect();
        let Ok(bytes) = serde_json::to_vec(&entry) else {
            return Vec::new();
        };
        let mut ids = self.index();
        ids.retain(|&i| i != id);
        ids.push(id);
        let over = ids.len().saturating_sub(self.cap);
        let evicted: Vec<u64> = ids.drain(..over).collect();
        for e in &evicted {
            self.store.delete(&key(*e));
        }
        self.store.set(&key(id), &bytes);
        self.save_index(&ids);
        evicted
    }

    #[cfg(test)]
    fn ids(&mut self) -> Vec<u64> {
        self.index()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Mem(HashMap<String, Vec<u8>>);

    impl Store for Mem {
        fn get(&mut self, k: &str) -> Option<Vec<u8>> {
            self.0.get(k).cloned()
        }
        fn set(&mut self, k: &str, v: &[u8]) {
            self.0.insert(k.into(), v.to_vec());
        }
        fn delete(&mut self, k: &str) {
            self.0.remove(k);
        }
    }

    fn entry(t: &str, h: u64) -> Entry {
        Entry {
            text: t.into(),
            src: Some("en".into()),
            target: "es".into(),
            hash: h,
        }
    }

    #[test]
    fn roundtrip_and_hash_invalidation() {
        let mut c = Cache::new(Mem::default());
        assert_eq!(c.get(1, 7), None);
        assert!(c.put(1, entry("hola", 7)).is_empty());
        assert_eq!(c.get(1, 7), Some(entry("hola", 7)));
        assert_eq!(c.get(1, 8), None, "edited message");
    }

    #[test]
    fn evicts_oldest_beyond_cap() {
        let mut c = Cache::with_cap(Mem::default(), 3);
        for id in 1..=3 {
            assert!(c.put(id, entry("x", id)).is_empty());
        }
        assert_eq!(c.put(4, entry("x", 4)), vec![1]);
        assert_eq!(c.get(1, 1), None);
        assert_eq!(c.get(2, 2).map(|e| e.hash), Some(2));
        assert_eq!(c.ids(), vec![2, 3, 4]);
        assert!(
            !c.store.0.contains_key("m1"),
            "evicted entry is deleted from KV"
        );
        assert_eq!(c.store.0.len(), 4, "three entries plus the index");
    }

    #[test]
    fn rewriting_a_message_refreshes_its_position() {
        let mut c = Cache::with_cap(Mem::default(), 3);
        for id in 1..=3 {
            c.put(id, entry("x", id));
        }
        assert!(c.put(1, entry("y", 1)).is_empty());
        assert_eq!(c.put(4, entry("x", 4)), vec![2]);
        assert_eq!(c.ids(), vec![3, 1, 4]);
        assert_eq!(c.get(1, 1).unwrap().text, "y");
    }

    #[test]
    fn corrupt_index_or_entry_is_ignored() {
        let mut m = Mem::default();
        m.set("idx", b"not json");
        m.set("m9", b"\xff");
        let mut c = Cache::new(m);
        assert_eq!(c.get(9, 0), None);
        assert!(c.put(1, entry("a", 1)).is_empty());
        assert_eq!(c.ids(), vec![1]);
    }

    #[test]
    fn stored_text_is_capped() {
        let mut c = Cache::new(Mem::default());
        c.put(1, entry(&"é".repeat(MAX_TEXT_CHARS + 5), 1));
        assert_eq!(c.get(1, 1).unwrap().text.chars().count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn fnv_differs_on_edit() {
        assert_ne!(fnv1a("hello"), fnv1a("hello!"));
        assert_eq!(fnv1a(""), 0xcbf2_9ce4_8422_2325);
    }
}
