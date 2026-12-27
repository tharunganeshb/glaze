//! Multi-monitor desktop pixel eyedropper using `BitBlt` into a 1×1 32-bpp DIB section
//! (works cleanly across ALL monitors including negative virtual-screen coordinates).

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// Samples the pixel at `(x, y)` in virtual desktop coordinates across any monitor -> `#RRGGBB`.
pub fn pick_color_at(x: i32, y: i32) -> Option<String> {
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(None, screen_dc);
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 1,
                biHeight: -1,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(hbm) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return None;
        };
        let old = SelectObject(mem_dc, hbm.into());
        let ok = BitBlt(mem_dc, 0, 0, 1, 1, Some(screen_dc), x, y, SRCCOPY).is_ok();
        let _ = GdiFlush();
        let res = if ok && !bits.is_null() {
            let bgra = std::slice::from_raw_parts(bits as *const u8, 4);
            Some(format!("#{:02X}{:02X}{:02X}", bgra[2], bgra[1], bgra[0]))
        } else {
            None
        };
        SelectObject(mem_dc, old);
        let _ = DeleteObject(hbm.into());
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        res
    }
}

/// Samples the pixel currently under the mouse cursor across any monitor -> `#RRGGBB`.
pub fn pick_color_at_cursor() -> Option<String> {
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt).ok()?;
        pick_color_at(pt.x, pt.y)
    }
}
