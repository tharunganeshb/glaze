//! Running top-level window enumeration & activation.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::ProcessStatus::GetModuleBaseNameW;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
    SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_MINIMIZE, SW_RESTORE, WM_CLOSE,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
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

unsafe extern "system" fn enum_win_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<AppWindow>);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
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
    let fg = GetForegroundWindow();
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);

    out.push(AppWindow {
        hwnd: hwnd.0 as isize,
        monitor_handle: hmon.0 as isize,
        title,
        process_name,
        is_foreground: fg == hwnd,
        is_minimized: IsIconic(hwnd).as_bool(),
    });
    BOOL(1)
}

fn process_base_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, false, pid).ok()?;
        let mut buf = [0u16; 260];
        let n = GetModuleBaseNameW(h, None, &mut buf);
        let _ = windows::Win32::Foundation::CloseHandle(h);
        if n > 0 {
            Some(String::from_utf16_lossy(&buf[..n as usize]))
        } else {
            None
        }
    }
}

pub fn list_windows() -> Vec<AppWindow> {
    let mut out = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_win_proc), LPARAM(&mut out as *mut Vec<AppWindow> as isize));
    }
    out
}

pub fn focus_or_toggle(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        } else if GetForegroundWindow() == hwnd {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn close_window(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}
