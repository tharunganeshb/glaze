//! Main Settings & Live Visual Customization Studio — True GPU Glassmorphism (`GlassSurface`).
//!
//! Built on `smooth-compose::Glass` (`Backdrop::Live`, nine-grid outer shadows, specular top rim,
//! spring `pop_in`), translucent left navigation rail with `Segoe MDL2 Assets` icons, 8 clean tabs,
//! **real click+drag sliders**, pill toggle switches, segmented controls, 8 accent swatches,
//! and 1-click visual presets.

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::{bar, config_io};
use smooth_compose::{Align, TextStyle};
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use win10ui_core::config::{
    parse_hex_rgb, BackdropMode, BarEdge, Config, IslandId, MotionPreset, ThemeMode,
};
use win10ui_platform::{monitors, taskbar};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, PostQuitMessage, RegisterClassW, SetWindowPos,
    ShowWindow, CS_HREDRAW, CS_VREDRAW, HTCAPTION, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOW, SW_SHOWNOACTIVATE, WM_DESTROY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

static STUDIO_OPEN: AtomicBool = AtomicBool::new(false);

const WIN_W: f32 = 740.0;
const WIN_H: f32 = 532.0;
const SIDEBAR_W: f32 = 192.0;

const ACCENTS: &[&str] = &[
    "#38BDF8", "#818CF8", "#A78BFA", "#F472B6", "#FB7185", "#F59E0B", "#34D399", "#22D3EE",
];

// Segoe MDL2 Assets tab icons
const IC_GENERAL: char = '\u{E713}';
const IC_APPEAR: char = '\u{E790}';
const IC_BAR: char = '\u{E74C}';
const IC_ISLANDS: char = '\u{F0E2}';
const IC_HOME: char = '\u{E80F}';
const IC_AI: char = '\u{E9D9}';
const IC_PROFILES: char = '\u{E77B}';
const IC_SAFETY: char = '\u{EA18}';
const IC_CLOSE: char = '\u{E8BB}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    General,
    Appearance,
    Bar,
    Islands,
    HomePanel,
    AiLimits,
    Profiles,
    Safety,
}

const TABS: &[(StudioTab, char, &str)] = &[
    (StudioTab::General, IC_GENERAL, "General"),
    (StudioTab::Appearance, IC_APPEAR, "Appearance"),
    (StudioTab::Bar, IC_BAR, "Bar & Layout"),
    (StudioTab::Islands, IC_ISLANDS, "Islands"),
    (StudioTab::HomePanel, IC_HOME, "Home Panel"),
    (StudioTab::AiLimits, IC_AI, "AI Limits"),
    (StudioTab::Profiles, IC_PROFILES, "Profiles & Snap"),
    (StudioTab::Safety, IC_SAFETY, "Safety & About"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderKind {
    Opacity,
    BarHeight,
    CornerRadius,
    IslandGap,
    HoverMagnify,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Close,
    SelectTab(StudioTab),
    SetTheme(ThemeMode),
    SetBackdrop(BackdropMode),
    SetMotion(MotionPreset),
    SetEdge(BarEdge),
    SetProfile(usize),
    SetFocusMinutes(u32),
    AccentSwatch(usize),
    ToggleWallpaperPalette,
    ToggleAllMonitors,
    ToggleClock24,
    ToggleSeconds,
    ToggleIslandDisks,
    ToggleIslandMemory,
    ToggleIslandProcessor,
    ToggleIslandAiLimits,
    ToggleIslandApps,
    ToggleIslandPill,
    ToggleIslandClock,
    ToggleIslandQuick,
    ToggleHomeMusic,
    ToggleHomeTimer,
    ToggleHomeStash,
    ToggleHomeTodo,
    ToggleHomeCalendar,
    ToggleAiT3,
    ToggleAiCodex,
    ToggleGameYield,
    ToggleSnap,
    PresetNeon,
    PresetLight,
    PresetSharp,
    PresetPill,
    OpenToml,
    ResetDefaults,
    RestoreTaskbar,
    QuitApp,
}

enum ControlKind {
    PillBtn { label: String, active: bool },
    Toggle { on: bool },
    Swatch { hex: &'static str, active: bool },
    SidebarTab { icon: char, label: &'static str, active: bool },
    Slider { kind: SliderKind, frac: f32, value_label: String },
    CloseBtn,
}

struct HitItem {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    kind: ControlKind,
    action: Option<Action>,
}

struct RowCard {
    y: f32,
    h: f32,
    title: String,
    subtitle: String,
    right_reserve: f32,
}

struct StudioState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
    cfg: Config,
    tab: StudioTab,
    cards: Vec<RowCard>,
    hits: Vec<HitItem>,
    hovered: Option<usize>,
    dragging_slider: Option<(SliderKind, f32, f32)>, // (kind, x0, width)
    tracking_mouse: bool,
    status: String,
}

thread_local! {
    static STUDIO: RefCell<Option<StudioState>> = const { RefCell::new(None) };
}

pub fn close_studio() {
    STUDIO.with(|c| {
        if let Some(st) = c.borrow().as_ref() {
            unsafe {
                let _ = DestroyWindow(st.hwnd);
            }
        }
    });
}

pub fn open_studio_window() {
    open_studio_on_tab(StudioTab::Appearance, true);
}

pub fn open_studio_on_tab(initial_tab: StudioTab, activate: bool) {
    if STUDIO_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some((gfx, palette, _)) = bar::shared_gfx_and_palette() else {
        STUDIO_OPEN.store(false, Ordering::SeqCst);
        return;
    };
    let Some(mon) = monitors::primary_monitor() else {
        STUDIO_OPEN.store(false, Ordering::SeqCst);
        return;
    };

    let scale = mon.rect.scale;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((WIN_W + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((WIN_H + SHADOW_PAD * 2.0) * scale).round() as i32;
    let win_x = mon.physical_rect.left + (mon.physical_rect.width() - (WIN_W * scale) as i32) / 2 - pad_px;
    let win_y = mon.physical_rect.top + (mon.physical_rect.height() - (WIN_H * scale) as i32) / 2 - 24 - pad_px;

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            STUDIO_OPEN.store(false, Ordering::SeqCst);
            return;
        };
        let cls = w!("Win10BetterUIGlassStudioV5");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(studio_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            cls,
            w!("Glaze — Live Studio"),
            WS_POPUP,
            win_x,
            win_y,
            total_w,
            total_h,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            STUDIO_OPEN.store(false, Ordering::SeqCst);
            return;
        };

        let cfg = config_io::load_or_create_config();
        let live_glass = !matches!(cfg.glass.backdrop, BackdropMode::Solid);
        let Ok(surface) = GlassSurface::attach(
            &gfx,
            hwnd,
            WIN_W,
            WIN_H,
            18.0,
            scale,
            &palette,
            live_glass,
            cfg.glass.shadow_strength,
            (0.5, 0.5),
        ) else {
            STUDIO_OPEN.store(false, Ordering::SeqCst);
            let _ = DestroyWindow(hwnd);
            return;
        };

        let mut st = StudioState {
            hwnd,
            surface,
            palette,
            cfg,
            tab: initial_tab,
            cards: Vec::new(),
            hits: Vec::new(),
            hovered: None,
            dragging_slider: None,
            tracking_mouse: false,
            status: "Drag sliders for instant live preview across every monitor".into(),
        };
        rebuild_layout(&mut st);
        paint_studio(&st);
        STUDIO.with(|c| *c.borrow_mut() = Some(st));

        let flags = if activate { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), win_x, win_y, total_w, total_h, flags);
        let _ = ShowWindow(hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
    }
}

fn studio_palette(cfg: &Config) -> Palette {
    let dark = !matches!(cfg.glass.mode, ThemeMode::Light);
    let accent = cfg
        .glass
        .accent_override
        .as_deref()
        .and_then(parse_hex_rgb)
        .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
        .unwrap_or_else(|| rgb(0x38BDF8));
    let mut p = Palette::new(dark, accent, cfg.glass.tint_opacity);
    p.rim = p.rim.alpha(cfg.glass.rim_opacity.clamp(0.0, 1.0));
    p
}

fn rebuild_layout(st: &mut StudioState) {
    st.cards.clear();
    st.hits.clear();

    // Close button top-right
    st.hits.push(HitItem {
        x: WIN_W - 44.0,
        y: 16.0,
        w: 28.0,
        h: 28.0,
        kind: ControlKind::CloseBtn,
        action: Some(Action::Close),
    });

    // Left sidebar tabs
    for (i, &(tab, icon, label)) in TABS.iter().enumerate() {
        st.hits.push(HitItem {
            x: 14.0,
            y: 66.0 + i as f32 * 38.0,
            w: SIDEBAR_W - 28.0,
            h: 32.0,
            kind: ControlKind::SidebarTab { icon, label, active: st.tab == tab },
            action: Some(Action::SelectTab(tab)),
        });
    }

    let rx = SIDEBAR_W + 22.0;
    let rw = WIN_W - rx - 22.0;
    let re = rx + rw;
    let mut y = 70.0;

    let card = |cards: &mut Vec<RowCard>, y: f32, h: f32, t: &str, s: &str, reserve: f32| {
        cards.push(RowCard { y, h, title: t.into(), subtitle: s.into(), right_reserve: reserve });
    };
    let toggle = |hits: &mut Vec<HitItem>, y: f32, h: f32, on: bool, act: Action| {
        hits.push(HitItem { x: re - 56.0, y: y + (h - 24.0) * 0.5, w: 44.0, h: 24.0, kind: ControlKind::Toggle { on }, action: Some(act) });
    };
    let slider = |hits: &mut Vec<HitItem>, y: f32, h: f32, kind: SliderKind, frac: f32, label: String| {
        hits.push(HitItem {
            x: re - 194.0,
            y: y + (h - 22.0) * 0.5,
            w: 182.0,
            h: 22.0,
            kind: ControlKind::Slider { kind, frac: frac.clamp(0.0, 1.0), value_label: label },
            action: None,
        });
    };

    match st.tab {
        StudioTab::General => {
            card(&mut st.cards, y, 56.0, "24-Hour Clock", "Display time in 24h format on the bar", 76.0);
            toggle(&mut st.hits, y, 56.0, st.cfg.clock_24h, Action::ToggleClock24);
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Show Seconds", "Live seconds tick in the Date & Clock island", 76.0);
            toggle(&mut st.hits, y, 56.0, st.cfg.show_seconds, Action::ToggleSeconds);
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Show on Every Monitor", "Native GPU glass overlay on all displays", 76.0);
            toggle(&mut st.hits, y, 56.0, st.cfg.geometry.all_monitors, Action::ToggleAllMonitors);
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Step Aside for Fullscreen Games", "Pause polling & hide overlays in fullscreen games", 76.0);
            toggle(&mut st.hits, y, 56.0, st.cfg.game_mode.auto_yield_fullscreen, Action::ToggleGameYield);
            y += 66.0;

            card(&mut st.cards, y, 56.0, "1-Click Theme Presets", "Apply a complete glass + geometry look", 262.0);
            let presets = [(Action::PresetNeon, "Neon"), (Action::PresetLight, "Frosted"), (Action::PresetSharp, "Sharp"), (Action::PresetPill, "Pill")];
            for (i, &(act, lbl)) in presets.iter().enumerate() {
                st.hits.push(HitItem { x: re - 246.0 + i as f32 * 60.0, y: y + 14.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: false }, action: Some(act) });
            }
        }
        StudioTab::Appearance => {
            let live = !matches!(st.cfg.glass.backdrop, BackdropMode::Solid);
            card(&mut st.cards, y, 54.0, "Theme & Glass Surface", "Dark/Light mode and live frosted glass", 252.0);
            st.hits.push(HitItem { x: re - 244.0, y: y + 13.0, w: 54.0, h: 28.0, kind: ControlKind::PillBtn { label: "Dark".into(), active: matches!(st.cfg.glass.mode, ThemeMode::Dark | ThemeMode::AutoSystem) }, action: Some(Action::SetTheme(ThemeMode::Dark)) });
            st.hits.push(HitItem { x: re - 186.0, y: y + 13.0, w: 54.0, h: 28.0, kind: ControlKind::PillBtn { label: "Light".into(), active: matches!(st.cfg.glass.mode, ThemeMode::Light) }, action: Some(Action::SetTheme(ThemeMode::Light)) });
            st.hits.push(HitItem { x: re - 124.0, y: y + 13.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: "Glass".into(), active: live }, action: Some(Action::SetBackdrop(BackdropMode::Auto)) });
            st.hits.push(HitItem { x: re - 64.0, y: y + 13.0, w: 52.0, h: 28.0, kind: ControlKind::PillBtn { label: "Solid".into(), active: !live }, action: Some(Action::SetBackdrop(BackdropMode::Solid)) });
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Glass Tint Opacity", "Drag to control frosted translucency", 210.0);
            let op_frac = (st.cfg.glass.tint_opacity - 0.30) / 0.65;
            slider(&mut st.hits, y, 54.0, SliderKind::Opacity, op_frac, format!("{:.0}%", st.cfg.glass.tint_opacity * 100.0));
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Accent Colour", "Pick a vibrant hue or match wallpaper", 256.0);
            for (i, &hex) in ACCENTS.iter().enumerate() {
                st.hits.push(HitItem {
                    x: re - 246.0 + i as f32 * 30.0,
                    y: y + 16.0,
                    w: 22.0,
                    h: 22.0,
                    kind: ControlKind::Swatch { hex, active: st.cfg.glass.accent_override.as_deref() == Some(hex) },
                    action: Some(Action::AccentSwatch(i)),
                });
            }
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Adaptive Wallpaper Tint", "Extract palette automatically from Windows wallpaper", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.glass.use_wallpaper_palette, Action::ToggleWallpaperPalette);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Spring Motion Character", "Interruptible Rust spring physics", 262.0);
            let motions = [(MotionPreset::Snappy, "Snappy"), (MotionPreset::Silky, "Silky"), (MotionPreset::Bouncy, "Bouncy"), (MotionPreset::Calm, "Calm")];
            for (i, &(m, lbl)) in motions.iter().enumerate() {
                st.hits.push(HitItem { x: re - 246.0 + i as f32 * 60.0, y: y + 13.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.motion.preset == m }, action: Some(Action::SetMotion(m)) });
            }
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Dock Hover Wave Scale", "Smooth 60fps icon magnification under pointer", 210.0);
            let hm_frac = (st.cfg.motion.hover_magnify - 1.0) / 0.35;
            slider(&mut st.hits, y, 54.0, SliderKind::HoverMagnify, hm_frac, format!("{:.2}x", st.cfg.motion.hover_magnify));
        }
        StudioTab::Bar => {
            card(&mut st.cards, y, 56.0, "Screen Edge", "Anchor the floating glass islands anywhere", 262.0);
            let edges = [(BarEdge::Bottom, "Bottom"), (BarEdge::Top, "Top"), (BarEdge::Left, "Left"), (BarEdge::Right, "Right")];
            for (i, &(e, lbl)) in edges.iter().enumerate() {
                st.hits.push(HitItem { x: re - 246.0 + i as f32 * 60.0, y: y + 14.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.edge == e }, action: Some(Action::SetEdge(e)) });
            }
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Bar Height", "Drag from compact 38px to roomy 64px", 210.0);
            slider(&mut st.hits, y, 56.0, SliderKind::BarHeight, (st.cfg.geometry.height - 38.0) / 26.0, format!("{:.0} px", st.cfg.geometry.height));
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Corner Radius", "From crisp architectural corners to full pill", 210.0);
            slider(&mut st.hits, y, 56.0, SliderKind::CornerRadius, (st.cfg.geometry.corner_radius - 4.0) / 24.0, format!("{:.0} px", st.cfg.geometry.corner_radius));
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Island Gap", "Breathing space between floating glass islands", 210.0);
            slider(&mut st.hits, y, 56.0, SliderKind::IslandGap, (st.cfg.geometry.island_gap - 4.0) / 18.0, format!("{:.0} px", st.cfg.geometry.island_gap));
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Multi-Monitor Glass", "Render synced glass islands on every connected display", 76.0);
            toggle(&mut st.hits, y, 56.0, st.cfg.geometry.all_monitors, Action::ToggleAllMonitors);
        }
        StudioTab::Islands => {
            card(&mut st.cards, y, 52.0, "System Telemetry Islands", "Disks, RAM ring + Top-6, CPU wave + Top-6", 224.0);
            st.hits.push(HitItem { x: re - 210.0, y: y + 12.0, w: 62.0, h: 28.0, kind: ControlKind::PillBtn { label: "Disks".into(), active: st.cfg.islands.contains(&IslandId::Disks) }, action: Some(Action::ToggleIslandDisks) });
            st.hits.push(HitItem { x: re - 142.0, y: y + 12.0, w: 62.0, h: 28.0, kind: ControlKind::PillBtn { label: "RAM".into(), active: st.cfg.islands.contains(&IslandId::Memory) }, action: Some(Action::ToggleIslandMemory) });
            st.hits.push(HitItem { x: re - 74.0, y: y + 12.0, w: 62.0, h: 28.0, kind: ControlKind::PillBtn { label: "CPU".into(), active: st.cfg.islands.contains(&IslandId::Processor) }, action: Some(Action::ToggleIslandProcessor) });
            y += 62.0;

            card(&mut st.cards, y, 52.0, "AI Plan Limits Rings", "Compact live rings for Codex, Antigravity & OpenCode", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.islands.contains(&IslandId::AiLimits), Action::ToggleIslandAiLimits);
            y += 62.0;

            card(&mut st.cards, y, 52.0, "Dynamic Center Pill", "SMTC media, screenshot fly-in, timers & Home Panel", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.islands.contains(&IslandId::Pill), Action::ToggleIslandPill);
            y += 62.0;

            card(&mut st.cards, y, 52.0, "Apps Dock & Start Grid", "Real Win32 icons with 60fps hover wave + Arke link", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.islands.contains(&IslandId::Apps), Action::ToggleIslandApps);
            y += 62.0;

            card(&mut st.cards, y, 52.0, "Date/Clock & Quick Settings", "Click Clock for Home Panel, Quick for volume & tiles", 168.0);
            st.hits.push(HitItem { x: re - 150.0, y: y + 12.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Clock".into(), active: st.cfg.islands.contains(&IslandId::Clock) }, action: Some(Action::ToggleIslandClock) });
            st.hits.push(HitItem { x: re - 78.0, y: y + 12.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Quick".into(), active: st.cfg.islands.contains(&IslandId::QuickSettings) }, action: Some(Action::ToggleIslandQuick) });
        }
        StudioTab::HomePanel => {
            card(&mut st.cards, y, 52.0, "Media Player", "Live Windows 10 SMTC now-playing controls", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.home_panel.music, Action::ToggleHomeMusic);
            y += 62.0;

            card(&mut st.cards, y, 52.0, "Timer & Focus Mode", "Quick 5m / 15m / Focus countdown in center pill", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.home_panel.timer_focus, Action::ToggleHomeTimer);
            y += 62.0;

            card(&mut st.cards, y, 52.0, "Screenshot Stash & Clipboard", "Recent captures and copied items ready to copy", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.home_panel.stash, Action::ToggleHomeStash);
            y += 62.0;

            card(&mut st.cards, y, 52.0, "To-Do List & Mini Calendar", "Quick tasks and current week highlight", 168.0);
            st.hits.push(HitItem { x: re - 152.0, y: y + 12.0, w: 68.0, h: 28.0, kind: ControlKind::PillBtn { label: "To-Do".into(), active: st.cfg.home_panel.todo }, action: Some(Action::ToggleHomeTodo) });
            st.hits.push(HitItem { x: re - 78.0, y: y + 12.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Cal".into(), active: st.cfg.home_panel.calendar }, action: Some(Action::ToggleHomeCalendar) });
            y += 62.0;

            card(&mut st.cards, y, 52.0, "Focus Session Length", "Default minutes when starting Focus from Home Panel", 230.0);
            for (i, &m) in [15u32, 25, 45, 60].iter().enumerate() {
                st.hits.push(HitItem { x: re - 216.0 + i as f32 * 52.0, y: y + 12.0, w: 46.0, h: 28.0, kind: ControlKind::PillBtn { label: format!("{m}m"), active: st.cfg.home_panel.focus_minutes == m }, action: Some(Action::SetFocusMinutes(m)) });
            }
        }
        StudioTab::AiLimits => {
            card(&mut st.cards, y, 58.0, "T3 Code / Antigravity / OpenCode", "Reads local ~/.t3/userdata/usage-summary-cache-v1.json", 76.0);
            toggle(&mut st.hits, y, 58.0, st.cfg.ai_limits.read_t3_code, Action::ToggleAiT3);
            y += 68.0;

            card(&mut st.cards, y, 58.0, "Codex Local Rate Limits", "Reads latest ~/.codex/sessions JSONL rate_limits", 76.0);
            toggle(&mut st.hits, y, 58.0, st.cfg.ai_limits.read_codex, Action::ToggleAiCodex);
            y += 68.0;

            card(&mut st.cards, y, 58.0, "Show AI Limits Island on Bar", "Compact rings turn amber when remaining quota <= 25%", 76.0);
            toggle(&mut st.hits, y, 58.0, st.cfg.islands.contains(&IslandId::AiLimits), Action::ToggleIslandAiLimits);
            y += 68.0;

            card(&mut st.cards, y, 64.0, "Privacy & Custom JSON", "100% local reads — zero accounts or cloud login.", 20.0);
        }
        StudioTab::Profiles => {
            for (i, prof) in st.cfg.profiles.iter().take(4).enumerate() {
                let active = st.cfg.active_profile.eq_ignore_ascii_case(&prof.name);
                let sub = format!("DND: {} • Hidden islands: {}", if prof.dnd { "On" } else { "Off" }, prof.hidden_islands.len());
                card(&mut st.cards, y, 54.0, &prof.name, &sub, 114.0);
                st.hits.push(HitItem { x: re - 96.0, y: y + 13.0, w: 84.0, h: 28.0, kind: ControlKind::PillBtn { label: if active { "Active" } else { "Switch" }.into(), active }, action: Some(Action::SetProfile(i)) });
                y += 64.0;
            }

            card(&mut st.cards, y, 54.0, "Win10 Snap Tiling (Win+Alt+Arrows / C)", "DWM-compensated halves & focus center layout", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.snap.enabled, Action::ToggleSnap);
        }
        StudioTab::Safety => {
            card(&mut st.cards, y, 56.0, "Restore Windows 10 Taskbar", "Unconditionally shows Shell_TrayWnd on all monitors", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Restore Now".into(), active: true }, action: Some(Action::RestoreTaskbar) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Edit config.toml Directly", "Hot-reloads live in 0.5s after saving in Notepad", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Open TOML".into(), active: false }, action: Some(Action::OpenToml) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Reset All Settings", "Restore default glassmorphism & islands", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Reset".into(), active: false }, action: Some(Action::ResetDefaults) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Quit Glaze", "Exits cleanly and ensures Windows taskbar is visible", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Quit App".into(), active: false }, action: Some(Action::QuitApp) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Glaze v0.5.0 • ItzMidasLab", "Inspired by fursonek/smooth (MIT/Apache-2.0 compose, shapes & motion)", 20.0);
        }
    }
}

fn paint_studio(st: &StudioState) {
    let pal = st.palette;
    let rx = SIDEBAR_W + 22.0;
    let rw = WIN_W - rx - 22.0;

    st.surface.paint(|p| {
        // Top glass sheen + crisp inner specular border
        p.fill_gradient(
            rect(0.0, 0.0, WIN_W, 68.0),
            18.0,
            &[(0.0, Color::WHITE.alpha(if pal.dark { 0.10 } else { 0.42 })), (1.0, Color::WHITE.alpha(0.0))],
            false,
        );
        p.stroke(rect(0.5, 0.5, WIN_W - 1.0, WIN_H - 1.0), 17.5, 1.0, Color::WHITE.alpha(if pal.dark { 0.16 } else { 0.55 }));

        // Translucent left sidebar panel + 1px divider
        p.fill(rect(0.0, 0.0, SIDEBAR_W, WIN_H), 0.0, Color::BLACK.alpha(if pal.dark { 0.24 } else { 0.04 }));
        p.fill(rect(SIDEBAR_W, 0.0, 1.0, WIN_H), 0.0, pal.line);

        // Brand mark & active tab heading
        p.circle(26.0, 32.0, 6.0, pal.accent);
        p.text("Glaze Studio", rect(38.0, 18.0, SIDEBAR_W - 46.0, 28.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

        let tab_title = TABS.iter().find(|(t, _, _)| *t == st.tab).map(|(_, _, l)| *l).unwrap_or("Studio");
        p.text(tab_title, rect(rx, 16.0, 360.0, 34.0), TextStyle { size: 20.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

        // Setting cards
        for c in &st.cards {
            let r = rect(rx, c.y, rw, c.h);
            p.fill(r, 12.0, pal.card);
            p.stroke(r, 12.0, 1.0, pal.line);
            let tw = (rw - c.right_reserve - 18.0).max(160.0);
            p.text(&c.title, rect(rx + 14.0, c.y + 7.0, tw, 22.0), TextStyle { size: 13.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
            p.text(&c.subtitle, rect(rx + 14.0, c.y + 27.0, tw, 20.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
        }

        // Interactive controls
        for (i, h) in st.hits.iter().enumerate() {
            let hov = st.hovered == Some(i);
            let r = rect(h.x, h.y, h.w, h.h);
            match &h.kind {
                ControlKind::SidebarTab { icon, label, active } => {
                    if *active {
                        p.fill(r, 9.0, pal.accent.alpha(0.22));
                        p.stroke(r, 9.0, 1.0, pal.accent.alpha(0.75));
                    } else if hov {
                        p.fill(r, 9.0, pal.card);
                    }
                    p.icon(*icon, rect(h.x + 8.0, h.y, 22.0, h.h), 13.0, if *active { pal.accent } else { pal.dim });
                    p.text(label, rect(h.x + 34.0, h.y, h.w - 40.0, h.h), TextStyle { size: 12.5, weight: if *active { 600 } else { 500 }, align: Align::Left, color: if *active { pal.text } else { pal.dim }, wrap: false });
                }
                ControlKind::PillBtn { label, active } => {
                    p.fill(r, 8.0, if *active { pal.accent.alpha(0.26) } else if hov { pal.raised } else { pal.well });
                    p.stroke(r, 8.0, 1.0, if *active { pal.accent.alpha(0.80) } else if hov { pal.rim } else { pal.line });
                    p.text(label, r, TextStyle { size: 11.5, weight: 600, align: Align::Center, color: if *active { pal.text } else { pal.dim }, wrap: false });
                }
                ControlKind::Toggle { on } => {
                    p.fill(r, h.h * 0.5, if *on { pal.accent } else { pal.track });
                    let kx = if *on { h.x + h.w - h.h * 0.5 } else { h.x + h.h * 0.5 };
                    p.circle(kx, h.y + h.h * 0.5, h.h * 0.36, Color::WHITE);
                }
                ControlKind::Swatch { hex, active } => {
                    if let Some((sr, sg, sb)) = parse_hex_rgb(hex) {
                        p.circle(r.cx(), r.cy(), h.w * 0.44, Color { r: sr, g: sg, b: sb, a: 1.0 });
                    }
                    if *active || hov {
                        p.ring(r.cx(), r.cy(), h.w * 0.52, 1.8, 1.0, Color::WHITE, Color::WHITE.alpha(0.0));
                    }
                }
                ControlKind::Slider { frac, value_label, .. } => {
                    let track_w = h.w - 48.0;
                    let tr = rect(h.x, h.y + 7.0, track_w, 8.0);
                    p.fill(tr, 4.0, pal.track);
                    let fw = (track_w * frac).max(8.0);
                    p.fill_gradient(rect(tr.x, tr.y, fw, 8.0), 4.0, &[(0.0, pal.accent.alpha(0.75)), (1.0, pal.accent)], true);
                    p.circle(tr.x + fw - 2.0, tr.cy(), 6.5, Color::WHITE);
                    p.text(value_label, rect(h.x + track_w + 4.0, h.y, 44.0, h.h), TextStyle { size: 11.0, weight: 600, align: Align::Right, color: pal.text, wrap: false });
                }
                ControlKind::CloseBtn => {
                    if hov {
                        p.fill(r, 8.0, pal.raised);
                    }
                    p.icon(IC_CLOSE, r, 11.5, pal.dim);
                }
            }
        }

        // Footer bar
        p.text(&st.status, rect(rx, WIN_H - 32.0, rw, 20.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
    });
}

fn apply_slider(st: &mut StudioState, kind: SliderKind, frac: f32) {
    let f = frac.clamp(0.0, 1.0);
    match kind {
        SliderKind::Opacity => st.cfg.glass.tint_opacity = 0.30 + f * 0.65,
        SliderKind::BarHeight => st.cfg.geometry.height = (38.0 + f * 26.0).round(),
        SliderKind::CornerRadius => st.cfg.geometry.corner_radius = (4.0 + f * 24.0).round(),
        SliderKind::IslandGap => st.cfg.geometry.island_gap = (4.0 + f * 18.0).round(),
        SliderKind::HoverMagnify => st.cfg.motion.hover_magnify = 1.0 + f * 0.35,
    }
    st.cfg.clamp();
    let _ = config_io::save_config(&st.cfg);
    st.palette = studio_palette(&st.cfg);
    let live = !matches!(st.cfg.glass.backdrop, BackdropMode::Solid);
    st.surface.restyle(&st.palette, live, st.cfg.glass.shadow_strength);
    rebuild_layout(st);
    paint_studio(st);
}

fn apply_action(st: &mut StudioState, act: Action) {
    match act {
        Action::Close => {
            unsafe { let _ = DestroyWindow(st.hwnd); }
            return;
        }
        Action::SelectTab(t) => {
            st.tab = t;
            rebuild_layout(st);
            paint_studio(st);
            return;
        }
        Action::SetTheme(m) => st.cfg.glass.mode = m,
        Action::SetBackdrop(b) => st.cfg.glass.backdrop = b,
        Action::SetMotion(m) => st.cfg.motion.preset = m,
        Action::SetEdge(e) => st.cfg.geometry.edge = e,
        Action::SetFocusMinutes(m) => st.cfg.home_panel.focus_minutes = m,
        Action::SetProfile(idx) => {
            if let Some(p) = st.cfg.profiles.get(idx) {
                st.cfg.active_profile = p.name.clone();
                st.status = format!("Active workspace profile -> {}", p.name);
            }
        }
        Action::AccentSwatch(i) => {
            if let Some(&hex) = ACCENTS.get(i) {
                st.cfg.glass.accent_override = Some(hex.to_string());
                st.cfg.glass.use_wallpaper_palette = false;
                st.status = format!("Accent color -> {hex}");
            }
        }
        Action::ToggleWallpaperPalette => {
            st.cfg.glass.use_wallpaper_palette = !st.cfg.glass.use_wallpaper_palette;
            if st.cfg.glass.use_wallpaper_palette {
                st.cfg.glass.accent_override = None;
            }
        }
        Action::ToggleAllMonitors => st.cfg.geometry.all_monitors = !st.cfg.geometry.all_monitors,
        Action::ToggleClock24 => st.cfg.clock_24h = !st.cfg.clock_24h,
        Action::ToggleSeconds => st.cfg.show_seconds = !st.cfg.show_seconds,
        Action::ToggleIslandDisks => toggle_island(&mut st.cfg, IslandId::Disks),
        Action::ToggleIslandMemory => toggle_island(&mut st.cfg, IslandId::Memory),
        Action::ToggleIslandProcessor => toggle_island(&mut st.cfg, IslandId::Processor),
        Action::ToggleIslandAiLimits => toggle_island(&mut st.cfg, IslandId::AiLimits),
        Action::ToggleIslandApps => toggle_island(&mut st.cfg, IslandId::Apps),
        Action::ToggleIslandPill => toggle_island(&mut st.cfg, IslandId::Pill),
        Action::ToggleIslandClock => toggle_island(&mut st.cfg, IslandId::Clock),
        Action::ToggleIslandQuick => toggle_island(&mut st.cfg, IslandId::QuickSettings),
        Action::ToggleHomeMusic => st.cfg.home_panel.music = !st.cfg.home_panel.music,
        Action::ToggleHomeTimer => st.cfg.home_panel.timer_focus = !st.cfg.home_panel.timer_focus,
        Action::ToggleHomeStash => st.cfg.home_panel.stash = !st.cfg.home_panel.stash,
        Action::ToggleHomeTodo => st.cfg.home_panel.todo = !st.cfg.home_panel.todo,
        Action::ToggleHomeCalendar => st.cfg.home_panel.calendar = !st.cfg.home_panel.calendar,
        Action::ToggleAiT3 => st.cfg.ai_limits.read_t3_code = !st.cfg.ai_limits.read_t3_code,
        Action::ToggleAiCodex => st.cfg.ai_limits.read_codex = !st.cfg.ai_limits.read_codex,
        Action::ToggleGameYield => st.cfg.game_mode.auto_yield_fullscreen = !st.cfg.game_mode.auto_yield_fullscreen,
        Action::ToggleSnap => st.cfg.snap.enabled = !st.cfg.snap.enabled,
        Action::PresetNeon => {
            st.cfg.geometry.edge = BarEdge::Bottom;
            st.cfg.geometry.height = 46.0;
            st.cfg.geometry.corner_radius = 18.0;
            st.cfg.glass.mode = ThemeMode::Dark;
            st.cfg.glass.backdrop = BackdropMode::Auto;
            st.cfg.glass.tint_opacity = 0.56;
            st.cfg.glass.accent_override = Some("#38BDF8".into());
            st.status = "Applied Neon Dev Glass preset.".into();
        }
        Action::PresetLight => {
            st.cfg.geometry.edge = BarEdge::Top;
            st.cfg.geometry.height = 42.0;
            st.cfg.geometry.corner_radius = 16.0;
            st.cfg.glass.mode = ThemeMode::Light;
            st.cfg.glass.backdrop = BackdropMode::Auto;
            st.cfg.glass.tint_opacity = 0.68;
            st.cfg.glass.accent_override = Some("#2563EB".into());
            st.status = "Applied Frosted Light preset.".into();
        }
        Action::PresetSharp => {
            st.cfg.geometry.edge = BarEdge::Bottom;
            st.cfg.geometry.height = 42.0;
            st.cfg.geometry.corner_radius = 8.0;
            st.cfg.glass.mode = ThemeMode::Dark;
            st.cfg.glass.backdrop = BackdropMode::Solid;
            st.cfg.glass.tint_opacity = 0.88;
            st.cfg.glass.accent_override = Some("#A78BFA".into());
            st.status = "Applied Sharp Focus preset.".into();
        }
        Action::PresetPill => {
            st.cfg.geometry.edge = BarEdge::Bottom;
            st.cfg.geometry.height = 50.0;
            st.cfg.geometry.corner_radius = 25.0;
            st.cfg.glass.mode = ThemeMode::Dark;
            st.cfg.glass.backdrop = BackdropMode::Auto;
            st.cfg.glass.tint_opacity = 0.52;
            st.cfg.glass.accent_override = Some("#34D399".into());
            st.status = "Applied Midnight Pill preset.".into();
        }
        Action::OpenToml => {
            let _ = std::process::Command::new("notepad.exe").arg(config_io::config_path()).spawn();
            st.status = "Opened config.toml in Notepad.".into();
            paint_studio(st);
            return;
        }
        Action::ResetDefaults => {
            st.cfg = Config::default();
            st.status = "Reset all settings to defaults.".into();
        }
        Action::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            st.status = "Windows 10 taskbar restored.".into();
            paint_studio(st);
            return;
        }
        Action::QuitApp => {
            taskbar::restore_taskbar(None);
            unsafe { PostQuitMessage(0); }
            return;
        }
    }

    st.cfg.clamp();
    let _ = config_io::save_config(&st.cfg);
    st.palette = studio_palette(&st.cfg);
    let live = !matches!(st.cfg.glass.backdrop, BackdropMode::Solid);
    st.surface.restyle(&st.palette, live, st.cfg.glass.shadow_strength);
    rebuild_layout(st);
    paint_studio(st);
}

fn toggle_island(cfg: &mut Config, id: IslandId) {
    if let Some(pos) = cfg.islands.iter().position(|i| i == &id) {
        cfg.islands.remove(pos);
    } else {
        cfg.islands.insert(1.min(cfg.islands.len()), id);
    }
}

unsafe extern "system" fn studio_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let res: isize = STUDIO.with(|c| {
                let b = c.borrow();
                let Some(st) = b.as_ref() else { return HTTRANSPARENT as isize };
                let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                if !st.surface.hit_content(x, y) {
                    return HTTRANSPARENT as isize;
                }
                if y < 56.0 && x < WIN_W - 56.0 {
                    return HTCAPTION as isize;
                }
                HTCLIENT as isize
            });
            LRESULT(res)
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            STUDIO.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    if !st.tracking_mouse {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        st.tracking_mouse = true;
                    }
                    let (x, y) = st.surface.client_to_content(px, py);
                    if let Some((sk, sx, sw)) = st.dragging_slider {
                        apply_slider(st, sk, (x - sx) / sw);
                        return;
                    }
                    let hit = st.hits.iter().position(|b| x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h);
                    if hit != st.hovered {
                        st.hovered = hit;
                        paint_studio(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            STUDIO.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    st.tracking_mouse = false;
                    if st.hovered.take().is_some() {
                        paint_studio(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            STUDIO.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    let (x, y) = st.surface.client_to_content(px, py);
                    let mut slider_hit = None;
                    let mut action_hit = None;
                    for b in &st.hits {
                        if x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h {
                            if let ControlKind::Slider { kind, .. } = b.kind {
                                let tw = (b.w - 48.0).max(20.0);
                                slider_hit = Some((kind, b.x, tw));
                            } else {
                                action_hit = b.action;
                            }
                            break;
                        }
                    }
                    if let Some((sk, sx, sw)) = slider_hit {
                        st.dragging_slider = Some((sk, sx, sw));
                        SetCapture(hwnd);
                        apply_slider(st, sk, (x - sx) / sw);
                    } else if let Some(act) = action_hit {
                        apply_action(st, act);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            STUDIO.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    if st.dragging_slider.take().is_some() {
                        let _ = ReleaseCapture();
                    }
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            STUDIO_OPEN.store(false, Ordering::SeqCst);
            STUDIO.with(|c| *c.borrow_mut() = None);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
