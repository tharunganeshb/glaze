//! Non-blocking Windows 10/11 SMTC (`GlobalSystemMediaTransportControls`) reader.
//!
//! Glaze v5.0 critical fix:
//! Runs WinRT `RequestAsync().join()` / `TryGetMediaPropertiesAsync().join()` strictly on a
//! dedicated **MTA background thread** (`COINIT_MULTITHREADED`), NEVER on the STA UI thread —
//! eliminating STA deadlocks, UI freezes, and `WH_KEYBOARD_LL` timeouts!

use std::sync::{Mutex, OnceLock};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaNowPlaying {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
}

static LATEST_MEDIA: OnceLock<Mutex<Option<MediaNowPlaying>>> = OnceLock::new();
static WORKER_STARTED: OnceLock<()> = OnceLock::new();

fn media_cache() -> &'static Mutex<Option<MediaNowPlaying>> {
    LATEST_MEDIA.get_or_init(|| Mutex::new(None))
}

fn query_once_on_mta() -> Option<MediaNowPlaying> {
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .join()
        .ok()?;
    let session = mgr.GetCurrentSession().ok()?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = props.Title().ok()?.to_string();
    let artist = props.Artist().ok().map(|a| a.to_string()).unwrap_or_default();
    if title.trim().is_empty() {
        return None;
    }
    let is_playing = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|p| p.PlaybackStatus().ok())
        .is_some_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    Some(MediaNowPlaying {
        title,
        artist,
        is_playing,
    })
}

/// Ensures the background MTA SMTC poller thread is running.
pub fn start_media_worker() {
    WORKER_STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("glaze-smtc-mta".into())
            .spawn(|| unsafe {
                let _com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                loop {
                    let latest = query_once_on_mta();
                    if let Ok(mut slot) = media_cache().lock() {
                        *slot = latest;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1600));
                }
            });
    });
}

/// Non-blocking snapshot of the currently playing media (0 ms on UI thread!).
pub fn poll_now_playing() -> Option<MediaNowPlaying> {
    start_media_worker();
    media_cache().lock().ok().and_then(|g| g.clone())
}
