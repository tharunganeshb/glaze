//! Custom JSON / Command Island SDK poller.
//!
//! Any local JSON file matching:
//! `{ "label": "API", "value": "99.9%", "progress": 0.99, "alert": false }`
//! can become a live island on the bar.

use serde::Deserialize;
use win10ui_core::CustomIslandDef;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CustomIslandReading {
    pub label: Option<String>,
    pub value: String,
    pub progress: Option<f32>,
    #[serde(default)]
    pub alert: bool,
}

pub fn poll_custom_island(def: &CustomIslandDef) -> Option<CustomIslandReading> {
    if !def.enabled {
        return None;
    }
    if let Some(path) = &def.json_path {
        let raw = std::fs::read_to_string(path).ok()?;
        let mut parsed: CustomIslandReading = serde_json::from_str(&raw).ok()?;
        if parsed.label.is_none() {
            parsed.label = Some(def.label.clone());
        }
        return Some(parsed);
    }
    None
}
