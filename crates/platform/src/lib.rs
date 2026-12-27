//! Clean-room Windows 10 (19045+) & Windows 11 platform layer (Glaze v5.0).

pub mod acrylic;
pub mod ai_limits;
pub mod apps;
pub mod audio;
pub mod brightness;
pub mod clipboard;
pub mod custom_islands;
pub mod disks;
pub mod drag_drop;
pub mod eyedropper;
pub mod fullscreen;
pub mod icons;
pub mod ime;
pub mod media;
pub mod monitors;
pub mod network;
pub mod notifications;
pub mod probe;
pub mod screenshot_stash;
pub mod stats;
pub mod taskbar;
pub mod tray_procs;
pub mod wallpaper;
pub mod win_key;
pub mod windows;

pub use probe::{run_probe, ProbeReport};

/// Safely launches any URL, `ms-settings:` URI, `.lnk`, folder, or `.exe` directly via Win32
/// `ShellExecuteW` (never `cmd /C start` — zero shell metacharacter injection, zero `&` URL
/// truncation, and zero console window flash).
pub fn open_shell_target(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return false;
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let res = ::windows::Win32::UI::Shell::ShellExecuteW(
            None,
            ::windows::core::w!("open"),
            ::windows::core::PCWSTR(wide.as_ptr()),
            None,
            None,
            ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        (res.0 as isize) > 32
    }
}

/// Launches an `.exe` or `.lnk` elevated via Win32 `ShellExecuteW("runas")`,
/// automatically preserving shortcut target arguments and working directory.
pub fn run_as_admin(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return false;
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let res = ::windows::Win32::UI::Shell::ShellExecuteW(
            None,
            ::windows::core::w!("runas"),
            ::windows::core::PCWSTR(wide.as_ptr()),
            None,
            None,
            ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        (res.0 as isize) > 32
    }
}

/// Opens a screenshot in modern Snipping Tool / Photos editor when available, falling back to Paint.
pub fn open_image_editor(path: &std::path::Path) -> bool {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let snip = std::path::PathBuf::from(local)
            .join("Microsoft\\WindowsApps\\SnippingTool.exe");
        if snip.exists() && std::process::Command::new(&snip).arg(path).spawn().is_ok() {
            return true;
        }
    }
    std::process::Command::new("mspaint.exe")
        .arg(path)
        .spawn()
        .is_ok()
}
