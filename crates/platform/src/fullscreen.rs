//! Fullscreen & Game Auto-Yield detection (strict, zero false positives on maximized windows).
//!
//! When Glaze hides the Windows 10 taskbar, normal maximized apps (Chrome, Brave, VS Code,
//! T3 Code) expand to cover `rcMonitor`. This detector explicitly excludes maximized windows
//! (`IsZoomed`), windows with `WS_CAPTION`/`WS_THICKFRAME`, and Windows shell/desktop classes,
//! and returns the exact `HMONITOR` so only the fullscreen monitor yields.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsZoomed, GWL_STYLE,
    WS_CAPTION, WS_POPUP, WS_THICKFRAME,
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

pub fn detect_fullscreen() -> FullscreenInfo {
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
            return FullscreenInfo { state: FullscreenState::Normal, monitor_handle: None };
        }

        // Never treat a standard maximized app (Brave, T3 Code, Explorer, VS Code) as a fullscreen game!
        if IsZoomed(fg).as_bool() {
            return FullscreenInfo { state: FullscreenState::Normal, monitor_handle: None };
        }

        // Ignore desktop, taskbar, Start Menu, and Glaze's own windows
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
                    | "ApplicationFrameWindow"
                    | "Win10BetterUIGlassOverlay"
                    | "Win10BetterUIGlassPopover"
                    | "Win10BetterUIGlassPalette"
                    | "GlazeV2GlassStudio"
            ) {
                return FullscreenInfo { state: FullscreenState::Normal, monitor_handle: None };
            }
        }

        // Require true borderless fullscreen style: NO titlebar (`WS_CAPTION`) and NO resize frame (`WS_THICKFRAME`),
        // and explicitly `WS_POPUP` (games / F11 video players).
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        let has_chrome = (style & (WS_CAPTION.0 | WS_THICKFRAME.0)) != 0;
        let is_popup = (style & WS_POPUP.0) != 0;
        if has_chrome || !is_popup {
            return FullscreenInfo { state: FullscreenState::Normal, monitor_handle: None };
        }

        let mut wrc = RECT::default();
        if GetWindowRect(fg, &mut wrc).is_err() {
            return FullscreenInfo { state: FullscreenState::Normal, monitor_handle: None };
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
    FullscreenInfo { state: FullscreenState::Normal, monitor_handle: None }
}
