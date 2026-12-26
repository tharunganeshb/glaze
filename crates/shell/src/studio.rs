//! Glaze Studio v2.0 — Frosted Crystal Live Customization Panel (GPL-3.0).
//!
//! Features Dark Mode, Luminous White Glassmorphism (Crystal White), 6 Curated Color Palettes,
//! 5 Hover Animation Styles (Wave/Bounce/Glow/Lift/Minimal), Scroll-Over-Bar Actions
//! (Volume/Brightness/Windows/Profile), Per-Monitor App Filtering, Live Replace-Taskbar Toggle,
//! Startup Time & Active Uptime readout, and guaranteed taskbar restoration on Quit.

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::{build_glaze_palette, paint_crystal_chrome_cfg};
use crate::{bar, config_io};
use smooth_compose::{Align, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use win10ui_core::config::{
    parse_hex_rgb, BackdropMode, BarEdge, BarScrollAction, ColorPalettePreset, Config,
    GlassSurfaceStyle, HoverAnimationStyle, IslandId, MiddleClickAction, MonitorAppFilter,
    MotionPreset, ThemeMode,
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
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, HTCAPTION, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_SHOW, SW_SHOWNOACTIVATE, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

static STUDIO_OPEN: AtomicBool = AtomicBool::new(false);

const WIN_W: f32 = 816.0;
const WIN_H: f32 = 656.0;
const SIDEBAR_W: f32 = 198.0;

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
    (StudioTab::Bar, IC_BAR, "Bar & Monitors"),
    (StudioTab::Islands, IC_ISLANDS, "Islands"),
    (StudioTab::HomePanel, IC_HOME, "Home Panel"),
    (StudioTab::AiLimits, IC_AI, "AI Limits"),
    (StudioTab::Profiles, IC_PROFILES, "Profiles & Snap"),
    (StudioTab::Safety, IC_SAFETY, "Safety & About"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderKind {
    Opacity,
    BarOpacity,
    WhiteFrost,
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
    SetPalette(ColorPalettePreset),
    SetSurfaceStyle(GlassSurfaceStyle),
    SetGradientPreset(usize),
    ToggleGradient,
    SetHoverStyle(HoverAnimationStyle),
    SetMotion(MotionPreset),
    SetEdge(BarEdge),
    SetMonitorFilter(MonitorAppFilter),
    SetScrollAction(BarScrollAction),
    SetMiddleClick(MiddleClickAction),
    SetProfile(usize),
    SetFocusMinutes(u32),
    ToggleReplaceTaskbar,
    ToggleReplaceWinKey,
    ToggleClickThrough,
    ToggleBarVisible,
    ToggleAllMonitors,
    ToggleClock24,
    ToggleSeconds,
    ToggleIslandDisks,
    ToggleIslandMemory,
    ToggleIslandProcessor,
    ToggleIslandNetwork,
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
    OpenToml,
    ResetDefaults,
    RestoreTaskbar,
    QuitApp,
}

enum ControlKind {
    PillBtn { label: String, active: bool },
    Toggle { on: bool },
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
    dragging_slider: Option<(SliderKind, f32, f32)>,
    tracking_mouse: bool,
    status: String,
}

thread_local! {
    static STUDIO: RefCell<Option<StudioState>> = const { RefCell::new(None) };
}

pub fn close_studio() {
    let hwnd = STUDIO.with(|c| c.borrow().as_ref().map(|st| st.hwnd));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

pub fn open_studio_window() {
    open_studio_on_tab(StudioTab::Appearance, true);
}

pub fn open_studio_on_tab(initial_tab: StudioTab, activate: bool) {
    if STUDIO_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some((gfx, palette, cfg)) = bar::shared_gfx_and_palette() else {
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
    let win_y = mon.physical_rect.top + (mon.physical_rect.height() - (WIN_H * scale) as i32) / 2 - 22 - pad_px;

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            STUDIO_OPEN.store(false, Ordering::SeqCst);
            return;
        };
        let cls = w!("GlazeV2GlassStudio");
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
            w!("Glaze Studio v2.0"),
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

        let (boot_ms, up_s) = bar::session_telemetry();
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
            status: format!("Glaze v3.0.0 (GPL-3.0) • Boot: {boot_ms} ms • Active: {up_s}s • Win+Alt+H hide • Win+Alt+T click-through • Win+Alt+N alerts"),
        };
        rebuild_layout(&mut st);
        paint_studio(&st);
        STUDIO.with(|c| *c.borrow_mut() = Some(st));

        let flags = if activate { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), win_x, win_y, total_w, total_h, flags);
        let _ = ShowWindow(hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
    }
}

fn rebuild_layout(st: &mut StudioState) {
    st.cards.clear();
    st.hits.clear();

    st.hits.push(HitItem {
        x: WIN_W - 44.0,
        y: 16.0,
        w: 28.0,
        h: 28.0,
        kind: ControlKind::CloseBtn,
        action: Some(Action::Close),
    });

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
    let mut y = 68.0;

    let card = |cards: &mut Vec<RowCard>, y: f32, h: f32, t: &str, s: &str, reserve: f32| {
        cards.push(RowCard { y, h, title: t.into(), subtitle: s.into(), right_reserve: reserve });
    };
    let toggle = |hits: &mut Vec<HitItem>, y: f32, h: f32, on: bool, act: Action| {
        hits.push(HitItem { x: re - 56.0, y: y + (h - 24.0) * 0.5, w: 44.0, h: 24.0, kind: ControlKind::Toggle { on }, action: Some(act) });
    };
    let slider = |hits: &mut Vec<HitItem>, y: f32, h: f32, kind: SliderKind, frac: f32, label: String| {
        hits.push(HitItem {
            x: re - 204.0,
            y: y + (h - 22.0) * 0.5,
            w: 192.0,
            h: 22.0,
            kind: ControlKind::Slider { kind, frac: frac.clamp(0.0, 1.0), value_label: label },
            action: None,
        });
    };

    match st.tab {
        StudioTab::General => {
            card(&mut st.cards, y, 52.0, "Replace the Windows Taskbar", "Hides Windows taskbar on launch; Quit restores it cleanly", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.replace_taskbar, Action::ToggleReplaceTaskbar);
            y += 60.0;

            card(&mut st.cards, y, 52.0, "Replace Windows Key Start Menu", "Pressing Win opens Glaze's native Rust Start Menu", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.replace_win_key, Action::ToggleReplaceWinKey);
            y += 60.0;

            card(&mut st.cards, y, 52.0, "Hide / Reappear Glaze Bar (Win+Alt+H)", "Toggle floating bar visibility anytime with Win+Alt+H", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 12.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Hide / Show".into(), active: false }, action: Some(Action::ToggleBarVisible) });
            y += 60.0;

            card(&mut st.cards, y, 52.0, "Show on Every Monitor", "Native GPU glass islands across all connected screens", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.geometry.all_monitors, Action::ToggleAllMonitors);
            y += 60.0;

            card(&mut st.cards, y, 52.0, "24-Hour Clock & Seconds", "Customize the Date & Clock island format", 164.0);
            st.hits.push(HitItem { x: re - 150.0, y: y + 12.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "24h".into(), active: st.cfg.clock_24h }, action: Some(Action::ToggleClock24) });
            st.hits.push(HitItem { x: re - 78.0, y: y + 12.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Seconds".into(), active: st.cfg.show_seconds }, action: Some(Action::ToggleSeconds) });
            y += 60.0;

            card(&mut st.cards, y, 52.0, "Step Aside for Fullscreen Games", "Yields only true fullscreen games (never maximized apps)", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.game_mode.auto_yield_fullscreen, Action::ToggleGameYield);
            y += 60.0;

            card(&mut st.cards, y, 52.0, "Win10 Snap Tiling (Win+Alt+Arrows / C)", "DWM-border-compensated halves & center focus tiling", 76.0);
            toggle(&mut st.hits, y, 52.0, st.cfg.snap.enabled, Action::ToggleSnap);
        }
        StudioTab::Appearance => {
            let is_light = matches!(st.cfg.glass.mode, ThemeMode::Light)
                || matches!(st.cfg.glass.palette_preset, ColorPalettePreset::CrystalWhite | ColorPalettePreset::NordicIce);
            card(&mut st.cards, y, 48.0, "Glass Surface Style", "Crystal, Acrylic, Velvet or Prism", 336.0);
            let styles = [
                (GlassSurfaceStyle::FrostedCrystal, "Crystal"),
                (GlassSurfaceStyle::PureAcrylic, "Acrylic"),
                (GlassSurfaceStyle::VelvetMatte, "Velvet"),
                (GlassSurfaceStyle::LiquidPrism, "Prism"),
            ];
            for (i, &(ss, lbl)) in styles.iter().enumerate() {
                st.hits.push(HitItem { x: re - 322.0 + i as f32 * 80.0, y: y + 10.0, w: 74.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.glass.surface_style == ss }, action: Some(Action::SetSurfaceStyle(ss)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 64.0, "8 Curated Color Palettes", "Instant palettes for every surface", 372.0);
            let palettes = [
                (ColorPalettePreset::CrystalWhite, "Crystal"),
                (ColorPalettePreset::NordicIce, "Nordic"),
                (ColorPalettePreset::ObsidianGlass, "Obsidian"),
                (ColorPalettePreset::AuroraSlate, "Aurora"),
                (ColorPalettePreset::RoseQuartz, "Rose"),
                (ColorPalettePreset::EmeraldMist, "Emerald"),
                (ColorPalettePreset::AmberDusk, "Amber"),
                (ColorPalettePreset::AutoWallpaper, "Wallpaper"),
            ];
            for (i, &(pp, lbl)) in palettes.iter().enumerate() {
                let row = i / 4;
                let col = i % 4;
                st.hits.push(HitItem {
                    x: re - 356.0 + col as f32 * 88.0,
                    y: y + 6.0 + row as f32 * 28.0,
                    w: 82.0,
                    h: 24.0,
                    kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.glass.palette_preset == pp },
                    action: Some(Action::SetPalette(pp)),
                });
            }
            y += 71.0;

            card(&mut st.cards, y, 48.0, "Custom 2-Stop Color Gradient", "Blend dual accent hues across frosted surfaces", 316.0);
            st.hits.push(HitItem { x: re - 306.0, y: y + 10.0, w: 54.0, h: 28.0, kind: ControlKind::PillBtn { label: if st.cfg.glass.gradient_enabled { "On" } else { "Off" }.into(), active: st.cfg.glass.gradient_enabled }, action: Some(Action::ToggleGradient) });
            for (i, lbl) in ["Ocean", "Sunset", "Mint", "Prism"].iter().enumerate() {
                st.hits.push(HitItem { x: re - 246.0 + i as f32 * 60.0, y: y + 10.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: (*lbl).into(), active: false }, action: Some(Action::SetGradientPreset(i)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Mode & Glass Opacity", "Dark / White Glass plus translucency level", 344.0);
            st.hits.push(HitItem { x: re - 336.0, y: y + 10.0, w: 54.0, h: 28.0, kind: ControlKind::PillBtn { label: "Dark".into(), active: !is_light }, action: Some(Action::SetTheme(ThemeMode::Dark)) });
            st.hits.push(HitItem { x: re - 278.0, y: y + 10.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "White".into(), active: is_light }, action: Some(Action::SetTheme(ThemeMode::Light)) });
            slider(&mut st.hits, y, 48.0, SliderKind::Opacity, (st.cfg.glass.tint_opacity - 0.30) / 0.65, format!("{:.0}%", st.cfg.glass.tint_opacity * 100.0));
            y += 55.0;

            card(&mut st.cards, y, 48.0, "White Crystal Frost Sheen", "Specular top highlight & bright crystal rim", 214.0);
            slider(&mut st.hits, y, 48.0, SliderKind::WhiteFrost, st.cfg.glass.white_glass_frost, format!("{:.0}%", st.cfg.glass.white_glass_frost * 100.0));
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Hover Animation Style", "Dock icon & island hover motion", 316.0);
            let hovers = [
                (HoverAnimationStyle::Wave, "Wave"),
                (HoverAnimationStyle::Bounce, "Bounce"),
                (HoverAnimationStyle::Glow, "Glow"),
                (HoverAnimationStyle::Lift, "Lift"),
                (HoverAnimationStyle::Minimal, "Minimal"),
            ];
            for (i, &(hs, lbl)) in hovers.iter().enumerate() {
                st.hits.push(HitItem { x: re - 308.0 + i as f32 * 60.0, y: y + 10.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.motion.hover_style == hs }, action: Some(Action::SetHoverStyle(hs)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Motion Physics", "Interruptible native Rust springs", 316.0);
            let motions = [
                (MotionPreset::Snappy, "Snappy"),
                (MotionPreset::Silky, "Silky"),
                (MotionPreset::Bouncy, "Bouncy"),
                (MotionPreset::Calm, "Calm"),
                (MotionPreset::Instant, "Instant"),
            ];
            for (i, &(m, lbl)) in motions.iter().enumerate() {
                st.hits.push(HitItem { x: re - 308.0 + i as f32 * 60.0, y: y + 10.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.motion.preset == m }, action: Some(Action::SetMotion(m)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Hover Wave Magnify", "Peak icon zoom scale under pointer", 214.0);
            slider(&mut st.hits, y, 48.0, SliderKind::HoverMagnify, (st.cfg.motion.hover_magnify - 1.0) / 0.35, format!("{:.2}x", st.cfg.motion.hover_magnify));
        }
        StudioTab::Bar => {
            card(&mut st.cards, y, 48.0, "Screen Edge", "Place the floating glass bar on any monitor edge", 262.0);
            let edges = [(BarEdge::Bottom, "Bottom"), (BarEdge::Top, "Top"), (BarEdge::Left, "Left"), (BarEdge::Right, "Right")];
            for (i, &(e, lbl)) in edges.iter().enumerate() {
                st.hits.push(HitItem { x: re - 248.0 + i as f32 * 60.0, y: y + 10.0, w: 56.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.edge == e }, action: Some(Action::SetEdge(e)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Per-Monitor Window Icons", "Show all apps or isolate each monitor to its own apps", 268.0);
            let filters = [
                (MonitorAppFilter::AllMonitors, "All Screens"),
                (MonitorAppFilter::ThisMonitorOnly, "Per Monitor"),
                (MonitorAppFilter::PrimaryOnly, "Main Only"),
            ];
            for (i, &(mf, lbl)) in filters.iter().enumerate() {
                st.hits.push(HitItem { x: re - 258.0 + i as f32 * 84.0, y: y + 10.0, w: 80.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.monitor_app_filter == mf }, action: Some(Action::SetMonitorFilter(mf)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Scroll Over Taskbar Action", "Wheel over bar: volume, bright, apps", 300.0);
            let scrolls = [
                (BarScrollAction::Volume, "Volume"),
                (BarScrollAction::Brightness, "Bright"),
                (BarScrollAction::SwitchWindows, "Windows"),
                (BarScrollAction::CycleProfile, "Profile"),
            ];
            for (i, &(sa, lbl)) in scrolls.iter().enumerate() {
                st.hits.push(HitItem { x: re - 288.0 + i as f32 * 70.0, y: y + 10.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.scroll_action == sa }, action: Some(Action::SetScrollAction(sa)) });
            }
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Click-Through Mode (Win+Alt+T)", "Clicks pass through bar; hold Ctrl to interact", 76.0);
            toggle(&mut st.hits, y, 48.0, st.cfg.geometry.click_through, Action::ToggleClickThrough);
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Bar Transparency", "GPU root opacity from 15% ghost to 100% solid", 214.0);
            slider(&mut st.hits, y, 48.0, SliderKind::BarOpacity, (st.cfg.glass.bar_opacity - 0.15) / 0.85, format!("{:.0}%", st.cfg.glass.bar_opacity * 100.0));
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Middle-Click App Icon", "Close window (browser-tab style) or launch new window", 220.0);
            st.hits.push(HitItem { x: re - 208.0, y: y + 10.0, w: 96.0, h: 28.0, kind: ControlKind::PillBtn { label: "Close App".into(), active: st.cfg.geometry.middle_click_action == MiddleClickAction::CloseWindow }, action: Some(Action::SetMiddleClick(MiddleClickAction::CloseWindow)) });
            st.hits.push(HitItem { x: re - 106.0, y: y + 10.0, w: 96.0, h: 28.0, kind: ControlKind::PillBtn { label: "New Window".into(), active: st.cfg.geometry.middle_click_action == MiddleClickAction::NewInstance }, action: Some(Action::SetMiddleClick(MiddleClickAction::NewInstance)) });
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Bar Height & Radius", "Adjust bar height (38–64px)", 214.0);
            slider(&mut st.hits, y, 48.0, SliderKind::BarHeight, (st.cfg.geometry.height - 38.0) / 26.0, format!("{:.0} px", st.cfg.geometry.height));
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Corner Radius", "Sharp architectural to full crystal pill", 214.0);
            slider(&mut st.hits, y, 48.0, SliderKind::CornerRadius, (st.cfg.geometry.corner_radius - 4.0) / 24.0, format!("{:.0} px", st.cfg.geometry.corner_radius));
            y += 55.0;

            card(&mut st.cards, y, 48.0, "Island Gap", "Spacing between floating glass islands", 214.0);
            slider(&mut st.hits, y, 48.0, SliderKind::IslandGap, (st.cfg.geometry.island_gap - 4.0) / 18.0, format!("{:.0} px", st.cfg.geometry.island_gap));
        }
        StudioTab::Islands => {
            card(&mut st.cards, y, 54.0, "System Telemetry Islands", "Disks free, RAM ring, CPU wave & live Network throughput", 276.0);
            st.hits.push(HitItem { x: re - 266.0, y: y + 13.0, w: 62.0, h: 28.0, kind: ControlKind::PillBtn { label: "Disks".into(), active: st.cfg.islands.contains(&IslandId::Disks) }, action: Some(Action::ToggleIslandDisks) });
            st.hits.push(HitItem { x: re - 200.0, y: y + 13.0, w: 62.0, h: 28.0, kind: ControlKind::PillBtn { label: "RAM".into(), active: st.cfg.islands.contains(&IslandId::Memory) }, action: Some(Action::ToggleIslandMemory) });
            st.hits.push(HitItem { x: re - 134.0, y: y + 13.0, w: 62.0, h: 28.0, kind: ControlKind::PillBtn { label: "CPU".into(), active: st.cfg.islands.contains(&IslandId::Processor) }, action: Some(Action::ToggleIslandProcessor) });
            st.hits.push(HitItem { x: re - 68.0, y: y + 13.0, w: 58.0, h: 28.0, kind: ControlKind::PillBtn { label: "Net".into(), active: st.cfg.islands.contains(&IslandId::Network) }, action: Some(Action::ToggleIslandNetwork) });
            y += 64.0;

            card(&mut st.cards, y, 54.0, "AI Plan Limits Rings", "Live Codex, Antigravity & OpenCode quota meters", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.islands.contains(&IslandId::AiLimits), Action::ToggleIslandAiLimits);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Dynamic Center Pill", "SMTC media, screenshot fly-in, timers & Home Panel", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.islands.contains(&IslandId::Pill), Action::ToggleIslandPill);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Apps Dock & Start Grid", "Native icons with 60fps hover styles + 24-app Start modal", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.islands.contains(&IslandId::Apps), Action::ToggleIslandApps);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Date/Clock & Quick Settings", "Per-monitor brightness, volume slider & color picker", 168.0);
            st.hits.push(HitItem { x: re - 150.0, y: y + 13.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Clock".into(), active: st.cfg.islands.contains(&IslandId::Clock) }, action: Some(Action::ToggleIslandClock) });
            st.hits.push(HitItem { x: re - 78.0, y: y + 13.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Quick".into(), active: st.cfg.islands.contains(&IslandId::QuickSettings) }, action: Some(Action::ToggleIslandQuick) });
        }
        StudioTab::HomePanel => {
            card(&mut st.cards, y, 54.0, "Media Player", "Live Windows 10 SMTC now-playing controls", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.home_panel.music, Action::ToggleHomeMusic);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Timer & Focus Mode", "Quick 5m / 15m / Focus countdown in center pill", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.home_panel.timer_focus, Action::ToggleHomeTimer);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Screenshot Stash & Clipboard", "Recent captures and copied items ready to copy", 76.0);
            toggle(&mut st.hits, y, 54.0, st.cfg.home_panel.stash, Action::ToggleHomeStash);
            y += 64.0;

            card(&mut st.cards, y, 54.0, "To-Do List & Mini Calendar", "Quick tasks and current week highlight", 168.0);
            st.hits.push(HitItem { x: re - 152.0, y: y + 13.0, w: 68.0, h: 28.0, kind: ControlKind::PillBtn { label: "To-Do".into(), active: st.cfg.home_panel.todo }, action: Some(Action::ToggleHomeTodo) });
            st.hits.push(HitItem { x: re - 78.0, y: y + 13.0, w: 66.0, h: 28.0, kind: ControlKind::PillBtn { label: "Cal".into(), active: st.cfg.home_panel.calendar }, action: Some(Action::ToggleHomeCalendar) });
            y += 64.0;

            card(&mut st.cards, y, 54.0, "Focus Session Length", "Default minutes when starting Focus from Home Panel", 230.0);
            for (i, &m) in [15u32, 25, 45, 60].iter().enumerate() {
                st.hits.push(HitItem { x: re - 216.0 + i as f32 * 52.0, y: y + 13.0, w: 46.0, h: 28.0, kind: ControlKind::PillBtn { label: format!("{m}m"), active: st.cfg.home_panel.focus_minutes == m }, action: Some(Action::SetFocusMinutes(m)) });
            }
        }
        StudioTab::AiLimits => {
            card(&mut st.cards, y, 60.0, "T3 Code / Antigravity / OpenCode", "Reads local ~/.t3/userdata/usage-summary-cache-v1.json", 76.0);
            toggle(&mut st.hits, y, 60.0, st.cfg.ai_limits.read_t3_code, Action::ToggleAiT3);
            y += 70.0;

            card(&mut st.cards, y, 60.0, "Codex Local Rate Limits", "Reads latest ~/.codex/sessions JSONL rate_limits", 76.0);
            toggle(&mut st.hits, y, 60.0, st.cfg.ai_limits.read_codex, Action::ToggleAiCodex);
            y += 70.0;

            card(&mut st.cards, y, 60.0, "Show AI Limits Island on Bar", "Compact rings turn amber when remaining quota <= 25%", 76.0);
            toggle(&mut st.hits, y, 60.0, st.cfg.islands.contains(&IslandId::AiLimits), Action::ToggleIslandAiLimits);
            y += 70.0;

            card(&mut st.cards, y, 64.0, "100% Local Privacy", "Reads only files already on your PC — zero accounts, zero telemetry.", 20.0);
        }
        StudioTab::Profiles => {
            for (i, prof) in st.cfg.profiles.iter().take(4).enumerate() {
                let active = st.cfg.active_profile.eq_ignore_ascii_case(&prof.name);
                let sub = format!("DND: {} • Hidden islands: {}", if prof.dnd { "On" } else { "Off" }, prof.hidden_islands.len());
                card(&mut st.cards, y, 56.0, &prof.name, &sub, 114.0);
                st.hits.push(HitItem { x: re - 96.0, y: y + 14.0, w: 84.0, h: 28.0, kind: ControlKind::PillBtn { label: if active { "Active" } else { "Switch" }.into(), active }, action: Some(Action::SetProfile(i)) });
                y += 66.0;
            }
            card(&mut st.cards, y, 56.0, "Per-Monitor Pinned Apps", "Configure monitor_pinned.{0,1} in config.toml for monitor-specific pins", 20.0);
        }
        StudioTab::Safety => {
            let (boot_ms, up_s) = bar::session_telemetry();
            card(
                &mut st.cards,
                y,
                60.0,
                "Glaze v3.0.0 • GNU GPL-3.0",
                &format!("Startup: {boot_ms} ms • Uptime: {}m {}s • Win+Alt+H/T/N/B/D/V/Space/E", up_s / 60, up_s % 60),
                20.0,
            );
            y += 70.0;

            card(&mut st.cards, y, 56.0, "Restore Windows 10 Taskbar", "Unconditionally restores primary & secondary taskbars now", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Restore Now".into(), active: true }, action: Some(Action::RestoreTaskbar) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Edit config.toml Directly", "Hot-reloads live in 0.5s after saving in Notepad", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Open TOML".into(), active: false }, action: Some(Action::OpenToml) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Reset All Settings", "Restore default Frosted Crystal Glass & islands", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Reset".into(), active: false }, action: Some(Action::ResetDefaults) });
            y += 66.0;

            card(&mut st.cards, y, 56.0, "Quit Glaze & Restore Windows Taskbar", "Closes all monitor bars and brings back your old taskbar immediately", 130.0);
            st.hits.push(HitItem { x: re - 114.0, y: y + 14.0, w: 102.0, h: 28.0, kind: ControlKind::PillBtn { label: "Quit Glaze".into(), active: true }, action: Some(Action::QuitApp) });
        }
    }
}

fn paint_studio(st: &StudioState) {
    let pal = st.palette;
    let rx = SIDEBAR_W + 22.0;
    let rw = WIN_W - rx - 22.0;

    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, WIN_W, WIN_H, 18.0, pal, &st.cfg);

        // Translucent left sidebar panel + divider
        p.fill(
            rect(0.0, 0.0, SIDEBAR_W, WIN_H),
            0.0,
            if pal.dark { Color::BLACK.alpha(0.22) } else { Color::WHITE.alpha(0.32) },
        );
        p.fill(rect(SIDEBAR_W, 0.0, 1.0, WIN_H), 0.0, pal.line);

        p.circle(26.0, 32.0, 6.0, pal.accent);
        p.text("Glaze Studio", rect(38.0, 18.0, SIDEBAR_W - 46.0, 28.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

        let tab_title = TABS.iter().find(|(t, _, _)| *t == st.tab).map(|(_, _, l)| *l).unwrap_or("Studio");
        p.text(tab_title, rect(rx, 16.0, 420.0, 34.0), TextStyle { size: 20.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

        for c in &st.cards {
            let r = rect(rx, c.y, rw, c.h);
            p.fill(r, 12.0, pal.card);
            p.stroke(r, 12.0, 1.0, pal.line);
            let tw = (rw - c.right_reserve - 18.0).max(160.0);
            p.text(&c.title, rect(rx + 14.0, c.y + 7.0, tw, 22.0), TextStyle { size: 13.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
            p.text(&c.subtitle, rect(rx + 14.0, c.y + 27.0, tw, 20.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
        }

        for (i, h) in st.hits.iter().enumerate() {
            let hov = st.hovered == Some(i);
            let r = rect(h.x, h.y, h.w, h.h);
            match &h.kind {
                ControlKind::SidebarTab { icon, label, active } => {
                    if *active {
                        p.fill(r, 9.0, pal.accent.alpha(0.22));
                        p.stroke(r, 9.0, 1.0, pal.accent.alpha(0.78));
                    } else if hov {
                        p.fill(r, 9.0, pal.card);
                    }
                    p.icon(*icon, rect(h.x + 8.0, h.y, 22.0, h.h), 13.0, if *active { pal.accent } else { pal.dim });
                    p.text(label, rect(h.x + 34.0, h.y, h.w - 40.0, h.h), TextStyle { size: 12.5, weight: if *active { 600 } else { 500 }, align: Align::Left, color: if *active { pal.text } else { pal.dim }, wrap: false });
                }
                ControlKind::PillBtn { label, active } => {
                    p.fill(r, 8.0, if *active { pal.accent.alpha(0.26) } else if hov { pal.raised } else { pal.well });
                    p.stroke(r, 8.0, 1.0, if *active { pal.accent.alpha(0.80) } else if hov { pal.rim } else { pal.line });
                    p.text(label, r, TextStyle { size: 11.2, weight: 600, align: Align::Center, color: if *active { pal.text } else { pal.dim }, wrap: false });
                }
                ControlKind::Toggle { on } => {
                    p.fill(r, h.h * 0.5, if *on { pal.accent } else { pal.track });
                    let kx = if *on { h.x + h.w - h.h * 0.5 } else { h.x + h.h * 0.5 };
                    p.circle(kx, h.y + h.h * 0.5, h.h * 0.36, Color::WHITE);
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
                    if hov { p.fill(r, 8.0, pal.raised); }
                    p.icon(IC_CLOSE, r, 11.5, pal.dim);
                }
            }
        }

        p.text(&st.status, rect(rx, WIN_H - 32.0, rw, 20.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
    });
}

fn restyle_and_save(st: &mut StudioState) {
    st.cfg.clamp();
    let _ = config_io::save_config(&st.cfg);
    st.palette = build_glaze_palette(&st.cfg, None);
    let live = !matches!(st.cfg.glass.backdrop, BackdropMode::Solid);
    st.surface.restyle(&st.palette, live, st.cfg.glass.shadow_strength);
    rebuild_layout(st);
    paint_studio(st);
}

fn apply_slider(st: &mut StudioState, kind: SliderKind, frac: f32) {
    let f = frac.clamp(0.0, 1.0);
    match kind {
        SliderKind::Opacity => st.cfg.glass.tint_opacity = 0.30 + f * 0.65,
        SliderKind::BarOpacity => st.cfg.glass.bar_opacity = 0.15 + f * 0.85,
        SliderKind::WhiteFrost => st.cfg.glass.white_glass_frost = f,
        SliderKind::BarHeight => st.cfg.geometry.height = (38.0 + f * 26.0).round(),
        SliderKind::CornerRadius => st.cfg.geometry.corner_radius = (4.0 + f * 24.0).round(),
        SliderKind::IslandGap => st.cfg.geometry.island_gap = (4.0 + f * 18.0).round(),
        SliderKind::HoverMagnify => st.cfg.motion.hover_magnify = 1.0 + f * 0.35,
    }
    restyle_and_save(st);
}

enum StudioPost {
    Stay,
    Close,
    Quit,
}

fn apply_action(st: &mut StudioState, act: Action) -> StudioPost {
    match act {
        Action::Close => return StudioPost::Close,
        Action::SelectTab(t) => {
            st.tab = t;
            rebuild_layout(st);
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::SetTheme(m) => {
            st.cfg.glass.mode = m;
            st.cfg.glass.palette_preset = match m {
                ThemeMode::Light => ColorPalettePreset::CrystalWhite,
                ThemeMode::Dark | ThemeMode::AutoSystem => ColorPalettePreset::ObsidianGlass,
            };
            st.cfg.glass.accent_override = None;
        }
        Action::SetPalette(pp) => {
            st.cfg.glass.palette_preset = pp;
            st.cfg.glass.accent_override = None;
            st.cfg.glass.mode = if matches!(pp, ColorPalettePreset::CrystalWhite | ColorPalettePreset::NordicIce) {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            st.cfg.glass.use_wallpaper_palette = matches!(pp, ColorPalettePreset::AutoWallpaper);
            st.status = format!("Applied palette -> {pp:?}");
        }
        Action::SetSurfaceStyle(ss) => {
            st.cfg.glass.surface_style = ss;
            st.status = format!("Glass surface -> {ss:?}");
        }
        Action::ToggleGradient => {
            st.cfg.glass.gradient_enabled = !st.cfg.glass.gradient_enabled;
            st.status = if st.cfg.glass.gradient_enabled { "2-stop gradient wash enabled.".into() } else { "2-stop gradient wash disabled.".into() };
        }
        Action::SetGradientPreset(idx) => {
            let (s, e, name) = match idx {
                0 => ("#38BDF8", "#818CF8", "Ocean"),
                1 => ("#F472B6", "#F59E0B", "Sunset"),
                2 => ("#34D399", "#38BDF8", "Mint"),
                _ => ("#A855F7", "#38BDF8", "Prism"),
            };
            st.cfg.glass.gradient_enabled = true;
            st.cfg.glass.gradient_start = s.into();
            st.cfg.glass.gradient_end = e.into();
            st.status = format!("Applied {name} gradient ({s} -> {e}).");
        }
        Action::SetHoverStyle(hs) => st.cfg.motion.hover_style = hs,
        Action::SetMotion(m) => st.cfg.motion.preset = m,
        Action::SetEdge(e) => st.cfg.geometry.edge = e,
        Action::SetMonitorFilter(mf) => st.cfg.geometry.monitor_app_filter = mf,
        Action::SetScrollAction(sa) => st.cfg.geometry.scroll_action = sa,
        Action::SetMiddleClick(mc) => st.cfg.geometry.middle_click_action = mc,
        Action::SetFocusMinutes(m) => st.cfg.home_panel.focus_minutes = m,
        Action::SetProfile(idx) => {
            if let Some(p) = st.cfg.profiles.get(idx) {
                st.cfg.active_profile = p.name.clone();
                st.status = format!("Active profile -> {}", p.name);
            }
        }
        Action::ToggleReplaceTaskbar => {
            st.cfg.replace_taskbar = !st.cfg.replace_taskbar;
            if st.cfg.replace_taskbar {
                taskbar::hide_taskbar();
                st.status = "Windows taskbar hidden (Quit or Restore brings it back).".into();
            } else {
                taskbar::restore_taskbar(None);
                st.status = "Windows taskbar restored side-by-side.".into();
            }
        }
        Action::ToggleReplaceWinKey => {
            st.cfg.replace_win_key = !st.cfg.replace_win_key;
            st.status = if st.cfg.replace_win_key {
                "Windows key now opens Glaze's native Rust Start Menu.".into()
            } else {
                "Windows key handed back to Windows Start Menu.".into()
            };
        }
        Action::ToggleClickThrough => {
            st.cfg.geometry.click_through = !st.cfg.geometry.click_through;
            st.status = if st.cfg.geometry.click_through {
                "Click-Through ON (hold Ctrl to click bar, or press Win+Alt+T to disable).".into()
            } else {
                "Click-Through OFF — bar receives clicks normally.".into()
            };
        }
        Action::ToggleBarVisible => {
            bar::toggle_bar_visibility();
            st.status = "Toggled Glaze bar visibility (shortcut: Win+Alt+H).".into();
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::ToggleAllMonitors => st.cfg.geometry.all_monitors = !st.cfg.geometry.all_monitors,
        Action::ToggleClock24 => st.cfg.clock_24h = !st.cfg.clock_24h,
        Action::ToggleSeconds => st.cfg.show_seconds = !st.cfg.show_seconds,
        Action::ToggleIslandDisks => toggle_island(&mut st.cfg, IslandId::Disks),
        Action::ToggleIslandMemory => toggle_island(&mut st.cfg, IslandId::Memory),
        Action::ToggleIslandProcessor => toggle_island(&mut st.cfg, IslandId::Processor),
        Action::ToggleIslandNetwork => toggle_island(&mut st.cfg, IslandId::Network),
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
        Action::OpenToml => {
            let _ = std::process::Command::new("notepad.exe").arg(config_io::config_path()).spawn();
            st.status = "Opened config.toml in Notepad.".into();
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::ResetDefaults => {
            st.cfg = Config::default();
            st.status = "Reset all settings to defaults.".into();
        }
        Action::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            st.status = "Windows 10 taskbar restored on all monitors.".into();
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::QuitApp => {
            return StudioPost::Quit;
        }
    }

    let _ = parse_hex_rgb("#ffffff"); // keep helper linked
    restyle_and_save(st);
    StudioPost::Stay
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
            let mut post = StudioPost::Stay;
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
                        post = apply_action(st, act);
                    }
                }
            });
            match post {
                StudioPost::Stay => {}
                StudioPost::Close => { let _ = DestroyWindow(hwnd); }
                StudioPost::Quit => { bar::shutdown_all(); }
            }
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
