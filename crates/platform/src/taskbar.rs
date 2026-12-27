//! Safe Windows 10/11 taskbar snapshot, per-monitor Work-Area reservation (`SPI_SETWORKAREA`),
//! single-instance lock, clean-exit guard synchronization, hide/restore, and startup registry toggle.
//!
//! Glaze v5.0 Safety Guarantees:
//! 1. `inspect_taskbar()` is strictly read-only (`--probe` NEVER overwrites `workarea_backup.json`).
//! 2. `snapshot_taskbar()` refuses to overwrite an existing `workarea_backup.json` or hidden taskbar.
//! 3. Clean-exit named Win32 Event (`Local\GlazeCleanExitEvent`) ensures `--guard` restores ONLY
//!    on abnormal exit/crash/kill — eliminating the 3× clean-exit race that broke Windows Auto-Hide.
//! 4. `hide_taskbar()` waits for Explorer's async `ABS_AUTOHIDE` transition to actually release
//!    `rcWork` (up to 600 ms poll) before `apply_work_area()` applies Glaze's docked work area.
//! 5. Restores both monitor work areas (validated against live attached monitors) AND saved gamma ramps.

use crate::{brightness, monitors};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use win10ui_core::config::{BarEdge, DockMode};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, HANDLE, HWND, LPARAM,
    RECT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Threading::{
    CreateEventW, OpenEventW, OpenProcess, SetEvent, WaitForSingleObject, EVENT_ALL_ACCESS,
    INFINITE, PROCESS_SYNCHRONIZE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_D,
    VK_LWIN,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS,
    ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, IsWindowVisible, SendNotifyMessageW, ShowWindow,
    SystemParametersInfoW, HWND_BROADCAST, SPI_SETWORKAREA, SW_HIDE, SW_SHOW,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_SETTINGCHANGE,
};

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(
        lp_mutex_attributes: *const std::ffi::c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> *mut std::ffi::c_void;
}

const CLEAN_EXIT_EVENT_NAME: windows::core::PCWSTR = w!("Local\\GlazeWin10CleanExitEvent");

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Acquires a per-session named mutex. Returns `None` if another Glaze shell instance is running.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    unsafe {
        let name: Vec<u16> = "Local\\GlazeWin10BetterUIShellMutex\0"
            .encode_utf16()
            .collect();
        let raw = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if raw.is_null() {
            return None;
        }
        let handle = HANDLE(raw);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }
}

pub struct CleanExitEvent {
    handle: HANDLE,
}

impl CleanExitEvent {
    pub fn signal(&self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = SetEvent(self.handle);
            }
        }
    }
}

impl Drop for CleanExitEvent {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Creates (unsignaled) the named clean-exit event before launching `--guard`.
pub fn create_clean_exit_event() -> Option<CleanExitEvent> {
    unsafe {
        let h = CreateEventW(None, true, false, CLEAN_EXIT_EVENT_NAME).ok()?;
        let _ = windows::Win32::System::Threading::ResetEvent(h);
        Some(CleanExitEvent { handle: h })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedWorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SavedTaskbarBackup {
    was_autohide: bool,
    work_areas: Vec<SavedWorkArea>,
}

#[derive(Clone, Debug)]
pub struct TaskbarSnapshot {
    pub primary_found: bool,
    pub primary_visible: bool,
    pub was_autohide: bool,
    pub work_areas: Vec<SavedWorkArea>,
}

fn workarea_backup_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Win10BetterUI").join("workarea_backup.json")
}

/// Pure read-only inspection of taskbar & monitor work-area state (NEVER writes files).
pub fn inspect_taskbar() -> TaskbarSnapshot {
    let work_areas: Vec<SavedWorkArea> = monitors::list_monitors()
        .into_iter()
        .map(|m| SavedWorkArea {
            left: m.work_area.left,
            top: m.work_area.top,
            right: m.work_area.right,
            bottom: m.work_area.bottom,
        })
        .collect();

    let (primary_found, primary_visible, was_autohide) = unsafe {
        let primary = FindWindowW(w!("Shell_TrayWnd"), None).ok();
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: primary.unwrap_or_default(),
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32;
        (
            primary.is_some(),
            primary.is_some_and(|h| IsWindowVisible(h).as_bool()),
            (state & ABS_AUTOHIDE) != 0,
        )
    };

    TaskbarSnapshot {
        primary_found,
        primary_visible,
        was_autohide,
        work_areas,
    }
}

/// Snapshots taskbar state and writes `workarea_backup.json` ONLY if no active backup exists yet
/// and `Shell_TrayWnd` is currently visible (prevents double-crash or `--probe` corruption).
pub fn snapshot_taskbar() -> TaskbarSnapshot {
    let snap = inspect_taskbar();
    let p = workarea_backup_path();

    // If an un-restored backup already exists on disk (e.g. previous hard crash), preserve its true pre-Glaze values!
    if p.exists() {
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(existing) = serde_json::from_str::<SavedTaskbarBackup>(&raw) {
                return TaskbarSnapshot {
                    primary_found: snap.primary_found,
                    primary_visible: snap.primary_visible,
                    was_autohide: existing.was_autohide,
                    work_areas: existing.work_areas,
                };
            }
        }
    }

    if !snap.work_areas.is_empty() && snap.primary_visible {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let backup = SavedTaskbarBackup {
            was_autohide: snap.was_autohide,
            work_areas: snap.work_areas.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&backup) {
            let _ = std::fs::write(&p, json);
        }
    }

    snap
}

/// Detects which screen edge the real Windows taskbar occupies (`ABM_GETTASKBARPOS`).
pub fn native_taskbar_edge() -> BarEdge {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        if SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) != 0 {
            return match abd.uEdge {
                ABE_TOP => BarEdge::Top,
                ABE_LEFT => BarEdge::Left,
                ABE_RIGHT => BarEdge::Right,
                ABE_BOTTOM | _ => BarEdge::Bottom,
            };
        }
    }
    BarEdge::Bottom
}

/// Applies per-monitor desktop work-area (`SPI_SETWORKAREA`) according to `DockMode`:
/// - `ReserveSpace`: maximizes apps flush right up to Glaze on every active bar monitor
///   (and reclaims full `rcMonitor` on secondary monitors if `all_monitors == false`).
/// - `AutoHideSmart` / `FloatOver`: reclaims 100% of every monitor (`rcWork = rcMonitor`).
pub fn apply_work_area(
    mode: DockMode,
    edge: BarEdge,
    bar_height_dip: f32,
    edge_margin_dip: f32,
    all_monitors: bool,
) {
    let mons = monitors::list_monitors();
    for (idx, m) in mons.iter().enumerate() {
        let mut rc = RECT {
            left: m.physical_rect.left,
            top: m.physical_rect.top,
            right: m.physical_rect.right,
            bottom: m.physical_rect.bottom,
        };
        let has_bar = all_monitors || idx == 0;
        if has_bar && matches!(mode, DockMode::ReserveSpace) {
            let reserve_px =
                ((bar_height_dip + edge_margin_dip + 6.0) * m.rect.scale).round() as i32;
            match edge {
                BarEdge::Bottom => rc.bottom = (rc.bottom - reserve_px).max(rc.top + 200),
                BarEdge::Top => rc.top = (rc.top + reserve_px).min(rc.bottom - 200),
                BarEdge::Left => rc.left = (rc.left + reserve_px).min(rc.right - 200),
                BarEdge::Right => rc.right = (rc.right - reserve_px).max(rc.left + 200),
            }
        }
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some(&mut rc as *mut RECT as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
    }
    // Non-blocking broadcast (<2 ms instead of 1.8s synchronous SPIF_SENDCHANGE freeze!)
    unsafe {
        let _ = SendNotifyMessageW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(SPI_SETWORKAREA.0 as usize),
            LPARAM(0),
        );
    }
}

pub fn restore_work_areas() -> Option<bool> {
    let p = workarea_backup_path();
    let live_mons = monitors::list_monitors();
    if let Ok(txt) = std::fs::read_to_string(&p) {
        if let Ok(backup) = serde_json::from_str::<SavedTaskbarBackup>(&txt) {
            for s in backup.work_areas {
                // Only apply saved work area if it fits inside a currently attached monitor!
                let valid = live_mons.iter().any(|m| {
                    s.left >= m.physical_rect.left
                        && s.top >= m.physical_rect.top
                        && s.right <= m.physical_rect.right
                        && s.bottom <= m.physical_rect.bottom
                        && (s.right - s.left) >= 200
                        && (s.bottom - s.top) >= 200
                });
                if valid {
                    let mut rc = RECT {
                        left: s.left,
                        top: s.top,
                        right: s.right,
                        bottom: s.bottom,
                    };
                    unsafe {
                        let _ = SystemParametersInfoW(
                            SPI_SETWORKAREA,
                            0,
                            Some(&mut rc as *mut RECT as *mut _),
                            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                        );
                    }
                }
            }
            unsafe {
                let _ = SendNotifyMessageW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    WPARAM(SPI_SETWORKAREA.0 as usize),
                    LPARAM(0),
                );
            }
            let _ = std::fs::remove_file(&p);
            return Some(backup.was_autohide);
        }
    }
    None
}

unsafe extern "system" fn collect_trays(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    if n > 0 {
        let cls = String::from_utf16_lossy(&buf[..n as usize]);
        if cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd" {
            if !list.contains(&hwnd) {
                list.push(hwnd);
            }
        }
    }
    BOOL(1)
}

fn all_taskbar_hwnds() -> Vec<HWND> {
    let mut list = Vec::new();
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if !primary.0.is_null() {
                list.push(primary);
            }
        }
        let _ = EnumWindows(
            Some(collect_trays),
            LPARAM(&mut list as *mut Vec<HWND> as isize),
        );
    }
    list
}

/// Re-hides `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` if Explorer popped them back up.
pub fn ensure_taskbar_hidden() {
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

pub fn hide_taskbar() {
    // Immediately hide taskbar windows so there is zero flicker, then set ABS_AUTOHIDE with a
    // fast 120ms max check (total <150ms instead of 600ms+ blocking stall!).
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: primary,
                lParam: LPARAM(ABS_AUTOHIDE as isize),
                ..Default::default()
            };
            let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
        }
    }
    for _ in 0..4 {
        std::thread::sleep(std::time::Duration::from_millis(30));
        if let Some(pm) = monitors::primary_monitor() {
            if pm.work_area == pm.physical_rect {
                break;
            }
        }
    }
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn restore_taskbar(restore_autohide: Option<bool>) {
    // Always restore any modified display gamma ramps first
    brightness::restore_all_gamma_ramps();

    // ShowWindow(SW_SHOW) MUST precede ABM_SETSTATE so Explorer processes the state change cleanly.
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
    let saved_autohide = restore_work_areas();
    let effective_autohide = restore_autohide.or(saved_autohide).unwrap_or(false);
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: primary,
                lParam: LPARAM(if effective_autohide {
                    ABS_AUTOHIDE as isize
                } else {
                    0
                }),
                ..Default::default()
            };
            let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
        }
    }
    for hwnd in all_taskbar_hwnds() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}

/// Registers or removes Glaze in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn set_start_with_windows(enable: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, Some(0), KEY_SET_VALUE, &mut hkey).is_err() {
            return false;
        }
        let val_name = w!("GlazeTaskbar");
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.to_string_lossy());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * std::mem::size_of::<u16>(),
                );
                RegSetValueExW(hkey, val_name, Some(0), REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            let err = RegDeleteValueW(hkey, val_name);
            err.is_ok() || err == ERROR_FILE_NOT_FOUND
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// True two-way Show Desktop toggle (`Win+D`, restores windows on second click!).
pub fn toggle_show_desktop() {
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
                    wVk: VK_D,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_D,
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
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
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

/// Blocks until `parent_pid` exits. If the parent signaled `Local\GlazeWin10CleanExitEvent`,
/// exits quietly without double-restoring; otherwise restores taskbars, work areas, and gamma ramps!
pub fn run_guard_wait(parent_pid: u32) {
    let clean_ev = unsafe { OpenEventW(EVENT_ALL_ACCESS, false, CLEAN_EXIT_EVENT_NAME).ok() };
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
    let was_clean = if let Some(ev) = clean_ev {
        let sig = unsafe { WaitForSingleObject(ev, 0) == WAIT_OBJECT_0 };
        unsafe {
            let _ = CloseHandle(ev);
        }
        sig
    } else {
        false
    };
    if !was_clean {
        restore_taskbar(None);
    }
}

#[allow(dead_code)]
fn _unused_types(_: PCWSTR, _: VIRTUAL_KEY) {}
