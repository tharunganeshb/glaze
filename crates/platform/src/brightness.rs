//! Per-monitor hardware brightness control via Windows `dxva2.dll` (DDC/CI).
//!
//! Differentiates between every connected display (Display 1, Display 2, etc.)
//! so Quick Settings and scroll-over-bar brightness can control each screen independently.

use crate::monitors::list_monitors;
use std::ffi::c_void;
use windows::core::{BOOL, PCSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

#[repr(C)]
#[derive(Clone, Copy)]
struct PhysicalMonitor {
    h_physical_monitor: HANDLE,
    sz_description: [u16; 128],
}

type GetNumFn = unsafe extern "system" fn(HMONITOR, *mut u32) -> BOOL;
type GetListFn = unsafe extern "system" fn(HMONITOR, u32, *mut PhysicalMonitor) -> BOOL;
type GetBrightFn = unsafe extern "system" fn(HANDLE, *mut u32, *mut u32, *mut u32) -> BOOL;
type SetBrightFn = unsafe extern "system" fn(HANDLE, u32) -> BOOL;
type DestroyFn = unsafe extern "system" fn(u32, *const PhysicalMonitor) -> BOOL;

struct Dxva2 {
    get_num: GetNumFn,
    get_list: GetListFn,
    get_bright: GetBrightFn,
    set_bright: SetBrightFn,
    destroy: DestroyFn,
}

fn load_dxva2() -> Option<Dxva2> {
    unsafe {
        let hmod = LoadLibraryA(PCSTR(b"dxva2.dll\0".as_ptr())).ok()?;
        let get_num: GetNumFn = std::mem::transmute(
            GetProcAddress(hmod, PCSTR(b"GetNumberOfPhysicalMonitorsFromHMONITOR\0".as_ptr()))?,
        );
        let get_list: GetListFn = std::mem::transmute(
            GetProcAddress(hmod, PCSTR(b"GetPhysicalMonitorsFromHMONITOR\0".as_ptr()))?,
        );
        let get_bright: GetBrightFn = std::mem::transmute(
            GetProcAddress(hmod, PCSTR(b"GetMonitorBrightness\0".as_ptr()))?,
        );
        let set_bright: SetBrightFn = std::mem::transmute(
            GetProcAddress(hmod, PCSTR(b"SetMonitorBrightness\0".as_ptr()))?,
        );
        let destroy: DestroyFn = std::mem::transmute(
            GetProcAddress(hmod, PCSTR(b"DestroyPhysicalMonitors\0".as_ptr()))?,
        );
        Some(Dxva2 {
            get_num,
            get_list,
            get_bright,
            set_bright,
            destroy,
        })
    }
}

#[derive(Clone, Debug)]
pub struct DisplayBrightness {
    pub monitor_index: usize,
    pub hmon: isize,
    pub label: String,
    pub is_primary: bool,
    pub brightness_pct: u32,
    pub supported: bool,
}

pub fn query_all_monitors_brightness() -> Vec<DisplayBrightness> {
    let mons = list_monitors();
    let dxva = load_dxva2();
    let mut out = Vec::with_capacity(mons.len());

    for (idx, m) in mons.iter().enumerate() {
        let mut label = if m.is_primary {
            format!("Display {} (Main)", idx + 1)
        } else {
            format!("Display {}", idx + 1)
        };
        let mut pct = 75u32;
        let mut supported = false;

        if let Some(ref api) = dxva {
            let hmon = HMONITOR(m.handle as *mut c_void);
            let mut count = 0u32;
            unsafe {
                if (api.get_num)(hmon, &mut count).as_bool() && count > 0 {
                    let mut arr = vec![
                        PhysicalMonitor {
                            h_physical_monitor: HANDLE::default(),
                            sz_description: [0u16; 128],
                        };
                        count as usize
                    ];
                    if (api.get_list)(hmon, count, arr.as_mut_ptr()).as_bool() {
                        let desc_len = arr[0]
                            .sz_description
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(128);
                        let desc = String::from_utf16_lossy(&arr[0].sz_description[..desc_len]);
                        let clean = desc.trim();
                        if !clean.is_empty() && !clean.eq_ignore_ascii_case("Generic PnP Monitor") {
                            let short: String = clean.chars().take(18).collect();
                            label = format!("Display {}: {short}", idx + 1);
                        }
                        let (mut min_b, mut cur_b, mut max_b) = (0u32, 0u32, 100u32);
                        if (api.get_bright)(
                            arr[0].h_physical_monitor,
                            &mut min_b,
                            &mut cur_b,
                            &mut max_b,
                        )
                        .as_bool()
                            && max_b > min_b
                        {
                            pct = (((cur_b.saturating_sub(min_b)) as f32
                                / (max_b - min_b) as f32)
                                * 100.0)
                                .round()
                                .clamp(0.0, 100.0) as u32;
                            supported = true;
                        }
                        let _ = (api.destroy)(count, arr.as_ptr());
                    }
                }
            }
        }

        out.push(DisplayBrightness {
            monitor_index: idx,
            hmon: m.handle,
            label,
            is_primary: m.is_primary,
            brightness_pct: pct,
            supported,
        });
    }

    out
}

/// Sets hardware brightness (`0..=100`) for a specific `HMONITOR` handle via DDC/CI.
pub fn set_monitor_brightness(hmon_val: isize, pct: u32) -> bool {
    let Some(api) = load_dxva2() else { return false };
    let hmon = HMONITOR(hmon_val as *mut c_void);
    let mut count = 0u32;
    let clamped = pct.min(100);
    unsafe {
        if !(api.get_num)(hmon, &mut count).as_bool() || count == 0 {
            return false;
        }
        let mut arr = vec![
            PhysicalMonitor {
                h_physical_monitor: HANDLE::default(),
                sz_description: [0u16; 128],
            };
            count as usize
        ];
        if !(api.get_list)(hmon, count, arr.as_mut_ptr()).as_bool() {
            return false;
        }
        let mut ok_any = false;
        for pm in &arr {
            let (mut min_b, mut cur_b, mut max_b) = (0u32, 0u32, 100u32);
            let target = if (api.get_bright)(pm.h_physical_monitor, &mut min_b, &mut cur_b, &mut max_b)
                .as_bool()
                && max_b > min_b
            {
                min_b + (((max_b - min_b) as f32 * (clamped as f32 / 100.0)).round() as u32)
            } else {
                clamped
            };
            if (api.set_bright)(pm.h_physical_monitor, target).as_bool() {
                ok_any = true;
            }
        }
        let _ = (api.destroy)(count, arr.as_ptr());
        ok_any
    }
}
