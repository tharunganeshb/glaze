//! Local AI Plan Limits reader for Codex, Antigravity, OpenCode, T3 Code, and custom JSON files.
//!
//! Reads only local files already written on this PC:
//! - `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl` (exact `rate_limits` primary & secondary windows)
//! - `~/.t3/userdata/usage-summary-cache-v1.json` (today's per-provider token & cost summary)
//! - Optional user-configured custom JSON file (`{"accounts": [...]}` or single account object)

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LimitWindow {
    pub label: String,
    /// Remaining percentage (0.0..=100.0).
    pub left_pct: f32,
    pub reset_text: String,
}

#[derive(Clone, Debug)]
pub struct AiAccount {
    pub name: String,
    pub windows: Vec<LimitWindow>,
    pub note: Option<String>,
}

impl AiAccount {
    /// Lowest remaining percentage across windows (used for the compact ring on the bar).
    pub fn min_left_pct(&self) -> f32 {
        self.windows
            .iter()
            .map(|w| w.left_pct)
            .fold(100.0f32, f32::min)
            .clamp(0.0, 100.0)
    }
}

pub fn read_ai_limits(read_t3: bool, read_codex: bool, custom_json: Option<&str>) -> Vec<AiAccount> {
    let mut out = Vec::new();
    let home = std::env::var("USERPROFILE").ok().map(PathBuf::from);

    if read_codex {
        if let Some(ref h) = home {
            if let Some(acc) = read_codex_latest(h) {
                out.push(acc);
            }
        }
    }

    if read_t3 {
        if let Some(ref h) = home {
            out.extend(read_t3_usage_summary(h));
        }
    }

    if let Some(path) = custom_json {
        out.extend(read_custom_json(Path::new(path)));
    }

    out
}

fn read_codex_latest(home: &Path) -> Option<AiAccount> {
    let sessions_dir = home.join(".codex").join("sessions");
    let newest = find_newest_file(&sessions_dir, "jsonl", 4)?;
    let raw = std::fs::read_to_string(newest).ok()?;

    // Scan from the end for the most recent `rate_limits` JSON object
    for line in raw.lines().rev().take(200) {
        if !line.contains("rate_limits") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let rl = v
            .pointer("/payload/rate_limits")
            .or_else(|| v.pointer("/rate_limits"))?;

        let mut windows = Vec::new();
        if let Some(p) = rl.get("primary") {
            if let Some(used) = p.get("used_percent").and_then(|x| x.as_f64()) {
                let left = (100.0 - used as f32).clamp(0.0, 100.0);
                let reset = format_reset_epoch(p.get("resets_at").and_then(|x| x.as_i64()));
                windows.push(LimitWindow {
                    label: "Session".into(),
                    left_pct: left,
                    reset_text: reset,
                });
            }
        }
        if let Some(s) = rl.get("secondary") {
            if let Some(used) = s.get("used_percent").and_then(|x| x.as_f64()) {
                let left = (100.0 - used as f32).clamp(0.0, 100.0);
                let reset = format_reset_epoch(s.get("resets_at").and_then(|x| x.as_i64()));
                windows.push(LimitWindow {
                    label: "Week".into(),
                    left_pct: left,
                    reset_text: reset,
                });
            }
        }
        if !windows.is_empty() {
            return Some(AiAccount {
                name: "Codex".into(),
                windows,
                note: None,
            });
        }
    }
    None
}

fn read_t3_usage_summary(home: &Path) -> Vec<AiAccount> {
    let path = home.join(".t3").join("userdata").join("usage-summary-cache-v1.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(buckets) = v
        .pointer("/entries/0/summary/buckets")
        .and_then(|b| b.as_array())
    else {
        return Vec::new();
    };

    let until_day = v
        .pointer("/entries/0/summary/untilDay")
        .and_then(|s| s.as_str())
        .unwrap_or("");

    // Aggregate today's & 7-day spend per provider (antigravity, opencode, claudeAgent)
    let mut totals: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for b in buckets {
        let Some(prov) = b.get("provider").and_then(|s| s.as_str()) else { continue };
        if prov == "codex" {
            continue; // Codex already reported directly with exact rate_limits above
        }
        let cost = b.get("costUsd").and_then(|c| c.as_f64()).unwrap_or(0.0);
        let day = b.get("day").and_then(|d| d.as_str()).unwrap_or("");
        let e = totals.entry(prov.to_string()).or_insert((0.0, 0.0));
        e.1 += cost;
        if day == until_day {
            e.0 += cost;
        }
    }

    let mut out = Vec::new();
    for (prov, (today_usd, month_usd)) in totals {
        let display = match prov.as_str() {
            "antigravity" => "Antigravity",
            "opencode" => "OpenCode",
            "claudeAgent" => "Claude Code",
            other => other,
        };
        // Visualize relative activity against a $50/day & $500/30d reference meter
        let today_left = (100.0 - (today_usd / 50.0 * 100.0) as f32).clamp(5.0, 100.0);
        let period_left = (100.0 - (month_usd / 500.0 * 100.0) as f32).clamp(5.0, 100.0);
        out.push(AiAccount {
            name: display.into(),
            windows: vec![
                LimitWindow {
                    label: "Today".into(),
                    left_pct: today_left,
                    reset_text: format!("${:.2} used", today_usd),
                },
                LimitWindow {
                    label: "30d".into(),
                    left_pct: period_left,
                    reset_text: format!("${:.1} total", month_usd),
                },
            ],
            note: Some("Live from T3 Code cache".into()),
        });
    }
    out
}

fn read_custom_json(path: &Path) -> Vec<AiAccount> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let items: Vec<&Value> = if let Some(arr) = v.as_array() {
        arr.iter().collect()
    } else if let Some(arr) = v.get("accounts").and_then(|a| a.as_array()) {
        arr.iter().collect()
    } else {
        vec![&v]
    };

    let mut out = Vec::new();
    for item in items {
        let Some(name) = item.get("name").and_then(|n| n.as_str()) else { continue };
        let Some(wins) = item.get("windows").and_then(|w| w.as_array()) else { continue };
        let mut parsed_wins = Vec::new();
        for w in wins {
            let label = w.get("label").and_then(|l| l.as_str()).unwrap_or("Limit").to_string();
            let used = w.get("used").and_then(|u| u.as_f64()).unwrap_or(0.0);
            let of = w.get("of").and_then(|o| o.as_f64());
            let used_pct = match of {
                Some(max) if max > 0.0 => (used / max * 100.0) as f32,
                _ => used as f32,
            };
            let reset_text = w
                .get("resets_at")
                .and_then(|r| r.as_str().map(|s| format!("resets {s}")).or_else(|| r.as_i64().map(|e| format_reset_epoch(Some(e)))))
                .unwrap_or_default();
            parsed_wins.push(LimitWindow {
                label,
                left_pct: (100.0 - used_pct).clamp(0.0, 100.0),
                reset_text,
            });
        }
        if !parsed_wins.is_empty() {
            out.push(AiAccount {
                name: name.into(),
                windows: parsed_wins,
                note: None,
            });
        }
    }
    out
}

fn format_reset_epoch(epoch_secs: Option<i64>) -> String {
    let Some(target) = epoch_secs else {
        return String::new();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let diff = (target - now).max(0);
    let days = diff / 86400;
    let hours = (diff % 86400) / 3600;
    let mins = (diff % 3600) / 60;
    if days > 0 {
        format!("resets in {days}d {hours}h")
    } else if hours > 0 {
        format!("resets in {hours}h {mins}m")
    } else {
        format!("resets in {mins}m")
    }
}

fn find_newest_file(dir: &Path, ext: &str, max_depth: usize) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    walk_newest(dir, ext, max_depth, &mut best);
    best.map(|(_, p)| p)
}

fn walk_newest(
    dir: &Path,
    ext: &str,
    depth: usize,
    best: &mut Option<(std::time::SystemTime, PathBuf)>,
) {
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_newest(&path, ext, depth - 1, best);
        } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
            if let Ok(mtime) = entry.metadata().and_then(|m| m.modified()) {
                if best.as_ref().is_none_or(|(b, _)| mtime > *b) {
                    *best = Some((mtime, path));
                }
            }
        }
    }
}
