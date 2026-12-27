//! Local AI Plan Limits reader for Codex, Antigravity, OpenCode, T3 Code, and custom JSON files.
//!
//! Glaze v5.0 fixes:
//! - Fixes `?` early-abort in `read_codex_latest` when non-rate-limit lines mention `"rate_limits"`
//! - Tail-reads only the last 256 KB of Codex `.jsonl` (instead of loading 100+ MB files into RAM)
//! - Handles expired reset timestamps cleanly (`100% left` / `"reset"`) instead of `"resets in 0m"`
//! - Computes real `pace_fraction` (expected remaining fraction for even usage pace)

use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LimitWindow {
    pub label: String,
    /// Remaining percentage (0.0..=100.0).
    pub left_pct: f32,
    pub reset_text: String,
    /// Expected remaining fraction (`0.0..=1.0`) for an even burn pace across the window, if known.
    pub pace_fraction: Option<f32>,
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

pub fn read_ai_limits(
    read_t3: bool,
    read_codex: bool,
    read_claude_app: bool,
    custom_json: Option<&str>,
) -> Vec<AiAccount> {
    let mut out = Vec::new();
    let home = std::env::var("USERPROFILE").ok().map(PathBuf::from);

    if read_codex {
        if let Some(ref h) = home {
            if let Some(acc) = read_codex_latest(h) {
                out.push(acc);
            }
        }
    }

    if read_claude_app {
        if let Some(ref h) = home {
            if let Some(acc) = read_claude_desktop_limits(h) {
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
        if !path.trim().is_empty() {
            out.extend(read_custom_json(Path::new(path)));
        }
    }

    out
}

/// Reads local Claude Desktop App / Claude Code cached rate-limit status when present
/// (`%APPDATA%\Claude\*.json` or `%USERPROFILE%\.claude\usage.json`).
fn read_claude_desktop_limits(home: &Path) -> Option<AiAccount> {
    let appdata = std::env::var("APPDATA").ok().map(PathBuf::from);
    let mut candidates = vec![
        home.join(".claude").join("usage.json"),
        home.join(".claude").join("rate_limits.json"),
    ];
    if let Some(ad) = appdata {
        candidates.push(ad.join("Claude").join("rate_limits.json"));
        candidates.push(ad.join("Claude").join("usage.json"));
    }
    let now = now_epoch_secs();
    for path in candidates {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let mut wins = Vec::new();
        for (key, label, span_secs) in [
            ("five_hour", "5h", 18000.0),
            ("seven_day", "7d", 604800.0),
            ("session", "Session", 18000.0),
            ("weekly", "Weekly", 604800.0),
        ] {
            if let Some(obj) = v.get(key) {
                let util = obj
                    .get("utilization")
                    .or_else(|| obj.get("used_percent"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0);
                let reset_ts = obj.get("resets_at").and_then(|x| x.as_i64());
                let expired = reset_ts.is_some_and(|ts| ts <= now);
                let left = if expired {
                    100.0
                } else {
                    (100.0 - util as f32).clamp(0.0, 100.0)
                };
                let pace = reset_ts.and_then(|ts| {
                    if ts > now {
                        Some((((ts - now) as f64) / span_secs).clamp(0.0, 1.0) as f32)
                    } else {
                        None
                    }
                });
                wins.push(LimitWindow {
                    label: label.into(),
                    left_pct: left,
                    reset_text: format_reset_epoch(reset_ts),
                    pace_fraction: pace,
                });
            }
        }
        if !wins.is_empty() {
            return Some(AiAccount {
                name: "Claude App".into(),
                windows: wins,
                note: Some("Local Claude cache".into()),
            });
        }
    }
    None
}

fn read_tail_utf8(path: &Path, max_bytes: u64) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    if start > 0 {
        // Drop partial first line cleanly
        if let Some(idx) = text.find('\n') {
            return Some(text[idx + 1..].to_string());
        }
    }
    Some(text.into_owned())
}

fn now_epoch_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn read_codex_latest(home: &Path) -> Option<AiAccount> {
    let sessions_dir = home.join(".codex").join("sessions");
    let newest = find_newest_file(&sessions_dir, "jsonl", 4)?;
    let raw = read_tail_utf8(&newest, 256 * 1024)?;
    let now = now_epoch_secs();

    for line in raw.lines().rev() {
        if !line.contains("rate_limits") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        // Never use `?` here — other lines can mention "rate_limits" in prompt text!
        let Some(rl) = v
            .pointer("/payload/rate_limits")
            .or_else(|| v.pointer("/rate_limits"))
        else {
            continue;
        };

        let mut windows = Vec::new();
        for (key, label, default_mins) in [
            ("primary", "Session", 300.0f64),
            ("secondary", "Week", 10_080.0f64),
        ] {
            if let Some(win) = rl.get(key) {
                if let Some(used) = win.get("used_percent").and_then(|x| x.as_f64()) {
                    let reset_ts = win.get("resets_at").and_then(|x| x.as_i64());
                    let mins = win
                        .get("window_minutes")
                        .and_then(|x| x.as_f64())
                        .unwrap_or(default_mins);
                    let (left, reset, pace) = if let Some(ts) = reset_ts {
                        if ts <= now {
                            (100.0, "reset".to_string(), Some(1.0))
                        } else {
                            let rem_secs = (ts - now) as f64;
                            let dur_secs = (mins * 60.0).max(60.0);
                            let pace_rem = (rem_secs / dur_secs).clamp(0.0, 1.0) as f32;
                            (
                                (100.0 - used as f32).clamp(0.0, 100.0),
                                format_reset_epoch(Some(ts)),
                                Some(pace_rem),
                            )
                        }
                    } else {
                        ((100.0 - used as f32).clamp(0.0, 100.0), String::new(), None)
                    };
                    windows.push(LimitWindow {
                        label: label.into(),
                        left_pct: left,
                        reset_text: reset,
                        pace_fraction: pace,
                    });
                }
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
    let path = home
        .join(".t3")
        .join("userdata")
        .join("usage-summary-cache-v1.json");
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

    let mut totals: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for b in buckets {
        let Some(prov) = b.get("provider").and_then(|s| s.as_str()) else {
            continue;
        };
        if prov == "codex" {
            continue;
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
        let today_left = (100.0 - (today_usd / 50.0 * 100.0) as f32).clamp(0.0, 100.0);
        let period_left = (100.0 - (month_usd / 500.0 * 100.0) as f32).clamp(0.0, 100.0);
        out.push(AiAccount {
            name: display.into(),
            windows: vec![
                LimitWindow {
                    label: "Today".into(),
                    left_pct: today_left,
                    reset_text: format!("${today_usd:.2} used"),
                    pace_fraction: None,
                },
                LimitWindow {
                    label: "30d".into(),
                    left_pct: period_left,
                    reset_text: format!("${month_usd:.1} total"),
                    pace_fraction: None,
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
    let now = now_epoch_secs();

    let mut out = Vec::new();
    for item in items {
        let Some(name) = item.get("name").and_then(|n| n.as_str()) else {
            continue;
        };
        let Some(wins) = item.get("windows").and_then(|w| w.as_array()) else {
            continue;
        };
        let mut parsed_wins = Vec::new();
        for w in wins {
            let label = w
                .get("label")
                .and_then(|l| l.as_str())
                .unwrap_or("Limit")
                .to_string();
            let used = w.get("used").and_then(|u| u.as_f64()).unwrap_or(0.0);
            let of = w.get("of").and_then(|o| o.as_f64());
            let used_pct = match of {
                Some(max) if max > 0.0 => (used / max * 100.0) as f32,
                _ => used as f32,
            };
            let reset_ts = w.get("resets_at").and_then(|r| r.as_i64());
            let minutes = w.get("minutes").and_then(|m| m.as_f64());
            let pace_fraction = match (reset_ts, minutes) {
                (Some(ts), Some(mins)) if ts > now && mins > 0.0 => {
                    Some((((ts - now) as f64) / (mins * 60.0)).clamp(0.0, 1.0) as f32)
                }
                _ => None,
            };
            let reset_text = w
                .get("resets_at")
                .and_then(|r| {
                    r.as_str()
                        .map(|s| format!("resets {s}"))
                        .or_else(|| r.as_i64().map(|e| format_reset_epoch(Some(e))))
                })
                .unwrap_or_default();
            parsed_wins.push(LimitWindow {
                label,
                left_pct: (100.0 - used_pct).clamp(0.0, 100.0),
                reset_text,
                pace_fraction,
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
    let now = now_epoch_secs();
    if target <= now {
        return "reset".to_string();
    }
    let diff = target - now;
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
