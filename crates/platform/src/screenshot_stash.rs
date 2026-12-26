//! Watches `Pictures\Screenshots` for newly captured screenshots so they fly into the center pill.

use std::path::PathBuf;
use std::time::{Instant, SystemTime};

#[derive(Clone, Debug)]
pub struct RecentScreenshot {
    pub path: PathBuf,
    pub name: String,
    pub captured_at: Instant,
}

pub struct ScreenshotWatcher {
    dir: PathBuf,
    last_seen_mtime: Option<SystemTime>,
    pub latest: Option<RecentScreenshot>,
    pub history: Vec<RecentScreenshot>,
}

impl ScreenshotWatcher {
    pub fn new() -> Self {
        let dir = std::env::var("USERPROFILE")
            .map(|h| PathBuf::from(h).join("Pictures").join("Screenshots"))
            .unwrap_or_else(|_| PathBuf::from("."));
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
                let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                if ext == "png" || ext == "jpg" || ext == "jpeg" {
                    let mt = e.metadata().ok()?.modified().ok()?;
                    Some((mt, p))
                } else {
                    None
                }
            })
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((mt, _)) = files.first() {
            self.last_seen_mtime = Some(*mt);
        }
        for (_, p) in files.into_iter().take(6) {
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

    /// Returns `true` if a brand-new screenshot arrived since the last poll.
    pub fn poll(&mut self) -> bool {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return false };
        let mut newest: Option<(SystemTime, PathBuf)> = None;
        for e in rd.flatten() {
            let p = e.path();
            let Some(ext) = p.extension().and_then(|x| x.to_str()) else { continue };
            if !ext.eq_ignore_ascii_case("png") && !ext.eq_ignore_ascii_case("jpg") {
                continue;
            }
            if let Ok(mt) = e.metadata().and_then(|m| m.modified()) {
                if newest.as_ref().is_none_or(|(b, _)| mt > *b) {
                    newest = Some((mt, p));
                }
            }
        }
        if let Some((mt, p)) = newest {
            if self.last_seen_mtime.is_none_or(|prev| mt > prev) {
                self.last_seen_mtime = Some(mt);
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Screenshot")
                    .to_string();
                let item = RecentScreenshot {
                    path: p,
                    name,
                    captured_at: Instant::now(),
                };
                self.latest = Some(item.clone());
                self.history.insert(0, item);
                self.history.truncate(8);
                return true;
            }
        }
        // Clear pill banner after 8 seconds
        if let Some(ref cur) = self.latest {
            if cur.captured_at.elapsed().as_secs() >= 8 {
                self.latest = None;
            }
        }
        false
    }
}
