//! Watches the Windows Screenshots Known Folder (`FOLDERID_Screenshots`, OneDrive-aware)
//! for newly captured screenshots so they fly into the center pill cleanly.

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};

#[derive(Clone, Debug)]
pub struct RecentScreenshot {
    pub path: PathBuf,
    pub name: String,
    pub captured_at: Instant,
}

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            e.eq_ignore_ascii_case("png")
                || e.eq_ignore_ascii_case("jpg")
                || e.eq_ignore_ascii_case("jpeg")
        })
}

fn resolve_screenshots_dir() -> PathBuf {
    unsafe {
        if let Ok(pw) = SHGetKnownFolderPath(&FOLDERID_Screenshots, KNOWN_FOLDER_FLAG(0), None) {
            let s = pw.to_string().ok();
            if !pw.0.is_null() {
                CoTaskMemFree(Some(pw.0 as *const _));
            }
            if let Some(dir) = s.filter(|t| !t.is_empty()) {
                let pb = PathBuf::from(dir);
                if pb.exists() {
                    return pb;
                }
            }
        }
    }
    std::env::var("USERPROFILE")
        .map(|h| PathBuf::from(h).join("Pictures").join("Screenshots"))
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub struct ScreenshotWatcher {
    dir: PathBuf,
    last_seen_mtime: Option<SystemTime>,
    pub latest: Option<RecentScreenshot>,
    pub history: Vec<RecentScreenshot>,
}

impl ScreenshotWatcher {
    pub fn new() -> Self {
        let dir = resolve_screenshots_dir();
        let mut w = Self {
            dir,
            last_seen_mtime: None,
            latest: None,
            history: Vec::new(),
        };
        w.seed_existing();
        w
    }

    fn seed_existing(&mut self) {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return };
        let mut files: Vec<(SystemTime, PathBuf)> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if is_image_ext(&p) {
                    let meta = e.metadata().ok()?;
                    if meta.len() > 0 {
                        return Some((meta.modified().ok()?, p));
                    }
                }
                None
            })
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((mt, _)) = files.first() {
            self.last_seen_mtime = Some(*mt);
        }
        for (_, p) in files.into_iter().take(12) {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Screenshot")
                .to_string();
            self.history.push(RecentScreenshot {
                path: p,
                name,
                captured_at: Instant::now(),
            });
        }
    }

    /// Removes a deleted screenshot immediately from both `latest` and `history`.
    pub fn remove_path(&mut self, path: &Path) {
        if self.latest.as_ref().is_some_and(|s| s.path == path) {
            self.latest = None;
        }
        self.history.retain(|s| s.path != path);
    }

    /// Returns `true` if `latest` arrived OR expired (so the bar always repaints cleanly!).
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        // Prune deleted files from history silently
        let before_hist = self.history.len();
        self.history.retain(|s| s.path.exists());
        if self.history.len() != before_hist {
            changed = true;
        }
        if self.latest.as_ref().is_some_and(|s| !s.path.exists()) {
            self.latest = None;
            changed = true;
        }

        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            let mut arrived: Vec<(SystemTime, PathBuf)> = Vec::new();
            for e in rd.flatten() {
                let p = e.path();
                if !is_image_ext(&p) {
                    continue;
                }
                if let Ok(meta) = e.metadata() {
                    // Skip 0-byte partially written files until flushed
                    if meta.len() == 0 {
                        continue;
                    }
                    if let Ok(mt) = meta.modified() {
                        if self.last_seen_mtime.is_none_or(|prev| mt > prev) {
                            arrived.push((mt, p));
                        }
                    }
                }
            }
            if !arrived.is_empty() {
                arrived.sort_by(|a, b| a.0.cmp(&b.0));
                for (mt, p) in arrived {
                    self.last_seen_mtime = Some(mt);
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Screenshot")
                        .to_string();
                    let item = RecentScreenshot {
                        path: p.clone(),
                        name,
                        captured_at: Instant::now(),
                    };
                    self.latest = Some(item.clone());
                    self.history.retain(|h| h.path != p);
                    self.history.insert(0, item);
                    self.history.truncate(12);
                    changed = true;
                }
                return changed;
            }
        }

        // Clear pill banner after 8 seconds and signal repaint
        if let Some(ref cur) = self.latest {
            if cur.captured_at.elapsed().as_secs() >= 8 {
                self.latest = None;
                changed = true;
            }
        }
        changed
    }
}
