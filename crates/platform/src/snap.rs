//! Windows 10 Window Snapping & Tiling engine with DWM invisible-border compensation.

use crate::monitors::monitor_work_area_for_hwnd;
use win10ui_core::snap::{compute_snap_rect, SnapZone};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_RESTORE,
};

/// Snaps the current foreground window into `zone` with `outer_gap` and `inner_gap`.
pub fn snap_foreground_window(zone: SnapZone, outer_gap: i32, inner_gap: i32) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        let Some(work_area) = monitor_work_area_for_hwnd(hwnd) else {
            return false;
        };
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }

        let target = compute_snap_rect(work_area, zone, outer_gap, inner_gap);

        // Compensate for Windows 10's invisible 7px DWM drop-shadow resize borders
        let (mut pad_l, mut pad_t, mut pad_r, mut pad_b) = (0, 0, 0, 0);
        let mut wr = RECT::default();
        let mut ext = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_ok()
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut ext as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
        {
            pad_l = ext.left - wr.left;
            pad_t = ext.top - wr.top;
            pad_r = wr.right - ext.right;
            pad_b = wr.bottom - ext.bottom;
        }

        let x = target.left - pad_l;
        let y = target.top - pad_t;
        let w = (target.width() + pad_l + pad_r).max(120);
        let h = (target.height() + pad_t + pad_b).max(120);

        SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE).is_ok()
    }
}
