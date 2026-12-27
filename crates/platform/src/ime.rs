//! Active Keyboard Input Language / IME indicator & click-to-cycle helper (Glaze v5.0).
//!
//! Uses `GetGUIThreadInfo` (works inside UWP `ApplicationFrameWindow` apps) and
//! `GetLocaleInfoW(LOCALE_SISO639LANGNAME2)` so every Windows language displays its true 3-letter ISO code.

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME2};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VK_LWIN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, GUITHREADINFO,
    WM_INPUTLANGCHANGEREQUEST,
};

const INPUTLANGCHANGE_FORWARD: usize = 0x0002;

/// Returns a crisp 3-letter ISO code for the focused window's active keyboard layout (`ENG`, `HIN`, `DEU`, etc.).
pub fn current_layout_code() -> String {
    unsafe {
        let mut gti = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let tid = if GetGUIThreadInfo(0, &mut gti).is_ok() && !gti.hwndFocus.0.is_null() {
            GetWindowThreadProcessId(gti.hwndFocus, None)
        } else {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, None)
            }
        };
        let hkl = GetKeyboardLayout(tid);
        let lang_id = (hkl.0 as usize & 0xFFFF) as u32;
        let mut buf = [0u16; 16];
        let n = GetLocaleInfoW(lang_id, LOCALE_SISO639LANGNAME2, Some(&mut buf));
        if n > 1 {
            let code = String::from_utf16_lossy(&buf[..(n as usize - 1)])
                .trim()
                .to_ascii_uppercase();
            if !code.is_empty() {
                return code.chars().take(3).collect();
            }
        }
        "ENG".to_string()
    }
}

/// Cycles to the next installed keyboard layout reliably (works across UWP/TSF & elevated windows).
pub fn cycle_keyboard_layout() {
    unsafe {
        let mut gti = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let target = if GetGUIThreadInfo(0, &mut gti).is_ok() && !gti.hwndFocus.0.is_null() {
            gti.hwndFocus
        } else {
            GetForegroundWindow()
        };
        if !target.0.is_null()
            && PostMessageW(
                Some(target),
                WM_INPUTLANGCHANGEREQUEST,
                WPARAM(INPUTLANGCHANGE_FORWARD),
                LPARAM(0),
            )
            .is_ok()
        {
            return;
        }
        // Fallback: Win+Space (handled by Windows input shell even on elevated/UWP windows)
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_SPACE,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_SPACE,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
