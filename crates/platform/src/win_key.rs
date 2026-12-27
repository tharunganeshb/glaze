//! Safe, dedicated-thread low-level keyboard interceptor (`WH_KEYBOARD_LL`) for Glaze v5.0:
//! 1. Runs on its OWN zero-I/O message-loop thread so UI painting/I/O can NEVER stall OS keyboard
//!    input or trigger Windows 10's silent `LowLevelHooksTimeout` unhooking.
//! 2. Lone `Win` key tap -> Glaze native Start Menu (suppresses native Win10 Start reliably by
//!    consuming `VK_LWIN`/`VK_RWIN` UP and injecting clean dummy mask off-hook; passes all `Win+*`
//!    and `Ctrl/Alt/Shift+Win` chords untouched).
//! 3. `Alt+Tab` / `Alt+Shift+Tab` -> Glaze Glassmorphism live-thumbnail Window Switcher
//!    (skips `Ctrl+Alt+Tab`, consumes `Tab` UP, suppresses Alt menu-bar activation, and self-heals
//!    stuck flags via live `GetAsyncKeyState` across elevated windows / `Win+L` / UAC!).

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LMENU, VK_LWIN, VK_MENU, VK_RMENU, VK_RWIN, VK_SHIFT,
    VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_ALTDOWN, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub const WM_APP_WIN_KEY: u32 = WM_APP + 42;
pub const WM_APP_ALT_TAB: u32 = WM_APP + 43;
pub const WM_APP_ALT_RELEASE: u32 = WM_APP + 44;

const WM_THREAD_MASK_WIN: u32 = WM_APP + 90;
const WM_THREAD_MASK_ALT: u32 = WM_APP + 91;

static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static ENABLED_WIN: AtomicBool = AtomicBool::new(false);
static ENABLED_ALT_TAB: AtomicBool = AtomicBool::new(false);
static ALT_TAB_ACTIVE: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static OTHER_KEY_USED: AtomicBool = AtomicBool::new(false);

fn key_down_async(vk: VIRTUAL_KEY) -> bool {
    unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
}

fn spawn_hook_thread_if_needed() {
    if HOOK_THREAD_ID.load(Ordering::SeqCst) != 0 {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("glaze-kbd-hook".into())
        .spawn(|| unsafe {
            let tid = GetCurrentThreadId();
            if HOOK_THREAD_ID
                .compare_exchange(0, tid, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }
            let hmod = GetModuleHandleW(None).ok();
            let hook = match SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(ll_keyboard_proc),
                hmod.map(|m| m.into()),
                0,
            ) {
                Ok(h) => h,
                Err(_) => {
                    HOOK_THREAD_ID.store(0, Ordering::SeqCst);
                    return;
                }
            };

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                match msg.message {
                    WM_THREAD_MASK_WIN => {
                        let vk = VIRTUAL_KEY(msg.wParam.0 as u16);
                        send_mask_and_up(vk);
                    }
                    WM_THREAD_MASK_ALT => {
                        let vk = VIRTUAL_KEY(msg.wParam.0 as u16);
                        send_mask_and_up(vk);
                    }
                    _ => {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }

            let _ = UnhookWindowsHookEx(hook);
            HOOK_THREAD_ID.store(0, Ordering::SeqCst);
        });
}

/// Sends a harmless `0xFF` mask key followed by clean `KEYUP` for `vk` OUTSIDE the hook callback,
/// preventing Windows 10 from opening native Start or activating classic Win32 app menu bars.
unsafe fn send_mask_and_up(vk: VIRTUAL_KEY) {
    let seq = [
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
    let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
}

pub fn install(target_hwnd: isize, enable_win: bool, enable_alt_tab: bool) {
    TARGET_HWND.store(target_hwnd, Ordering::SeqCst);
    ENABLED_WIN.store(enable_win, Ordering::SeqCst);
    ENABLED_ALT_TAB.store(enable_alt_tab, Ordering::SeqCst);
    if enable_win || enable_alt_tab {
        spawn_hook_thread_if_needed();
    }
}

pub fn set_enabled(enable_win: bool, enable_alt_tab: bool) {
    ENABLED_WIN.store(enable_win, Ordering::SeqCst);
    ENABLED_ALT_TAB.store(enable_alt_tab, Ordering::SeqCst);
    if !enable_win {
        WIN_DOWN.store(false, Ordering::SeqCst);
        OTHER_KEY_USED.store(false, Ordering::SeqCst);
    }
    if !enable_alt_tab {
        ALT_TAB_ACTIVE.store(false, Ordering::SeqCst);
    }
    if enable_win || enable_alt_tab {
        spawn_hook_thread_if_needed();
    }
}

pub fn clear_alt_tab_active() {
    ALT_TAB_ACTIVE.store(false, Ordering::SeqCst);
}

pub fn uninstall() {
    ENABLED_WIN.store(false, Ordering::SeqCst);
    ENABLED_ALT_TAB.store(false, Ordering::SeqCst);
    ALT_TAB_ACTIVE.store(false, Ordering::SeqCst);
    WIN_DOWN.store(false, Ordering::SeqCst);
    OTHER_KEY_USED.store(false, Ordering::SeqCst);
    let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
        if !injected {
            let vk = kb.vkCode as u16;
            let msg = wparam.0 as u32;
            let target = TARGET_HWND.load(Ordering::Relaxed);
            let tid = HOOK_THREAD_ID.load(Ordering::Relaxed);

            // 1. Alt+Tab / Alt+Shift+Tab interception for Glaze Glassmorphism Window Switcher
            if ENABLED_ALT_TAB.load(Ordering::Relaxed) && target != 0 {
                let alt_down = (kb.flags.0 & LLKHF_ALTDOWN.0) != 0;
                let ctrl_down = key_down_async(VK_CONTROL);

                if vk == VK_TAB.0 && alt_down && !ctrl_down {
                    if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                        ALT_TAB_ACTIVE.store(true, Ordering::SeqCst);
                        let shift = key_down_async(VK_SHIFT);
                        let _ = PostMessageW(
                            Some(HWND(target as *mut _)),
                            WM_APP_ALT_TAB,
                            WPARAM(if shift { 1 } else { 0 }),
                            LPARAM(0),
                        );
                        return LRESULT(1);
                    } else if (msg == WM_KEYUP || msg == WM_SYSKEYUP)
                        && ALT_TAB_ACTIVE.load(Ordering::Relaxed)
                    {
                        // Also consume Tab UP so foreground app never receives orphan Tab UP
                        return LRESULT(1);
                    }
                }

                if (vk == VK_LMENU.0 || vk == VK_RMENU.0)
                    && (msg == WM_KEYUP || msg == WM_SYSKEYUP)
                    && ALT_TAB_ACTIVE.swap(false, Ordering::SeqCst)
                {
                    let _ = PostMessageW(
                        Some(HWND(target as *mut _)),
                        WM_APP_ALT_RELEASE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                    if tid != 0 {
                        let _ = PostThreadMessageW(tid, WM_THREAD_MASK_ALT, WPARAM(vk as usize), LPARAM(0));
                    }
                    return LRESULT(1);
                }

                if vk == VK_ESCAPE.0
                    && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN)
                    && ALT_TAB_ACTIVE.load(Ordering::Relaxed)
                {
                    // Self-heal: if Alt is no longer physically down (e.g. lost over UAC/Admin),
                    // clear stale flag and DO NOT swallow Escape globally!
                    if !key_down_async(VK_MENU) {
                        ALT_TAB_ACTIVE.store(false, Ordering::SeqCst);
                    } else if ALT_TAB_ACTIVE.swap(false, Ordering::SeqCst) {
                        let _ = PostMessageW(
                            Some(HWND(target as *mut _)),
                            WM_APP_ALT_RELEASE,
                            WPARAM(1), // cancel
                            LPARAM(0),
                        );
                        return LRESULT(1);
                    }
                }
            }

            // 2. Lone Win-key tap interception for Glaze native Start Menu
            if ENABLED_WIN.load(Ordering::Relaxed) {
                let is_win = vk == VK_LWIN.0 || vk == VK_RWIN.0;
                if is_win {
                    if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                        if !WIN_DOWN.swap(true, Ordering::SeqCst) {
                            // If Ctrl/Alt/Shift was ALREADY held, this is a chord (not a lone tap)
                            let any_mod = key_down_async(VK_CONTROL)
                                || key_down_async(VK_MENU)
                                || key_down_async(VK_SHIFT);
                            OTHER_KEY_USED.store(any_mod, Ordering::SeqCst);
                        }
                    } else if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                        let was_down = WIN_DOWN.swap(false, Ordering::SeqCst);
                        let used_other = OTHER_KEY_USED.swap(false, Ordering::SeqCst);
                        if was_down && !used_other {
                            if target != 0 {
                                let _ = PostMessageW(
                                    Some(HWND(target as *mut _)),
                                    WM_APP_WIN_KEY,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                            if tid != 0 {
                                let _ = PostThreadMessageW(
                                    tid,
                                    WM_THREAD_MASK_WIN,
                                    WPARAM(vk as usize),
                                    LPARAM(0),
                                );
                            }
                            // Consume raw Win UP so Windows 10 native Start NEVER races ahead of mask!
                            return LRESULT(1);
                        }
                    }
                } else if WIN_DOWN.load(Ordering::Relaxed)
                    && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN)
                {
                    // Self-heal stale WIN_DOWN after Win+L / UAC
                    if !key_down_async(VK_LWIN) && !key_down_async(VK_RWIN) {
                        WIN_DOWN.store(false, Ordering::SeqCst);
                        OTHER_KEY_USED.store(false, Ordering::SeqCst);
                    } else {
                        OTHER_KEY_USED.store(true, Ordering::SeqCst);
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

#[allow(dead_code)]
fn _unused_hook(_: HHOOK) {}
