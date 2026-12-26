//! Real Windows 10/11 SMTC (`GlobalSystemMediaTransportControls`) reader.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

#[derive(Clone, Debug, Default)]
pub struct MediaNowPlaying {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
}

/// Queries the active Windows media session (Brave, Spotify, YouTube, Media Player, etc.).
pub fn poll_now_playing() -> Option<MediaNowPlaying> {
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
