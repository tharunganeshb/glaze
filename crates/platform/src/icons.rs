//! Real Win32 application icon extractor -> premultiplied BGRA `smooth_compose::Bitmap`.
//!
//! Tries `WM_GETICON` (ICON_BIG / ICON_SMALL2), `GetClassLongPtrW(GCLP_HICON)`,
//! and finally `SHGetFileInfoW(SHGFI_ICON | SHGFI_LARGEICON)` on the process exe path.

use smooth_compose::Bitmap;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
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

#[derive(Default)]
pub struct IconCache {
    by_key: HashMap<String, Option<Rc<Bitmap>>>,
}

impl IconCache {
    pub fn get_for_window(&mut self, hwnd_val: isize, process_name: &str) -> Option<Rc<Bitmap>> {
        // Bound cache to 64 entries so private RAM stays flat over 24h+ uptime
        if self.by_key.len() > 64 {
            self.by_key.clear();
        }
        let key = format!("{process_name}:{hwnd_val}");
        if let Some(cached) = self.by_key.get(&key) {
            return cached.clone();
        }
        // Fallback cache by process_name so multiple windows of the same app share fast lookup
        if let Some(Some(bmp)) = self.by_key.get(process_name) {
            return Some(bmp.clone());
        }
        let bmp = extract_window_icon(HWND(hwnd_val as *mut _));
        if let Some(ref b) = bmp {
            self.by_key.insert(process_name.to_string(), Some(b.clone()));
        }
        self.by_key.insert(key, bmp.clone());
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
        60,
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
    let mut buf = [0u16; 520];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        h,
        PROCESS_NAME_WIN32,
        windows::core::PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = windows::Win32::Foundation::CloseHandle(h);
    ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

unsafe fn hicon_to_bitmap(hicon: HICON, size: u32) -> Option<Rc<Bitmap>> {
    let mut info = ICONINFO::default();
    if GetIconInfo(hicon, &mut info).is_err() {
        return None;
    }
    let _ = DeleteObject(info.hbmColor.into());
    let _ = DeleteObject(info.hbmMask.into());

    let hdc = CreateCompatibleDC(None);
    if hdc.0.is_null() {
        return None;
    }

    let mut bmi = BITMAPINFO {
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
    let hbm = windows::Win32::Graphics::Gdi::CreateDIBSection(
        Some(hdc),
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        None,
        0,
    )
    .ok();

    let Some(hbm) = hbm else {
        let _ = DeleteDC(hdc);
        return None;
    };

    let old = SelectObject(hdc, hbm.into());
    let total_bytes = (size * size * 4) as usize;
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

    let mut bgra = vec![0u8; total_bytes];
    let mut bm_obj = BITMAP::default();
    let _ = GetObjectW(
        hbm.into(),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm_obj as *mut _ as *mut _),
    );
    let rows = GetDIBits(
        hdc,
        hbm,
        0,
        size,
        Some(bgra.as_mut_ptr() as *mut _),
        &mut bmi,
        DIB_RGB_COLORS,
    );

    SelectObject(hdc, old);
    let _ = DeleteObject(hbm.into());
    let _ = DeleteDC(hdc);

    if rows == 0 {
        return None;
    }

    // Some legacy Win32 icons leave alpha=0 on non-black pixels; fix & premultiply BGRA.
    let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
    for px in bgra.chunks_exact_mut(4) {
        if !any_alpha {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                px[3] = 255;
            }
        } else {
            let a = px[3] as u32;
            px[0] = ((px[0] as u32 * a) / 255) as u8;
            px[1] = ((px[1] as u32 * a) / 255) as u8;
            px[2] = ((px[2] as u32 * a) / 255) as u8;
        }
    }

    Some(Bitmap::new(size, size, bgra))
}
