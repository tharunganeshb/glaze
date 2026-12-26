//! Instant desktop pixel eyedropper (`GetCursorPos` + `GetPixel`).

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// Samples the pixel currently under the mouse cursor and returns `#RRGGBB`.
pub fn pick_color_at_cursor() -> Option<String> {
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt).ok()?;
        let hdc = GetDC(None);
        if hdc.0.is_null() {
            return None;
        }
        let col = GetPixel(hdc, pt.x, pt.y).0;
        let _ = ReleaseDC(None, hdc);
        if col == 0xFFFF_FFFF {
            return None;
        }
        let r = col & 0xFF;
        let g = (col >> 8) & 0xFF;
        let b = (col >> 16) & 0xFF;
        Some(format!("#{r:02X}{g:02X}{b:02X}"))
    }
}
