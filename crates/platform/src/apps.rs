//! Installed Start Menu & Desktop App Scanner with exact Win32 `HICON` extraction.
//!
//! Populates the expanded Glaze Start & Apps glass modal with 24+ real installed
//! applications, their exact Windows icons, and full un-truncated names.

use crate::icons::extract_file_icon;
use smooth_compose::Bitmap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone)]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
    pub icon: Option<Rc<Bitmap>>,
}

const PRIORITY_NAMES: &[&str] = &[
    "brave",
    "google chrome",
    "t3 code",
    "visual studio code",
    "obsidian",
    "whatsapp",
    "chatgpt",
    "opencode",
    "antigravity",
    "windows terminal",
    "terminal",
    "file explorer",
    "arke",
    "excel",
    "word",
    "powerpoint",
    "notepad++",
    "notepad",
    "thunderbird",
    "discord",
    "spotify",
    "steam",
    "snipping tool",
    "calculator",
    "paint",
    "settings",
    "task manager",
    "powershell",
];

fn priority_rank(name_lower: &str) -> usize {
    for (idx, &kw) in PRIORITY_NAMES.iter().enumerate() {
        if name_lower.contains(kw) {
            return idx;
        }
    }
    999
}

fn collect_shortcuts(dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_shortcuts(&p, depth - 1, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                let lower = stem.to_ascii_lowercase();
                if lower.contains("uninstall")
                    || lower.contains("readme")
                    || lower.contains("help")
                    || lower.contains("manual")
                    || lower.contains("license")
                    || lower.contains("website")
                {
                    continue;
                }
                out.push((stem.to_string(), p));
            }
        }
    }
}

/// Scans Windows Start Menu folders + Desktop shortcuts + portable Arke and extracts real icons.
pub fn scan_installed_apps(max_apps: usize) -> Vec<InstalledApp> {
    let mut raw: Vec<(String, PathBuf)> = Vec::new();

    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        collect_shortcuts(
            &PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"),
            3,
            &mut raw,
        );
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        collect_shortcuts(
            &PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"),
            3,
            &mut raw,
        );
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        collect_shortcuts(&PathBuf::from(up).join("Desktop"), 1, &mut raw);
    }

    // Add portable Arke if present in our workspace without launching it
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.parent().and_then(|p| p.parent()) {
            for cand in [
                root.join("reference\\Arke-portable\\arke.exe"),
                root.parent()
                    .map(|p| p.join("reference\\Arke-portable\\arke.exe"))
                    .unwrap_or_default(),
            ] {
                if cand.exists() {
                    raw.push(("Arke Files".into(), cand));
                    break;
                }
            }
        }
    }

    // Add built-in Windows essentials so they're always present with exact system icons
    for (name, path) in [
        ("File Explorer", "C:\\Windows\\explorer.exe"),
        ("Task Manager", "C:\\Windows\\System32\\Taskmgr.exe"),
        ("Notepad", "C:\\Windows\\System32\\notepad.exe"),
        ("PowerShell", "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"),
    ] {
        let pb = PathBuf::from(path);
        if pb.exists() {
            raw.push((name.into(), pb));
        }
    }

    // Deduplicate by lowercase name and rank priority apps first
    let mut seen = HashSet::new();
    let mut dedup: Vec<(String, PathBuf)> = Vec::new();
    for (name, path) in raw {
        let key = name.trim().to_ascii_lowercase();
        if !key.is_empty() && seen.insert(key) {
            dedup.push((name.trim().to_string(), path));
        }
    }

    dedup.sort_by(|a, b| {
        let ra = priority_rank(&a.0.to_ascii_lowercase());
        let rb = priority_rank(&b.0.to_ascii_lowercase());
        ra.cmp(&rb).then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
    });

    dedup
        .into_iter()
        .take(max_apps)
        .enumerate()
        .map(|(idx, (name, path))| {
            let p_str = path.to_string_lossy().to_string();
            // Eagerly extract native Win32 HICONs for the first 24 visible tiles (fast startup);
            // remaining apps load icons lazily when matched in Start Menu live search.
            let icon = if idx < 24 { extract_file_icon(&p_str) } else { None };
            InstalledApp {
                name,
                path: p_str,
                icon,
            }
        })
        .collect()
}
