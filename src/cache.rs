use egui::{Color32, TextureHandle};
use std::collections::{HashMap, HashSet};

pub struct TextureCache {
    entries: HashMap<String, Entry>,
    budget: usize,
    clock: u64,
}

struct Entry {
    texture: TextureHandle,
    bytes: usize,
    last_used: u64,
    pinned: bool,
}

impl TextureCache {
    pub fn new(budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            budget,
            clock: 0,
        }
    }

    pub fn get(&mut self, id: &str) -> Option<TextureHandle> {
        self.clock += 1;
        let entry = self.entries.get_mut(id)?;
        entry.last_used = self.clock;
        Some(entry.texture.clone())
    }

    pub fn insert(&mut self, id: String, texture: TextureHandle, bytes: usize) {
        self.clock += 1;
        self.entries.insert(
            id,
            Entry {
                texture,
                bytes,
                last_used: self.clock,
                pinned: false,
            },
        );
        self.evict();
    }

    pub fn set_pinned(&mut self, ids: &HashSet<String>) {
        for (key, entry) in self.entries.iter_mut() {
            entry.pinned = ids.contains(key);
        }
    }

    pub fn used_bytes(&self) -> usize {
        self.entries.values().map(|e| e.bytes).sum()
    }

    fn evict(&mut self) {
        if self.used_bytes() <= self.budget {
            return;
        }
        let mut items: Vec<(u64, String)> = self
            .entries
            .iter()
            .filter(|(_, e)| !e.pinned)
            .map(|(k, e)| (e.last_used, k.clone()))
            .collect();
        items.sort_by_key(|(t, _)| *t);
        for (_, key) in items {
            if self.used_bytes() <= self.budget {
                break;
            }
            self.entries.remove(&key);
        }
    }
}

pub struct AccentCache {
    entries: HashMap<String, Color32>,
    cap: usize,
}

impl AccentCache {
    pub fn new(cap: usize) -> Self {
        Self {
            entries: HashMap::new(),
            cap,
        }
    }

    pub fn get(&self, id: &str) -> Option<Color32> {
        self.entries.get(id).copied()
    }

    pub fn insert(&mut self, id: String, color: Color32) {
        if self.entries.len() >= self.cap {
            self.entries.clear();
        }
        self.entries.insert(id, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{ColorImage, Context, TextureOptions};

    fn tiny_texture(ctx: &Context, name: &str, r: u8, g: u8, b: u8) -> TextureHandle {
        ctx.load_texture(
            name,
            ColorImage::new([1, 1], vec![Color32::from_rgb(r, g, b)]),
            TextureOptions::LINEAR,
        )
    }

    #[test]
    fn evicts_unpinned_over_budget() {
        let ctx = Context::default();
        let mut cache = TextureCache::new(10);
        for i in 0..4 {
            cache.insert(
                format!("t{i}"),
                tiny_texture(&ctx, &format!("t{i}"), 10, 10, 10),
                4,
            );
        }
        assert!(cache.used_bytes() <= 10);
        assert_eq!(cache.used_bytes(), 8);
    }

    #[test]
    fn pinned_entries_survive() {
        let ctx = Context::default();
        let mut cache = TextureCache::new(10);
        cache.insert("keep".to_string(), tiny_texture(&ctx, "keep", 1, 1, 1), 4);
        cache.set_pinned(&{
            let mut s = HashSet::new();
            s.insert("keep".to_string());
            s
        });
        for i in 0..8 {
            cache.insert(
                format!("t{i}"),
                tiny_texture(&ctx, &format!("t{i}"), 2, 2, 2),
                4,
            );
        }
        assert!(cache.get("keep").is_some());
    }

    #[test]
    fn lru_order_keeps_recent() {
        let ctx = Context::default();
        let mut cache = TextureCache::new(8);
        cache.insert("a".to_string(), tiny_texture(&ctx, "a", 1, 1, 1), 4);
        cache.insert("b".to_string(), tiny_texture(&ctx, "b", 2, 2, 2), 4);
        cache.get("a");
        cache.insert("c".to_string(), tiny_texture(&ctx, "c", 3, 3, 3), 4);
        assert!(cache.get("a").is_some());
        assert!(cache.get("b").is_none());
        assert!(cache.get("c").is_some());
    }

    #[test]
    fn accent_cache_caps_size() {
        let mut cache = AccentCache::new(2);
        cache.insert("a".to_string(), Color32::RED);
        cache.insert("b".to_string(), Color32::GREEN);
        assert_eq!(cache.entries.len(), 2);
        cache.insert("c".to_string(), Color32::BLUE);
        assert_eq!(cache.entries.len(), 1);
    }
}
