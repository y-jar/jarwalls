use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::preview_cache;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metadata {
    pub wallpaper_id: String,
    pub page_url: String,
    pub artist: String,
    pub tags: Vec<String>,
    pub uploaded: Option<String>,
    pub saved_at: u64,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub meta: Option<Metadata>,
}

#[derive(Debug, Serialize, Deserialize)]
struct IndexFile {
    version: u32,
    entries: BTreeMap<String, Metadata>,
}

pub fn index_path(downloads: &Path) -> PathBuf {
    preview_cache::cache_dir(downloads).join("index.json")
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_index(downloads: &Path) -> HashMap<String, Metadata> {
    let Ok(text) = std::fs::read_to_string(index_path(downloads)) else {
        return HashMap::new();
    };
    match serde_json::from_str::<IndexFile>(&text) {
        Ok(index) => index.entries.into_iter().collect(),
        Err(_) => HashMap::new(),
    }
}

pub fn save_index(downloads: &Path, entries: &HashMap<String, Metadata>) -> Result<(), String> {
    let path = index_path(downloads);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let index = IndexFile {
        version: 1,
        entries: entries
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    };
    let text = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn add_entry(downloads: &Path, filename: &str, meta: Metadata) -> Result<(), String> {
    let mut entries = load_index(downloads);
    entries.insert(filename.to_string(), meta);
    save_index(downloads, &entries)
}

pub fn remove_entry(downloads: &Path, filename: &str) -> Result<(), String> {
    let mut entries = load_index(downloads);
    if entries.remove(filename).is_some() {
        save_index(downloads, &entries)
    } else {
        Ok(())
    }
}

fn is_showcase_name(name: &str) -> bool {
    name.contains("-by-")
}

pub fn artist_from_filename(name: &str) -> Option<String> {
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    let mut artist = stem.split_once("-by-").map(|(_, a)| a)?;
    artist = artist.trim();
    if let Some(idx) = artist.rfind('_') {
        let tail = &artist[idx + 1..];
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
            artist = &artist[..idx];
        }
    }
    let artist = artist.trim();
    if artist.is_empty() {
        None
    } else {
        Some(artist.to_string())
    }
}

fn has_image_ext(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png")
}

pub fn scan(downloads: &Path) -> Vec<Entry> {
    let index = load_index(downloads);
    let mut entries: Vec<Entry> = Vec::new();
    let Ok(read) = std::fs::read_dir(downloads) else {
        return entries;
    };
    for item in read.flatten() {
        let path = item.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || !is_showcase_name(name) || !has_image_ext(name) {
            continue;
        }
        let Ok(meta_fs) = item.metadata() else {
            continue;
        };
        if !meta_fs.is_file() {
            continue;
        }
        let name = name.to_string();
        let meta = index.get(&name).cloned();
        entries.push(Entry { name, path, meta });
    }
    entries.sort_by(|a, b| {
        let ma = a
            .path
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        let mb = b
            .path
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        // Newest first; equal timestamps (coarse filesystem clocks, files
        // written in the same instant) fall back to the name so the order is
        // stable across runs and platforms.
        mb.cmp(&ma).then_with(|| a.name.cmp(&b.name))
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_downloads(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("jarwalls-showcase-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scan_filters_and_sorts() {
        let dir = temp_downloads("scan");
        let names = [
            "zzz-by-unknown.jpg",
            "aaa-by-artist.png",
            "noart.jpg",
            "hidden.txt",
        ];
        for name in names {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::fs::create_dir_all(dir.join("wallhavenCache")).unwrap();
        std::fs::write(dir.join("wallhavenCache").join("inside-by-x.jpg"), b"x").unwrap();

        let entries = scan(&dir);
        let got: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(got, vec!["aaa-by-artist.png", "zzz-by-unknown.jpg"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Files with identical modification times must still come out in a stable
    /// order (CI filesystems have coarse clocks, so ties are common).
    #[test]
    fn scan_orders_equal_timestamps_by_name() {
        let dir = temp_downloads("ties");
        let stamp = std::time::SystemTime::now();
        for name in [
            "zzz-by-unknown.jpg",
            "mmm-by-someone.jpg",
            "aaa-by-artist.png",
        ] {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(stamp).unwrap();
        }
        let entries = scan(&dir);
        let got: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            got,
            vec![
                "aaa-by-artist.png",
                "mmm-by-someone.jpg",
                "zzz-by-unknown.jpg"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn index_round_trip() {
        let dir = temp_downloads("index");
        let meta = Metadata {
            wallpaper_id: "k8v7l7".into(),
            page_url: "https://wallhaven.cc/w/k8v7l7".into(),
            artist: "ulup".into(),
            tags: vec!["anime".into()],
            uploaded: Some("2026-12-24T00:00:00+00:00".into()),
            saved_at: 100,
        };
        add_entry(&dir, "a-by-ulup.jpg", meta.clone()).unwrap();
        let loaded = load_index(&dir);
        assert_eq!(loaded.get("a-by-ulup.jpg").unwrap().artist, "ulup");
        remove_entry(&dir, "a-by-ulup.jpg").unwrap();
        assert!(load_index(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn artist_from_filename_variants() {
        assert_eq!(
            artist_from_filename("cyberpunk_x-by-ulup.jpg").as_deref(),
            Some("ulup")
        );
        assert_eq!(
            artist_from_filename("a-by-ulup_2.png").as_deref(),
            Some("ulup")
        );
        assert_eq!(
            artist_from_filename("a-by-rella_art.jpg").as_deref(),
            Some("rella_art")
        );
        assert_eq!(
            artist_from_filename("a-by-unknown.jpg").as_deref(),
            Some("unknown")
        );
        assert_eq!(artist_from_filename("a-by-2b_2.jpg").as_deref(), Some("2b"));
        assert_eq!(artist_from_filename("nobye.jpg"), None);
        assert_eq!(artist_from_filename("a-by-.jpg"), None);
        assert!(artist_from_filename("a-by-").is_none());
    }

    #[test]
    fn malformed_index_is_tolerated() {
        let dir = temp_downloads("bad");
        std::fs::create_dir_all(preview_cache::cache_dir(&dir)).unwrap();
        std::fs::write(index_path(&dir), "{ not json").unwrap();
        assert!(load_index(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
