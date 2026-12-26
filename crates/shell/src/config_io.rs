//! Config persistence in `%LOCALAPPDATA%\Win10BetterUI\config.toml`.

use std::path::PathBuf;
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
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(mut cfg) = Config::from_toml(&raw) {
            // Auto-upgrade legacy v0.3.0 island list (Stats/Profile/Studio text clutter) to clean v0.4.0 islands
            if cfg.islands.contains(&win10ui_core::IslandId::Stats)
                && !cfg.islands.contains(&win10ui_core::IslandId::Memory)
            {
                cfg.islands = Config::default().islands;
                let _ = save_config(&cfg);
            }
            return cfg;
        }
    }
    let cfg = Config::default();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &Config) -> std::io::Result<()> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let toml_str = cfg
        .to_toml()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
    std::fs::write(config_path(), toml_str)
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
