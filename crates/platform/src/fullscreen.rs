//! Fullscreen & Game Auto-Yield detection (surpasses Smooth's untested fullscreen behavior).

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FullscreenState {
    Normal,
    FullscreenApp,
    Direct3DGame,
    PresentationMode,
}

impl FullscreenState {
    pub fn should_yield(self) -> bool {
        !matches!(self, FullscreenState::Normal)
    }
}

pub fn detect_fullscreen() -> FullscreenState {
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return FullscreenState::Direct3DGame;
            }
            if state == QUNS_PRESENTATION_MODE {
                return FullscreenState::PresentationMode;
            }
            if state == QUNS_BUSY {
                return FullscreenState::FullscreenApp;
            }
        }

        // Secondary geometric check for borderless fullscreen games/videos
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return FullscreenState::Normal;
        }
        let mut wrc = RECT::default();
        if GetWindowRect(fg, &mut wrc).is_err() {
            return FullscreenState::Normal;
        }
        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut minfo = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut minfo).as_bool() {
            let m = minfo.rcMonitor;
            let covers = wrc.left <= m.left
                && wrc.top <= m.top
                && wrc.right >= m.right
                && wrc.bottom >= m.bottom;
            if covers && (m.right - m.left) > 300 && (m.bottom - m.top) > 300 {
                return FullscreenState::FullscreenApp;
            }
        }
    }
    FullscreenState::Normal
}
