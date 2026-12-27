//! Installed Start Menu & Desktop App Scanner (Glaze v5.0).
//!
//! Resolves real Windows Known Folders (`FOLDERID_CommonPrograms`, `FOLDERID_Programs`,
//! `FOLDERID_Desktop`) via `SHGetKnownFolderPath` (supporting OneDrive Known Folder Move)
//! and `%SystemRoot%` for Windows essentials.

use crate::icons::extract_file_icon;
use smooth_compose::Bitmap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::core::GUID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, SHGetKnownFolderPath,
    KNOWN_FOLDER_FLAG,
};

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

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let pw = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = pw.to_string().ok();
        if !pw.0.is_null() {
            CoTaskMemFree(Some(pw.0 as *const _));
        }
        s.filter(|t| !t.is_empty()).map(PathBuf::from)
    }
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

/// Scans Windows Start Menu folders + OneDrive-aware Desktop shortcuts + essentials.
pub fn scan_installed_apps(max_apps: usize) -> Vec<InstalledApp> {
    scan_installed_apps_inner(max_apps, true)
}

/// Fast catalog scan WITHOUT `SHGetFileInfoW` icon extraction (safe to run on a background worker).
pub fn scan_installed_apps_paths(max_apps: usize) -> Vec<(String, String)> {
    scan_installed_apps_inner(max_apps, false)
        .into_iter()
        .map(|a| (a.name, a.path))
        .collect()
}

fn scan_installed_apps_inner(max_apps: usize, eager_icons: bool) -> Vec<InstalledApp> {
    let mut raw: Vec<(String, PathBuf)> = Vec::new();

    if let Some(p) = known_folder(&FOLDERID_CommonPrograms) {
        collect_shortcuts(&p, 3, &mut raw);
    }
    if let Some(p) = known_folder(&FOLDERID_Programs) {
        collect_shortcuts(&p, 3, &mut raw);
    }
    if let Some(p) = known_folder(&FOLDERID_Desktop) {
        collect_shortcuts(&p, 1, &mut raw);
    }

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

    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let sys_path = PathBuf::from(&sys_root);
    for (name, rel) in [
        ("File Explorer", "explorer.exe"),
        ("Task Manager", "System32\\Taskmgr.exe"),
        ("Notepad", "System32\\notepad.exe"),
        (
            "PowerShell",
            "System32\\WindowsPowerShell\\v1.0\\powershell.exe",
        ),
    ] {
        let pb = sys_path.join(rel);
        if pb.exists() {
            raw.push((name.into(), pb));
        }
    }

    let mut seen = HashSet::new();
    let mut dedup: Vec<(String, PathBuf)> = Vec::new();
    for (name, path) in raw {
        // Accent-insensitive + punctuation-stripped key so duplicate Steam / Desktop shortcuts never appear twice!
        let key: String = win10ui_core::fold_ascii_lower(name.trim())
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if !key.is_empty() && seen.insert(key) {
            dedup.push((name.trim().to_string(), path));
        }
    }

    dedup.sort_by(|a, b| {
        let ra = priority_rank(&a.0.to_ascii_lowercase());
        let rb = priority_rank(&b.0.to_ascii_lowercase());
        ra.cmp(&rb)
            .then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
    });

    dedup
        .into_iter()
        .take(max_apps)
        .enumerate()
        .map(|(idx, (name, path))| {
            let p_str = path.to_string_lossy().to_string();
            let icon = if eager_icons && idx < 24 {
                extract_file_icon(&p_str)
            } else {
                None
            };
            InstalledApp {
                name,
                path: p_str,
                icon,
            }
        })
        .collect()
}
