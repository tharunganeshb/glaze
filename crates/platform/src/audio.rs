//! Master audio volume/mute via Core Audio (`IAudioEndpointVolume`) + media keys.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct AudioState {
    pub volume_percent: u32,
    pub muted: bool,
}

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        device.Activate(CLSCTX_ALL, None)
    }
}

pub fn get_audio_state() -> Option<AudioState> {
    let ep = endpoint().ok()?;
    unsafe {
        let scalar = ep.GetMasterVolumeLevelScalar().ok()?;
        let muted = ep.GetMute().ok()?.as_bool();
        Some(AudioState {
            volume_percent: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
            muted,
        })
    }
}

pub fn set_volume_percent(pct: u32) -> bool {
    let Ok(ep) = endpoint() else { return false };
    let scalar = (pct.min(100) as f32) / 100.0;
    unsafe { ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null()).is_ok() }
}

pub fn adjust_volume(delta: i32) -> Option<AudioState> {
    let cur = get_audio_state()?;
    let next = (cur.volume_percent as i32 + delta).clamp(0, 100) as u32;
    set_volume_percent(next);
    get_audio_state()
}

pub fn toggle_mute() -> Option<AudioState> {
    let ep = endpoint().ok()?;
    unsafe {
        let muted = ep.GetMute().ok()?.as_bool();
        let _ = ep.SetMute(!muted, std::ptr::null());
    }
    get_audio_state()
}

fn send_vk(vk: VIRTUAL_KEY) {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: vk, ..Default::default() },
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
