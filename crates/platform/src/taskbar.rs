//! Safe Windows 10/11 taskbar snapshot, hide/restore, and watchdog guard.
//!
//! Safety guarantee:
//! 1. `--try` mode NEVER hides the taskbar.
//! 2. Real mode saves taskbar state first, spawns a lightweight `--guard <pid>`
//!    process that blocks on `WaitForSingleObject(parent_handle, INFINITE)`, and
//!    unconditionally restores `Shell_TrayWnd` + `Shell_SecondaryTrayWnd` if the
//!    main process exits, crashes, or is killed in Task Manager.
//! 3. `--restore` always restores the taskbar immediately.

use windows::core::{w, BOOL};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOW,
};

#[derive(Clone, Debug)]
pub struct TaskbarSnapshot {
    pub primary_found: bool,
    pub primary_visible: bool,
    pub was_autohide: bool,
}

pub fn snapshot_taskbar() -> TaskbarSnapshot {
    unsafe {
        let primary = FindWindowW(w!("Shell_TrayWnd"), None).ok();
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: primary.unwrap_or_default(),
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32;
        TaskbarSnapshot {
            primary_found: primary.is_some(),
            primary_visible: primary.is_some_and(|h| IsWindowVisible(h).as_bool()),
            was_autohide: (state & ABS_AUTOHIDE) != 0,
        }
    }
}

unsafe extern "system" fn collect_trays(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    if n > 0 {
        let cls = String::from_utf16_lossy(&buf[..n as usize]);
        if cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd" {
            list.push(hwnd);
        }
    }
    BOOL(1)
}

fn all_taskbar_hwnds() -> Vec<HWND> {
    let mut list = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_trays), LPARAM(&mut list as *mut Vec<HWND> as isize));
    }
    list
}

pub fn hide_taskbar() {
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn restore_taskbar(restore_autohide: Option<bool>) {
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
    if let Some(auto_hide) = restore_autohide {
        unsafe {
            if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: primary,
                    lParam: LPARAM(if auto_hide { ABS_AUTOHIDE as isize } else { 0 }),
                    ..Default::default()
                };
                let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
            }
        }
    }
}

/// Spawns a detached `--guard <current_pid>` watchdog using the current executable.
pub fn spawn_guard() -> std::io::Result<std::process::Child> {
    let exe = std::env::current_exe()?;
    let pid = std::process::id();
    std::process::Command::new(exe)
        .arg("--guard")
        .arg(pid.to_string())
        .spawn()
}

/// Blocks until `parent_pid` exits (cleanly or killed), then restores the taskbar.
pub fn run_guard_wait(parent_pid: u32) {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
    restore_taskbar(None);
}
