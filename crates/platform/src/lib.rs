//! Clean-room Windows 10 (19045+) & Windows 11 platform layer.

pub mod acrylic;
pub mod ai_limits;
pub mod apps;
pub mod audio;
pub mod brightness;
pub mod clipboard;
pub mod custom_islands;
pub mod disks;
pub mod eyedropper;
pub mod fullscreen;
pub mod icons;
pub mod media;
pub mod monitors;
pub mod network;
pub mod notifications;
pub mod probe;
pub mod screenshot_stash;
pub mod snap;
pub mod stats;
pub mod taskbar;
pub mod tray_procs;
pub mod wallpaper;
pub mod win_key;
pub mod windows;

pub use probe::{run_probe, ProbeReport};
