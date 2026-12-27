//! Per-monitor hardware brightness control via Windows `dxva2.dll` (DDC/CI)
//! with safe per-monitor software Gamma-Ramp fallback (`SetDeviceGammaRamp`) that
//! captures, persists, scales, and cleanly restores original monitor ICC/Night-Light LUTs.

use crate::monitors::list_monitors;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::core::{w, BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HANDLE};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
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

#[link(name = "gdi32")]
extern "system" {
    fn GetDeviceGammaRamp(hdc: HDC, lp_ramp: *mut u16) -> i32;
    fn SetDeviceGammaRamp(hdc: HDC, lp_ramp: *const u16) -> i32;
}

struct Dxva2 {
    get_num: GetNumFn,
    get_list: GetListFn,
    get_bright: GetBrightFn,
    set_bright: SetBrightFn,
    destroy: DestroyFn,
}

unsafe impl Send for Dxva2 {}
unsafe impl Sync for Dxva2 {}

static DXVA2_API: OnceLock<Option<Dxva2>> = OnceLock::new();
static SOFT_BRIGHTNESS: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
static SAVED_RAMPS: OnceLock<Mutex<HashMap<String, Vec<u16>>>> = OnceLock::new();

fn soft_map() -> &'static Mutex<HashMap<String, u32>> {
    SOFT_BRIGHTNESS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn saved_ramps() -> &'static Mutex<HashMap<String, Vec<u16>>> {
    SAVED_RAMPS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn gamma_backup_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Win10BetterUI").join("gamma_backup.json")
}

#[derive(Serialize, Deserialize)]
struct GammaBackupFile {
    ramps: HashMap<String, Vec<u16>>,
}

fn persist_gamma_backup(map: &HashMap<String, Vec<u16>>) {
    let p = gamma_backup_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(&GammaBackupFile { ramps: map.clone() }) {
        let _ = std::fs::write(p, json);
    }
}

/// Loads `dxva2.dll` ONCE per process (eliminates `HMODULE` refcount leak).
fn load_dxva2() -> Option<&'static Dxva2> {
    DXVA2_API
        .get_or_init(|| unsafe {
            let hmod = LoadLibraryA(PCSTR(b"dxva2.dll\0".as_ptr())).ok()?;
            let load_all = || -> Option<Dxva2> {
                let get_num: GetNumFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    PCSTR(b"GetNumberOfPhysicalMonitorsFromHMONITOR\0".as_ptr()),
                )?);
                let get_list: GetListFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    PCSTR(b"GetPhysicalMonitorsFromHMONITOR\0".as_ptr()),
                )?);
                let get_bright: GetBrightFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    PCSTR(b"GetMonitorBrightness\0".as_ptr()),
                )?);
                let set_bright: SetBrightFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    PCSTR(b"SetMonitorBrightness\0".as_ptr()),
                )?);
                let destroy: DestroyFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    PCSTR(b"DestroyPhysicalMonitors\0".as_ptr()),
                )?);
                Some(Dxva2 {
                    get_num,
                    get_list,
                    get_bright,
                    set_bright,
                    destroy,
                })
            };
            match load_all() {
                Some(api) => Some(api),
                None => {
                    let _ = FreeLibrary(hmod);
                    None
                }
            }
        })
        .as_ref()
}

fn device_name_for_hmon(hmon_val: isize) -> Option<String> {
    let hmon = HMONITOR(hmon_val as *mut c_void);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        if !GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut _).as_bool() {
            return None;
        }
    }
    let len = info
        .szDevice
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(info.szDevice.len());
    Some(String::from_utf16_lossy(&info.szDevice[..len]))
}

#[derive(Clone, Debug)]
pub struct DisplayBrightness {
    pub monitor_index: usize,
    pub hmon: isize,
    pub label: String,
    pub is_primary: bool,
    pub brightness_pct: u32,
    pub supported: bool,
    pub software_fallback: bool,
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
        let dev_key = device_name_for_hmon(m.handle).unwrap_or_else(|| format!("mon-{idx}"));
        let mut pct = soft_map()
            .lock()
            .ok()
            .and_then(|map| map.get(&dev_key).copied())
            .unwrap_or(100);
        let mut supported = false;

        if let Some(api) = dxva {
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
            software_fallback: !supported,
        });
    }

    out
}

fn open_display_dc(dev_name: &str) -> HDC {
    let wide: Vec<u16> = dev_name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { CreateDCW(w!("DISPLAY"), PCWSTR(wide.as_ptr()), None, None) }
}

fn set_gamma_brightness(hmon_val: isize, pct: u32) -> Option<u32> {
    let dev_name = device_name_for_hmon(hmon_val)?;
    let hdc = open_display_dc(&dev_name);
    if hdc.is_invalid() {
        return None;
    }

    // Capture original ICC/Night-Light gamma ramp ONCE before modifying it
    let base_ramp: Vec<u16> = {
        let mut guard = saved_ramps().lock().ok()?;
        if let Some(orig) = guard.get(&dev_name) {
            orig.clone()
        } else {
            let mut orig = vec![0u16; 256 * 3];
            let got = unsafe { GetDeviceGammaRamp(hdc, orig.as_mut_ptr()) != 0 };
            if !got {
                for i in 0..256usize {
                    let v = (i * 257).min(65535) as u16;
                    orig[i] = v;
                    orig[256 + i] = v;
                    orig[512 + i] = v;
                }
            }
            guard.insert(dev_name.clone(), orig.clone());
            persist_gamma_backup(&guard);
            orig
        }
    };

    // Stock Windows 10 GDI rejects linear ramps below ~50%; try target and gracefully step up if rejected
    let mut try_pct = pct.clamp(35, 100);
    let mut applied = None;
    loop {
        let scale = (try_pct as f32) / 100.0;
        let mut ramp = [0u16; 256 * 3];
        for i in 0..(256 * 3) {
            ramp[i] = ((base_ramp[i] as f32) * scale).round().clamp(0.0, 65535.0) as u16;
        }
        let ok = unsafe { SetDeviceGammaRamp(hdc, ramp.as_ptr()) != 0 };
        if ok {
            applied = Some(try_pct);
            break;
        }
        if try_pct >= 55 {
            break;
        }
        try_pct = (try_pct + 5).min(55);
    }
    unsafe {
        let _ = DeleteDC(hdc);
    }
    if let Some(actual) = applied {
        if let Ok(mut map) = soft_map().lock() {
            map.insert(dev_name, actual);
        }
    }
    applied
}

/// Restores all captured original monitor gamma ramps (both in-memory and from `gamma_backup.json`
/// in case of crash recovery via `--guard` or `--restore`).
pub fn restore_all_gamma_ramps() {
    let mut to_restore: HashMap<String, Vec<u16>> = HashMap::new();
    if let Ok(mut guard) = saved_ramps().lock() {
        for (k, v) in guard.drain() {
            to_restore.insert(k, v);
        }
    }
    let p = gamma_backup_path();
    if let Ok(raw) = std::fs::read_to_string(&p) {
        if let Ok(file) = serde_json::from_str::<GammaBackupFile>(&raw) {
            for (k, v) in file.ramps {
                to_restore.entry(k).or_insert(v);
            }
        }
    }
    for (dev_name, ramp) in to_restore {
        if ramp.len() == 256 * 3 {
            let hdc = open_display_dc(&dev_name);
            if !hdc.is_invalid() {
                unsafe {
                    let _ = SetDeviceGammaRamp(hdc, ramp.as_ptr());
                    let _ = DeleteDC(hdc);
                }
            }
        }
    }
    let _ = std::fs::remove_file(p);
    if let Ok(mut sm) = soft_map().lock() {
        sm.clear();
    }
}

/// Sets hardware brightness (`0..=100`) via DDC/CI for a specific `HMONITOR`, falling back cleanly
/// to per-monitor `SetDeviceGammaRamp` when DDC/CI is unavailable. Returns `Some(actual_pct)` applied.
pub fn set_monitor_brightness(hmon_val: isize, pct: u32) -> Option<u32> {
    let clamped = pct.min(100);
    if let Some(api) = load_dxva2() {
        let hmon = HMONITOR(hmon_val as *mut c_void);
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
                    let mut ok_any = false;
                    for pm in &arr {
                        let (mut min_b, mut cur_b, mut max_b) = (0u32, 0u32, 100u32);
                        if (api.get_bright)(
                            pm.h_physical_monitor,
                            &mut min_b,
                            &mut cur_b,
                            &mut max_b,
                        )
                        .as_bool()
                            && max_b > min_b
                        {
                            let target = min_b
                                + (((max_b - min_b) as f32 * (clamped as f32 / 100.0)).round()
                                    as u32);
                            if (api.set_bright)(pm.h_physical_monitor, target).as_bool() {
                                ok_any = true;
                            }
                        }
                    }
                    let _ = (api.destroy)(count, arr.as_ptr());
                    if ok_any {
                        return Some(clamped);
                    }
                }
            }
        }
    }
    set_gamma_brightness(hmon_val, clamped)
}
