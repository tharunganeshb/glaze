//! Windows 10 DWM Acrylic & BlurBehind via `SetWindowCompositionAttribute`.
//!
//! On Windows 10 (1803–22H2 / build 19045), `CreateHostBackdropBrush` on unpackaged
//! Win32 windows often fails or renders opaque. `SetWindowCompositionAttribute`
//! gives real translucent DWM Acrylic directly behind any Win32 layered/popup HWND.

use std::ffi::c_void;
use windows::core::{BOOL, PCSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

#[repr(C)]
#[derive(Clone, Copy)]
enum AccentState {
    Disabled = 0,
    EnableBlurBehind = 3,
    EnableAcrylicBlurBehind = 4,
}

#[repr(C)]
struct AccentPolicy {
    accent_state: i32,
    accent_flags: u32,
    gradient_color: u32, // 0xAABBGGRR
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

const WCA_ACCENT_POLICY: u32 = 19;

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

fn load_swca() -> Option<SetWindowCompositionAttributeFn> {
    unsafe {
        let hmod = GetModuleHandleA(PCSTR(b"user32.dll\0".as_ptr())).ok()?;
        let proc = GetProcAddress(hmod, PCSTR(b"SetWindowCompositionAttribute\0".as_ptr()))?;
        Some(std::mem::transmute(proc))
    }
}

pub fn is_available() -> bool {
    load_swca().is_some()
}

/// Applies Windows 10 Acrylic blur behind `hwnd`.
/// `rgba` is `(r, g, b, a)` in `0..=255`.
pub fn apply_acrylic(hwnd: HWND, r: u8, g: u8, b: u8, a: u8) -> bool {
    let Some(func) = load_swca() else {
        return false;
    };
    let abgr: u32 = ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
    let mut policy = AccentPolicy {
        accent_state: AccentState::EnableAcrylicBlurBehind as i32,
        accent_flags: 2, // draw border/full region
        gradient_color: abgr,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: &mut policy as *mut _ as *mut c_void,
        cb_data: std::mem::size_of::<AccentPolicy>(),
    };
    unsafe { func(hwnd, &mut data).as_bool() }
}

/// Applies classic Windows 10 BlurBehind (lighter than Acrylic, zero lag during drag).
pub fn apply_blur_behind(hwnd: HWND) -> bool {
    let Some(func) = load_swca() else {
        return false;
    };
    let mut policy = AccentPolicy {
        accent_state: AccentState::EnableBlurBehind as i32,
        accent_flags: 0,
        gradient_color: 0,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: &mut policy as *mut _ as *mut c_void,
        cb_data: std::mem::size_of::<AccentPolicy>(),
    };
    unsafe { func(hwnd, &mut data).as_bool() }
}

pub fn clear_acrylic(hwnd: HWND) -> bool {
    let Some(func) = load_swca() else {
        return false;
    };
    let mut policy = AccentPolicy {
        accent_state: AccentState::Disabled as i32,
        accent_flags: 0,
        gradient_color: 0,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: &mut policy as *mut _ as *mut c_void,
        cb_data: std::mem::size_of::<AccentPolicy>(),
    };
    unsafe { func(hwnd, &mut data).as_bool() }
}
