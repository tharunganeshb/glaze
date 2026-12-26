//! Comprehensive configuration & customization studio schema.
//!
//! Designed to give power users far deeper live editing than Smooth:
//! geometry, glass surface, motion physics, island order + custom JSON islands,
//! workspace profiles, snap tiling, fullscreen game yield, clipboard/OCR,
//! rebindable hotkeys, and preset import/export.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BarEdge {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutoHideMode {
    #[default]
    Never,
    Smart,
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    AutoSystem,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackdropMode {
    /// Picks HostBackdrop on Win11, Accent Acrylic / Wallpaper Blur on Win10.
    #[default]
    Auto,
    HostBackdrop,
    Win10Acrylic,
    WallpaperBlur,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MotionPreset {
    #[default]
    Snappy,
    Silky,
    Bouncy,
    Calm,
    Instant,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HoverAnimationStyle {
    #[default]
    Wave,
    Bounce,
    Glow,
    Lift,
    Minimal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BarScrollAction {
    #[default]
    Volume,
    Brightness,
    SwitchWindows,
    CycleProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MonitorAppFilter {
    #[default]
    AllMonitors,
    ThisMonitorOnly,
    PrimaryOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColorPalettePreset {
    #[default]
    CrystalWhite,
    ObsidianGlass,
    AuroraSlate,
    RoseQuartz,
    EmeraldMist,
    AmberDusk,
    NordicIce,
    AutoWallpaper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GlassSurfaceStyle {
    #[default]
    FrostedCrystal,
    PureAcrylic,
    VelvetMatte,
    LiquidPrism,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MiddleClickAction {
    #[default]
    CloseWindow,
    NewInstance,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IslandId {
    Disks,
    Memory,
    Processor,
    Network,
    Start,
    Apps,
    Pill,
    Clock,
    Stats,
    AiLimits,
    QuickSettings,
    Tray,
    Notifications,
    Profile,
    Studio,
    Custom(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarGeometry {
    pub edge: BarEdge,
    /// Bar height in logical pixels (clamped 36..=68).
    pub height: f32,
    /// Distance from screen edge in logical pixels (clamped 0..=28).
    pub edge_margin: f32,
    /// Gap between adjacent glass islands (clamped 4..=24).
    pub island_gap: f32,
    /// Corner radius in logical pixels (0 = sharp, 28 = full pill).
    pub corner_radius: f32,
    /// App icon size in logical pixels (clamped 20..=44).
    pub icon_size: f32,
    /// Horizontal inner padding inside each island (clamped 6..=24).
    pub padding_x: f32,
    /// Show bar on every monitor or primary only.
    pub all_monitors: bool,
    /// Per-monitor window filtering (All / This monitor only / Primary only).
    pub monitor_app_filter: MonitorAppFilter,
    /// Action when scrolling mouse wheel over the bar.
    pub scroll_action: BarScrollAction,
    /// Action when middle-clicking an app icon on the dock.
    pub middle_click_action: MiddleClickAction,
    /// Click-through mode: clicks pass through the floating bar (toggle with Win+Alt+T; hold Ctrl to interact).
    pub click_through: bool,
    pub auto_hide: AutoHideMode,
    /// Auto-hide reveal edge thickness in pixels.
    pub reveal_zone_px: f32,
}

impl Default for BarGeometry {
    fn default() -> Self {
        Self {
            edge: BarEdge::Bottom,
            height: 46.0,
            edge_margin: 10.0,
            island_gap: 10.0,
            corner_radius: 18.0,
            icon_size: 28.0,
            padding_x: 12.0,
            all_monitors: true,
            monitor_app_filter: MonitorAppFilter::AllMonitors,
            scroll_action: BarScrollAction::Volume,
            middle_click_action: MiddleClickAction::CloseWindow,
            click_through: false,
            auto_hide: AutoHideMode::Never,
            reveal_zone_px: 4.0,
        }
    }
}

impl BarGeometry {
    pub fn clamp(&mut self) {
        self.height = self.height.clamp(36.0, 68.0);
        self.edge_margin = self.edge_margin.clamp(0.0, 28.0);
        self.island_gap = self.island_gap.clamp(4.0, 24.0);
        self.corner_radius = self.corner_radius.clamp(0.0, self.height * 0.5);
        self.icon_size = self.icon_size.clamp(20.0, (self.height - 10.0).max(20.0));
        self.padding_x = self.padding_x.clamp(6.0, 24.0);
        self.reveal_zone_px = self.reveal_zone_px.clamp(2.0, 16.0);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlassTheme {
    pub mode: ThemeMode,
    pub palette_preset: ColorPalettePreset,
    pub surface_style: GlassSurfaceStyle,
    pub backdrop: BackdropMode,
    /// Blur sigma in logical pixels (0..=48).
    pub blur_radius: f32,
    /// Glass tint opacity (0.05..=0.98).
    pub tint_opacity: f32,
    /// Overall floating bar transparency / opacity (0.15..=1.00).
    pub bar_opacity: f32,
    /// Luminous white crystal frost sheen strength (0.0..=1.0).
    pub white_glass_frost: f32,
    /// Custom 2-stop color gradient wash on glass surfaces.
    pub gradient_enabled: bool,
    pub gradient_start: String,
    pub gradient_end: String,
    pub gradient_strength: f32,
    /// Glass rim/border opacity (0.0..=1.0).
    pub rim_opacity: f32,
    /// Glass rim thickness in logical pixels (0.0..=3.0).
    pub rim_thickness: f32,
    /// Drop shadow strength (0.0..=1.0).
    pub shadow_strength: f32,
    /// Extract adaptive tint & accent from current Windows wallpaper.
    pub use_wallpaper_palette: bool,
    /// Optional hex accent override (e.g. "#38BDF8"); overrides wallpaper accent when set.
    pub accent_override: Option<String>,
    /// Optional custom tint base hex (e.g. "#0F172A").
    pub tint_override: Option<String>,
    /// UI font family name.
    pub font_family: String,
    /// UI text/control scale factor (0.85..=1.35).
    pub ui_scale: f32,
}

impl Default for GlassTheme {
    fn default() -> Self {
        Self {
            mode: ThemeMode::Dark,
            palette_preset: ColorPalettePreset::ObsidianGlass,
            surface_style: GlassSurfaceStyle::FrostedCrystal,
            backdrop: BackdropMode::Auto,
            blur_radius: 28.0,
            tint_opacity: 0.52,
            bar_opacity: 1.0,
            white_glass_frost: 0.65,
            gradient_enabled: false,
            gradient_start: "#38BDF8".to_string(),
            gradient_end: "#818CF8".to_string(),
            gradient_strength: 0.16,
            rim_opacity: 0.26,
            rim_thickness: 1.0,
            shadow_strength: 0.58,
            use_wallpaper_palette: true,
            accent_override: None,
            tint_override: None,
            font_family: "Segoe UI Variable".to_string(),
            ui_scale: 1.0,
        }
    }
}

impl GlassTheme {
    pub fn clamp(&mut self) {
        self.blur_radius = self.blur_radius.clamp(0.0, 48.0);
        self.tint_opacity = self.tint_opacity.clamp(0.05, 0.98);
        self.bar_opacity = self.bar_opacity.clamp(0.15, 1.0);
        self.white_glass_frost = self.white_glass_frost.clamp(0.0, 1.0);
        self.gradient_strength = self.gradient_strength.clamp(0.0, 0.55);
        self.rim_opacity = self.rim_opacity.clamp(0.0, 1.0);
        self.rim_thickness = self.rim_thickness.clamp(0.0, 3.0);
        self.shadow_strength = self.shadow_strength.clamp(0.0, 1.0);
        self.ui_scale = self.ui_scale.clamp(0.85, 1.35);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MotionConfig {
    pub preset: MotionPreset,
    pub hover_style: HoverAnimationStyle,
    /// Undamped angular frequency (rad/s), clamped 8.0..=45.0.
    pub spring_omega: f32,
    /// Damping ratio, clamped 0.45..=1.4.
    pub spring_zeta: f32,
    /// Icon hover magnification factor (1.0..=1.5).
    pub hover_magnify: f32,
    /// Light ripple from click point.
    pub click_ripple: bool,
    /// Respect Windows SPI_GETCLIENTAREAANIMATION / reduced motion.
    pub respect_reduced_motion: bool,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            preset: MotionPreset::Snappy,
            hover_style: HoverAnimationStyle::Wave,
            spring_omega: 24.0,
            spring_zeta: 0.85,
            hover_magnify: 1.18,
            click_ripple: true,
            respect_reduced_motion: true,
        }
    }
}

impl MotionConfig {
    /// Returns effective `(omega, zeta)` for the active preset.
    pub fn effective_spring(&self) -> Option<(f32, f32)> {
        match self.preset {
            MotionPreset::Snappy => Some((24.0, 0.85)),
            MotionPreset::Silky => Some((16.0, 0.95)),
            MotionPreset::Bouncy => Some((22.0, 0.62)),
            MotionPreset::Calm => Some((18.0, 1.0)),
            MotionPreset::Instant => None,
            MotionPreset::Custom => Some((
                self.spring_omega.clamp(8.0, 45.0),
                self.spring_zeta.clamp(0.45, 1.4),
            )),
        }
    }

    pub fn clamp(&mut self) {
        self.spring_omega = self.spring_omega.clamp(8.0, 45.0);
        self.spring_zeta = self.spring_zeta.clamp(0.45, 1.4);
        self.hover_magnify = self.hover_magnify.clamp(1.0, 1.5);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomIslandDef {
    pub id: String,
    pub label: String,
    /// Path to a local JSON file (`{"value": "42%", "progress": 0.42, "alert": false}`).
    pub json_path: Option<String>,
    /// Optional shell command returning that JSON on stdout (disabled unless explicitly allowed).
    pub command: Option<String>,
    /// Poll interval in seconds (clamped 2..=3600).
    pub poll_secs: u64,
    /// Optional accent hex for the island ring/indicator.
    pub accent: Option<String>,
    pub enabled: bool,
}

impl Default for CustomIslandDef {
    fn default() -> Self {
        Self {
            id: "custom-1".to_string(),
            label: "Metric".to_string(),
            json_path: None,
            command: None,
            poll_secs: 15,
            accent: None,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapConfig {
    pub enabled: bool,
    /// Outer margin from screen edge in logical pixels.
    pub outer_gap: i32,
    /// Inner gap between snapped windows in logical pixels.
    pub inner_gap: i32,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            outer_gap: 10,
            inner_gap: 8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameModeConfig {
    /// Automatically pause polling and hide overlays when a fullscreen game/app is active.
    pub auto_yield_fullscreen: bool,
    pub pause_stats_in_game: bool,
    pub suppress_hotkeys_in_game: bool,
    /// Extra executable names (lowercase, e.g. "valorant.exe") that always trigger game yield.
    pub game_processes: Vec<String>,
}

impl Default for GameModeConfig {
    fn default() -> Self {
        Self {
            auto_yield_fullscreen: true,
            pause_stats_in_game: true,
            suppress_hotkeys_in_game: true,
            game_processes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipboardConfig {
    pub enabled: bool,
    pub max_items: usize,
    /// Use Windows 10 built-in offline OCR on captured screenshots/images.
    pub enable_ocr: bool,
    /// Strip utm_*, fbclid, gclid tracking parameters when smart-pasting URLs.
    pub smart_paste_strip_trackers: bool,
    /// Auto-expire sensitive clipboard entries after N seconds (0 = disabled).
    pub auto_expire_sensitive_secs: u64,
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_items: 80,
            enable_ocr: true,
            smart_paste_strip_trackers: true,
            auto_expire_sensitive_secs: 90,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyMap {
    pub command_palette: String,
    pub quick_settings: String,
    pub clipboard: String,
    pub alt_tab: String,
    pub snap_left: String,
    pub snap_right: String,
    pub snap_top: String,
    pub snap_bottom: String,
    pub snap_center: String,
    pub studio_editor: String,
    pub cycle_profile: String,
}

impl Default for HotkeyMap {
    fn default() -> Self {
        Self {
            command_palette: "Win+Space".to_string(),
            quick_settings: "Win+A".to_string(),
            clipboard: "Win+V".to_string(),
            alt_tab: "Alt+Tab".to_string(),
            snap_left: "Win+Alt+Left".to_string(),
            snap_right: "Win+Alt+Right".to_string(),
            snap_top: "Win+Alt+Up".to_string(),
            snap_bottom: "Win+Alt+Down".to_string(),
            snap_center: "Win+Alt+C".to_string(),
            studio_editor: "Win+Alt+E".to_string(),
            cycle_profile: "Win+Alt+P".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceProfile {
    pub name: String,
    pub icon: String,
    pub dnd: bool,
    pub auto_hide: Option<AutoHideMode>,
    pub hidden_islands: Vec<IslandId>,
    pub pinned_apps: Vec<String>,
    pub accent_override: Option<String>,
}

impl Default for WorkspaceProfile {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            icon: "home".to_string(),
            dnd: false,
            auto_hide: None,
            hidden_islands: Vec::new(),
            pinned_apps: Vec::new(),
            accent_override: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomePanelConfig {
    pub music: bool,
    pub timer_focus: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: u32,
}

impl Default for HomePanelConfig {
    fn default() -> Self {
        Self {
            music: true,
            timer_focus: true,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            focus_minutes: 25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiLimitsConfig {
    pub enabled: bool,
    pub read_t3_code: bool,
    pub read_codex: bool,
    pub custom_json_path: Option<String>,
}

impl Default for AiLimitsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            read_t3_code: true,
            read_codex: true,
            custom_json_path: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub user_name: String,
    pub replace_taskbar: bool,
    /// Intercept lone Windows-key taps to open Glaze's native Rust Start Menu instead of Win10 Start.
    pub replace_win_key: bool,
    pub file_manager_path: Option<String>,
    pub active_profile: String,
    pub geometry: BarGeometry,
    pub glass: GlassTheme,
    pub motion: MotionConfig,
    pub home_panel: HomePanelConfig,
    pub ai_limits: AiLimitsConfig,
    pub islands: Vec<IslandId>,
    pub custom_islands: Vec<CustomIslandDef>,
    pub profiles: Vec<WorkspaceProfile>,
    pub pinned_apps: Vec<String>,
    /// Per-monitor pinned apps: monitor index (0 = Primary, 1 = Secondary) -> list of exe names.
    pub monitor_pinned: BTreeMap<usize, Vec<String>>,
    pub todos: Vec<String>,
    pub snap: SnapConfig,
    pub game_mode: GameModeConfig,
    pub clipboard: ClipboardConfig,
    pub hotkeys: HotkeyMap,
    /// Custom Command Palette shortcuts: trigger -> command or URL.
    pub custom_commands: BTreeMap<String, String>,
    /// 24-hour clock format.
    pub clock_24h: bool,
    pub show_seconds: bool,
    /// Do Not Disturb / Focus Assist state for Action Center.
    pub dnd: bool,
    /// Optional city label for Calendar & Weather flyout.
    pub weather_city: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            user_name: std::env::var("USERNAME").unwrap_or_else(|_| "User".to_string()),
            replace_taskbar: true,
            replace_win_key: true,
            file_manager_path: None,
            active_profile: "Work".to_string(),
            geometry: BarGeometry::default(),
            glass: GlassTheme::default(),
            motion: MotionConfig::default(),
            home_panel: HomePanelConfig::default(),
            ai_limits: AiLimitsConfig::default(),
            islands: vec![
                IslandId::Disks,
                IslandId::Memory,
                IslandId::Processor,
                IslandId::Network,
                IslandId::Clock,
                IslandId::Pill,
                IslandId::Apps,
                IslandId::AiLimits,
                IslandId::QuickSettings,
            ],
            custom_islands: Vec::new(),
            profiles: vec![
                WorkspaceProfile {
                    name: "Work".to_string(),
                    icon: "briefcase".to_string(),
                    dnd: false,
                    auto_hide: None,
                    hidden_islands: Vec::new(),
                    pinned_apps: vec!["explorer.exe".to_string()],
                    accent_override: None,
                },
                WorkspaceProfile {
                    name: "Dev".to_string(),
                    icon: "code".to_string(),
                    dnd: false,
                    auto_hide: None,
                    hidden_islands: Vec::new(),
                    pinned_apps: vec!["wt.exe".to_string(), "code.exe".to_string()],
                    accent_override: Some("#38BDF8".to_string()),
                },
                WorkspaceProfile {
                    name: "Focus".to_string(),
                    icon: "moon".to_string(),
                    dnd: true,
                    auto_hide: Some(AutoHideMode::Smart),
                    hidden_islands: vec![IslandId::Stats],
                    pinned_apps: Vec::new(),
                    accent_override: Some("#A78BFA".to_string()),
                },
                WorkspaceProfile {
                    name: "Gaming".to_string(),
                    icon: "gamepad".to_string(),
                    dnd: true,
                    auto_hide: Some(AutoHideMode::Always),
                    hidden_islands: vec![IslandId::Clock, IslandId::QuickSettings],
                    pinned_apps: Vec::new(),
                    accent_override: Some("#F43F5E".to_string()),
                },
            ],
            pinned_apps: vec![
                "brave.exe".to_string(),
                "explorer.exe".to_string(),
                "wt.exe".to_string(),
                "notepad.exe".to_string(),
            ],
            monitor_pinned: BTreeMap::new(),
            todos: vec![
                "Explore Glaze v2.0 White Glassmorphism".to_string(),
            ],
            snap: SnapConfig::default(),
            game_mode: GameModeConfig::default(),
            clipboard: ClipboardConfig::default(),
            hotkeys: HotkeyMap::default(),
            custom_commands: BTreeMap::new(),
            clock_24h: false,
            show_seconds: false,
            dnd: false,
            weather_city: String::new(),
        }
    }
}

/// Shareable visual preset (geometry + glass + motion) for import/export.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThemePreset {
    pub name: String,
    pub geometry: BarGeometry,
    pub glass: GlassTheme,
    pub motion: MotionConfig,
}

impl Config {
    pub fn clamp(&mut self) {
        self.geometry.clamp();
        self.glass.clamp();
        self.motion.clamp();
        for ci in &mut self.custom_islands {
            ci.poll_secs = ci.poll_secs.clamp(2, 3600);
        }
        self.clipboard.max_items = self.clipboard.max_items.clamp(10, 500);
    }

    pub fn from_toml(src: &str) -> Result<Self, toml::de::Error> {
        let mut cfg: Self = toml::from_str(src)?;
        cfg.clamp();
        Ok(cfg)
    }

    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    pub fn active_profile_ref(&self) -> Option<&WorkspaceProfile> {
        self.profiles
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&self.active_profile))
            .or_else(|| self.profiles.first())
    }

    pub fn visible_islands(&self) -> Vec<IslandId> {
        let hidden: &[IslandId] = self
            .active_profile_ref()
            .map(|p| p.hidden_islands.as_slice())
            .unwrap_or(&[]);
        self.islands
            .iter()
            .filter(|id| !hidden.contains(id))
            .cloned()
            .collect()
    }

    pub fn cycle_profile(&mut self) -> String {
        if self.profiles.is_empty() {
            return self.active_profile.clone();
        }
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(&self.active_profile))
            .unwrap_or(0);
        let next = (idx + 1) % self.profiles.len();
        self.active_profile = self.profiles[next].name.clone();
        self.active_profile.clone()
    }

    pub fn export_preset(&self, name: impl Into<String>) -> ThemePreset {
        ThemePreset {
            name: name.into(),
            geometry: self.geometry.clone(),
            glass: self.glass.clone(),
            motion: self.motion.clone(),
        }
    }

    pub fn apply_preset(&mut self, preset: &ThemePreset) {
        self.geometry = preset.geometry.clone();
        self.glass = preset.glass.clone();
        self.motion = preset.motion.clone();
        self.clamp();
    }
}

/// Parses a `#RRGGBB` or `RRGGBB` hex string into normalized `(r, g, b)` floats.
pub fn parse_hex_rgb(hex: &str) -> Option<(f32, f32, f32)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_toml_and_clamp() {
        let mut cfg = Config::default();
        cfg.geometry.height = 999.0;
        cfg.glass.blur_radius = -10.0;
        cfg.clamp();
        assert_eq!(cfg.geometry.height, 68.0);
        assert_eq!(cfg.glass.blur_radius, 0.0);

        let txt = cfg.to_toml().unwrap();
        let parsed = Config::from_toml(&txt).unwrap();
        assert_eq!(parsed.geometry.height, 68.0);
        assert_eq!(parsed.profiles.len(), 4);
    }

    #[test]
    fn profile_cycling_and_hidden_islands() {
        let mut cfg = Config::default();
        assert_eq!(cfg.active_profile, "Work");
        assert!(cfg.visible_islands().contains(&IslandId::Memory));
        assert!(cfg.visible_islands().contains(&IslandId::AiLimits));

        assert_eq!(cfg.cycle_profile(), "Dev");
        assert_eq!(cfg.cycle_profile(), "Focus");
        assert!(!cfg.visible_islands().contains(&IslandId::Stats));
    }

    #[test]
    fn preset_export_import() {
        let mut cfg = Config::default();
        cfg.geometry.corner_radius = 6.0;
        cfg.glass.tint_opacity = 0.82;
        let preset = cfg.export_preset("Sharp Dark");
        let json = serde_json::to_string(&preset).unwrap();
        let loaded: ThemePreset = serde_json::from_str(&json).unwrap();

        let mut cfg2 = Config::default();
        cfg2.apply_preset(&loaded);
        assert_eq!(cfg2.geometry.corner_radius, 6.0);
        assert_eq!(cfg2.glass.tint_opacity, 0.82);
    }

    #[test]
    fn hex_rgb_parser() {
        let (r, g, b) = parse_hex_rgb("#38BDF8").unwrap();
        assert!((r - 56.0 / 255.0).abs() < 1e-4);
        assert!((g - 189.0 / 255.0).abs() < 1e-4);
        assert!((b - 248.0 / 255.0).abs() < 1e-4);
        assert!(parse_hex_rgb("bad").is_none());
    }

    #[test]
    fn v2_palettes_hover_scroll_monitor_and_replace_default() {
        let mut cfg = Config::default();
        assert!(cfg.replace_taskbar);
        assert!(cfg.replace_win_key);
        assert!(!cfg.geometry.click_through);
        assert!((cfg.glass.bar_opacity - 1.0).abs() < 1e-4);
        cfg.glass.palette_preset = ColorPalettePreset::CrystalWhite;
        cfg.glass.white_glass_frost = 1.5;
        cfg.glass.bar_opacity = 0.02;
        cfg.geometry.click_through = true;
        cfg.motion.hover_style = HoverAnimationStyle::Bounce;
        cfg.geometry.scroll_action = BarScrollAction::Brightness;
        cfg.geometry.monitor_app_filter = MonitorAppFilter::ThisMonitorOnly;
        cfg.islands.push(IslandId::Network);
        cfg.monitor_pinned.insert(1, vec!["brave.exe".into()]);
        cfg.clamp();
        assert_eq!(cfg.glass.white_glass_frost, 1.0);
        assert!((cfg.glass.bar_opacity - 0.15).abs() < 1e-4);

        let toml = cfg.to_toml().unwrap();
        let back = Config::from_toml(&toml).unwrap();
        assert_eq!(back.glass.palette_preset, ColorPalettePreset::CrystalWhite);
        assert_eq!(back.motion.hover_style, HoverAnimationStyle::Bounce);
        assert_eq!(back.geometry.scroll_action, BarScrollAction::Brightness);
        assert_eq!(back.geometry.monitor_app_filter, MonitorAppFilter::ThisMonitorOnly);
        assert!(back.geometry.click_through);
        assert!((back.glass.bar_opacity - 0.15).abs() < 1e-4);
        assert!(back.islands.contains(&IslandId::Network));
        assert_eq!(back.monitor_pinned.get(&1).unwrap(), &vec!["brave.exe".to_string()]);
    }

    #[test]
    fn v3_glass_styles_gradients_and_middle_click() {
        let mut cfg = Config::default();
        cfg.glass.surface_style = GlassSurfaceStyle::LiquidPrism;
        cfg.glass.palette_preset = ColorPalettePreset::NordicIce;
        cfg.glass.gradient_enabled = true;
        cfg.glass.gradient_start = "#38BDF8".into();
        cfg.glass.gradient_end = "#F472B6".into();
        cfg.glass.gradient_strength = 0.99;
        cfg.geometry.middle_click_action = MiddleClickAction::NewInstance;
        cfg.dnd = true;
        cfg.clamp();
        assert!((cfg.glass.gradient_strength - 0.55).abs() < 1e-4);

        let toml = cfg.to_toml().unwrap();
        let back = Config::from_toml(&toml).unwrap();
        assert_eq!(back.glass.surface_style, GlassSurfaceStyle::LiquidPrism);
        assert_eq!(back.glass.palette_preset, ColorPalettePreset::NordicIce);
        assert!(back.glass.gradient_enabled);
        assert_eq!(back.geometry.middle_click_action, MiddleClickAction::NewInstance);
        assert!(back.dnd);
    }
}
