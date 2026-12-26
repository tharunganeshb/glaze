//! Safe low-level Windows-key interceptor (`WH_KEYBOARD_LL`) for Glaze's native Rust Start Menu.
//!
//! Only intercepts a **lone** tap of Left/Right `Win` (down + up with no other key pressed in between).
//! Every Windows chord (`Win+E`, `Win+D`, `Win+L`, `Win+R`, `Win+V`, `Win+Shift+S`, `Win+Arrows`,
//! `Win+Alt+E`, etc.) passes through 100% untouched.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN,
    VK_RWIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub const WM_APP_WIN_KEY: u32 = WM_APP + 42;

static HOOK_HANDLE: AtomicIsize = AtomicIsize::new(0);
static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static OTHER_KEY_USED: AtomicBool = AtomicBool::new(false);

pub fn install(target_hwnd: isize, enabled: bool) {
    TARGET_HWND.store(target_hwnd, Ordering::SeqCst);
    ENABLED.store(enabled, Ordering::SeqCst);
    if HOOK_HANDLE.load(Ordering::SeqCst) != 0 {
        return;
    }
    unsafe {
        let hmod = GetModuleHandleW(None).ok();
        if let Ok(hhook) = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(ll_keyboard_proc),
            hmod.map(|m| m.into()),
            0,
        ) {
            HOOK_HANDLE.store(hhook.0 as isize, Ordering::SeqCst);
        }
    }
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    if !enabled {
        WIN_DOWN.store(false, Ordering::SeqCst);
        OTHER_KEY_USED.store(false, Ordering::SeqCst);
    }
}

pub fn uninstall() {
    ENABLED.store(false, Ordering::SeqCst);
    let raw = HOOK_HANDLE.swap(0, Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(raw as *mut _));
        }
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && ENABLED.load(Ordering::Relaxed) {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
        if !injected {
            let vk = kb.vkCode as u16;
            let is_win = vk == VK_LWIN.0 || vk == VK_RWIN.0;
            let msg = wparam.0 as u32;

            if is_win {
                if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                    if !WIN_DOWN.swap(true, Ordering::SeqCst) {
                        OTHER_KEY_USED.store(false, Ordering::SeqCst);
                    }
                } else if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                    let was_down = WIN_DOWN.swap(false, Ordering::SeqCst);
                    let used_other = OTHER_KEY_USED.swap(false, Ordering::SeqCst);
                    if was_down && !used_other {
                        // Inject a harmless unassigned key (0xFF) so Windows suppresses the built-in
                        // Start Menu cleanly while still releasing the Win modifier cleanly.
                        let mask = [
                            INPUT {
                                r#type: INPUT_KEYBOARD,
                                Anonymous: INPUT_0 {
                                    ki: KEYBDINPUT {
                                        wVk: VIRTUAL_KEY(0xFF),
                                        ..Default::default()
                                    },
                                },
                            },
                            INPUT {
                                r#type: INPUT_KEYBOARD,
                                Anonymous: INPUT_0 {
                                    ki: KEYBDINPUT {
                                        wVk: VIRTUAL_KEY(0xFF),
                                        dwFlags: KEYEVENTF_KEYUP,
                                        ..Default::default()
                                    },
                                },
                            },
                        ];
                        let _ = SendInput(&mask, std::mem::size_of::<INPUT>() as i32);

                        let target = TARGET_HWND.load(Ordering::Relaxed);
                        if target != 0 {
                            let _ = PostMessageW(
                                Some(HWND(target as *mut _)),
                                WM_APP_WIN_KEY,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            } else if WIN_DOWN.load(Ordering::Relaxed) && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN)
            {
                OTHER_KEY_USED.store(true, Ordering::SeqCst);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}
