//! Multi-monitor and per-monitor DPI enumeration (deterministic secondary monitor ordering).

use win10ui_core::layout::{IntRect, MonitorRect};
use windows::core::BOOL;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub handle: isize,
    pub is_primary: bool,
    pub rect: MonitorRect,
    pub physical_rect: IntRect,
    pub work_area: IntRect,
    pub dpi: u32,
}

unsafe extern "system" fn enum_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut info).as_bool() {
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let scale = (dpi_x as f32 / 96.0).max(1.0);
        let rc = info.rcMonitor;
        let wa = info.rcWork;
        list.push(MonitorInfo {
            handle: hmon.0 as isize,
            is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
            rect: MonitorRect {
                x: rc.left as f32 / scale,
                y: rc.top as f32 / scale,
                width: (rc.right - rc.left) as f32 / scale,
                height: (rc.bottom - rc.top) as f32 / scale,
                scale,
            },
            physical_rect: IntRect {
                left: rc.left,
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            },
            work_area: IntRect {
                left: wa.left,
                top: wa.top,
                right: wa.right,
                bottom: wa.bottom,
            },
            dpi: dpi_x,
        });
    }
    BOOL(1)
}

pub fn list_monitors() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_proc),
            LPARAM(&mut list as *mut Vec<MonitorInfo> as isize),
        );
    }
    list.sort_by_key(|m| (!m.is_primary, m.physical_rect.left, m.physical_rect.top));
    list
}

pub fn primary_monitor() -> Option<MonitorInfo> {
    list_monitors().into_iter().next()
}

pub fn monitor_work_area_for_hwnd(hwnd: windows::Win32::Foundation::HWND) -> Option<IntRect> {
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let wa = info.rcWork;
            Some(IntRect {
                left: wa.left,
                top: wa.top,
                right: wa.right,
                bottom: wa.bottom,
            })
        } else {
            None
        }
    }
}
