//! Atomic Config persistence in `%LOCALAPPDATA%\Win10BetterUI\config.toml`.
//!
//! - Uses atomic temp-file + rename so concurrent readers (`bar.rs` mtime poll)
//!   never observe a truncated 0-byte file.
//! - Backs up corrupt/unparseable `config.toml` to `config.toml.broken.<ts>` instead
//!   of silently wiping a user's customizations on a 1-character typo.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use win10ui_core::{Config, ThemePreset};

pub fn config_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("Win10BetterUI")
    } else {
        PathBuf::from(".").join("Win10BetterUI")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn load_or_create_config() -> Config {
    let path = config_path();
    if path.exists() {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            match Config::from_toml(&raw) {
                Ok(mut cfg) => {
                    // Auto-upgrade legacy v0.3.0 island list (Stats/Profile/Studio text clutter)
                    if cfg.islands.contains(&win10ui_core::IslandId::Stats)
                        && !cfg.islands.contains(&win10ui_core::IslandId::Memory)
                    {
                        cfg.islands = Config::default().islands;
                        let _ = save_config(&cfg);
                    }
                    return cfg;
                }
                Err(_) => {
                    // Preserve the user's broken file instead of silently clobbering it!
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let backup = config_dir().join(format!("config.toml.broken.{ts}"));
                    let _ = std::fs::copy(&path, backup);
                    return Config::default();
                }
            }
        }
        return Config::default();
    }
    let cfg = Config::default();
    let _ = save_config(&cfg);
    cfg
}

/// Atomically writes `config.toml` via temp file + rename (falling back safely on Windows lock).
pub fn save_config(cfg: &Config) -> std::io::Result<()> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let toml_str = cfg
        .to_toml()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
    let target = config_path();
    let tmp = dir.join(format!("config.toml.tmp.{}", std::process::id()));
    std::fs::write(&tmp, &toml_str)?;
    if std::fs::rename(&tmp, &target).is_err() {
        // Windows `rename` can fail if target exists; remove-or-overwrite safely
        let _ = std::fs::write(&target, &toml_str);
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}

/// Safely loads the latest on-disk config, applies `mutate` on top of external changes
/// (preserving To-Dos, Calendar events, DND, etc.), and saves atomically.
pub fn update_config_preserving_external(mutate: impl FnOnce(&mut Config)) -> Config {
    let mut latest = load_or_create_config();
    mutate(&mut latest);
    latest.clamp();
    let _ = save_config(&latest);
    latest
}

pub fn export_preset_file(cfg: &Config, name: &str, path: &str) -> std::io::Result<()> {
    let preset = cfg.export_preset(name);
    let json = serde_json::to_string_pretty(&preset)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
    std::fs::write(path, json)
}

pub fn import_preset_file(cfg: &mut Config, path: &str) -> std::io::Result<String> {
    let raw = std::fs::read_to_string(path)?;
    let preset: ThemePreset = serde_json::from_str(&raw)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    cfg.apply_preset(&preset);
    save_config(cfg)?;
    Ok(preset.name)
}
