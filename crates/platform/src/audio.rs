//! Master audio volume/mute (`IAudioEndpointVolume`), per-app Volume Mixer
//! (`IAudioSessionManager2` + `ISimpleAudioVolume`), and hardware media keys.
//!
//! Glaze v5.0 fixes:
//! - Balanced `CoInitializeEx`/`CoUninitialize` Drop guard (eliminates COM refcount leak)
//! - `CoTaskMemFree` on `GetDisplayName()` `PWSTR` (eliminates COM heap leak)
//! - Uses `PROCESS_QUERY_LIMITED_INFORMATION` + `QueryFullProcessImageNameW` (works on elevated apps)
//! - Skips `AudioSessionStateExpired` sessions & synchronizes mute across multi-session PIDs

use std::collections::HashMap;
use windows::core::Interface;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, AudioSessionStateActive, AudioSessionStateExpired, IAudioSessionControl2,
    IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

struct ComGuard(bool);
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AudioState {
    pub volume_percent: u32,
    pub muted: bool,
}

#[derive(Clone, Debug)]
pub struct AppAudioSession {
    pub pid: u32,
    pub name: String,
    pub volume_percent: u32,
    pub muted: bool,
}

fn with_default_device<T>(
    f: impl FnOnce(windows::Win32::Media::Audio::IMMDevice) -> Option<T>,
) -> Option<T> {
    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let _com = ComGuard(com_ok);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()?;
        f(device)
    }
}

pub fn get_audio_state() -> Option<AudioState> {
    with_default_device(|device| unsafe {
        let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let scalar = ep.GetMasterVolumeLevelScalar().ok()?;
        let muted = ep.GetMute().ok()?.as_bool();
        Some(AudioState {
            volume_percent: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
            muted,
        })
    })
}

pub fn set_volume_percent(pct: u32) -> bool {
    with_default_device(|device| unsafe {
        let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let scalar = (pct.min(100) as f32) / 100.0;
        ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .ok()
            .map(|_| true)
    })
    .unwrap_or(false)
}

pub fn adjust_volume(delta: i32) -> Option<AudioState> {
    with_default_device(|device| unsafe {
        let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let cur = (ep.GetMasterVolumeLevelScalar().ok()? * 100.0)
            .round()
            .clamp(0.0, 100.0) as i32;
        let next = (cur + delta).clamp(0, 100) as u32;
        let _ = ep.SetMasterVolumeLevelScalar((next as f32) / 100.0, std::ptr::null());
        let muted = ep.GetMute().ok()?.as_bool();
        Some(AudioState {
            volume_percent: next,
            muted,
        })
    })
}

pub fn toggle_mute() -> Option<AudioState> {
    with_default_device(|device| unsafe {
        let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let muted = ep.GetMute().ok()?.as_bool();
        let _ = ep.SetMute(!muted, std::ptr::null());
        let scalar = ep.GetMasterVolumeLevelScalar().ok()?;
        Some(AudioState {
            volume_percent: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
            muted: !muted,
        })
    })
}

fn proc_name_for_pid(pid: u32) -> String {
    if pid == 0 {
        return "System Sounds".to_string();
    }
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(h);
            if ok && len > 0 {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(stem) = std::path::Path::new(&full)
                    .file_stem()
                    .and_then(|s| s.to_str())
                {
                    if !stem.is_empty() {
                        return stem.to_string();
                    }
                }
            }
        }
    }
    format!("App #{pid}")
}

/// Enumerates active/inactive (non-expired) per-application audio sessions, preferring active ones.
pub fn list_app_sessions() -> Vec<AppAudioSession> {
    with_default_device(|device| unsafe {
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let en = mgr.GetSessionEnumerator().ok()?;
        let count = en.GetCount().unwrap_or(0);
        // pid -> (is_active, AppAudioSession)
        let mut by_pid: HashMap<u32, (bool, AppAudioSession)> = HashMap::new();
        for i in 0..count {
            let Ok(ctrl) = en.GetSession(i) else { continue };
            let state = ctrl.GetState().ok();
            if state == Some(AudioSessionStateExpired) {
                continue;
            }
            let is_active = state == Some(AudioSessionStateActive);
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if let Some((prev_active, _)) = by_pid.get(&pid) {
                if *prev_active || !is_active {
                    continue;
                }
            }
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let scalar = vol.GetMasterVolume().unwrap_or(1.0);
            let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let disp_name = ctrl.GetDisplayName().ok().and_then(|p| {
                let s = p.to_string().ok();
                if !p.0.is_null() {
                    CoTaskMemFree(Some(p.0 as *const _));
                }
                s.filter(|t| !t.is_empty() && !t.starts_with('@'))
            });
            let mut name = disp_name.unwrap_or_else(|| proc_name_for_pid(pid));
            if name.chars().count() > 22 {
                name = name.chars().take(22).collect();
            }
            by_pid.insert(
                pid,
                (
                    is_active,
                    AppAudioSession {
                        pid,
                        name,
                        volume_percent: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
                        muted,
                    },
                ),
            );
        }
        let mut items: Vec<(bool, AppAudioSession)> = by_pid.into_values().collect();
        items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        Some(items.into_iter().map(|(_, s)| s).collect())
    })
    .unwrap_or_default()
}

pub fn set_app_session_volume(target_pid: u32, pct: u32) -> bool {
    with_default_device(|device| unsafe {
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let en = mgr.GetSessionEnumerator().ok()?;
        let count = en.GetCount().unwrap_or(0);
        let scalar = (pct.min(100) as f32) / 100.0;
        let mut ok = false;
        for i in 0..count {
            if let Ok(ctrl) = en.GetSession(i) {
                if let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() {
                    if ctrl2.GetProcessId().unwrap_or(u32::MAX) == target_pid {
                        if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                            if vol.SetMasterVolume(scalar, std::ptr::null()).is_ok() {
                                ok = true;
                            }
                        }
                    }
                }
            }
        }
        Some(ok)
    })
    .unwrap_or(false)
}

pub fn toggle_app_session_mute(target_pid: u32) -> bool {
    with_default_device(|device| unsafe {
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let en = mgr.GetSessionEnumerator().ok()?;
        let count = en.GetCount().unwrap_or(0);
        let mut vols = Vec::new();
        let mut any_muted = false;
        for i in 0..count {
            if let Ok(ctrl) = en.GetSession(i) {
                if let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() {
                    if ctrl2.GetProcessId().unwrap_or(u32::MAX) == target_pid {
                        if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                            if vol.GetMute().map(|b| b.as_bool()).unwrap_or(false) {
                                any_muted = true;
                            }
                            vols.push(vol);
                        }
                    }
                }
            }
        }
        let target_muted = !any_muted;
        let mut ok = false;
        for vol in vols {
            if vol.SetMute(target_muted, std::ptr::null()).is_ok() {
                ok = true;
            }
        }
        Some(ok)
    })
    .unwrap_or(false)
}

fn send_vk(vk: VIRTUAL_KEY) {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn media_play_pause() {
    send_vk(VK_MEDIA_PLAY_PAUSE);
}
pub fn media_next() {
    send_vk(VK_MEDIA_NEXT_TRACK);
}
pub fn media_prev() {
    send_vk(VK_MEDIA_PREV_TRACK);
}

/// Reads live output peak amplitude (`0.0..=1.0`) from the default Windows audio endpoint via
/// WASAPI `IAudioMeterInformation` (drives real audio-reactive wave bars even at low volume!).
pub fn get_audio_peak() -> f32 {
    with_default_device(|device| unsafe {
        let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None).ok()?;
        let peak = meter.GetPeakValue().ok()?;
        Some(peak.clamp(0.0, 1.0))
    })
    .unwrap_or(0.0)
}

/// Focuses the window belonging to the currently active audio-playing application (for clicking
/// the song cover/title in Home Panel to jump straight to its player!).
pub fn focus_active_audio_app() -> bool {
    let sessions = list_app_sessions();
    let wins = crate::windows::list_windows();
    for s in &sessions {
        if s.pid == 0 {
            continue;
        }
        let s_low = s.name.to_ascii_lowercase();
        if let Some(w) = wins
            .iter()
            .find(|w| w.process_name.to_ascii_lowercase().contains(&s_low))
        {
            crate::windows::activate_window(w.hwnd);
            return true;
        }
    }
    false
}
