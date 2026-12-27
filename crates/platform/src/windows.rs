//! Running top-level window enumeration & reliable Win10 activation.
//!
//! Glaze v5.0 fixes:
//! - Uses `PROCESS_QUERY_LIMITED_INFORMATION` + `QueryFullProcessImageNameW` so elevated windows
//!   never fall back to `"app.exe"`
//! - Captures `GetForegroundWindow()` once per pass and skips `WS_EX_NOACTIVATE` overlays
//! - Provides dedicated `activate_window()` (resolves `GetLastActivePopup`, restores if iconic,
//!   uses `SwitchToThisWindow` + `AttachThreadInput` foreground unlock, NEVER minimizes)

use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetForegroundWindow,
    GetLastActivePopup, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
    SetForegroundWindow, ShowWindow, SwitchToThisWindow, ASFW_ANY, GWL_EXSTYLE, GW_OWNER,
    SW_MINIMIZE, SW_RESTORE, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

#[derive(Clone, Debug)]
pub struct AppWindow {
    pub hwnd: isize,
    pub monitor_handle: isize,
    pub title: String,
    pub process_name: String,
    pub is_foreground: bool,
    pub is_minimized: bool,
}

struct EnumCtx {
    fg: HWND,
    out: Vec<AppWindow>,
}

unsafe extern "system" fn enum_win_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
        return BOOL(1);
    }
    if (ex & WS_EX_NOACTIVATE.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
        return BOOL(1);
    }
    if GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.0.is_null()) && (ex & WS_EX_APPWINDOW.0) == 0 {
        return BOOL(1);
    }
    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        std::mem::size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return BOOL(1);
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return BOOL(1);
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let n = GetWindowTextW(hwnd, &mut buf);
    if n <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&buf[..n as usize]);
    if title == "Program Manager" || title == "Windows Input Experience" {
        return BOOL(1);
    }

    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let process_name = process_base_name(pid).unwrap_or_else(|| "app.exe".to_string());
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);

    ctx.out.push(AppWindow {
        hwnd: hwnd.0 as isize,
        monitor_handle: hmon.0 as isize,
        title,
        process_name,
        is_foreground: ctx.fg == hwnd,
        is_minimized: IsIconic(hwnd).as_bool(),
    });
    BOOL(1)
}

fn process_base_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if ok && len > 0 {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            std::path::Path::new(&full)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        } else {
            None
        }
    }
}

pub fn list_windows() -> Vec<AppWindow> {
    let fg = unsafe { GetForegroundWindow() };
    let mut ctx = EnumCtx {
        fg,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_win_proc),
            LPARAM(&mut ctx as *mut EnumCtx as isize),
        );
    }
    ctx.out
}

/// Reliably brings `hwnd_val` (and its active owned popup if any) to foreground across Win10's
/// Foreground Lock Timeout — NEVER minimizes an already-foreground window.
pub fn activate_window(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let target = {
            let pop = GetLastActivePopup(hwnd);
            if !pop.0.is_null() && IsWindowVisible(pop).as_bool() {
                pop
            } else {
                hwnd
            }
        };
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        if SetForegroundWindow(target).as_bool() {
            return;
        }
        let cur_tid = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let attached = fg_tid != 0
            && fg_tid != cur_tid
            && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);
        SwitchToThisWindow(target, true);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
    }
}

/// Dock-icon click toggle: minimizes if already foreground, otherwise reliably activates.
pub fn focus_or_toggle(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        if IsIconic(hwnd).as_bool() {
            activate_window(hwnd_val);
        } else if GetForegroundWindow() == hwnd {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            activate_window(hwnd_val);
        }
    }
}

/// Brings one of Glaze's own popup/switcher windows reliably to keyboard foreground (bypassing
/// Win10 Foreground Lock Timeout when triggered from `WH_KEYBOARD_LL`).
pub fn force_foreground_self(hwnd: HWND) {
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        if SetForegroundWindow(hwnd).as_bool() {
            return;
        }
        let cur_tid = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let attached = fg_tid != 0
            && fg_tid != cur_tid
            && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
    }
}

pub fn close_window(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}
