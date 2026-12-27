//! Safe Windows 10/11 Clipboard access (`CF_UNICODETEXT` + `CF_DIB` image copy) & OCR probe.
//!
//! Glaze v5.0 fixes:
//! - Uses `GetClipboardSequenceNumber()` so polling NEVER contends with Excel/RDP/password managers
//! - Retries `OpenClipboard` transiently (5× @ 6 ms)
//! - Bounds `CF_UNICODETEXT` scan by `GlobalSize(h) / 2` (eliminates heap OOB read UB)
//! - Frees `HGLOBAL` via `GlobalFree` on error paths before `SetClipboardData` takes ownership
//! - Adds `set_clipboard_image_from_file()` so Screenshot Preview copies the REAL image (`CF_DIB`), not a file path

use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};

struct ComGuard(bool);
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

pub fn sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

unsafe fn open_clipboard_retry(owner: Option<HWND>) -> bool {
    for _ in 0..5 {
        if OpenClipboard(owner).is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    false
}

/// Reads plain UTF-16 text from the Windows clipboard cleanly (bounded by `GlobalSize`).
pub fn get_clipboard_text() -> Option<String> {
    unsafe {
        if !open_clipboard_retry(None) {
            return None;
        }
        let result = (|| -> Option<String> {
            let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let hg = HGLOBAL(h.0);
            let max_u16 = (GlobalSize(hg) / 2).min(262_144);
            if max_u16 == 0 {
                return None;
            }
            let ptr = GlobalLock(hg) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < max_u16 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hg);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

/// Writes UTF-16 text onto the Windows clipboard safely (with retry + zero `HGLOBAL` leaks).
pub fn set_clipboard_text(text: &str) -> bool {
    unsafe {
        let owner = windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow();
        let owner_opt = (!owner.0.is_null()).then_some(owner);
        if !open_clipboard_retry(owner_opt) {
            return false;
        }
        let ok = (|| -> bool {
            if EmptyClipboard().is_err() {
                return false;
            }
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = wide.len() * std::mem::size_of::<u16>();
            let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
                return false;
            };
            let ptr = GlobalLock(h) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(h));
                return false;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(h);
            if SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0))).is_err() {
                let _ = GlobalFree(Some(h));
                return false;
            }
            true
        })();
        let _ = CloseClipboard();
        ok
    }
}

/// Decodes a PNG/JPG file via WIC and copies it onto the Windows clipboard as a `CF_DIB` bitmap
/// so pasting into Discord, WhatsApp, Chrome, Slack, or Word pastes the actual screenshot image!
pub fn set_clipboard_image_from_file(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    let wpath: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let decoded = unsafe {
        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let _com = ComGuard(com_ok);
        (|| -> Option<(u32, u32, Vec<u8>)> {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let decoder = factory
                .CreateDecoderFromFilename(
                    PCWSTR(wpath.as_ptr()),
                    None,
                    windows::Win32::Foundation::GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h).ok()?;
            if w == 0 || h == 0 || w > 8192 || h > 8192 {
                return None;
            }
            let conv = factory.CreateFormatConverter().ok()?;
            conv.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
            let stride = w * 4;
            let mut bgra = vec![0u8; (stride * h) as usize];
            conv.CopyPixels(std::ptr::null(), stride, &mut bgra).ok()?;
            Some((w, h, bgra))
        })()
    };

    let Some((w, h, bgra)) = decoded else {
        return false;
    };

    // Build standard bottom-up 32-bpp DIB (compatible with every Windows app including Chrome/Discord/Word)
    let hdr_sz = std::mem::size_of::<BITMAPINFOHEADER>();
    let total = hdr_sz + bgra.len();
    let stride = (w * 4) as usize;
    unsafe {
        let owner = windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow();
        let owner_opt = (!owner.0.is_null()).then_some(owner);
        if !open_clipboard_retry(owner_opt) {
            return false;
        }
        let ok = (|| -> bool {
            if EmptyClipboard().is_err() {
                return false;
            }
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total) else {
                return false;
            };
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(Some(hmem));
                return false;
            }
            let bih = BITMAPINFOHEADER {
                biSize: hdr_sz as u32,
                biWidth: w as i32,
                biHeight: h as i32, // bottom-up standard CF_DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: bgra.len() as u32,
                ..Default::default()
            };
            std::ptr::write(ptr as *mut BITMAPINFOHEADER, bih);
            let dst = ptr.add(hdr_sz);
            for row in 0..(h as usize) {
                let src_row = (h as usize - 1 - row) * stride;
                std::ptr::copy_nonoverlapping(
                    bgra.as_ptr().add(src_row),
                    dst.add(row * stride),
                    stride,
                );
            }
            let _ = GlobalUnlock(hmem);
            if SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(hmem.0))).is_err() {
                let _ = GlobalFree(Some(hmem));
                return false;
            }
            true
        })();
        let _ = CloseClipboard();
        ok
    }
}

/// Checks if Windows 10 built-in offline OCR (`Windows.Media.Ocr.OcrEngine`) is available.
pub fn ocr_available() -> bool {
    windows::Media::Ocr::OcrEngine::TryCreateFromUserProfileLanguages().is_ok()
}
