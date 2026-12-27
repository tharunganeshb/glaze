//! Clean-room core for Glaze v5.0 (Windows 10 & 11 Better UI).
//!
//! Contains all OS-free logic: rich customization config, Liquid Glassmorphism theme presets,
//! workspace profiles, adaptive island layout engine, command palette parsing,
//! and clipboard smart-paste transforms.

pub mod config;
pub mod layout;
pub mod nlp;
pub mod palette;
pub mod transform;

pub use config::{
    AiBarDisplayMode, AiLimitsConfig, AutoHideMode, BackdropMode, BarEdge, BarGeometry,
    BarScrollAction, CalendarEvent, ClipboardConfig, ColorPalettePreset, Config, CustomIslandDef,
    DockMode, GameModeConfig, GlassSurfaceStyle, GlassTheme, HomePanelConfig, HotkeyMap,
    HoverAnimationStyle, IslandId, MiddleClickAction, MonitorAppFilter, MotionConfig,
    MotionPreset, ThemeMode, ThemePreset, TodoItem, WorkspaceProfile,
};
pub use layout::{compute_bar_layout, BarLayout, IntRect, IslandRect, IslandSize, MonitorRect};
pub use nlp::{fold_ascii_lower, parse_natural_event, ParsedEvent};
pub use palette::{parse_command, CommandAction};
pub use transform::{smart_paste, SmartPasteMode};
