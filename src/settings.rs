use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::preview_cache::{CacheMode, DEFAULT_MAX_BYTES, DEFAULT_MAX_FILES};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub download_dir: PathBuf,
    pub cache_mode: CacheMode,
    pub cache_max_bytes: u64,
    pub cache_max_files: u64,
}

#[derive(Serialize, Deserialize)]
struct SettingsFile {
    #[serde(default = "default_download_dir")]
    download_dir: PathBuf,
    #[serde(default = "default_mode")]
    cache_mode: CacheMode,
    #[serde(default = "default_max_bytes")]
    cache_max_bytes: u64,
    #[serde(default = "default_max_files")]
    cache_max_files: u64,
}

fn default_download_dir() -> PathBuf {
    Settings::default_download_dir()
}

fn default_mode() -> CacheMode {
    CacheMode::Size
}

fn default_max_bytes() -> u64 {
    DEFAULT_MAX_BYTES
}

fn default_max_files() -> u64 {
    DEFAULT_MAX_FILES
}

impl Settings {
    pub fn config_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "jarwalls")
            .map(|d| d.config_dir().join("settings.toml"))
    }

    pub fn default_download_dir() -> PathBuf {
        directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|p| p.to_path_buf()))
            .or_else(|| home_dir().map(|h| h.join("Downloads")))
            .unwrap_or_else(|| PathBuf::from("Downloads"))
    }

    pub fn load() -> (Self, Option<String>) {
        match Self::config_path().and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(text) => match toml::from_str::<SettingsFile>(&text) {
                Ok(file) => (
                    Settings {
                        download_dir: file.download_dir,
                        cache_mode: file.cache_mode,
                        cache_max_bytes: file.cache_max_bytes.max(1),
                        cache_max_files: file.cache_max_files.max(1),
                    },
                    None,
                ),
                Err(e) => (
                    Settings::defaults(),
                    Some(format!("settings file unreadable, using defaults: {e}")),
                ),
            },
            None => (Settings::defaults(), None),
        }
    }

    fn defaults() -> Self {
        Settings {
            download_dir: Self::default_download_dir(),
            cache_mode: CacheMode::Size,
            cache_max_bytes: DEFAULT_MAX_BYTES,
            cache_max_files: DEFAULT_MAX_FILES,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path =
            Self::config_path().ok_or_else(|| "cannot resolve config directory".to_string())?;
        let dir = path
            .parent()
            .ok_or_else(|| "config path has no parent".to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create config directory: {e}"))?;
        let tmp = dir.join("settings.toml.tmp");
        let text = toml::to_string_pretty(&SettingsFile {
            download_dir: self.download_dir.clone(),
            cache_mode: self.cache_mode,
            cache_max_bytes: self.cache_max_bytes,
            cache_max_files: self.cache_max_files,
        })
        .map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| format!("cannot write settings: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("cannot save settings: {e}"))?;
        Ok(())
    }
}

/// The user's home directory on every platform (`$HOME` on Unix,
/// the profile folder on Windows).
fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf())
}

pub fn normalize_dir(input: &str) -> Result<PathBuf, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("directory is empty".to_string());
    }
    let expanded = if trimmed == "~" || trimmed.starts_with("~/") {
        let home = home_dir().ok_or_else(|| "cannot resolve home directory".to_string())?;
        home.join(&trimmed[2..])
    } else {
        PathBuf::from(trimmed)
    };
    if !expanded.is_absolute() {
        return Err("directory must be an absolute path".to_string());
    }
    Ok(expanded)
}

pub fn check_dir(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("directory does not exist: {}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!("not a directory: {}", path.display()));
    }
    let probe = path.join(format!(".jarwalls-write-test-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(e) => Err(format!("directory is not writable: {e}")),
    }
}

pub fn create_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("cannot create directory: {e}"))
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose download directory")
        .pick_folder()
}

#[cfg(target_os = "linux")]
pub fn pick_folder() -> Option<PathBuf> {
    for (cmd, args) in [
        (
            "zenity",
            vec![
                "--file-selection",
                "--directory",
                "--title=Choose download directory",
            ],
        ),
        ("kdialog", vec!["--getexistingdirectory", "."]),
    ] {
        if let Ok(out) = std::process::Command::new(cmd).args(&args).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                let s = s.trim();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_expands_home() {
        let home = home_dir().expect("a home directory is available");
        let path = normalize_dir("~/Pictures").unwrap();
        assert_eq!(path, home.join("Pictures"));
        assert!(path.is_absolute());
    }

    #[test]
    fn normalize_rejects_relative() {
        assert!(normalize_dir("relative/dir").is_err());
        assert!(normalize_dir("").is_err());
    }

    #[test]
    fn check_dir_validates() {
        let dir = std::env::temp_dir().join(format!("jarwalls-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(check_dir(&dir).is_ok());
        assert!(check_dir(&dir.join("missing")).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn toml_round_trip() {
        let settings = Settings {
            download_dir: PathBuf::from("/tmp/jarwalls"),
            cache_mode: CacheMode::Count,
            cache_max_bytes: 500,
            cache_max_files: 12,
        };
        let file = SettingsFile {
            download_dir: settings.download_dir.clone(),
            cache_mode: settings.cache_mode,
            cache_max_bytes: settings.cache_max_bytes,
            cache_max_files: settings.cache_max_files,
        };
        let text = toml::to_string_pretty(&file).unwrap();
        let parsed: SettingsFile = toml::from_str(&text).unwrap();
        assert_eq!(parsed.download_dir, settings.download_dir);
        assert_eq!(parsed.cache_mode, CacheMode::Count);
        assert_eq!(parsed.cache_max_bytes, 500);
        assert_eq!(parsed.cache_max_files, 12);
    }

    #[test]
    fn toml_defaults_on_missing_keys() {
        let parsed: SettingsFile = toml::from_str("download_dir = \"/tmp/x\"").unwrap();
        assert_eq!(parsed.cache_mode, CacheMode::Size);
        assert_eq!(parsed.cache_max_bytes, DEFAULT_MAX_BYTES);
        assert_eq!(parsed.cache_max_files, DEFAULT_MAX_FILES);
    }
}
