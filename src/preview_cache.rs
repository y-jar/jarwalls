use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

pub const DEFAULT_MAX_BYTES: u64 = 1 << 30;
pub const DEFAULT_MAX_FILES: u64 = 200;
const EVICT_RATIO: f64 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CacheMode {
    Size,
    Count,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub mode: CacheMode,
    pub max_bytes: u64,
    pub max_files: u64,
}

pub fn cache_dir(downloads: &Path) -> PathBuf {
    downloads.join("wallhavenCache")
}

pub fn find_cached(downloads: &Path, id: &str) -> Option<PathBuf> {
    let dir = cache_dir(downloads);
    let prefix = format!("{id}.");
    let entries = std::fs::read_dir(&dir).ok()?;
    entries.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(&prefix))
    })
}

pub fn store(downloads: &Path, id: &str, ext: &str, bytes: &[u8]) -> Result<(), String> {
    let ext = if ext.is_empty() { "img" } else { ext };
    let dir = cache_dir(downloads);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let final_path = dir.join(format!("{id}.{ext}"));
    if final_path.exists() {
        return Ok(());
    }
    let tmp = dir.join(format!(".{id}.{}.part", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &final_path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn usage(downloads: &Path) -> (u64, u64) {
    let dir = cache_dir(downloads);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut count = 0u64;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                bytes += meta.len();
                count += 1;
            }
        }
    }
    (bytes, count)
}

pub fn prune(downloads: &Path, mode: CacheMode, max_bytes: u64, max_files: u64) {
    let dir = cache_dir(downloads);
    let Ok(read) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut entries: Vec<(PathBuf, std::time::SystemTime, u64)> = Vec::new();
    for entry in read.flatten() {
        let path = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                entries.push((path, meta.modified().unwrap_or(UNIX_EPOCH), meta.len()));
            }
        }
    }
    entries.sort_by_key(|(_, t, _)| *t);

    let mut bytes: u64 = entries.iter().map(|(_, _, l)| *l).sum();
    let mut files = entries.len() as u64;
    let over = match mode {
        CacheMode::Size => bytes > max_bytes,
        CacheMode::Count => files > max_files,
    };
    if !over {
        return;
    }
    for (path, _, len) in entries {
        let still_over = match mode {
            CacheMode::Size => bytes > (max_bytes as f64 * EVICT_RATIO) as u64,
            CacheMode::Count => files > max_files,
        };
        if !still_over || files <= 1 {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            bytes = bytes.saturating_sub(len);
            files -= 1;
        }
    }
}

pub fn remove_entry(downloads: &Path, id: &str) {
    if let Some(path) = find_cached(downloads, id) {
        let _ = std::fs::remove_file(path);
    }
}

pub fn clear(downloads: &Path) -> Result<(), String> {
    let dir = cache_dir(downloads);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn fresh(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("jarwalls-cache-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn store_and_find() {
        let dir = fresh("store");
        store(&dir, "k8v7l7", "jpg", b"hello").unwrap();
        let found = find_cached(&dir, "k8v7l7").unwrap();
        assert_eq!(std::fs::read(&found).unwrap(), b"hello");
        assert!(find_cached(&dir, "missing").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn size_prune_removes_oldest() {
        let dir = fresh("size");
        let start = SystemTime::now() - Duration::from_secs(60);
        for (i, len) in [(1u32, 300u64), (2, 300), (3, 300)] {
            let p = cache_dir(&dir).join(format!("id{i}.jpg"));
            std::fs::create_dir_all(cache_dir(&dir)).unwrap();
            std::fs::write(&p, vec![0u8; len as usize]).unwrap();
            let times = filetime(start + Duration::from_secs(i as u64 * 10));
            set_mtime(&p, times);
        }
        prune(&dir, CacheMode::Size, 500, 1000);
        let (bytes, files) = usage(&dir);
        assert!(bytes <= 375);
        assert_eq!(files, 1);
        assert!(find_cached(&dir, "id3").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn count_prune_removes_oldest() {
        let dir = fresh("count");
        for i in 1..=4 {
            let p = cache_dir(&dir).join(format!("id{i}.jpg"));
            std::fs::create_dir_all(cache_dir(&dir)).unwrap();
            std::fs::write(&p, b"x").unwrap();
            let t = filetime(SystemTime::now() - Duration::from_secs(40 - i as u64 * 10));
            set_mtime(&p, t);
        }
        prune(&dir, CacheMode::Count, 1 << 30, 2);
        let (_, files) = usage(&dir);
        assert_eq!(files, 2);
        assert!(find_cached(&dir, "id4").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_empties() {
        let dir = fresh("clear");
        store(&dir, "a", "jpg", b"x").unwrap();
        clear(&dir).unwrap();
        let (bytes, files) = usage(&dir);
        assert_eq!((bytes, files), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn filetime(t: SystemTime) -> std::fs::FileTimes {
        std::fs::FileTimes::new().set_modified(t)
    }

    fn set_mtime(path: &Path, times: std::fs::FileTimes) {
        if let Ok(f) = std::fs::File::options().write(true).open(path) {
            let _ = f.set_times(times);
        }
    }
}
