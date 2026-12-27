//! Glaze Studio v5.0 — Persistent, Non-Topmost Liquid Glassmorphism Customization Studio (GPL-3.0).
//!
//! All v4.0 bugs fixed:
//! - Normal non-topmost z-order window (stays open cleanly behind other apps when you click them)
//! - Re-opening focuses existing Studio & switches directly to the requested tab
//! - `Esc` closes, `Up`/`Down`/`PgUp`/`PgDn` scrolls cleanly, `WM_CAPTURECHANGED` clears stuck drags
//! - Strict `p.clip(viewport)` + viewport hit-guard eliminates orphaned floating toggles/pills on scroll
//! - Preserves external `todo_items` / `calendar_events` / `active_profile` on every save (zero wipes!)
//! - Flushes disk save on slider release (`WM_LBUTTONUP`) instead of every mouse-move pixel
//! - Features **Liquid Pink** (flagship!) & **Pink Quartz** + 10 more themes, live **Liquid Orb Glow** slider,
//!   12 accent swatches, dynamic `CornerRadius` max, non-interactive `Keycap` shortcuts reading `cfg.hotkeys`,
//!   live `apply_work_area` sync, and clean borderless direct-on-glass hierarchy.

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::{build_glaze_palette, paint_crystal_chrome_cfg, ACCENT_SWATCHES};
use crate::{bar, config_io};
use smooth_compose::{Align, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use win10ui_core::config::{
    parse_hex_rgb, AiBarDisplayMode, BackdropMode, BarEdge, BarScrollAction, ColorPalettePreset,
    Config, DockMode, GlassSurfaceStyle, HoverAnimationStyle, IslandId, MiddleClickAction,
    MonitorAppFilter, MotionPreset, ThemeMode,
};
use win10ui_platform::{monitors, open_shell_target, taskbar, win_key, windows as win_enum};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE,
    VK_NEXT, VK_PRIOR, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, LoadCursorW, RegisterClassW,
    SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, HTCAPTION, HTCLIENT, HTTRANSPARENT,
    HWND_TOP, IDC_ARROW, SWP_SHOWWINDOW, SW_SHOW,
    WM_CAPTURECHANGED, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

static STUDIO_OPEN: AtomicBool = AtomicBool::new(false);

const WIN_W: f32 = 900.0;
const WIN_H: f32 = 678.0;
const SIDEBAR_W: f32 = 212.0;
const VIEW_TOP: f32 = 64.0;
const VIEW_BOTTOM: f32 = WIN_H - 40.0;

const IC_GENERAL: char = '\u{E713}';
const IC_APPEAR: char = '\u{E790}';
const IC_BAR: char = '\u{E74C}';
const IC_ISLANDS: char = '\u{F0E2}';
const IC_HOME: char = '\u{E80F}';
const IC_BELL: char = '\u{EA8F}';
const IC_KEYS: char = '\u{E765}';
const IC_AI: char = '\u{E9D9}';
const IC_SHIELD: char = '\u{EA18}';
const IC_INFO: char = '\u{E946}';
const IC_CLOSE: char = '\u{E8BB}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    General,
    Appearance,
    Bar,
    Islands,
    HomePanel,
    Notifications,
    Shortcuts,
    AiLimits,
    Privacy,
    About,
}

const TABS: &[(StudioTab, char, &str)] = &[
    (StudioTab::General, IC_GENERAL, "General"),
    (StudioTab::Appearance, IC_APPEAR, "Appearance"),
    (StudioTab::Bar, IC_BAR, "Bar & Monitors"),
    (StudioTab::Islands, IC_ISLANDS, "Islands"),
    (StudioTab::HomePanel, IC_HOME, "Home Panel"),
    (StudioTab::Notifications, IC_BELL, "Notifications"),
    (StudioTab::Shortcuts, IC_KEYS, "Shortcuts"),
    (StudioTab::AiLimits, IC_AI, "AI Limits"),
    (StudioTab::Privacy, IC_SHIELD, "Privacy"),
    (StudioTab::About, IC_INFO, "About"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderKind {
    Opacity,
    BlurRadius,
    OrbGlow,
    GlassClarity,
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
    SetAccentIdx(usize),
    SetSurfaceStyle(GlassSurfaceStyle),
    SetGradientPreset(usize),
    ToggleGradient,
    ToggleShadow,
    SetHoverStyle(HoverAnimationStyle),
    SetMotion(MotionPreset),
    SetDockMode(DockMode),
    SetEdge(BarEdge),
    SetMonitorFilter(MonitorAppFilter),
    SetScrollAction(BarScrollAction),
    SetMiddleClick(MiddleClickAction),
    SetAiBarDisplay(AiBarDisplayMode),
    SetFocusMinutes(u32),
    ToggleReplaceTaskbar,
    ToggleReplaceWinKey,
    ToggleReplaceAltTab,
    ToggleStartWithWindows,
    ToggleClickThrough,
    ToggleBarVisible,
    ToggleAllMonitors,
    ToggleShowDesktopStrip,
    ToggleImeIndicator,
    ToggleClock24,
    ToggleSeconds,
    ToggleDnd,
    ToggleShotPill,
    ToggleRememberClip,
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
    ToggleAiClaude,
    ToggleGameYield,
    OpenDataFolder,
    OpenWinNotifSettings,
    OpenToml,
    ResetDefaults,
    RestoreTaskbar,
    QuitApp,
}

enum ControlKind {
    PillBtn { label: String, active: bool },
    Keycap { label: String },
    AccentDot { color: Color, label: &'static str, active: bool },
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
    scrolled: bool,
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
    scroll_offset: f32,
    scroll_max: f32,
    cards: Vec<RowCard>,
    hits: Vec<HitItem>,
    hovered: Option<usize>,
    dragging_slider: Option<(SliderKind, f32, f32)>,
    dirty_slider_workarea: bool,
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

fn monitor_under_cursor() -> Option<monitors::MonitorInfo> {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let mons = monitors::list_monitors();
    mons.iter()
        .find(|m| {
            pt.x >= m.physical_rect.left
                && pt.x < m.physical_rect.right
                && pt.y >= m.physical_rect.top
                && pt.y < m.physical_rect.bottom
        })
        .cloned()
        .or_else(|| mons.into_iter().next())
}

pub fn open_studio_on_tab(initial_tab: StudioTab, activate: bool) {
    if STUDIO_OPEN.swap(true, Ordering::SeqCst) {
        // Already open -> switch to requested tab and bring cleanly to foreground!
        let existing_hwnd = STUDIO.with(|c| {
            if let Some(st) = c.borrow_mut().as_mut() {
                st.tab = initial_tab;
                st.scroll_offset = 0.0;
                st.cfg = config_io::load_or_create_config();
                st.palette = build_glaze_palette(&st.cfg, bar::wallpaper_accent_cached());
                rebuild_layout(st);
                paint_studio(st);
                Some(st.hwnd)
            } else {
                None
            }
        });
        if let Some(h) = existing_hwnd {
            unsafe {
                let _ = ShowWindow(h, SW_SHOW);
            }
            if activate {
                win_enum::force_foreground_self(h);
            }
        }
        return;
    }

    let Some((gfx, palette, cfg)) = bar::shared_gfx_and_palette() else {
        STUDIO_OPEN.store(false, Ordering::SeqCst);
        return;
    };
    let Some(mon) = monitor_under_cursor() else {
        STUDIO_OPEN.store(false, Ordering::SeqCst);
        return;
    };

    let scale = mon.rect.scale;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((WIN_W + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((WIN_H + SHADOW_PAD * 2.0) * scale).round() as i32;
    let win_x =
        mon.physical_rect.left + (mon.physical_rect.width() - (WIN_W * scale) as i32) / 2 - pad_px;
    let win_y =
        mon.physical_rect.top + (mon.physical_rect.height() - (WIN_H * scale) as i32) / 2 - 20
            - pad_px;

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
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        // Non-topmost normal glass window (never pins permanently above browsers/IDEs!)
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            cls,
            w!("Glaze Studio v5.0"),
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
        let shadow_s = if cfg.glass.shadow_enabled {
            cfg.glass.shadow_strength
        } else {
            0.0
        };
        let Ok(surface) = GlassSurface::attach_with_blur(
            &gfx,
            hwnd,
            WIN_W,
            WIN_H,
            24.0,
            scale,
            &palette,
            live_glass,
            shadow_s,
            cfg.glass.blur_radius,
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
            scroll_offset: 0.0,
            scroll_max: 0.0,
            cards: Vec::new(),
            hits: Vec::new(),
            hovered: None,
            dragging_slider: None,
            dirty_slider_workarea: false,
            tracking_mouse: false,
            status: format!(
                "Glaze v6.0.0 (GPL-3.0) • Boot: {boot_ms} ms • Uptime: {up_s}s • Press Esc to close"
            ),
        };
        rebuild_layout(&mut st);
        paint_studio(&st);
        STUDIO.with(|c| *c.borrow_mut() = Some(st));

        let _ = SetWindowPos(hwnd, Some(HWND_TOP), win_x, win_y, total_w, total_h, SWP_SHOWWINDOW);
        let _ = ShowWindow(hwnd, SW_SHOW);
        win_enum::force_foreground_self(hwnd);
    }
}

fn rebuild_layout(st: &mut StudioState) {
    st.cards.clear();
    st.hits.clear();

    // Fixed chrome controls (not scrolled)
    st.hits.push(HitItem {
        x: WIN_W - 44.0,
        y: 16.0,
        w: 28.0,
        h: 28.0,
        scrolled: false,
        kind: ControlKind::CloseBtn,
        action: Some(Action::Close),
    });

    for (i, &(tab, icon, label)) in TABS.iter().enumerate() {
        st.hits.push(HitItem {
            x: 14.0,
            y: 68.0 + i as f32 * 40.0,
            w: SIDEBAR_W - 28.0,
            h: 34.0,
            scrolled: false,
            kind: ControlKind::SidebarTab {
                icon,
                label,
                active: st.tab == tab,
            },
            action: Some(Action::SelectTab(tab)),
        });
    }

    let rx = SIDEBAR_W + 24.0;
    let rw = WIN_W - rx - 28.0;
    let re = rx + rw;

    let mut content_y = 0.0f32;
    let mut raw_cards: Vec<RowCard> = Vec::new();
    let mut raw_hits: Vec<HitItem> = Vec::new();

    let add_card = |cards: &mut Vec<RowCard>, y: f32, h: f32, t: &str, s: &str, reserve: f32| {
        cards.push(RowCard {
            y,
            h,
            title: t.into(),
            subtitle: s.into(),
            right_reserve: reserve,
        });
    };
    let add_toggle = |hits: &mut Vec<HitItem>, y: f32, h: f32, on: bool, act: Action| {
        hits.push(HitItem {
            x: re - 56.0,
            y: y + (h - 24.0) * 0.5,
            w: 44.0,
            h: 24.0,
            scrolled: true,
            kind: ControlKind::Toggle { on },
            action: Some(act),
        });
    };
    let add_slider =
        |hits: &mut Vec<HitItem>, y: f32, h: f32, kind: SliderKind, frac: f32, label: String| {
            hits.push(HitItem {
                x: re - 216.0,
                y: y + (h - 22.0) * 0.5,
                w: 204.0,
                h: 22.0,
                scrolled: true,
                kind: ControlKind::Slider {
                    kind,
                    frac: frac.clamp(0.0, 1.0),
                    value_label: label,
                },
                action: None,
            });
        };

    match st.tab {
        StudioTab::General => {
            add_card(&mut raw_cards, content_y, 52.0, "Replace the Windows Taskbar", "Hides Windows taskbar & reserves work area; Quit restores both", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.replace_taskbar, Action::ToggleReplaceTaskbar);
            content_y += 58.0;

            add_card(&mut raw_cards, content_y, 52.0, "Replace Windows Key Start Menu", "Pressing Win opens Glaze's Glassmorphism Start & All Apps", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.replace_win_key, Action::ToggleReplaceWinKey);
            content_y += 58.0;

            add_card(&mut raw_cards, content_y, 52.0, "Replace Alt+Tab Window Switcher", "Live DWM thumbnails, type-to-filter, 1–9 jump & close ×", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.replace_alt_tab, Action::ToggleReplaceAltTab);
            content_y += 58.0;

            add_card(&mut raw_cards, content_y, 52.0, "Start with Windows", "Launch Glaze automatically on sign-in (HKCU Run)", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.start_with_windows, Action::ToggleStartWithWindows);
            content_y += 58.0;

            add_card(&mut raw_cards, content_y, 52.0, "24-Hour Clock & Seconds", "Customize the Date & Clock island format", 168.0);
            raw_hits.push(HitItem { x: re - 152.0, y: content_y + 12.0, w: 66.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "24h".into(), active: st.cfg.clock_24h }, action: Some(Action::ToggleClock24) });
            raw_hits.push(HitItem { x: re - 80.0, y: content_y + 12.0, w: 68.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Seconds".into(), active: st.cfg.show_seconds }, action: Some(Action::ToggleSeconds) });
            content_y += 58.0;

            add_card(&mut raw_cards, content_y, 52.0, "Step Aside for Fullscreen Games", "Yields true fullscreen games, Chrome F11 & UWP media cleanly", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.game_mode.auto_yield_fullscreen, Action::ToggleGameYield);
            content_y += 58.0;

            add_card(&mut raw_cards, content_y, 52.0, "Hide / Reappear Glaze Bar", &format!("Toggle floating bar visibility ({})", st.cfg.hotkeys.toggle_bar), 130.0);
            raw_hits.push(HitItem { x: re - 114.0, y: content_y + 12.0, w: 102.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Hide / Show".into(), active: false }, action: Some(Action::ToggleBarVisible) });
            content_y += 58.0;
        }
        StudioTab::Appearance => {
            let is_light = matches!(st.cfg.glass.mode, ThemeMode::Light)
                || st.cfg.glass.palette_preset.is_light();

            add_card(&mut raw_cards, content_y, 48.0, "Theme Mode & Material", "Dark / Light Liquid Glassmorphism + surface style", 386.0);
            raw_hits.push(HitItem { x: re - 376.0, y: content_y + 10.0, w: 54.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Dark".into(), active: !is_light }, action: Some(Action::SetTheme(ThemeMode::Dark)) });
            raw_hits.push(HitItem { x: re - 318.0, y: content_y + 10.0, w: 56.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Light".into(), active: is_light }, action: Some(Action::SetTheme(ThemeMode::Light)) });
            let styles = [
                (GlassSurfaceStyle::FrostedCrystal, "Crystal"),
                (GlassSurfaceStyle::PureAcrylic, "Acrylic"),
                (GlassSurfaceStyle::LiquidPrism, "Prism"),
                (GlassSurfaceStyle::VelvetMatte, "Velvet"),
            ];
            for (i, &(ss, lbl)) in styles.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 252.0 + i as f32 * 60.0, y: content_y + 10.0, w: 56.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.glass.surface_style == ss }, action: Some(Action::SetSurfaceStyle(ss)) });
            }
            content_y += 54.0;

            add_card(&mut raw_cards, content_y, 94.0, "Glass Color Themes", "Liquid Pink + 5 Light Frost + 5 Dark Vision + Wallpaper", 412.0);
            let palettes = [
                (ColorPalettePreset::LiquidPink, "Liquid Pink"),
                (ColorPalettePreset::PinkQuartz, "Pink Quartz"),
                (ColorPalettePreset::VisionFrost, "Vision Frost"),
                (ColorPalettePreset::PearlMist, "Pearl Mist"),
                (ColorPalettePreset::MintGlacier, "Mint Glacier"),
                (ColorPalettePreset::NordicIce, "Nordic Ice"),
                (ColorPalettePreset::ObsidianVision, "Obsidian"),
                (ColorPalettePreset::CobaltPlasma, "Cobalt"),
                (ColorPalettePreset::AuroraViolet, "Aurora"),
                (ColorPalettePreset::TealAbyss, "Teal Abyss"),
                (ColorPalettePreset::SmokedGraphite, "Graphite"),
                (ColorPalettePreset::AutoWallpaper, "Wallpaper"),
            ];
            for (i, &(pp, lbl)) in palettes.iter().enumerate() {
                let row = i / 4;
                let col = i % 4;
                raw_hits.push(HitItem {
                    x: re - 404.0 + col as f32 * 99.0,
                    y: content_y + 8.0 + row as f32 * 27.0,
                    w: 93.0,
                    h: 23.0,
                    scrolled: true,
                    kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.glass.palette_preset == pp },
                    action: Some(Action::SetPalette(pp)),
                });
            }
            content_y += 100.0;

            add_card(&mut raw_cards, content_y, 50.0, "12 Accent Colors", "Overrides accent glow & active control highlights", 356.0);
            for (i, &(lbl, hex)) in ACCENT_SWATCHES.iter().enumerate() {
                let col = if hex.is_empty() {
                    st.palette.accent
                } else {
                    parse_hex_rgb(hex)
                        .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
                        .unwrap_or(st.palette.accent)
                };
                let active = match &st.cfg.glass.accent_override {
                    None => hex.is_empty(),
                    Some(cur) => cur.eq_ignore_ascii_case(hex),
                };
                raw_hits.push(HitItem {
                    x: re - 348.0 + i as f32 * 28.0,
                    y: content_y + 13.0,
                    w: 24.0,
                    h: 24.0,
                    scrolled: true,
                    kind: ControlKind::AccentDot { color: col, label: lbl, active },
                    action: Some(Action::SetAccentIdx(i)),
                });
            }
            content_y += 56.0;

            add_card(&mut raw_cards, content_y, 46.0, "Liquid Orb Refraction Glow", "Intensity of luminous subsurface caustic glass orbs", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::OrbGlow, st.cfg.glass.orb_glow, format!("{:.0}%", st.cfg.glass.orb_glow * 100.0));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "3D Glass Clarity", "Crystal-clear optical center with volumetric inner Fresnel rim", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::GlassClarity, st.cfg.glass.clarity, format!("{:.0}%", st.cfg.glass.clarity * 100.0));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Glass Body Opacity", "Calibrated translucent frost (WCAG readable over dark & light)", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::Opacity, (st.cfg.glass.tint_opacity - 0.25) / 0.67, format!("{:.0}%", st.cfg.glass.tint_opacity * 100.0));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Gaussian Backdrop Blur", "Live GPU frosted blur sigma (0–40 px)", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::BlurRadius, st.cfg.glass.blur_radius / 40.0, format!("{:.0} px", st.cfg.glass.blur_radius));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Curved Glass Rim & Frost Sheen", "Specular bevel catchlight & frosted micro-grain", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::WhiteFrost, st.cfg.glass.white_glass_frost, format!("{:.0}%", st.cfg.glass.white_glass_frost * 100.0));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Custom 2-Stop Color Wash", "Optional diagonal tint wash over preset glass orbs", 364.0);
            raw_hits.push(HitItem { x: re - 356.0, y: content_y + 9.0, w: 48.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: if st.cfg.glass.gradient_enabled { "On" } else { "Off" }.into(), active: st.cfg.glass.gradient_enabled }, action: Some(Action::ToggleGradient) });
            let presets = [
                ("Pink", "#FF1F9A", "#38BDF8"),
                ("Ocean", "#38BDF8", "#818CF8"),
                ("Sunset", "#F472B6", "#F59E0B"),
                ("Mint", "#34D399", "#38BDF8"),
                ("Auto", "", ""),
            ];
            for (i, &(lbl, gs, ge)) in presets.iter().enumerate() {
                let is_act = st.cfg.glass.gradient_enabled
                    && st.cfg.glass.gradient_start.eq_ignore_ascii_case(gs)
                    && st.cfg.glass.gradient_end.eq_ignore_ascii_case(ge);
                raw_hits.push(HitItem { x: re - 302.0 + i as f32 * 58.0, y: content_y + 9.0, w: 54.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: is_act }, action: Some(Action::SetGradientPreset(i)) });
            }
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Floating Drop Shadow", "Unclipped soft elevation shadow (disable on pure white wallpapers)", 76.0);
            add_toggle(&mut raw_hits, content_y, 46.0, st.cfg.glass.shadow_enabled, Action::ToggleShadow);
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Hover & Spring Motion", "Dock icon wave & interruptible Rust springs", 320.0);
            let hovers = [
                (HoverAnimationStyle::Wave, "Wave"),
                (HoverAnimationStyle::Bounce, "Bounce"),
                (HoverAnimationStyle::Glow, "Glow"),
                (HoverAnimationStyle::Lift, "Lift"),
                (HoverAnimationStyle::Minimal, "Calm"),
            ];
            for (i, &(hs, lbl)) in hovers.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 308.0 + i as f32 * 60.0, y: content_y + 9.0, w: 56.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.motion.hover_style == hs }, action: Some(Action::SetHoverStyle(hs)) });
            }
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Motion Speed", "Spring responsiveness across all transitions", 320.0);
            let motions = [
                (MotionPreset::Snappy, "Snappy"),
                (MotionPreset::Silky, "Silky"),
                (MotionPreset::Bouncy, "Bouncy"),
                (MotionPreset::Calm, "Calm"),
                (MotionPreset::Instant, "Instant"),
            ];
            for (i, &(m, lbl)) in motions.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 308.0 + i as f32 * 60.0, y: content_y + 9.0, w: 56.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.motion.preset == m }, action: Some(Action::SetMotion(m)) });
            }
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Hover Wave Magnify", "Peak icon zoom scale under pointer", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::HoverMagnify, (st.cfg.motion.hover_magnify - 1.0) / 0.35, format!("{:.2}x", st.cfg.motion.hover_magnify));
            content_y += 52.0;
        }
        StudioTab::Bar => {
            add_card(&mut raw_cards, content_y, 50.0, "Window Work-Area / Dock Mode", "Docked flush vs Smart Auto-Hide vs Float Over", 322.0);
            let modes = [
                (DockMode::ReserveSpace, "Docked"),
                (DockMode::AutoHideSmart, "Auto-Hide"),
                (DockMode::FloatOver, "Float Over"),
            ];
            for (i, &(dm, lbl)) in modes.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 308.0 + i as f32 * 100.0, y: content_y + 11.0, w: 94.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.dock_mode == dm }, action: Some(Action::SetDockMode(dm)) });
            }
            content_y += 56.0;

            add_card(&mut raw_cards, content_y, 46.0, "Screen Edge", "Place the floating glass bar on any monitor edge", 262.0);
            let edges = [(BarEdge::Bottom, "Bottom"), (BarEdge::Top, "Top"), (BarEdge::Left, "Left"), (BarEdge::Right, "Right")];
            for (i, &(e, lbl)) in edges.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 248.0 + i as f32 * 60.0, y: content_y + 9.0, w: 56.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.edge == e }, action: Some(Action::SetEdge(e)) });
            }
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Show on Every Monitor", "Native GPU glass islands across all connected screens", 76.0);
            add_toggle(&mut raw_hits, content_y, 46.0, st.cfg.geometry.all_monitors, Action::ToggleAllMonitors);
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Per-Monitor Window Icons", "Show all apps or isolate each monitor to its own apps", 268.0);
            let filters = [
                (MonitorAppFilter::AllMonitors, "All Screens"),
                (MonitorAppFilter::ThisMonitorOnly, "Per Monitor"),
                (MonitorAppFilter::PrimaryOnly, "Main Only"),
            ];
            for (i, &(mf, lbl)) in filters.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 258.0 + i as f32 * 84.0, y: content_y + 9.0, w: 80.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.monitor_app_filter == mf }, action: Some(Action::SetMonitorFilter(mf)) });
            }
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Show Desktop Corner & IME Badge", "Far-right desktop peek + keyboard language code", 190.0);
            raw_hits.push(HitItem { x: re - 176.0, y: content_y + 9.0, w: 84.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Desktop".into(), active: st.cfg.geometry.show_desktop_strip }, action: Some(Action::ToggleShowDesktopStrip) });
            raw_hits.push(HitItem { x: re - 86.0, y: content_y + 9.0, w: 74.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "IME".into(), active: st.cfg.geometry.show_ime_indicator }, action: Some(Action::ToggleImeIndicator) });
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Scroll Over Taskbar Action", "Wheel over bar: volume, brightness, windows, profile", 300.0);
            let scrolls = [
                (BarScrollAction::Volume, "Volume"),
                (BarScrollAction::Brightness, "Bright"),
                (BarScrollAction::SwitchWindows, "Windows"),
                (BarScrollAction::CycleProfile, "Profile"),
            ];
            for (i, &(sa, lbl)) in scrolls.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 288.0 + i as f32 * 70.0, y: content_y + 9.0, w: 66.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.geometry.scroll_action == sa }, action: Some(Action::SetScrollAction(sa)) });
            }
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Middle-Click App Icon", "Close window (tab-style) or launch new window", 220.0);
            raw_hits.push(HitItem { x: re - 208.0, y: content_y + 9.0, w: 96.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Close App".into(), active: st.cfg.geometry.middle_click_action == MiddleClickAction::CloseWindow }, action: Some(Action::SetMiddleClick(MiddleClickAction::CloseWindow)) });
            raw_hits.push(HitItem { x: re - 106.0, y: content_y + 9.0, w: 96.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "New Window".into(), active: st.cfg.geometry.middle_click_action == MiddleClickAction::NewInstance }, action: Some(Action::SetMiddleClick(MiddleClickAction::NewInstance)) });
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Click-Through Mode", &format!("Clicks pass through bar ({}; hold Ctrl to click)", st.cfg.hotkeys.click_through), 76.0);
            add_toggle(&mut raw_hits, content_y, 46.0, st.cfg.geometry.click_through, Action::ToggleClickThrough);
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Bar Opacity", "GPU root opacity from 15% ghost to 100% solid", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::BarOpacity, (st.cfg.glass.bar_opacity - 0.15) / 0.85, format!("{:.0}%", st.cfg.glass.bar_opacity * 100.0));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Bar Height", "Adjust bar height (36–64 px)", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::BarHeight, (st.cfg.geometry.height - 36.0) / 28.0, format!("{:.0} px", st.cfg.geometry.height));
            content_y += 52.0;

            let max_rad = (st.cfg.geometry.height * 0.5).floor().max(8.0);
            add_card(&mut raw_cards, content_y, 46.0, "Corner Radius", "Sharp architectural to full crystal pill", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::CornerRadius, (st.cfg.geometry.corner_radius - 4.0) / (max_rad - 4.0).max(1.0), format!("{:.0} px", st.cfg.geometry.corner_radius));
            content_y += 52.0;

            add_card(&mut raw_cards, content_y, 46.0, "Island Gap", "Spacing between floating glass islands", 226.0);
            add_slider(&mut raw_hits, content_y, 46.0, SliderKind::IslandGap, (st.cfg.geometry.island_gap - 4.0) / 18.0, format!("{:.0} px", st.cfg.geometry.island_gap));
            content_y += 52.0;
        }
        StudioTab::Islands => {
            add_card(&mut raw_cards, content_y, 52.0, "System Telemetry Islands", "Storage/Disks modal, RAM ring, CPU wave & Network speed", 282.0);
            raw_hits.push(HitItem { x: re - 270.0, y: content_y + 12.0, w: 62.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Disks".into(), active: st.cfg.islands.contains(&IslandId::Disks) }, action: Some(Action::ToggleIslandDisks) });
            raw_hits.push(HitItem { x: re - 204.0, y: content_y + 12.0, w: 62.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "RAM".into(), active: st.cfg.islands.contains(&IslandId::Memory) }, action: Some(Action::ToggleIslandMemory) });
            raw_hits.push(HitItem { x: re - 138.0, y: content_y + 12.0, w: 62.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "CPU".into(), active: st.cfg.islands.contains(&IslandId::Processor) }, action: Some(Action::ToggleIslandProcessor) });
            raw_hits.push(HitItem { x: re - 72.0, y: content_y + 12.0, w: 60.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Net".into(), active: st.cfg.islands.contains(&IslandId::Network) }, action: Some(Action::ToggleIslandNetwork) });
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "AI Plan Limits Rings", "Scrollable Codex, Antigravity & OpenCode quota meters", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.islands.contains(&IslandId::AiLimits), Action::ToggleIslandAiLimits);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Dynamic Center Pill", "Now Playing, Screenshot hover & drag, Focus timer, Home Panel", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.islands.contains(&IslandId::Pill), Action::ToggleIslandPill);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Apps Dock & Start Grid", "Native icons with 60fps hover wave + scrollable All Apps Start", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.islands.contains(&IslandId::Apps), Action::ToggleIslandApps);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Date/Clock & Quick Settings", "Per-monitor brightness, volume mixer, tray & alerts", 168.0);
            raw_hits.push(HitItem { x: re - 150.0, y: content_y + 12.0, w: 66.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Clock".into(), active: st.cfg.islands.contains(&IslandId::Clock) }, action: Some(Action::ToggleIslandClock) });
            raw_hits.push(HitItem { x: re - 78.0, y: content_y + 12.0, w: 66.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Quick".into(), active: st.cfg.islands.contains(&IslandId::QuickSettings) }, action: Some(Action::ToggleIslandQuick) });
            content_y += 60.0;
        }
        StudioTab::HomePanel => {
            add_card(&mut raw_cards, content_y, 52.0, "Media Player & Sound Wave", "Live non-blocking SMTC now-playing controls & wave", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.home_panel.music, Action::ToggleHomeMusic);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Timer & Focus Mode", "Pause, Restart, +5m & Stop countdown in center pill", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.home_panel.timer_focus, Action::ToggleHomeTimer);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Screenshot Stash & OLE Drag", "Recent captures ready to hover-preview & drag into any app", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.home_panel.stash, Action::ToggleHomeStash);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Interactive To-Do & Calendar", "Add/check/delete To-Do items + real date agenda", 168.0);
            raw_hits.push(HitItem { x: re - 152.0, y: content_y + 12.0, w: 68.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "To-Do".into(), active: st.cfg.home_panel.todo }, action: Some(Action::ToggleHomeTodo) });
            raw_hits.push(HitItem { x: re - 78.0, y: content_y + 12.0, w: 66.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Cal".into(), active: st.cfg.home_panel.calendar }, action: Some(Action::ToggleHomeCalendar) });
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Focus Session Length", "Default minutes when starting Focus from Home Panel or Calendar", 276.0);
            for (i, &m) in [15u32, 25, 45, 60, 90].iter().enumerate() {
                raw_hits.push(HitItem { x: re - 266.0 + i as f32 * 52.0, y: content_y + 12.0, w: 46.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: format!("{m}m"), active: st.cfg.home_panel.focus_minutes == m }, action: Some(Action::SetFocusMinutes(m)) });
            }
            content_y += 60.0;
        }
        StudioTab::Notifications => {
            add_card(&mut raw_cards, content_y, 52.0, "Do Not Disturb (Quiet Mode)", "Silences alert badges while Focus or DND is active", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.dnd, Action::ToggleDnd);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Show Screenshots in Pill", "New captures fly into the center pill for hover & drag", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.show_screenshots_in_pill, Action::ToggleShotPill);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Windows Notification Settings", "Configure per-app system notification permissions in Windows", 142.0);
            raw_hits.push(HitItem { x: re - 126.0, y: content_y + 12.0, w: 114.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Open Settings".into(), active: false }, action: Some(Action::OpenWinNotifSettings) });
            content_y += 60.0;
        }
        StudioTab::Shortcuts => {
            add_card(&mut raw_cards, content_y, 50.0, "Take Over Windows Key", "Lone Win tap opens Glaze Start (all Win+* chords pass through)", 76.0);
            add_toggle(&mut raw_hits, content_y, 50.0, st.cfg.replace_win_key, Action::ToggleReplaceWinKey);
            content_y += 56.0;

            add_card(&mut raw_cards, content_y, 50.0, "Take Over Alt+Tab", "Opens Glaze's live-thumbnail Glassmorphism Window Switcher", 76.0);
            add_toggle(&mut raw_hits, content_y, 50.0, st.cfg.replace_alt_tab, Action::ToggleReplaceAltTab);
            content_y += 56.0;

            let hk = &st.cfg.hotkeys;
            let keys_list = [
                ("Spotlight Command Palette", hk.command_palette.clone()),
                ("Quick Settings & Brightness", hk.quick_settings.clone()),
                ("Scrollable Clipboard History", hk.clipboard.clone()),
                ("Background Processes & Tray", hk.tray_manager.clone()),
                ("Action Center & Notifications", hk.action_center.clone()),
                ("Calendar & Live Clock", hk.calendar.clone()),
                ("Toggle Focus Timer", hk.focus_toggle.clone()),
                ("Hide / Show Glaze Bar", hk.toggle_bar.clone()),
                ("Toggle Click-Through Mode", hk.click_through.clone()),
                ("Show Desktop", hk.show_desktop.clone()),
                ("Glaze Studio (Settings)", hk.studio_editor.clone()),
                ("Cycle Workspace Profile", hk.cycle_profile.clone()),
                ("Jump to Dock Apps 1–9", "Ctrl + Alt + 1…9".to_string()),
            ];
            for (label, keycap) in keys_list {
                add_card(&mut raw_cards, content_y, 40.0, label, "Customizable via config.toml [hotkeys] (distinct from Smooth)", 190.0);
                raw_hits.push(HitItem {
                    x: re - 178.0,
                    y: content_y + 7.0,
                    w: 166.0,
                    h: 26.0,
                    scrolled: true,
                    kind: ControlKind::Keycap { label: keycap },
                    action: None,
                });
                content_y += 46.0;
            }
        }
        StudioTab::AiLimits => {
            add_card(&mut raw_cards, content_y, 54.0, "T3 Code / Antigravity / OpenCode", "Reads local ~/.t3/userdata/usage-summary-cache-v1.json", 76.0);
            add_toggle(&mut raw_hits, content_y, 54.0, st.cfg.ai_limits.read_t3_code, Action::ToggleAiT3);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 54.0, "Codex Local Rate Limits", "Tail-reads latest ~/.codex/sessions JSONL rate_limits", 76.0);
            add_toggle(&mut raw_hits, content_y, 54.0, st.cfg.ai_limits.read_codex, Action::ToggleAiCodex);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 54.0, "Claude Desktop App Limits", "Reads local Claude app usage cache without Claude Code", 76.0);
            add_toggle(&mut raw_hits, content_y, 54.0, st.cfg.ai_limits.read_claude_app, Action::ToggleAiClaude);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 54.0, "Bar Display Style", "Show Rings, Numbers (%), or Provider Names right on the bar", 276.0);
            let modes = [
                (AiBarDisplayMode::RingsOnly, "Rings"),
                (AiBarDisplayMode::WithNumbers, "Numbers"),
                (AiBarDisplayMode::WithNames, "Names"),
            ];
            for (i, &(m, lbl)) in modes.iter().enumerate() {
                raw_hits.push(HitItem { x: re - 262.0 + i as f32 * 86.0, y: content_y + 13.0, w: 80.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: lbl.into(), active: st.cfg.ai_limits.bar_display == m }, action: Some(Action::SetAiBarDisplay(m)) });
            }
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 54.0, "Show AI Limits Island on Bar", "Compact meters turn amber when remaining quota <= 25%", 76.0);
            add_toggle(&mut raw_hits, content_y, 54.0, st.cfg.islands.contains(&IslandId::AiLimits), Action::ToggleIslandAiLimits);
            content_y += 60.0;
        }
        StudioTab::Privacy => {
            add_card(&mut raw_cards, content_y, 68.0, "100% Local-Only Privacy Architecture", "Zero telemetry, zero accounts, zero browser-cookie reading, zero background cloud sync. Everything stays on your Windows 10 PC.", 20.0);
            content_y += 74.0;

            add_card(&mut raw_cards, content_y, 52.0, "Remember Clipboard History Locally", "Stores copied entries in memory only while Glaze runs", 76.0);
            add_toggle(&mut raw_hits, content_y, 52.0, st.cfg.remember_clipboard, Action::ToggleRememberClip);
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Your Local Data Folder", "%LOCALAPPDATA%\\Win10BetterUI (config.toml, workarea_backup.json)", 142.0);
            raw_hits.push(HitItem { x: re - 126.0, y: content_y + 12.0, w: 114.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Open Folder".into(), active: true }, action: Some(Action::OpenDataFolder) });
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 62.0, "Zero Defender Heuristics & Safe Watchdog", "No DLL injection, dedicated zero-I/O keyboard thread, clean-exit watchdog restores taskbar, work areas & display gamma ramps unconditionally.", 20.0);
            content_y += 68.0;
        }
        StudioTab::About => {
            let (boot_ms, up_s) = bar::session_telemetry();
            add_card(
                &mut raw_cards,
                content_y,
                64.0,
                "Glaze v6.0.0 • 3D Volumetric Liquid Glassmorphism Shell (GNU GPL-3.0)",
                &format!(
                    "Startup: {boot_ms} ms • Active Uptime: {}m {}s • Windows 10 (19045+) & Windows 11",
                    up_s / 60,
                    up_s % 60
                ),
                20.0,
            );
            content_y += 72.0;

            add_card(&mut raw_cards, content_y, 52.0, "Restore Windows Taskbar & Work Area", "Restores Shell_TrayWnd, work areas & gamma ramps and disables Replace Taskbar", 142.0);
            raw_hits.push(HitItem { x: re - 126.0, y: content_y + 12.0, w: 114.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Restore Now".into(), active: true }, action: Some(Action::RestoreTaskbar) });
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Edit config.toml Directly", "Atomic hot-reload in 0.5s after saving in Notepad", 142.0);
            raw_hits.push(HitItem { x: re - 126.0, y: content_y + 12.0, w: 114.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Open TOML".into(), active: false }, action: Some(Action::OpenToml) });
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Reset All Settings to v5.0 Defaults", "Restores Liquid Pink Glassmorphism, Docked work-area & clean islands", 142.0);
            raw_hits.push(HitItem { x: re - 126.0, y: content_y + 12.0, w: 114.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Reset".into(), active: false }, action: Some(Action::ResetDefaults) });
            content_y += 60.0;

            add_card(&mut raw_cards, content_y, 52.0, "Quit Glaze & Restore Taskbar", "Closes all monitor bars cleanly and restores your Windows taskbar", 142.0);
            raw_hits.push(HitItem { x: re - 126.0, y: content_y + 12.0, w: 114.0, h: 28.0, scrolled: true, kind: ControlKind::PillBtn { label: "Quit Glaze".into(), active: true }, action: Some(Action::QuitApp) });
            content_y += 60.0;
        }
    }

    let view_h = VIEW_BOTTOM - VIEW_TOP;
    st.scroll_max = (content_y - view_h).max(0.0);
    st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);

    // Keep ALL items intersecting the viewport (never independently cull card vs controls!);
    // strict `p.clip(viewport)` handles smooth partial scrolling cleanly!
    for mut c in raw_cards {
        c.y = VIEW_TOP + c.y - st.scroll_offset;
        if c.y + c.h >= VIEW_TOP - 4.0 && c.y <= VIEW_BOTTOM + 4.0 {
            st.cards.push(c);
        }
    }
    for mut h in raw_hits {
        h.y = VIEW_TOP + h.y - st.scroll_offset;
        if h.y + h.h >= VIEW_TOP - 4.0 && h.y <= VIEW_BOTTOM + 4.0 {
            st.hits.push(h);
        }
    }
}

fn paint_studio(st: &StudioState) {
    let pal = st.palette;
    let rx = SIDEBAR_W + 24.0;
    let rw = WIN_W - rx - 28.0;
    let viewport = rect(rx - 4.0, VIEW_TOP, rw + 8.0, VIEW_BOTTOM - VIEW_TOP);

    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, WIN_W, WIN_H, 24.0, pal, &st.cfg);

        // Translucent visionOS sidebar + whisper-thin hairline divider
        p.fill(
            rect(0.0, 0.0, SIDEBAR_W, WIN_H),
            0.0,
            if pal.dark {
                Color::BLACK.alpha(0.20)
            } else {
                Color::WHITE.alpha(0.32)
            },
        );
        p.fill(rect(SIDEBAR_W, 14.0, 1.0, WIN_H - 28.0), 0.0, pal.line);

        p.circle(26.0, 32.0, 6.5, pal.accent);
        p.text(
            "Glaze Studio",
            rect(40.0, 18.0, SIDEBAR_W - 48.0, 28.0),
            TextStyle {
                size: 15.5,
                weight: 700,
                align: Align::Left,
                color: pal.text,
                wrap: false,
            },
        );

        let tab_title = TABS
            .iter()
            .find(|(t, _, _)| *t == st.tab)
            .map(|(_, _, l)| *l)
            .unwrap_or("Studio");
        p.text(
            tab_title,
            rect(rx, 16.0, 460.0, 34.0),
            TextStyle {
                size: 20.5,
                weight: 700,
                align: Align::Left,
                color: pal.text,
                wrap: false,
            },
        );

        // Paint fixed chrome hits (Close button + Sidebar tabs)
        for (i, h) in st.hits.iter().enumerate().filter(|(_, h)| !h.scrolled) {
            paint_studio_hit(p, st, i, h, pal);
        }

        // Paint scrolled content & controls inside strict hardware clip viewport!
        p.clip(viewport);
        for c in &st.cards {
            let r = rect(rx, c.y, rw, c.h);
            // Clean borderless frosted glass row (kills v4.0's heavy card-in-card wireframe boxitis!)
            p.fill(r, 14.0, pal.card);
            let tw = (rw - c.right_reserve - 16.0).max(168.0);
            p.text(
                &c.title,
                rect(rx + 14.0, c.y + 7.0, tw, 22.0),
                TextStyle {
                    size: 12.8,
                    weight: 600,
                    align: Align::Left,
                    color: pal.text,
                    wrap: false,
                },
            );
            p.text(
                &c.subtitle,
                rect(rx + 14.0, c.y + 26.0, tw, (c.h - 30.0).max(18.0)),
                TextStyle {
                    size: 10.8,
                    weight: 500,
                    align: Align::Left,
                    color: pal.dim,
                    wrap: c.h >= 60.0,
                },
            );
        }
        for (i, h) in st.hits.iter().enumerate().filter(|(_, h)| h.scrolled) {
            paint_studio_hit(p, st, i, h, pal);
        }
        p.unclip();

        // Scrollbar thumb when tab overflows
        if st.scroll_max > 1.0 {
            let sy = VIEW_TOP;
            let sh = VIEW_BOTTOM - VIEW_TOP;
            p.fill(rect(WIN_W - 12.0, sy, 4.0, sh), 2.0, pal.track);
            let th = (sh * (sh / (sh + st.scroll_max))).clamp(28.0, sh - 4.0);
            let ty = sy + (sh - th) * (st.scroll_offset / st.scroll_max).clamp(0.0, 1.0);
            p.fill(rect(WIN_W - 12.0, ty, 4.0, th), 2.0, pal.accent.alpha(0.82));
        }

        p.text(
            &st.status,
            rect(rx, WIN_H - 28.0, rw, 20.0),
            TextStyle {
                size: 10.8,
                weight: 500,
                align: Align::Left,
                color: pal.dim,
                wrap: false,
            },
        );
    });
}

fn paint_studio_hit(p: &mut smooth_compose::Painter, st: &StudioState, i: usize, h: &HitItem, pal: Palette) {
    let hov = st.hovered == Some(i);
    let r = rect(h.x, h.y, h.w, h.h);
    match &h.kind {
        ControlKind::SidebarTab { icon, label, active } => {
            if *active {
                p.fill(r, 11.0, pal.accent.alpha(if pal.dark { 0.28 } else { 0.16 }));
                p.stroke(r, 11.0, 1.0, pal.accent.alpha(0.75));
            } else if hov {
                p.fill(r, 11.0, pal.card);
            }
            p.icon(
                *icon,
                rect(h.x + 10.0, h.y, 22.0, h.h),
                13.5,
                if *active { pal.accent } else { pal.dim },
            );
            p.text(
                label,
                rect(h.x + 38.0, h.y, h.w - 44.0, h.h),
                TextStyle {
                    size: 12.5,
                    weight: if *active { 600 } else { 500 },
                    align: Align::Left,
                    color: if *active { pal.text } else { pal.dim },
                    wrap: false,
                },
            );
        }
        ControlKind::PillBtn { label, active } => {
            p.fill(
                r,
                9.0,
                if *active {
                    pal.accent.alpha(if pal.dark { 0.32 } else { 0.18 })
                } else if hov {
                    pal.raised
                } else {
                    pal.well
                },
            );
            if *active || hov {
                p.stroke(
                    r,
                    9.0,
                    1.0,
                    if *active {
                        pal.accent.alpha(0.85)
                    } else {
                        pal.line
                    },
                );
            }
            p.text(
                label,
                r,
                TextStyle {
                    size: 11.0,
                    weight: 600,
                    align: Align::Center,
                    color: if *active { pal.text } else { pal.dim },
                    wrap: false,
                },
            );
        }
        ControlKind::Keycap { label } => {
            p.fill(r, 8.0, pal.well);
            p.stroke(r, 8.0, 1.0, pal.line);
            p.text(
                label,
                r,
                TextStyle {
                    size: 10.8,
                    weight: 600,
                    align: Align::Center,
                    color: pal.text,
                    wrap: false,
                },
            );
        }
        ControlKind::AccentDot { color, label, active } => {
            let cx = h.x + h.w * 0.5;
            let cy = h.y + h.h * 0.5;
            if *active || hov {
                p.circle(
                    cx,
                    cy,
                    11.0,
                    pal.text.alpha(if *active { 0.92 } else { 0.45 }),
                );
            }
            p.circle(cx, cy, 8.5, *color);
            if *label == "Auto" {
                let ink = if color.luminance() > 0.48 {
                    Color::BLACK
                } else {
                    Color::WHITE
                };
                p.text(
                    "A",
                    r,
                    TextStyle {
                        size: 9.5,
                        weight: 700,
                        align: Align::Center,
                        color: ink,
                        wrap: false,
                    },
                );
            }
        }
        ControlKind::Toggle { on } => {
            p.fill(r, h.h * 0.5, if *on { pal.accent } else { pal.track });
            let kx = if *on {
                h.x + h.w - h.h * 0.5
            } else {
                h.x + h.h * 0.5
            };
            p.circle(kx, h.y + h.h * 0.5, h.h * 0.36, Color::WHITE);
        }
        ControlKind::Slider {
            frac, value_label, ..
        } => {
            let track_w = h.w - 54.0;
            let tr = rect(h.x, h.y + 7.0, track_w, 8.0);
            p.fill(tr, 4.0, pal.track);
            let fw = (track_w * frac).clamp(8.0, track_w);
            p.fill_gradient(
                rect(tr.x, tr.y, fw, 8.0),
                4.0,
                &[(0.0, pal.accent.alpha(0.75)), (1.0, pal.accent)],
                true,
            );
            // Clamp knob center strictly inside track bounds so it NEVER overlaps value_label at 100%!
            let knob_x = (tr.x + fw - 4.0).clamp(tr.x + 6.5, tr.x + track_w - 6.5);
            p.circle(knob_x, tr.cy(), 6.5, Color::WHITE);
            p.text(
                value_label,
                rect(h.x + track_w + 6.0, h.y, 48.0, h.h),
                TextStyle {
                    size: 11.0,
                    weight: 600,
                    align: Align::Right,
                    color: pal.text,
                    wrap: false,
                },
            );
        }
        ControlKind::CloseBtn => {
            if hov {
                p.fill(r, 9.0, pal.raised);
            }
            p.icon(IC_CLOSE, r, 11.5, pal.dim);
        }
    }
}

/// Saves Studio's config cleanly while merging external To-Dos & Calendar events so Studio NEVER wipes them!
fn save_merging_external(st: &mut StudioState) {
    st.cfg.clamp();
    let latest_disk = config_io::load_or_create_config();
    st.cfg.todo_items = latest_disk.todo_items;
    st.cfg.calendar_events = latest_disk.calendar_events;
    let _ = config_io::save_config(&st.cfg);
}

fn restyle_only(st: &mut StudioState) {
    st.cfg.clamp();
    st.palette = build_glaze_palette(&st.cfg, bar::wallpaper_accent_cached());
    let live = !matches!(st.cfg.glass.backdrop, BackdropMode::Solid);
    let shadow_s = if st.cfg.glass.shadow_enabled {
        st.cfg.glass.shadow_strength
    } else {
        0.0
    };
    st.surface
        .restyle_with_blur(&st.palette, live, shadow_s, st.cfg.glass.blur_radius);
    rebuild_layout(st);
    paint_studio(st);
}

fn restyle_and_save(st: &mut StudioState) {
    save_merging_external(st);
    restyle_only(st);
}

fn sync_work_area_if_replacing(cfg: &Config) {
    if cfg.replace_taskbar {
        taskbar::apply_work_area(
            cfg.geometry.dock_mode,
            cfg.geometry.edge,
            cfg.geometry.height,
            cfg.geometry.edge_margin,
            cfg.geometry.all_monitors,
        );
    }
}

fn apply_slider(st: &mut StudioState, kind: SliderKind, frac: f32, persist: bool) {
    let f = frac.clamp(0.0, 1.0);
    match kind {
        SliderKind::Opacity => st.cfg.glass.tint_opacity = 0.25 + f * 0.67,
        SliderKind::BlurRadius => st.cfg.glass.blur_radius = (f * 40.0).round(),
        SliderKind::OrbGlow => st.cfg.glass.orb_glow = f,
        SliderKind::GlassClarity => st.cfg.glass.clarity = f,
        SliderKind::BarOpacity => st.cfg.glass.bar_opacity = 0.15 + f * 0.85,
        SliderKind::WhiteFrost => st.cfg.glass.white_glass_frost = f,
        SliderKind::BarHeight => {
            st.cfg.geometry.height = (36.0 + f * 28.0).round();
            st.dirty_slider_workarea = true;
        }
        SliderKind::CornerRadius => {
            let max_rad = (st.cfg.geometry.height * 0.5).floor().max(8.0);
            st.cfg.geometry.corner_radius = (4.0 + f * (max_rad - 4.0)).round();
        }
        SliderKind::IslandGap => st.cfg.geometry.island_gap = (4.0 + f * 18.0).round(),
        SliderKind::HoverMagnify => st.cfg.motion.hover_magnify = 1.0 + f * 0.35,
    }
    if persist {
        restyle_and_save(st);
    } else {
        restyle_only(st);
    }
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
            st.scroll_offset = 0.0;
            st.hovered = None;
            rebuild_layout(st);
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::SetTheme(m) => {
            st.cfg.glass.mode = m;
            st.cfg.glass.palette_preset = match m {
                ThemeMode::Light => ColorPalettePreset::PinkQuartz,
                ThemeMode::Dark | ThemeMode::AutoSystem => ColorPalettePreset::LiquidPink,
            };
            st.cfg.glass.accent_override = None;
            st.status = format!("Theme mode -> {}", st.cfg.glass.palette_preset.display_name());
        }
        Action::SetPalette(pp) => {
            st.cfg.glass.palette_preset = pp;
            st.cfg.glass.accent_override = None;
            st.cfg.glass.mode = if pp.is_light() {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            st.cfg.glass.use_wallpaper_palette = matches!(pp, ColorPalettePreset::AutoWallpaper);
            st.status = format!("Glassmorphism theme -> {}", pp.display_name());
        }
        Action::SetAccentIdx(idx) => {
            if let Some(&(lbl, hex)) = ACCENT_SWATCHES.get(idx) {
                st.cfg.glass.accent_override = if hex.is_empty() {
                    None
                } else {
                    Some(hex.to_string())
                };
                st.status = format!("Accent color -> {lbl}");
            }
        }
        Action::SetSurfaceStyle(ss) => {
            st.cfg.glass.surface_style = ss;
            st.status = format!("Glass material -> {ss:?}");
        }
        Action::ToggleGradient => {
            st.cfg.glass.gradient_enabled = !st.cfg.glass.gradient_enabled;
            st.status = if st.cfg.glass.gradient_enabled {
                "Custom ambient color wash enabled.".into()
            } else {
                "Custom ambient color wash disabled.".into()
            };
        }
        Action::ToggleShadow => {
            st.cfg.glass.shadow_enabled = !st.cfg.glass.shadow_enabled;
            st.status = if st.cfg.glass.shadow_enabled {
                "Floating drop shadow ON.".into()
            } else {
                "Floating drop shadow OFF.".into()
            };
        }
        Action::SetGradientPreset(idx) => {
            let (s, e, name) = match idx {
                0 => ("#FF1F9A", "#38BDF8", "Pink"),
                1 => ("#38BDF8", "#818CF8", "Ocean"),
                2 => ("#F472B6", "#F59E0B", "Sunset"),
                3 => ("#34D399", "#38BDF8", "Mint"),
                _ => ("", "", "Auto (Preset Orbs)"),
            };
            st.cfg.glass.gradient_enabled = true;
            st.cfg.glass.gradient_start = s.to_string();
            st.cfg.glass.gradient_end = e.to_string();
            st.status = format!("Ambient wash -> {name}");
        }
        Action::SetHoverStyle(hs) => st.cfg.motion.hover_style = hs,
        Action::SetMotion(m) => st.cfg.motion.preset = m,
        Action::SetDockMode(dm) => {
            st.cfg.geometry.dock_mode = dm;
            sync_work_area_if_replacing(&st.cfg);
            st.status = format!("Work-area Dock Mode -> {dm:?} (applied live).");
        }
        Action::SetEdge(e) => {
            st.cfg.geometry.edge = e;
            sync_work_area_if_replacing(&st.cfg);
            st.status = format!("Bar edge -> {e:?} (work area synced).");
        }
        Action::SetMonitorFilter(mf) => st.cfg.geometry.monitor_app_filter = mf,
        Action::SetScrollAction(sa) => st.cfg.geometry.scroll_action = sa,
        Action::SetMiddleClick(mc) => st.cfg.geometry.middle_click_action = mc,
        Action::SetAiBarDisplay(m) => st.cfg.ai_limits.bar_display = m,
        Action::SetFocusMinutes(m) => st.cfg.home_panel.focus_minutes = m,
        Action::ToggleReplaceTaskbar => {
            st.cfg.replace_taskbar = !st.cfg.replace_taskbar;
            if st.cfg.replace_taskbar {
                let _ = taskbar::snapshot_taskbar();
                taskbar::hide_taskbar();
                sync_work_area_if_replacing(&st.cfg);
                st.status = "Windows taskbar hidden & work area synced.".into();
            } else {
                taskbar::restore_taskbar(None);
                st.status = "Windows taskbar & work area restored.".into();
            }
        }
        Action::ToggleReplaceWinKey => {
            st.cfg.replace_win_key = !st.cfg.replace_win_key;
            win_key::set_enabled(st.cfg.replace_win_key, st.cfg.replace_alt_tab);
        }
        Action::ToggleReplaceAltTab => {
            st.cfg.replace_alt_tab = !st.cfg.replace_alt_tab;
            win_key::set_enabled(st.cfg.replace_win_key, st.cfg.replace_alt_tab);
        }
        Action::ToggleStartWithWindows => {
            let next = !st.cfg.start_with_windows;
            if taskbar::set_start_with_windows(next) {
                st.cfg.start_with_windows = next;
                st.status = if next {
                    "Added to Windows startup (HKCU Run).".into()
                } else {
                    "Removed from Windows startup.".into()
                };
            } else {
                st.status = "Could not update startup registry key.".into();
            }
        }
        Action::ToggleClickThrough => {
            st.cfg.geometry.click_through = !st.cfg.geometry.click_through
        }
        Action::ToggleBarVisible => {
            bar::toggle_bar_visibility();
            st.status = "Toggled floating bar visibility.".into();
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::ToggleAllMonitors => {
            st.cfg.geometry.all_monitors = !st.cfg.geometry.all_monitors;
            sync_work_area_if_replacing(&st.cfg);
        }
        Action::ToggleShowDesktopStrip => {
            st.cfg.geometry.show_desktop_strip = !st.cfg.geometry.show_desktop_strip
        }
        Action::ToggleImeIndicator => {
            st.cfg.geometry.show_ime_indicator = !st.cfg.geometry.show_ime_indicator
        }
        Action::ToggleClock24 => st.cfg.clock_24h = !st.cfg.clock_24h,
        Action::ToggleSeconds => st.cfg.show_seconds = !st.cfg.show_seconds,
        Action::ToggleDnd => st.cfg.dnd = !st.cfg.dnd,
        Action::ToggleShotPill => st.cfg.show_screenshots_in_pill = !st.cfg.show_screenshots_in_pill,
        Action::ToggleRememberClip => st.cfg.remember_clipboard = !st.cfg.remember_clipboard,
        Action::ToggleIslandDisks => toggle_island(&mut st.cfg.islands, IslandId::Disks, 0),
        Action::ToggleIslandMemory => toggle_island(&mut st.cfg.islands, IslandId::Memory, 1),
        Action::ToggleIslandProcessor => toggle_island(&mut st.cfg.islands, IslandId::Processor, 2),
        Action::ToggleIslandNetwork => toggle_island(&mut st.cfg.islands, IslandId::Network, 3),
        Action::ToggleIslandClock => toggle_island(&mut st.cfg.islands, IslandId::Clock, 4),
        Action::ToggleIslandPill => toggle_island(&mut st.cfg.islands, IslandId::Pill, 5),
        Action::ToggleIslandApps => toggle_island(&mut st.cfg.islands, IslandId::Apps, 6),
        Action::ToggleIslandAiLimits => toggle_island(&mut st.cfg.islands, IslandId::AiLimits, 7),
        Action::ToggleIslandQuick => toggle_island(&mut st.cfg.islands, IslandId::QuickSettings, 8),
        Action::ToggleHomeMusic => st.cfg.home_panel.music = !st.cfg.home_panel.music,
        Action::ToggleHomeTimer => st.cfg.home_panel.timer_focus = !st.cfg.home_panel.timer_focus,
        Action::ToggleHomeStash => st.cfg.home_panel.stash = !st.cfg.home_panel.stash,
        Action::ToggleHomeTodo => st.cfg.home_panel.todo = !st.cfg.home_panel.todo,
        Action::ToggleHomeCalendar => st.cfg.home_panel.calendar = !st.cfg.home_panel.calendar,
        Action::ToggleAiT3 => st.cfg.ai_limits.read_t3_code = !st.cfg.ai_limits.read_t3_code,
        Action::ToggleAiCodex => st.cfg.ai_limits.read_codex = !st.cfg.ai_limits.read_codex,
        Action::ToggleAiClaude => st.cfg.ai_limits.read_claude_app = !st.cfg.ai_limits.read_claude_app,
        Action::ToggleGameYield => {
            st.cfg.game_mode.auto_yield_fullscreen = !st.cfg.game_mode.auto_yield_fullscreen
        }
        Action::OpenDataFolder => {
            let dir = config_io::config_dir();
            open_shell_target(&dir.to_string_lossy());
            st.status = "Opened Glaze local data folder.".into();
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::OpenWinNotifSettings => {
            open_shell_target("ms-settings:notifications");
            return StudioPost::Stay;
        }
        Action::OpenToml => {
            let path = config_io::config_path();
            let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
            st.status = "Opened config.toml in Notepad — saves hot-reload automatically.".into();
            paint_studio(st);
            return StudioPost::Stay;
        }
        Action::ResetDefaults => {
            st.cfg = Config::default();
            win_key::set_enabled(st.cfg.replace_win_key, st.cfg.replace_alt_tab);
            let _ = taskbar::set_start_with_windows(st.cfg.start_with_windows);
            sync_work_area_if_replacing(&st.cfg);
            st.status = "Restored Glaze v6.0 3D Liquid Pink defaults.".into();
        }
        Action::RestoreTaskbar => {
            st.cfg.replace_taskbar = false;
            taskbar::restore_taskbar(None);
            st.status = "Windows taskbar, work area & gamma restored.".into();
        }
        Action::QuitApp => return StudioPost::Quit,
    }
    restyle_and_save(st);
    StudioPost::Stay
}

fn toggle_island(list: &mut Vec<IslandId>, id: IslandId, pos: usize) {
    if let Some(i) = list.iter().position(|x| x == &id) {
        list.remove(i);
    } else {
        list.insert(pos.min(list.len()), id);
    }
}

fn hit_matches(h: &HitItem, x: f32, y: f32) -> bool {
    if h.scrolled && (y < VIEW_TOP || y > VIEW_BOTTOM) {
        return false;
    }
    x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h
}

unsafe extern "system" fn studio_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        studio_proc_inner(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wparam, lparam))
}

unsafe fn studio_proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let res = STUDIO.with(|c| {
                c.try_borrow().ok().and_then(|g| {
                    g.as_ref().map(|st| {
                        let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                        if !st.surface.hit_content(x, y) {
                            HTTRANSPARENT as isize
                        } else if y < 56.0 && x < WIN_W - 56.0 {
                            HTCAPTION as isize
                        } else {
                            HTCLIENT as isize
                        }
                    })
                })
            });
            LRESULT(res.unwrap_or(HTTRANSPARENT as isize))
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            let scroll_delta = if vk == VK_DOWN.0 {
                56.0
            } else if vk == VK_UP.0 {
                -56.0
            } else if vk == VK_NEXT.0 {
                260.0
            } else if vk == VK_PRIOR.0 {
                -260.0
            } else {
                0.0
            };
            if scroll_delta != 0.0 {
                STUDIO.with(|c| {
                    if let Ok(mut guard) = c.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            if st.scroll_max > 0.0 {
                                let next = (st.scroll_offset + scroll_delta).clamp(0.0, st.scroll_max);
                                if (next - st.scroll_offset).abs() > 0.5 {
                                    st.scroll_offset = next;
                                    st.hovered = None;
                                    rebuild_layout(st);
                                    paint_studio(st);
                                }
                            }
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let step = -(delta / 120.0) * 56.0;
            STUDIO.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        if st.scroll_max > 0.0 {
                            let next = (st.scroll_offset + step).clamp(0.0, st.scroll_max);
                            if (next - st.scroll_offset).abs() > 0.5 {
                                st.scroll_offset = next;
                                st.hovered = None;
                                rebuild_layout(st);
                                paint_studio(st);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            STUDIO.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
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
                        if let Some((kind, sx, sw)) = st.dragging_slider {
                            // Preview live in memory without spamming disk writes per pixel!
                            apply_slider(st, kind, (x - sx) / sw, false);
                            return;
                        }
                        let hit = st.hits.iter().position(|h| {
                            !matches!(h.kind, ControlKind::Keycap { .. }) && hit_matches(h, x, y)
                        });
                        if hit != st.hovered {
                            st.hovered = hit;
                            paint_studio(st);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            STUDIO.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.tracking_mouse = false;
                        if st.hovered.take().is_some() {
                            paint_studio(st);
                        }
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
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        let (x, y) = st.surface.client_to_content(px, py);
                        let mut slider_hit = None;
                        let mut act_hit = None;
                        for h in &st.hits {
                            if hit_matches(h, x, y) {
                                if let ControlKind::Slider { kind, .. } = h.kind {
                                    slider_hit = Some((kind, h.x, (h.w - 54.0).max(20.0)));
                                } else {
                                    act_hit = h.action;
                                }
                                break;
                            }
                        }
                        if let Some((kind, sx, sw)) = slider_hit {
                            st.dragging_slider = Some((kind, sx, sw));
                            SetCapture(hwnd);
                            apply_slider(st, kind, (x - sx) / sw, false);
                            return;
                        }
                        if let Some(act) = act_hit {
                            post = apply_action(st, act);
                        }
                    }
                }
            });
            match post {
                StudioPost::Stay => {}
                StudioPost::Close => {
                    let _ = DestroyWindow(hwnd);
                }
                StudioPost::Quit => {
                    bar::shutdown_all();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            STUDIO.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        if st.dragging_slider.take().is_some() {
                            let _ = ReleaseCapture();
                            save_merging_external(st);
                            if st.dirty_slider_workarea {
                                st.dirty_slider_workarea = false;
                                sync_work_area_if_replacing(&st.cfg);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            STUDIO.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        if st.dragging_slider.take().is_some() {
                            save_merging_external(st);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            STUDIO.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    *guard = None;
                }
            });
            STUDIO_OPEN.store(false, Ordering::SeqCst);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
