//! Real Win32 application icon extractor & WIC image loader -> premultiplied BGRA `smooth_compose::Bitmap`.
//!
//! Glaze v5.0 fixes:
//! - Eliminates double-premultiplication dark halos around 32-bpp ARGB icons
//! - Uses `hbmMask` properly for legacy 24-bpp icons so pure-black `#000000` outlines stay opaque
//! - Reads directly from `CreateDIBSection` `bits_ptr` after `GdiFlush()` (no `GetDIBits` while selected)
//! - Keys `IconCache` by `hwnd` (never hijacking UWP / PWA / elevated windows across processes)
//! - Balanced `CoInitializeEx`/`CoUninitialize` in `load_image_bitmap`

use smooth_compose::Bitmap;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDIBits,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, GetClassLongPtrW, GetIconInfo, GetWindowThreadProcessId,
    SendMessageTimeoutW, DI_NORMAL, GCLP_HICON, GCLP_HICONSM, HICON, ICONINFO, ICON_BIG,
    ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
};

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

#[derive(Default)]
pub struct IconCache {
    by_hwnd: HashMap<isize, Rc<Bitmap>>,
    by_exe: HashMap<String, Option<Rc<Bitmap>>>,
}

impl IconCache {
    pub fn get_for_window(&mut self, hwnd_val: isize, process_name: &str) -> Option<Rc<Bitmap>> {
        if let Some(bmp) = self.by_hwnd.get(&hwnd_val) {
            return Some(bmp.clone());
        }
        // Only share process-level fallback for single-identity apps (NEVER host/browser/unknown processes)
        let lower = process_name.to_ascii_lowercase();
        let shareable = !matches!(
            lower.as_str(),
            "applicationframehost.exe"
                | "app.exe"
                | "brave.exe"
                | "chrome.exe"
                | "msedge.exe"
                | "firefox.exe"
                | "electron.exe"
        );
        if shareable {
            if let Some(Some(bmp)) = self.by_exe.get(&lower) {
                self.by_hwnd.insert(hwnd_val, bmp.clone());
                return Some(bmp.clone());
            }
        }

        if self.by_hwnd.len() > 96 {
            // Keep cache bounded cleanly without constant thrashing
            self.by_hwnd.retain(|&h, _| unsafe {
                windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(HWND(h as *mut _)))
                    .as_bool()
            });
            if self.by_hwnd.len() > 96 {
                self.by_hwnd.clear();
            }
        }

        let bmp = extract_window_icon(HWND(hwnd_val as *mut _))?;
        self.by_hwnd.insert(hwnd_val, bmp.clone());
        if shareable {
            if self.by_exe.len() > 96 {
                self.by_exe.clear();
            }
            self.by_exe.insert(lower, Some(bmp.clone()));
        }
        Some(bmp)
    }

    /// Cached extraction by `.exe` or `.lnk` file path (returns cached `None` on missing icons so
    /// broken shortcuts don't stall repeated scroll frames).
    pub fn get_for_path(&mut self, path: &str) -> Option<Rc<Bitmap>> {
        if path.is_empty() {
            return None;
        }
        if let Some(slot) = self.by_exe.get(path) {
            return slot.clone();
        }
        if self.by_exe.len() > 160 {
            self.by_exe.clear();
        }
        let bmp = extract_file_icon(path);
        self.by_exe.insert(path.to_string(), bmp.clone());
        bmp
    }
}

/// Extracts the exact Windows shell icon for any `.exe` or `.lnk` file path.
pub fn extract_file_icon(path: &str) -> Option<Rc<Bitmap>> {
    let wpath: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut shfi = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wpath.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok != 0 && !shfi.hIcon.0.is_null() {
            let bmp = hicon_to_bitmap(shfi.hIcon, 32);
            let _ = DestroyIcon(shfi.hIcon);
            bmp
        } else {
            None
        }
    }
}

fn extract_window_icon(hwnd: HWND) -> Option<Rc<Bitmap>> {
    unsafe {
        let mut owned_icon = false;
        let mut hicon = query_wm_icon(hwnd, ICON_BIG as usize)
            .or_else(|| query_wm_icon(hwnd, ICON_SMALL2 as usize))
            .or_else(|| {
                let p = GetClassLongPtrW(hwnd, GCLP_HICON);
                (p != 0).then_some(HICON(p as *mut _))
            })
            .or_else(|| {
                let p = GetClassLongPtrW(hwnd, GCLP_HICONSM);
                (p != 0).then_some(HICON(p as *mut _))
            });

        if hicon.is_none() {
            if let Some(exe) = query_process_path(hwnd) {
                let wexe: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
                let mut shfi = SHFILEINFOW::default();
                let ok = SHGetFileInfoW(
                    PCWSTR(wexe.as_ptr()),
                    windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&mut shfi),
                    std::mem::size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON | SHGFI_LARGEICON,
                );
                if ok != 0 && !shfi.hIcon.0.is_null() {
                    hicon = Some(shfi.hIcon);
                    owned_icon = true;
                }
            }
        }

        let icon = hicon?;
        let bmp = hicon_to_bitmap(icon, 32);
        if owned_icon {
            let _ = DestroyIcon(icon);
        }
        bmp
    }
}

unsafe fn query_wm_icon(hwnd: HWND, kind: usize) -> Option<HICON> {
    let mut res = 0usize;
    let ok = SendMessageTimeoutW(
        hwnd,
        WM_GETICON,
        WPARAM(kind),
        LPARAM(0),
        SMTO_ABORTIFHUNG,
        50,
        Some(&mut res),
    );
    if ok.0 != 0 && res != 0 {
        Some(HICON(res as *mut _))
    } else {
        None
    }
}

unsafe fn query_process_path(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        h,
        PROCESS_NAME_WIN32,
        windows::core::PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(h);
    ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

unsafe fn hicon_to_bitmap(hicon: HICON, size: u32) -> Option<Rc<Bitmap>> {
    let mut info = ICONINFO::default();
    if GetIconInfo(hicon, &mut info).is_err() {
        return None;
    }

    let hdc = CreateCompatibleDC(None);
    if hdc.0.is_null() {
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        return None;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbm = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).ok();
    let Some(hbm) = hbm else {
        let _ = DeleteDC(hdc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        return None;
    };

    let total_bytes = (size * size * 4) as usize;
    let old = SelectObject(hdc, hbm.into());
    if !bits_ptr.is_null() {
        std::ptr::write_bytes(bits_ptr as *mut u8, 0, total_bytes);
    }

    let _ = DrawIconEx(
        hdc,
        0,
        0,
        hicon,
        size as i32,
        size as i32,
        0,
        None,
        DI_NORMAL,
    );
    let _ = GdiFlush();

    let mut bgra = if !bits_ptr.is_null() {
        std::slice::from_raw_parts(bits_ptr as *const u8, total_bytes).to_vec()
    } else {
        vec![0u8; total_bytes]
    };

    SelectObject(hdc, old);
    let _ = DeleteObject(hbm.into());

    // Note: `DrawIconEx(DI_NORMAL)` onto a zeroed 32-bpp DIB ALREADY outputs premultiplied BGRA
    // for 32-bpp ARGB icons! Do NOT premultiply a second time (which caused dark halos in v4.0).
    // Only if ALL alpha bytes are 0 (legacy 24-bpp icon) derive alpha from `hbmMask`.
    let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
    if !any_alpha {
        let mut mask_bmi = bmi;
        let mut mask_buf = vec![0u8; total_bytes];
        let got_mask = !info.hbmMask.0.is_null()
            && GetDIBits(
                hdc,
                info.hbmMask,
                0,
                size,
                Some(mask_buf.as_mut_ptr() as *mut _),
                &mut mask_bmi,
                DIB_RGB_COLORS,
            ) > 0;
        for (px, mpx) in bgra.chunks_exact_mut(4).zip(mask_buf.chunks_exact(4)) {
            let opaque = if got_mask {
                mpx[0] == 0
            } else {
                px[0] != 0 || px[1] != 0 || px[2] != 0
            };
            px[3] = if opaque { 255 } else { 0 };
        }
    }

    let _ = DeleteDC(hdc);
    let _ = DeleteObject(info.hbmColor.into());
    let _ = DeleteObject(info.hbmMask.into());

    Some(Bitmap::new(size, size, bgra))
}

/// Loads any PNG/JPG image file via WIC into a premultiplied BGRA `smooth_compose::Bitmap`,
/// scaled down cleanly to fit within `(max_w, max_h)`. Returns `(bitmap, orig_w, orig_h)`.
pub fn load_image_bitmap(
    path: &std::path::Path,
    max_w: u32,
    max_h: u32,
) -> Option<(Rc<Bitmap>, u32, u32)> {
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand,
    };

    if !path.exists() {
        return None;
    }
    let wpath: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let _com = ComGuard(com_ok);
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
        let (mut orig_w, mut orig_h) = (0u32, 0u32);
        frame.GetSize(&mut orig_w, &mut orig_h).ok()?;
        if orig_w == 0 || orig_h == 0 {
            return None;
        }
        let scale = (max_w as f32 / orig_w as f32)
            .min(max_h as f32 / orig_h as f32)
            .min(1.0);
        let dst_w = ((orig_w as f32 * scale).round() as u32).max(1);
        let dst_h = ((orig_h as f32 * scale).round() as u32).max(1);

        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, dst_w, dst_h, WICBitmapInterpolationModeFant)
            .ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let stride = dst_w * 4;
        let mut pbgra = vec![0u8; (stride * dst_h) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut pbgra).ok()?;
        Some((Bitmap::new(dst_w, dst_h, pbgra), orig_w, orig_h))
    }
}
