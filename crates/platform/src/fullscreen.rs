//! Fullscreen & Game Auto-Yield detection (Glaze v5.0).
//!
//! Catches true borderless fullscreen apps (Chrome/Brave/Edge F11 & YouTube fullscreen,
//! VLC/MPV, DX11/DX12/Vulkan borderless games, UWP fullscreen media/games, plus user-configured
//! `game_processes`) while NEVER falsely triggering on normal maximized desktop apps.

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    GWL_STYLE, WS_CAPTION, WS_THICKFRAME,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FullscreenState {
    Normal,
    FullscreenApp,
    Direct3DGame,
    PresentationMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullscreenInfo {
    pub state: FullscreenState,
    pub monitor_handle: Option<isize>,
}

impl FullscreenInfo {
    pub fn should_yield_on(self, monitor_handle: isize) -> bool {
        if matches!(self.state, FullscreenState::Normal) {
            return false;
        }
        match self.monitor_handle {
            Some(hm) => hm == monitor_handle,
            None => true,
        }
    }
}

fn fg_exe_name_lower(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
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
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
}

pub fn detect_fullscreen() -> FullscreenInfo {
    detect_fullscreen_with_games(&[])
}

pub fn detect_fullscreen_with_games(game_processes: &[String]) -> FullscreenInfo {
    unsafe {
        let fg = GetForegroundWindow();
        let fg_mon = if !fg.0.is_null() {
            Some(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST).0 as isize)
        } else {
            None
        };

        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return FullscreenInfo {
                    state: FullscreenState::Direct3DGame,
                    monitor_handle: fg_mon,
                };
            }
            if state == QUNS_PRESENTATION_MODE {
                return FullscreenInfo {
                    state: FullscreenState::PresentationMode,
                    monitor_handle: fg_mon,
                };
            }
        }

        if fg.0.is_null() {
            return FullscreenInfo {
                state: FullscreenState::Normal,
                monitor_handle: None,
            };
        }

        // Check explicit user-configured game_processes list first
        if !game_processes.is_empty() {
            if let Some(exe) = fg_exe_name_lower(fg) {
                if game_processes
                    .iter()
                    .any(|g| g.trim().eq_ignore_ascii_case(&exe))
                {
                    return FullscreenInfo {
                        state: FullscreenState::Direct3DGame,
                        monitor_handle: fg_mon,
                    };
                }
            }
        }

        // Ignore desktop, taskbar, and Glaze's own windows (NOTE: do NOT blindly exclude
        // ApplicationFrameWindow so UWP fullscreen videos/games still yield cleanly!)
        let mut cls_buf = [0u16; 96];
        let clen = GetClassNameW(fg, &mut cls_buf);
        if clen > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "Win10BetterUIGlassOverlay"
                    | "Win10BetterUIGlassPopover"
                    | "Win10BetterUIGlassPalette"
                    | "Win10BetterUISwitcher"
                    | "GlazeV2GlassStudio"
            ) {
                return FullscreenInfo {
                    state: FullscreenState::Normal,
                    monitor_handle: None,
                };
            }
        }

        // True borderless fullscreen check: NO full WS_CAPTION titlebar AND NO WS_THICKFRAME resize border.
        // Works for Chrome/Brave/Edge F11, YouTube fullscreen, VLC/MPV, Electron, UWP, and borderless games!
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        let has_titlebar = (style & WS_CAPTION.0) == WS_CAPTION.0;
        let has_resize_frame = (style & WS_THICKFRAME.0) != 0;
        if has_titlebar || has_resize_frame {
            return FullscreenInfo {
                state: FullscreenState::Normal,
                monitor_handle: None,
            };
        }

        let mut wrc = RECT::default();
        if GetWindowRect(fg, &mut wrc).is_err() {
            return FullscreenInfo {
                state: FullscreenState::Normal,
                monitor_handle: None,
            };
        }
        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut minfo = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut minfo).as_bool() {
            let m = minfo.rcMonitor;
            let exact_cover = wrc.left <= m.left
                && wrc.top <= m.top
                && wrc.right >= m.right
                && wrc.bottom >= m.bottom;
            if exact_cover && (m.right - m.left) > 300 && (m.bottom - m.top) > 300 {
                return FullscreenInfo {
                    state: FullscreenState::FullscreenApp,
                    monitor_handle: Some(hmon.0 as isize),
                };
            }
        }
    }
    FullscreenInfo {
        state: FullscreenState::Normal,
        monitor_handle: None,
    }
}
