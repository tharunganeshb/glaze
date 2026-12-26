//! Interactive Quick Settings & Smart-Paste Popover.
//!
//! Gives 1-click access to Volume, Mute, Media controls, Win10 Snap Tiling,
//! Clipboard Smart-Paste transforms (Strip URL Trackers, Pretty JSON, Single Line),
//! and Windows 10 Settings shortcuts (Night Light, Wi-Fi, Bluetooth, Sound).

use crate::config_io;
use std::sync::atomic::{AtomicBool, Ordering};
use win10ui_core::snap::SnapZone;
use win10ui_core::transform::{smart_paste, SmartPasteMode};
use win10ui_platform::{audio, clipboard, snap};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, RegisterClassW, SetWindowTextW,
    ShowWindow, CS_HREDRAW, CS_VREDRAW, HMENU, SW_SHOW, WM_COMMAND, WM_DESTROY, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
};

static QS_OPEN: AtomicBool = AtomicBool::new(false);

const ID_VOL_DN: usize = 401;
const ID_VOL_MUTE: usize = 402;
const ID_VOL_UP: usize = 403;
const ID_MEDIA_PREV: usize = 404;
const ID_MEDIA_PLAY: usize = 405;
const ID_MEDIA_NEXT: usize = 406;
const ID_SNAP_L: usize = 407;
const ID_SNAP_C: usize = 408;
const ID_SNAP_R: usize = 409;
const ID_CLIP_URL: usize = 410;
const ID_CLIP_JSON: usize = 411;
const ID_CLIP_LINE: usize = 412;
const ID_WIN_NIGHT: usize = 413;
const ID_WIN_WIFI: usize = 414;
const ID_WIN_BT: usize = 415;
const ID_WIN_SOUND: usize = 416;
const ID_QS_STATUS: usize = 499;

pub fn open_quick_settings() {
    if QS_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            QS_OPEN.store(false, Ordering::SeqCst);
            return;
        };
        let cls = w!("Win10BetterUIQuickSettingsClass");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(qs_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            cls,
            w!("Quick Settings — Win10 Better UI"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            420,
            240,
            430,
            340,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            QS_OPEN.store(false, Ordering::SeqCst);
            return;
        };

        let mut y = 14;
        btn(hwnd, ID_VOL_DN, "Vol -10%", 14, y, 122, 30);
        btn(hwnd, ID_VOL_MUTE, "Mute / Unmute", 144, y, 126, 30);
        btn(hwnd, ID_VOL_UP, "Vol +10%", 278, y, 122, 30);
        y += 38;

        btn(hwnd, ID_MEDIA_PREV, "⏮ Prev", 14, y, 122, 30);
        btn(hwnd, ID_MEDIA_PLAY, "⏯ Play / Pause", 144, y, 126, 30);
        btn(hwnd, ID_MEDIA_NEXT, "⏭ Next", 278, y, 122, 30);
        y += 38;

        btn(hwnd, ID_SNAP_L, "Snap Left", 14, y, 122, 30);
        btn(hwnd, ID_SNAP_C, "Snap Center", 144, y, 126, 30);
        btn(hwnd, ID_SNAP_R, "Snap Right", 278, y, 122, 30);
        y += 38;

        btn(hwnd, ID_CLIP_URL, "Clean URL Clip", 14, y, 122, 30);
        btn(hwnd, ID_CLIP_JSON, "Pretty JSON Clip", 144, y, 126, 30);
        btn(hwnd, ID_CLIP_LINE, "Single-Line Clip", 278, y, 122, 30);
        y += 38;

        btn(hwnd, ID_WIN_NIGHT, "Night Light", 14, y, 92, 28);
        btn(hwnd, ID_WIN_WIFI, "Wi-Fi", 112, y, 92, 28);
        btn(hwnd, ID_WIN_BT, "Bluetooth", 210, y, 92, 28);
        btn(hwnd, ID_WIN_SOUND, "Sound", 308, y, 92, 28);
        y += 40;

        let aud = audio::get_audio_state().unwrap_or_default();
        let txt = format!(
            "Volume: {}% ({})",
            aud.volume_percent,
            if aud.muted { "Muted" } else { "Active" }
        );
        let wtxt: Vec<u16> = txt.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            PCWSTR(wtxt.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            14,
            y,
            390,
            56,
            Some(hwnd),
            Some(HMENU(ID_QS_STATUS as *mut _)),
            None,
            None,
        );

        let _ = ShowWindow(hwnd, SW_SHOW);
    }
}

unsafe fn btn(parent: HWND, id: usize, label: &str, x: i32, y: i32, w: i32, h: i32) {
    let wtxt: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = CreateWindowExW(
        Default::default(),
        w!("BUTTON"),
        PCWSTR(wtxt.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        w,
        h,
        Some(parent),
        Some(HMENU(id as *mut _)),
        None,
        None,
    );
}

fn set_status(hwnd: HWND, msg: &str) {
    let wtxt: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if let Ok(lbl) = GetDlgItem(Some(hwnd), ID_QS_STATUS as i32) {
            let _ = SetWindowTextW(lbl, PCWSTR(wtxt.as_ptr()));
        }
    }
}

fn open_ms_settings(uri: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", uri])
        .spawn();
}

unsafe extern "system" fn qs_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let cfg = config_io::load_or_create_config();
            match id {
                ID_VOL_DN => {
                    if let Some(a) = audio::adjust_volume(-10) {
                        set_status(hwnd, &format!("Volume: {}%", a.volume_percent));
                    }
                }
                ID_VOL_UP => {
                    if let Some(a) = audio::adjust_volume(10) {
                        set_status(hwnd, &format!("Volume: {}%", a.volume_percent));
                    }
                }
                ID_VOL_MUTE => {
                    if let Some(a) = audio::toggle_mute() {
                        set_status(
                            hwnd,
                            &format!("Volume: {}% ({})", a.volume_percent, if a.muted { "Muted" } else { "Active" }),
                        );
                    }
                }
                ID_MEDIA_PREV => { audio::media_prev(); set_status(hwnd, "Sent Previous Track."); }
                ID_MEDIA_PLAY => { audio::media_play_pause(); set_status(hwnd, "Sent Play/Pause."); }
                ID_MEDIA_NEXT => { audio::media_next(); set_status(hwnd, "Sent Next Track."); }
                ID_SNAP_L => {
                    snap::snap_foreground_window(SnapZone::LeftHalf, cfg.snap.outer_gap, cfg.snap.inner_gap);
                    set_status(hwnd, "Snapped window to Left Half.");
                }
                ID_SNAP_C => {
                    snap::snap_foreground_window(SnapZone::CenterFocus, cfg.snap.outer_gap, cfg.snap.inner_gap);
                    set_status(hwnd, "Snapped window to Center Focus.");
                }
                ID_SNAP_R => {
                    snap::snap_foreground_window(SnapZone::RightHalf, cfg.snap.outer_gap, cfg.snap.inner_gap);
                    set_status(hwnd, "Snapped window to Right Half.");
                }
                ID_CLIP_URL | ID_CLIP_JSON | ID_CLIP_LINE => {
                    let mode = match id {
                        ID_CLIP_URL => SmartPasteMode::StripUrlTrackers,
                        ID_CLIP_JSON => SmartPasteMode::PrettyJson,
                        _ => SmartPasteMode::SingleLine,
                    };
                    if let Some(txt) = clipboard::get_clipboard_text() {
                        let cleaned = smart_paste(&txt, mode);
                        let _ = clipboard::set_clipboard_text(&cleaned);
                        set_status(hwnd, &format!("Clipboard transformed ({mode:?})."));
                    } else {
                        set_status(hwnd, "No text found on clipboard.");
                    }
                }
                ID_WIN_NIGHT => open_ms_settings("ms-settings:nightlight"),
                ID_WIN_WIFI => open_ms_settings("ms-settings:network-wifi"),
                ID_WIN_BT => open_ms_settings("ms-settings:bluetooth"),
                ID_WIN_SOUND => open_ms_settings("ms-settings:sound"),
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            QS_OPEN.store(false, Ordering::SeqCst);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
