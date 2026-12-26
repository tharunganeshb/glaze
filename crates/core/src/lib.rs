//! Clean-room core for Windows 10 Better UI.
//!
//! Contains all OS-free logic: rich customization config, theme presets,
//! workspace profiles, island layout engine, window snap geometry,
//! command palette parsing, and clipboard smart-paste transforms.

pub mod config;
pub mod layout;
pub mod palette;
pub mod snap;
pub mod transform;

pub use config::{
    AutoHideMode, BackdropMode, BarEdge, BarGeometry, BarScrollAction, ClipboardConfig,
    ColorPalettePreset, Config, CustomIslandDef, GameModeConfig, GlassSurfaceStyle, GlassTheme,
    HotkeyMap, HoverAnimationStyle, IslandId, MiddleClickAction, MonitorAppFilter, MotionConfig,
    MotionPreset, SnapConfig, ThemeMode, ThemePreset, WorkspaceProfile,
};
pub use layout::{compute_bar_layout, BarLayout, IslandRect, MonitorRect};
pub use palette::{parse_command, CommandAction};
pub use snap::{compute_snap_rect, SnapZone};
pub use transform::{smart_paste, SmartPasteMode};
