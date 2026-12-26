use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::preview_cache;

pub const FRESH_SECS: u64 = 7 * 24 * 3600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Count {
    pub count: u64,
    pub at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub counts: HashMap<String, Count>,
}

impl Store {
    pub fn fresh_count(&self, id: &str, now: u64) -> Option<u64> {
        self.counts.get(id).and_then(|c| {
            if now.saturating_sub(c.at) <= FRESH_SECS {
                Some(c.count)
            } else {
                None
            }
        })
    }

    pub fn insert(&mut self, id: String, count: u64, now: u64) {
        self.counts.insert(id, Count { count, at: now });
    }
}

pub fn path(downloads: &Path) -> PathBuf {
    preview_cache::cache_dir(downloads).join("tag_counts.json")
}

pub fn load(downloads: &Path) -> Store {
    match std::fs::read_to_string(path(downloads)) {
        Ok(text) => serde_json::from_str::<Store>(&text).unwrap_or_default(),
        Err(_) => Store::default(),
    }
}

pub fn save(downloads: &Path, store: &Store) -> Result<(), String> {
    let path = path(downloads);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_rule() {
        let mut store = Store::default();
        store.insert("a".into(), 100, 1000);
        assert_eq!(store.fresh_count("a", 1000 + FRESH_SECS), Some(100));
        assert_eq!(store.fresh_count("a", 1000 + FRESH_SECS + 1), None);
        assert_eq!(store.fresh_count("b", 2000), None);
    }

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("jarwalls-tc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = Store::default();
        store.insert("185322".into(), 5, 100);
        save(&dir, &store).unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded.fresh_count("185322", 101), Some(5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_file_is_tolerated() {
        let dir = std::env::temp_dir().join(format!("jarwalls-tc2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(preview_cache::cache_dir(&dir)).unwrap();
        std::fs::write(path(&dir), "{ nope").unwrap();
        assert!(load(&dir).counts.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
