//! Live Windows 10 (19045+) & Windows 11 API capability probe.
//!
//! Runs before any UI window is shown to confirm exact OS build, monitors/DPI,
//! DirectComposition (`smooth-compose::Gfx`), `CreateHostBackdropBrush`,
//! `SetWindowCompositionAttribute` Acrylic, taskbar state, audio, wallpaper,
//! fullscreen state, and Windows 10 offline OCR.

use crate::{acrylic, audio, clipboard, fullscreen, monitors, stats, taskbar, wallpaper, windows as win_enum};
use serde::Serialize;
use windows::System::DispatcherQueueController;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
};

pub fn create_dispatcher_queue() -> windows::core::Result<DispatcherQueueController> {
    let opts = DispatcherQueueOptions {
        dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_STA,
    };
    unsafe { CreateDispatcherQueueController(opts) }
}

#[derive(Clone, Debug, Serialize)]
pub struct ProbeReport {
    pub os_build: u32,
    pub os_label: String,
    pub monitors: usize,
    pub primary_resolution: String,
    pub primary_dpi: u32,
    pub direct_composition_ok: bool,
    pub host_backdrop_ok: bool,
    pub win10_acrylic_available: bool,
    pub recommended_backdrop: String,
    pub taskbar_found: bool,
    pub taskbar_visible: bool,
    pub taskbar_autohide: bool,
    pub visible_windows: usize,
    pub ram_percent: u32,
    pub ram_total_gb: f32,
    pub audio_volume_percent: Option<u32>,
    pub audio_muted: Option<bool>,
    pub fullscreen_state: String,
    pub wallpaper_path: Option<String>,
    pub win10_ocr_available: bool,
}

fn read_os_build() -> u32 {
    // Read CurrentBuildNumber from HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .is_ok()
    };
    if ok {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len]).parse::<u32>().unwrap_or(0)
    } else {
        0
    }
}

pub fn run_probe() -> ProbeReport {
    let os_build = read_os_build();
    let os_label = if os_build >= 22000 {
        format!("Windows 11 (build {os_build})")
    } else if os_build >= 19041 {
        format!("Windows 10 (build {os_build})")
    } else {
        format!("Windows (build {os_build})")
    };

    let mons = monitors::list_monitors();
    let (primary_resolution, primary_dpi) = mons
        .first()
        .map(|m| {
            (
                format!(
                    "{}x{} (work {}x{})",
                    m.physical_rect.width(),
                    m.physical_rect.height(),
                    m.work_area.width(),
                    m.work_area.height()
                ),
                m.dpi,
            )
        })
        .unwrap_or_else(|| ("unknown".into(), 96));

    // Initialize DispatcherQueue on this thread (required by Windows.UI.Composition)
    let _dq = create_dispatcher_queue();

    // Probe smooth-compose DirectComposition + HostBackdropBrush
    let (direct_composition_ok, host_backdrop_ok) = match smooth_compose::Gfx::new() {
        Ok(gfx) => {
            let hb = gfx.compositor.CreateHostBackdropBrush().is_ok();
            (true, hb)
        }
        Err(_) => (false, false),
    };

    let transparency_enabled = smooth_compose::glass::system_transparency_enabled();
    let win10_acrylic_available = acrylic::is_available();
    let recommended_backdrop = if !transparency_enabled {
        "Solid (Windows Transparency Effects OFF)".to_string()
    } else if os_build >= 22000 && host_backdrop_ok {
        "HostBackdrop (Win11 native)".to_string()
    } else if host_backdrop_ok {
        "HostBackdrop + Liquid Subsurface Glass (Win10 19045)".to_string()
    } else if win10_acrylic_available {
        "Win10Acrylic + WallpaperBlur fallback".to_string()
    } else {
        "WallpaperBlur / Solid".to_string()
    };

    // Pure read-only inspection (NEVER overwrites workarea_backup.json!)
    let tb = taskbar::inspect_taskbar();
    let wins = win_enum::list_windows();
    let mut sampler = stats::StatsSampler::default();
    let st = sampler.sample();
    let aud = audio::get_audio_state();
    let fs = fullscreen::detect_fullscreen();
    let wp = wallpaper::current_wallpaper_path();
    let ocr = clipboard::ocr_available();

    ProbeReport {
        os_build,
        os_label,
        monitors: mons.len(),
        primary_resolution,
        primary_dpi,
        direct_composition_ok,
        host_backdrop_ok,
        win10_acrylic_available,
        recommended_backdrop,
        taskbar_found: tb.primary_found,
        taskbar_visible: tb.primary_visible,
        taskbar_autohide: tb.was_autohide,
        visible_windows: wins.len(),
        ram_percent: st.ram_percent,
        ram_total_gb: (st.ram_total_gb * 10.0).round() / 10.0,
        audio_volume_percent: aud.map(|a| a.volume_percent),
        audio_muted: aud.map(|a| a.muted),
        fullscreen_state: format!("{fs:?}"),
        wallpaper_path: wp,
        win10_ocr_available: ocr,
    }
}
