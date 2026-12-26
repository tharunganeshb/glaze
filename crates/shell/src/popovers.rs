//! Glaze v2.0 GPU Frosted-Crystal Popovers (`GlassSurface` + `smooth-compose::Painter`).
//!
//! - Memory (ring + Top 6 RAM processes)
//! - Processor (live Bezier sparkline + Top 6 CPU processes)
//! - AI Limits (Codex / Antigravity / OpenCode / custom glowing meters)
//! - Home Panel (greeting, startup ms & uptime, SMTC media, Focus timers, Stash/To-Do/Clipboard, calendar)
//! - Expanded Start & Apps Modal (690x524, 24 real installed apps with exact Win32 icons & full wrapped names!)
//! - Quick Settings (2x2 cards, separate Display 1 & Display 2 DDC/CI brightness sliders, Volume slider,
//!   4x2 quick tiles incl. White/Dark Glass & Eyedropper Color Picker, Studio/Restore footer)

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::paint_crystal_chrome;
use crate::{bar, config_io, palette_ui, studio};
use smooth_compose::{Align, Bitmap, Gfx, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use win10ui_core::config::{BackdropMode, ColorPalettePreset, Config, ThemeMode};
use win10ui_core::snap::SnapZone;
use win10ui_core::transform::{smart_paste, SmartPasteMode};
use win10ui_platform::{
    ai_limits::AiAccount,
    apps::InstalledApp,
    audio,
    brightness::{self, DisplayBrightness},
    clipboard,
    disks::{DiskInfo, ProcEntry},
    eyedropper,
    media::MediaNowPlaying,
    screenshot_stash::RecentScreenshot,
    snap, stats::SystemStats,
    taskbar,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_ESCAPE,
    VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CHAR, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

const IC_GEAR: char = '\u{E713}';
const IC_SEARCH: char = '\u{E721}';
const IC_PREV: char = '\u{E892}';
const IC_PLAY: char = '\u{E768}';
const IC_PAUSE: char = '\u{E769}';
const IC_NEXT: char = '\u{E893}';
const IC_WIFI: char = '\u{E701}';
const IC_BT: char = '\u{E702}';
const IC_VOL: char = '\u{E767}';
const IC_MUTE: char = '\u{E74F}';
const IC_POWER: char = '\u{E7E8}';
const IC_MOON: char = '\u{E708}';
const IC_SUN: char = '\u{E706}';
const IC_CAM: char = '\u{E722}';
const IC_TIMER: char = '\u{E916}';
const IC_SNAP_L: char = '\u{E76B}';
const IC_SNAP_R: char = '\u{E76C}';
const IC_LINK: char = '\u{E71B}';
const IC_USER: char = '\u{E77B}';
const IC_SPARKLE: char = '\u{E734}';
const IC_CLOSE: char = '\u{E8BB}';
const IC_TASKMGR: char = '\u{E9D9}';
const IC_CLIP: char = '\u{E77F}';
const IC_PICKER: char = '\u{EF3C}';
const IC_LOCK: char = '\u{E72E}';
const IC_RESTART: char = '\u{E777}';
const IC_APP_FALLBACK: char = '\u{E737}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverKind {
    Memory,
    Processor,
    AiLimits,
    HomePanel,
    StartSearch,
    QuickSettings,
}

#[derive(Clone)]
pub struct PopoverData {
    pub cfg: Config,
    pub disk: DiskInfo,
    pub stats: SystemStats,
    pub cpu_history: Vec<f32>,
    pub top_ram: Vec<ProcEntry>,
    pub top_cpu: Vec<ProcEntry>,
    pub ai_accounts: Vec<AiAccount>,
    pub audio: audio::AudioState,
    pub displays: Vec<DisplayBrightness>,
    pub installed_apps: Vec<InstalledApp>,
    pub media: Option<MediaNowPlaying>,
    pub screenshots: Vec<RecentScreenshot>,
    pub clipboard_items: Vec<String>,
    pub startup_ms: u64,
    pub uptime_secs: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PowerOp {
    Lock,
    Sleep,
    Restart,
    Shutdown,
}

#[derive(Clone)]
enum PopAction {
    Close,
    OpenStudio,
    OpenPalette,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    StartTimer(u32, String),
    SetHomeTab(usize),
    CopyText(String),
    ToggleMute,
    SetVolume(u32),
    SetBrightness(isize, u32),
    ToggleTheme,
    CycleProfile,
    Snap(SnapZone),
    SmartClip(SmartPasteMode),
    PickColor,
    OpenUri(String),
    LaunchApp(String),
    Power(PowerOp),
    TriggerScreenshot,
    RestoreTaskbar,
}

#[derive(Clone, Copy)]
enum DragSlider {
    Volume(f32, f32),
    Brightness(usize, isize, f32, f32),
}

struct HitBtn {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    icon: Option<char>,
    bitmap: Option<Rc<Bitmap>>,
    label: String,
    sub: String,
    active: bool,
    radius: f32,
    action: PopAction,
}

struct SliderBar {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    icon: char,
    label: String,
    pct: u32,
    kind: DragSlider,
}

struct PopState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
    kind: PopoverKind,
    auto_close: bool,
    home_tab: usize,
    search_query: String,
    confirm_power: Option<PowerOp>,
    data: PopoverData,
    hits: Vec<HitBtn>,
    sliders: Vec<SliderBar>,
    hovered: Option<usize>,
    dragging: Option<DragSlider>,
    tracking_mouse: bool,
    toast: Option<String>,
}

thread_local! {
    static POP: RefCell<Option<PopState>> = const { RefCell::new(None) };
    static LAST_CLOSED: RefCell<Option<(PopoverKind, Instant)>> = const { RefCell::new(None) };
}

fn popover_dims(kind: PopoverKind, display_count: usize) -> (f32, f32) {
    match kind {
        PopoverKind::Memory => (320.0, 340.0),
        PopoverKind::Processor => (320.0, 340.0),
        PopoverKind::AiLimits => (352.0, 420.0),
        PopoverKind::HomePanel => (372.0, 504.0),
        PopoverKind::StartSearch => (736.0, 562.0),
        PopoverKind::QuickSettings => {
            let extra_disp = display_count.clamp(1, 2) as f32 * 52.0;
            (378.0, 412.0 + extra_disp)
        }
    }
}

pub fn refresh_open_popover(data: PopoverData, palette: Palette) {
    POP.with(|c| {
        if let Some(st) = c.borrow_mut().as_mut() {
            if st.dragging.is_none() {
                st.data = data;
                st.palette = palette;
                let live = !matches!(st.data.cfg.glass.backdrop, BackdropMode::Solid);
                st.surface.restyle(&st.palette, live, st.data.cfg.glass.shadow_strength);
                rebuild_hits(st);
                paint_popover(st);
            }
        }
    });
}

pub fn close_popover() {
    let hwnd = POP.with(|c| c.borrow().as_ref().map(|st| st.hwnd));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn toggle_popover(
    gfx: &Rc<Gfx>,
    palette: Palette,
    kind: PopoverKind,
    anchor_cx: i32,
    anchor_top: i32,
    mon_left: i32,
    mon_right: i32,
    scale: f32,
    auto_close: bool,
    data: PopoverData,
) {
    let already_same = POP.with(|c| c.borrow().as_ref().is_some_and(|s| s.kind == kind));
    let recently_closed_same = LAST_CLOSED.with(|lc| {
        lc.borrow()
            .is_some_and(|(k, t)| k == kind && t.elapsed() < Duration::from_millis(320))
    });
    close_popover();
    if already_same || recently_closed_same {
        LAST_CLOSED.with(|lc| *lc.borrow_mut() = None);
        return;
    }

    let (cw, ch) = popover_dims(kind, data.displays.len());
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((cw + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((ch + SHADOW_PAD * 2.0) * scale).round() as i32;

    let content_x = (anchor_cx - (cw * scale * 0.5).round() as i32)
        .clamp(mon_left + 12, (mon_right - (cw * scale).round() as i32 - 12).max(mon_left + 12));
    let content_y = (anchor_top - (ch * scale).round() as i32 - 12).max(16);

    let win_x = content_x - pad_px;
    let win_y = content_y - pad_px;

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let cls = w!("GlazeV2GpuGlassPopover");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pop_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            cls,
            w!("Glaze Popover"),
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
            return;
        };

        let live_glass = !matches!(data.cfg.glass.backdrop, BackdropMode::Solid);
        let Ok(surface) = GlassSurface::attach(
            gfx,
            hwnd,
            cw,
            ch,
            18.0,
            scale,
            &palette,
            live_glass,
            data.cfg.glass.shadow_strength,
            (0.5, 1.0),
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };

        let mut st = PopState {
            hwnd,
            surface,
            palette,
            kind,
            auto_close,
            home_tab: 0,
            search_query: String::new(),
            confirm_power: None,
            data,
            hits: Vec::new(),
            sliders: Vec::new(),
            hovered: None,
            dragging: None,
            tracking_mouse: false,
            toast: None,
        };
        rebuild_hits(&mut st);
        paint_popover(&st);
        POP.with(|c| *c.borrow_mut() = Some(st));

        let flags = if auto_close { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), win_x, win_y, total_w, total_h, flags);
        let _ = ShowWindow(hwnd, if auto_close { SW_SHOW } else { SW_SHOWNOACTIVATE });
    }
}

fn rebuild_hits(st: &mut PopState) {
    st.hits.clear();
    st.sliders.clear();
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    let push_btn = |v: &mut Vec<HitBtn>, x, y, w, h, icon, label: String, sub: String, active, radius, action| {
        v.push(HitBtn { x, y, w, h, icon, bitmap: None, label, sub, active, radius, action });
    };

    match st.kind {
        PopoverKind::Memory | PopoverKind::Processor => {
            push_btn(&mut st.hits, w - 116.0, h - 38.0, 100.0, 26.0, Some(IC_TASKMGR), "Task Mgr".into(), String::new(), false, 8.0, PopAction::LaunchApp("taskmgr.exe".into()));
        }
        PopoverKind::AiLimits => {
            push_btn(&mut st.hits, w - 42.0, 14.0, 28.0, 28.0, Some(IC_GEAR), String::new(), String::new(), false, 8.0, PopAction::OpenStudio);
        }
        PopoverKind::HomePanel => {
            push_btn(&mut st.hits, w - 42.0, 16.0, 28.0, 28.0, Some(IC_GEAR), String::new(), String::new(), false, 8.0, PopAction::OpenStudio);

            let playing = st.data.media.as_ref().is_some_and(|m| m.is_playing);
            push_btn(&mut st.hits, 28.0, 128.0, 42.0, 28.0, Some(IC_PREV), String::new(), String::new(), false, 14.0, PopAction::MediaPrev);
            push_btn(&mut st.hits, 76.0, 128.0, 48.0, 28.0, Some(if playing { IC_PAUSE } else { IC_PLAY }), String::new(), String::new(), true, 14.0, PopAction::MediaPlayPause);
            push_btn(&mut st.hits, 130.0, 128.0, 42.0, 28.0, Some(IC_NEXT), String::new(), String::new(), false, 14.0, PopAction::MediaNext);

            let fm = st.data.cfg.home_panel.focus_minutes;
            push_btn(&mut st.hits, 18.0, 178.0, 98.0, 30.0, Some(IC_TIMER), "5 min".into(), String::new(), false, 10.0, PopAction::StartTimer(5, "Timer".into()));
            push_btn(&mut st.hits, 122.0, 178.0, 98.0, 30.0, Some(IC_TIMER), "15 min".into(), String::new(), false, 10.0, PopAction::StartTimer(15, "Timer".into()));
            push_btn(&mut st.hits, 226.0, 178.0, 128.0, 30.0, Some(IC_SPARKLE), format!("Focus {fm}"), String::new(), true, 10.0, PopAction::StartTimer(fm, "Focus".into()));

            let tw = (w - 36.0) / 3.0;
            for (i, lbl) in ["Stash", "To do", "Clipboard"].iter().enumerate() {
                push_btn(&mut st.hits, 18.0 + i as f32 * tw, 220.0, tw - 4.0, 28.0, None, (*lbl).into(), String::new(), st.home_tab == i, 8.0, PopAction::SetHomeTab(i));
            }

            if st.home_tab == 0 {
                for (i, sc) in st.data.screenshots.iter().take(4).enumerate() {
                    push_btn(&mut st.hits, 18.0, 258.0 + i as f32 * 36.0, w - 36.0, 30.0, Some(IC_CAM), sc.name.clone(), "Copy path".into(), false, 9.0, PopAction::CopyText(sc.path.to_string_lossy().to_string()));
                }
            } else if st.home_tab == 2 {
                for (i, item) in st.data.clipboard_items.iter().take(4).enumerate() {
                    let preview: String = item.replace('\n', " ").chars().take(34).collect();
                    push_btn(&mut st.hits, 18.0, 258.0 + i as f32 * 36.0, w - 36.0, 30.0, Some(IC_CLIP), preview, "Copy".into(), false, 9.0, PopAction::CopyText(item.clone()));
                }
            }
        }
        PopoverKind::StartSearch => {
            // Top live search bar pill
            let search_lbl = if st.search_query.is_empty() {
                "Type to filter apps instantly — or click for math, units & web search...".into()
            } else {
                format!("{}|", st.search_query)
            };
            push_btn(
                &mut st.hits,
                20.0,
                18.0,
                w - 40.0,
                40.0,
                Some(IC_SEARCH),
                search_lbl,
                String::new(),
                !st.search_query.is_empty(),
                13.0,
                PopAction::OpenPalette,
            );

            // Live-filtered 6x4 = 24 real installed apps grid with exact Win32 icons & full wrapped names!
            let q = st.search_query.trim().to_ascii_lowercase();
            let mut matched_indices = Vec::new();
            for (idx, a) in st.data.installed_apps.iter().enumerate() {
                if q.is_empty() || a.name.to_ascii_lowercase().contains(&q) {
                    matched_indices.push(idx);
                    if matched_indices.len() >= 24 {
                        break;
                    }
                }
            }
            for &idx in &matched_indices {
                if st.data.installed_apps[idx].icon.is_none() {
                    let path = st.data.installed_apps[idx].path.clone();
                    st.data.installed_apps[idx].icon = win10ui_platform::icons::extract_file_icon(&path);
                }
            }

            let cols = 6usize;
            let gap = 8.0;
            let cell_w = (w - 40.0 - gap * (cols as f32 - 1.0)) / cols as f32;
            let cell_h = 91.0;
            for (i, &app_idx) in matched_indices.iter().enumerate() {
                let app = &st.data.installed_apps[app_idx];
                let col = i % cols;
                let row = i / cols;
                st.hits.push(HitBtn {
                    x: 20.0 + col as f32 * (cell_w + gap),
                    y: 92.0 + row as f32 * (cell_h + gap),
                    w: cell_w,
                    h: cell_h,
                    icon: if app.icon.is_none() { Some(IC_APP_FALLBACK) } else { None },
                    bitmap: app.icon.clone(),
                    label: app.name.clone(),
                    sub: String::new(),
                    active: !q.is_empty() && i == 0,
                    radius: 12.0,
                    action: PopAction::LaunchApp(app.path.clone()),
                });
            }

            // Native Rust Start Menu Power & Workflow footer bar
            let restart_lbl = if st.confirm_power == Some(PowerOp::Restart) { "Confirm?" } else { "Restart" };
            let shut_lbl = if st.confirm_power == Some(PowerOp::Shutdown) { "Confirm?" } else { "Shut Down" };
            push_btn(&mut st.hits, w - 498.0, h - 46.0, 74.0, 30.0, Some(IC_LOCK), "Lock".into(), String::new(), false, 9.0, PopAction::Power(PowerOp::Lock));
            push_btn(&mut st.hits, w - 418.0, h - 46.0, 76.0, 30.0, Some(IC_MOON), "Sleep".into(), String::new(), false, 9.0, PopAction::Power(PowerOp::Sleep));
            push_btn(&mut st.hits, w - 336.0, h - 46.0, 86.0, 30.0, Some(IC_RESTART), restart_lbl.into(), String::new(), st.confirm_power == Some(PowerOp::Restart), 9.0, PopAction::Power(PowerOp::Restart));
            push_btn(&mut st.hits, w - 244.0, h - 46.0, 102.0, 30.0, Some(IC_POWER), shut_lbl.into(), String::new(), st.confirm_power == Some(PowerOp::Shutdown), 9.0, PopAction::Power(PowerOp::Shutdown));
            push_btn(&mut st.hits, w - 136.0, h - 46.0, 78.0, 30.0, Some(IC_GEAR), "Studio".into(), String::new(), true, 9.0, PopAction::OpenStudio);
            push_btn(&mut st.hits, w - 52.0, h - 46.0, 32.0, 30.0, Some(IC_CLOSE), String::new(), String::new(), false, 9.0, PopAction::Close);
        }
        PopoverKind::QuickSettings => {
            let cw = (w - 44.0) / 2.0;
            push_btn(&mut st.hits, 18.0, 18.0, cw, 54.0, Some(IC_WIFI), "Network".into(), "Wi-Fi / Ethernet".into(), true, 13.0, PopAction::OpenUri("ms-settings:network".into()));
            push_btn(&mut st.hits, 26.0 + cw, 18.0, cw, 54.0, Some(IC_BT), "Bluetooth".into(), "Devices".into(), false, 13.0, PopAction::OpenUri("ms-settings:bluetooth".into()));
            push_btn(&mut st.hits, 18.0, 80.0, cw, 54.0, Some(if st.data.audio.muted { IC_MUTE } else { IC_VOL }), if st.data.audio.muted { "Muted" } else { "Sound" }.into(), format!("Output {}%", st.data.audio.volume_percent), !st.data.audio.muted, 13.0, PopAction::ToggleMute);
            push_btn(&mut st.hits, 26.0 + cw, 80.0, cw, 54.0, Some(IC_POWER), "Power".into(), st.data.cfg.active_profile.clone(), false, 13.0, PopAction::OpenUri("ms-settings:powersleep".into()));

            // Separate per-monitor Brightness Sliders (Display 1 Main & Display 2!)
            let mut sy = 144.0;
            for (idx, d) in st.data.displays.iter().take(2).enumerate() {
                let lbl = if d.supported {
                    d.label.clone()
                } else {
                    format!("{} (DDC)", d.label)
                };
                st.sliders.push(SliderBar {
                    x: 18.0,
                    y: sy,
                    w: w - 36.0,
                    h: 44.0,
                    icon: IC_SUN,
                    label: lbl,
                    pct: d.brightness_pct,
                    kind: DragSlider::Brightness(idx, d.hmon, 30.0, w - 60.0),
                });
                sy += 52.0;
            }

            // Master Volume Slider
            st.sliders.push(SliderBar {
                x: 18.0,
                y: sy,
                w: w - 36.0,
                h: 44.0,
                icon: if st.data.audio.muted { IC_MUTE } else { IC_VOL },
                label: "Master Volume".into(),
                pct: st.data.audio.volume_percent,
                kind: DragSlider::Volume(30.0, w - 60.0),
            });
            sy += 54.0;

            let is_light = matches!(st.data.cfg.glass.mode, ThemeMode::Light)
                || matches!(st.data.cfg.glass.palette_preset, ColorPalettePreset::CrystalWhite);
            let tiles: Vec<(char, &str, bool, PopAction)> = vec![
                (IC_TIMER, "Focus", false, PopAction::StartTimer(25, "Focus".into())),
                (if is_light { IC_SUN } else { IC_MOON }, if is_light { "White" } else { "Dark" }, true, PopAction::ToggleTheme),
                (IC_PICKER, "Color", false, PopAction::PickColor),
                (IC_CAM, "Shot", false, PopAction::TriggerScreenshot),
                (IC_SNAP_L, "Snap L", false, PopAction::Snap(SnapZone::LeftHalf)),
                (IC_SNAP_R, "Snap R", false, PopAction::Snap(SnapZone::RightHalf)),
                (IC_LINK, "Clean", false, PopAction::SmartClip(SmartPasteMode::StripUrlTrackers)),
                (IC_SPARKLE, "Profile", true, PopAction::CycleProfile),
            ];
            let tw = (w - 54.0) / 4.0;
            for (i, (ic, lbl, act_st, act)) in tiles.into_iter().enumerate() {
                let col = i % 4;
                let row = i / 4;
                push_btn(&mut st.hits, 18.0 + col as f32 * (tw + 6.0), sy + row as f32 * 60.0, tw, 52.0, Some(ic), lbl.into(), String::new(), act_st, 12.0, act);
            }

            push_btn(&mut st.hits, 18.0, h - 44.0, 108.0, 30.0, Some(IC_GEAR), "Studio".into(), String::new(), true, 9.0, PopAction::OpenStudio);
            push_btn(&mut st.hits, 132.0, h - 44.0, 126.0, 30.0, None, "Restore Bar".into(), String::new(), false, 9.0, PopAction::RestoreTaskbar);
            push_btn(&mut st.hits, 264.0, h - 44.0, 96.0, 30.0, Some(IC_VOL), "Mixer".into(), String::new(), false, 9.0, PopAction::OpenUri("ms-settings:sound".into()));
        }
    }
}

fn paint_popover(st: &PopState) {
    let pal = st.palette;
    let w = st.surface.content_w;
    let h = st.surface.content_h;
    let frost = st.data.cfg.glass.white_glass_frost;

    st.surface.paint(|p| {
        paint_crystal_chrome(p, w, h, 18.0, pal, frost);

        match st.kind {
            PopoverKind::Memory => paint_memory(p, st, pal, w),
            PopoverKind::Processor => paint_processor(p, st, pal, w),
            PopoverKind::AiLimits => paint_ai_limits(p, st, pal, w),
            PopoverKind::HomePanel => paint_home(p, st, pal, w, h),
            PopoverKind::StartSearch => paint_start(p, st, pal, w, h),
            PopoverKind::QuickSettings => paint_quick_sliders(p, st, pal),
        }

        for (i, b) in st.hits.iter().enumerate() {
            let hov = st.hovered == Some(i);
            let r = rect(b.x, b.y, b.w, b.h);
            let bg = if b.active {
                pal.accent.alpha(if hov { 0.34 } else { 0.24 })
            } else if hov {
                pal.raised
            } else {
                pal.card
            };
            p.fill(r, b.radius, bg);
            let border = if b.active {
                pal.accent.alpha(0.75)
            } else if hov {
                pal.rim.alpha(0.55)
            } else {
                pal.line
            };
            p.stroke(r, b.radius, 1.0, border);

            // Real App Icon Tile (Start & Apps 6x4 grid — full wrapped names, zero truncation!)
            if b.h >= 76.0 {
                let icon_rc = rect(b.x + (b.w - 30.0) * 0.5, b.y + 8.0, 30.0, 30.0);
                if let Some(ref bmp) = b.bitmap {
                    p.image_fit(bmp, icon_rc, 1.0);
                } else if let Some(ic) = b.icon {
                    p.icon(ic, icon_rc, 22.0, pal.accent);
                }
                let font_sz = if b.label.len() > 22 { 9.5 } else { 10.6 };
                p.text(
                    &b.label,
                    rect(b.x + 4.0, b.y + 41.0, b.w - 8.0, b.h - 45.0),
                    TextStyle {
                        size: font_sz,
                        weight: 600,
                        align: Align::Center,
                        color: pal.text,
                        wrap: true,
                    },
                );
                continue;
            }

            if b.label.is_empty() {
                if let Some(ic) = b.icon {
                    p.icon(ic, r, 14.0, if b.active { pal.accent } else { pal.text });
                }
            } else if !b.sub.is_empty() && b.h >= 46.0 {
                let tx = if let Some(ic) = b.icon {
                    p.icon(ic, rect(b.x + 8.0, b.y, 26.0, b.h), 15.0, if b.active { pal.accent } else { pal.text });
                    b.x + 38.0
                } else {
                    b.x + 12.0
                };
                p.text(&b.label, rect(tx, b.y + 7.0, b.x + b.w - tx - 8.0, 20.0), TextStyle { size: 12.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
                p.text(&b.sub, rect(tx, b.y + 27.0, b.x + b.w - tx - 8.0, 18.0), TextStyle { size: 10.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
            } else if !b.sub.is_empty() {
                let tx = if let Some(ic) = b.icon {
                    p.icon(ic, rect(b.x + 8.0, b.y, 22.0, b.h), 12.5, pal.accent);
                    b.x + 32.0
                } else {
                    b.x + 10.0
                };
                p.text(&b.label, rect(tx, b.y, b.w - (tx - b.x) - 66.0, b.h), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: pal.text, wrap: false });
                p.text(&b.sub, rect(b.x + b.w - 64.0, b.y, 56.0, b.h), TextStyle { size: 10.5, weight: 600, align: Align::Right, color: pal.accent, wrap: false });
            } else if b.h >= 48.0 && b.icon.is_some() {
                if let Some(ic) = b.icon {
                    p.icon(ic, rect(b.x, b.y + 5.0, b.w, 24.0), 14.5, if b.active { pal.accent } else { pal.text });
                }
                p.text(&b.label, rect(b.x + 4.0, b.y + 28.0, b.w - 8.0, 20.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: if b.active { pal.text } else { pal.dim }, wrap: false });
            } else if let Some(ic) = b.icon {
                p.icon(ic, rect(b.x + 8.0, b.y, 20.0, b.h), 12.5, if b.active { pal.accent } else { pal.dim });
                p.text(&b.label, rect(b.x + 30.0, b.y, b.w - 36.0, b.h), TextStyle { size: 11.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
            } else {
                p.text(&b.label, r, TextStyle { size: 11.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
            }
        }

        if let Some(ref msg) = st.toast {
            p.fill(rect(18.0, h - 28.0, w - 36.0, 20.0), 6.0, pal.accent.alpha(0.28));
            p.text(msg, rect(22.0, h - 28.0, w - 44.0, 20.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
        }
    });
}

fn paint_quick_sliders(p: &mut Painter, st: &PopState, pal: Palette) {
    for sl in &st.sliders {
        let card = rect(sl.x, sl.y, sl.w, sl.h);
        p.fill(card, 12.0, pal.card);
        p.stroke(card, 12.0, 1.0, pal.line);

        // Top row: crisp icon + label + percentage (never overlaps the slider knob!)
        p.icon(sl.icon, rect(sl.x + 9.0, sl.y + 4.0, 18.0, 18.0), 12.5, pal.accent);
        p.text(
            &sl.label,
            rect(sl.x + 31.0, sl.y + 3.0, sl.w - 82.0, 20.0),
            TextStyle { size: 11.2, weight: 600, align: Align::Left, color: pal.text, wrap: false },
        );
        p.text(
            &format!("{}%", sl.pct),
            rect(sl.x + sl.w - 50.0, sl.y + 3.0, 38.0, 20.0),
            TextStyle { size: 11.2, weight: 700, align: Align::Right, color: pal.text, wrap: false },
        );

        // Bottom row: sleek full-width frosted track + accent fill + white crystal knob
        let tx = sl.x + 12.0;
        let tw = sl.w - 24.0;
        let ty = sl.y + 28.0;
        p.fill(rect(tx, ty, tw, 7.0), 3.5, pal.track);
        let fill_w = (tw * (sl.pct as f32 / 100.0)).max(8.0);
        p.fill_gradient(
            rect(tx, ty, fill_w, 7.0),
            3.5,
            &[(0.0, pal.accent.alpha(0.75)), (1.0, pal.accent)],
            true,
        );
        let kx = (tx + fill_w).clamp(tx + 6.0, tx + tw - 6.0);
        p.circle(kx, ty + 3.5, 6.2, Color::WHITE);
    }
}

fn paint_memory(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Memory", rect(18.0, 14.0, 120.0, 24.0), TextStyle { size: 14.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{:.1} GB / {:.1} GB", st.data.stats.ram_used_gb, st.data.stats.ram_total_gb), rect(120.0, 14.0, w - 138.0, 24.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false });

    let frac = (st.data.stats.ram_percent as f32 / 100.0).clamp(0.0, 1.0);
    let col = if st.data.stats.ram_percent >= 85 { pal.warn } else { pal.accent };
    p.fill(rect(18.0, 44.0, w - 36.0, 60.0), 12.0, pal.card);
    p.ring(48.0, 74.0, 18.0, 4.5, frac, col, pal.track);
    p.text(&format!("{}%", st.data.stats.ram_percent), rect(80.0, 50.0, 100.0, 26.0), TextStyle { size: 19.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text("in use", rect(80.0, 75.0, 100.0, 18.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    p.text("Takes the most memory", rect(18.0, 112.0, w - 36.0, 18.0), TextStyle { size: 11.0, weight: 600, align: Align::Left, color: pal.dim, wrap: false });
    let max_mb = st.data.top_ram.first().map(|x| x.mem_mb).unwrap_or(1024.0).max(1.0);
    for (i, proc) in st.data.top_ram.iter().take(6).enumerate() {
        let y = 136.0 + i as f32 * 25.0;
        let bar_w = ((w - 36.0) * (proc.mem_mb / max_mb)).clamp(12.0, w - 36.0);
        p.fill(rect(18.0, y + 1.0, bar_w, 21.0), 6.0, pal.accent.alpha(0.14));
        p.text(&proc.name, rect(24.0, y, w - 110.0, 23.0), TextStyle { size: 12.0, weight: 500, align: Align::Left, color: pal.text, wrap: false });
        let lbl = if proc.mem_mb >= 1024.0 { format!("{:.1} GB", proc.mem_mb / 1024.0) } else { format!("{:.0} MB", proc.mem_mb) };
        p.text(&lbl, rect(w - 92.0, y, 72.0, 23.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false });
    }
}

fn paint_processor(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Processor", rect(18.0, 14.0, 140.0, 24.0), TextStyle { size: 14.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

    p.fill(rect(18.0, 44.0, w - 36.0, 60.0), 12.0, pal.card);
    p.text(&format!("{:.0}%", st.data.stats.cpu_percent), rect(28.0, 50.0, 74.0, 48.0), TextStyle { size: 22.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.chart(rect(104.0, 54.0, w - 134.0, 40.0), &st.data.cpu_history, 2.0, pal.accent, true);

    p.text("Works the hardest", rect(18.0, 112.0, w - 36.0, 18.0), TextStyle { size: 11.0, weight: 600, align: Align::Left, color: pal.dim, wrap: false });
    let max_cpu = st.data.top_cpu.first().map(|x| x.cpu_pct).unwrap_or(10.0).max(1.0);
    for (i, proc) in st.data.top_cpu.iter().take(6).enumerate() {
        let y = 136.0 + i as f32 * 25.0;
        let bar_w = ((w - 36.0) * (proc.cpu_pct / max_cpu)).clamp(8.0, w - 36.0);
        p.fill(rect(18.0, y + 1.0, bar_w, 21.0), 6.0, pal.accent.alpha(0.14));
        p.text(&proc.name, rect(24.0, y, w - 96.0, 23.0), TextStyle { size: 12.0, weight: 500, align: Align::Left, color: pal.text, wrap: false });
        p.text(&format!("{:.1}%", proc.cpu_pct), rect(w - 82.0, y, 62.0, 23.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false });
    }
}

fn paint_ai_limits(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("AI limits", rect(18.0, 14.0, 90.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text("what is left", rect(88.0, 15.0, 120.0, 26.0), TextStyle { size: 12.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    if st.data.ai_accounts.is_empty() {
        p.fill(rect(18.0, 54.0, w - 36.0, 68.0), 12.0, pal.card);
        p.text("No local AI limit files detected yet.", rect(28.0, 66.0, w - 56.0, 44.0), TextStyle { size: 12.0, weight: 500, align: Align::Center, color: pal.dim, wrap: true });
        return;
    }

    let mut y = 52.0;
    for acc in st.data.ai_accounts.iter().take(3) {
        let card_h = 34.0 + acc.windows.len().min(2) as f32 * 36.0;
        let card_r = rect(18.0, y, w - 36.0, card_h);
        p.fill(card_r, 13.0, pal.card);
        p.stroke(card_r, 13.0, 1.0, pal.line);

        p.circle(32.0, y + 17.0, 4.0, if acc.min_left_pct() <= 25.0 { pal.warn } else { pal.accent });
        p.text(&acc.name, rect(44.0, y + 7.0, w - 76.0, 20.0), TextStyle { size: 13.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

        for (wi, win) in acc.windows.iter().take(2).enumerate() {
            let wy = y + 32.0 + wi as f32 * 36.0;
            p.text(&win.label, rect(30.0, wy, 100.0, 18.0), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
            p.text(&format!("{}  {:.0}%", win.reset_text, win.left_pct), rect(110.0, wy, w - 140.0, 18.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.text, wrap: false });
            let bx = 30.0;
            let bw = w - 60.0;
            p.fill(rect(bx, wy + 21.0, bw, 6.0), 3.0, pal.track);
            let fw = (bw * (win.left_pct / 100.0)).max(5.0);
            let bar_col = if win.left_pct <= 25.0 { pal.warn } else { pal.accent };
            p.fill_gradient(rect(bx, wy + 21.0, fw, 6.0), 3.0, &[(0.0, bar_col.alpha(0.75)), (1.0, bar_col)], true);
        }
        y += card_h + 10.0;
    }
}

fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 { format!("{h}h {m}m") } else if m > 0 { format!("{m}m {s}s") } else { format!("{s}s") }
}

fn paint_home(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let lt = unsafe { GetLocalTime() };
    let greet = match lt.wHour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    };
    let heading = match st.data.cfg.user_name.as_str() {
        "" | "HP" | "User" | "Admin" | "Administrator" => format!("{greet}!"),
        name => format!("{greet}, {name}"),
    };
    p.text(&heading, rect(18.0, 14.0, w - 130.0, 26.0), TextStyle { size: 16.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{:02}:{:02}", lt.wHour, lt.wMinute), rect(w - 118.0, 14.0, 68.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Right, color: pal.text, wrap: false });
    p.text(
        &format!(
            "Boot {} ms • Active {} • C: {:.1} GB free",
            st.data.startup_ms,
            format_uptime(st.data.uptime_secs),
            st.data.disk.free_gb
        ),
        rect(18.0, 42.0, w - 36.0, 18.0),
        TextStyle { size: 10.8, weight: 600, align: Align::Left, color: pal.dim, wrap: false },
    );

    let mcard = rect(18.0, 72.0, w - 36.0, 92.0);
    p.fill(mcard, 13.0, pal.card);
    p.stroke(mcard, 13.0, 1.0, pal.line);
    let (mt, ma) = match &st.data.media {
        Some(m) => (m.title.as_str(), if m.artist.is_empty() { "Now Playing" } else { m.artist.as_str() }),
        None => ("Media Player", "Press Play to control active audio"),
    };
    p.text(mt, rect(28.0, 80.0, w - 56.0, 22.0), TextStyle { size: 13.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(ma, rect(28.0, 101.0, w - 56.0, 18.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    if st.home_tab == 1 {
        for (i, td) in st.data.cfg.todos.iter().take(4).enumerate() {
            let r = rect(18.0, 258.0 + i as f32 * 36.0, w - 36.0, 30.0);
            p.fill(r, 9.0, pal.card);
            p.circle(32.0, r.cy(), 3.5, pal.accent);
            p.text(td, rect(44.0, r.y, r.w - 34.0, r.h), TextStyle { size: 12.0, weight: 500, align: Align::Left, color: pal.text, wrap: false });
        }
    }

    let ccard = rect(18.0, h - 78.0, w - 36.0, 60.0);
    p.fill(ccard, 12.0, pal.card);
    p.stroke(ccard, 12.0, 1.0, pal.line);
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let today_idx = if lt.wDayOfWeek == 0 { 6 } else { (lt.wDayOfWeek - 1) as usize };
    let dw = (ccard.w - 12.0) / 7.0;
    for (i, d) in days.iter().enumerate() {
        let dx = ccard.x + 6.0 + i as f32 * dw;
        if i == today_idx {
            p.fill(rect(dx + 3.0, ccard.y + 6.0, dw - 6.0, ccard.h - 12.0), 9.0, pal.accent.alpha(0.28));
            p.stroke(rect(dx + 3.0, ccard.y + 6.0, dw - 6.0, ccard.h - 12.0), 9.0, 1.0, pal.accent.alpha(0.75));
        }
        p.text(d, rect(dx, ccard.y + 8.0, dw, 20.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: if i == today_idx { pal.accent } else { pal.dim }, wrap: false });
        let day_num = (lt.wDay as i32 + (i as i32 - today_idx as i32)).clamp(1, 31);
        p.text(&day_num.to_string(), rect(dx, ccard.y + 28.0, dw, 22.0), TextStyle { size: 12.5, weight: 700, align: Align::Center, color: pal.text, wrap: false });
    }
}

fn paint_start(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let q = st.search_query.trim().to_ascii_lowercase();
    let match_count = st
        .data
        .installed_apps
        .iter()
        .filter(|a| q.is_empty() || a.name.to_ascii_lowercase().contains(&q))
        .count();
    let heading = if q.is_empty() {
        format!("Glaze Start • {} Installed Apps", st.data.installed_apps.len())
    } else {
        format!("Matching Apps ({match_count}) — Enter to launch")
    };
    p.text(
        &heading,
        rect(20.0, 66.0, 360.0, 20.0),
        TextStyle { size: 11.5, weight: 700, align: Align::Left, color: pal.dim, wrap: false },
    );
    p.text(
        "Win key opens Glaze Start",
        rect(w - 240.0, 66.0, 220.0, 20.0),
        TextStyle { size: 11.0, weight: 500, align: Align::Right, color: pal.faint, wrap: false },
    );

    p.fill(rect(20.0, h - 56.0, w - 40.0, 1.0), 0.5, pal.line);
    p.circle(34.0, h - 31.0, 13.0, pal.accent.alpha(0.26));
    p.icon(IC_USER, rect(21.0, h - 44.0, 26.0, 26.0), 13.0, pal.accent);
    let user_lbl = match st.data.cfg.user_name.as_str() {
        "" | "HP" | "User" | "Admin" | "Administrator" => "Glaze Start",
        name => name,
    };
    p.text(user_lbl, rect(54.0, h - 44.0, 160.0, 26.0), TextStyle { size: 12.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
}

fn apply_slider_drag(st: &mut PopState, sl: DragSlider, x: f32) {
    match sl {
        DragSlider::Volume(sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(0.0, 100.0) as u32;
            execute_action(st, PopAction::SetVolume(pct));
        }
        DragSlider::Brightness(idx, hmon, sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(5.0, 100.0) as u32;
            if let Some(d) = st.data.displays.get_mut(idx) {
                d.brightness_pct = pct;
            }
            execute_action(st, PopAction::SetBrightness(hmon, pct));
        }
    }
}

enum PopPost {
    Stay,
    CloseOnly,
    CloseAndStudio,
    CloseAndPalette,
    CloseAndSnap(SnapZone, i32, i32),
}

fn execute_action(st: &mut PopState, act: PopAction) -> PopPost {
    match act {
        PopAction::Close => return PopPost::CloseOnly,
        PopAction::OpenStudio => return PopPost::CloseAndStudio,
        PopAction::OpenPalette => return PopPost::CloseAndPalette,
        PopAction::MediaPrev => audio::media_prev(),
        PopAction::MediaPlayPause => audio::media_play_pause(),
        PopAction::MediaNext => audio::media_next(),
        PopAction::StartTimer(mins, lbl) => {
            bar::trigger_timer_from_palette(mins, lbl);
            return PopPost::CloseOnly;
        }
        PopAction::SetHomeTab(t) => {
            st.home_tab = t;
            rebuild_hits(st);
        }
        PopAction::CopyText(txt) => {
            let _ = clipboard::set_clipboard_text(&txt);
            st.toast = Some("Copied to clipboard".into());
        }
        PopAction::ToggleMute => {
            if let Some(a) = audio::toggle_mute() {
                st.data.audio = a;
                rebuild_hits(st);
            }
        }
        PopAction::SetVolume(pct) => {
            audio::set_volume_percent(pct);
            if let Some(a) = audio::get_audio_state() {
                st.data.audio = a;
                rebuild_hits(st);
            }
        }
        PopAction::SetBrightness(hmon, pct) => {
            let _ = brightness::set_monitor_brightness(hmon, pct);
            rebuild_hits(st);
        }
        PopAction::ToggleTheme => {
            let mut cfg = config_io::load_or_create_config();
            let currently_light = matches!(cfg.glass.mode, ThemeMode::Light)
                || matches!(cfg.glass.palette_preset, ColorPalettePreset::CrystalWhite);
            if currently_light {
                cfg.glass.mode = ThemeMode::Dark;
                cfg.glass.palette_preset = ColorPalettePreset::ObsidianGlass;
            } else {
                cfg.glass.mode = ThemeMode::Light;
                cfg.glass.palette_preset = ColorPalettePreset::CrystalWhite;
            }
            let _ = config_io::save_config(&cfg);
            st.data.cfg = cfg;
            rebuild_hits(st);
        }
        PopAction::CycleProfile => {
            let mut cfg = config_io::load_or_create_config();
            cfg.cycle_profile();
            let _ = config_io::save_config(&cfg);
            st.data.cfg = cfg;
            rebuild_hits(st);
        }
        PopAction::Snap(zone) => {
            return PopPost::CloseAndSnap(zone, st.data.cfg.snap.outer_gap, st.data.cfg.snap.inner_gap);
        }
        PopAction::SmartClip(mode) => {
            if let Some(txt) = clipboard::get_clipboard_text() {
                let cleaned = smart_paste(&txt, mode);
                let _ = clipboard::set_clipboard_text(&cleaned);
                st.toast = Some(format!("Clipboard transformed ({mode:?})"));
            }
        }
        PopAction::PickColor => {
            if let Some(hex) = eyedropper::pick_color_at_cursor() {
                let _ = clipboard::set_clipboard_text(&hex);
                st.toast = Some(format!("Picked {hex} -> copied to clipboard"));
            }
        }
        PopAction::OpenUri(uri) => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
            return PopPost::CloseOnly;
        }
        PopAction::LaunchApp(app) => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &app]).spawn();
            return PopPost::CloseOnly;
        }
        PopAction::Power(op) => match op {
            PowerOp::Lock => {
                let _ = std::process::Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).spawn();
                return PopPost::CloseOnly;
            }
            PowerOp::Sleep => {
                let _ = std::process::Command::new("rundll32.exe").args(["powrprof.dll,SetSuspendState", "0,1,0"]).spawn();
                return PopPost::CloseOnly;
            }
            PowerOp::Restart => {
                if st.confirm_power == Some(PowerOp::Restart) {
                    let _ = std::process::Command::new("shutdown.exe").args(["/r", "/t", "0"]).spawn();
                    return PopPost::CloseOnly;
                } else {
                    st.confirm_power = Some(PowerOp::Restart);
                    st.toast = Some("Click Restart again to confirm reboot".into());
                    rebuild_hits(st);
                }
            }
            PowerOp::Shutdown => {
                if st.confirm_power == Some(PowerOp::Shutdown) {
                    let _ = std::process::Command::new("shutdown.exe").args(["/s", "/t", "0"]).spawn();
                    return PopPost::CloseOnly;
                } else {
                    st.confirm_power = Some(PowerOp::Shutdown);
                    st.toast = Some("Click Shut Down again to confirm power off".into());
                    rebuild_hits(st);
                }
            }
        },
        PopAction::TriggerScreenshot => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", "ms-screenclip:"]).spawn();
            return PopPost::CloseOnly;
        }
        PopAction::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            st.toast = Some("Windows 10 taskbar restored".into());
        }
    }
    PopPost::Stay
}

unsafe extern "system" fn pop_proc(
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
            let inside = POP.with(|c| {
                c.borrow().as_ref().is_some_and(|st| {
                    let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                    st.surface.hit_content(x, y)
                })
            });
            LRESULT(if inside { HTCLIENT as isize } else { HTTRANSPARENT as isize })
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                let close_kind = POP.with(|c| {
                    c.borrow()
                        .as_ref()
                        .filter(|s| s.auto_close)
                        .map(|s| s.kind)
                });
                if let Some(k) = close_kind {
                    LAST_CLOSED.with(|lc| *lc.borrow_mut() = Some((k, Instant::now())));
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let mut cleared = false;
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::StartSearch && !st.search_query.is_empty() {
                            st.search_query.clear();
                            rebuild_hits(st);
                            paint_popover(st);
                            cleared = true;
                        }
                    }
                });
                if !cleared {
                    let _ = DestroyWindow(hwnd);
                }
            } else if vk == VK_BACK.0 {
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::StartSearch && !st.search_query.is_empty() {
                            st.search_query.pop();
                            rebuild_hits(st);
                            paint_popover(st);
                        }
                    }
                });
            } else if vk == VK_RETURN.0 {
                let mut launch: Option<String> = None;
                let mut fallback_query: Option<String> = None;
                POP.with(|c| {
                    if let Some(st) = c.borrow().as_ref() {
                        if st.kind == PopoverKind::StartSearch {
                            let q = st.search_query.trim().to_ascii_lowercase();
                            if !q.is_empty() {
                                if let Some(app) = st.data.installed_apps.iter().find(|a| a.name.to_ascii_lowercase().contains(&q)) {
                                    launch = Some(app.path.clone());
                                } else {
                                    fallback_query = Some(st.search_query.clone());
                                }
                            }
                        }
                    }
                });
                if let Some(path) = launch {
                    let _ = std::process::Command::new("cmd").args(["/C", "start", "", &path]).spawn();
                    let _ = DestroyWindow(hwnd);
                } else if let Some(q) = fallback_query {
                    let _ = DestroyWindow(hwnd);
                    palette_ui::open_palette_with_options(true, q);
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    POP.with(|c| {
                        if let Some(st) = c.borrow_mut().as_mut() {
                            if st.kind == PopoverKind::StartSearch && st.search_query.len() < 48 {
                                st.search_query.push(ch);
                                st.confirm_power = None;
                                rebuild_hits(st);
                                paint_popover(st);
                            }
                        }
                    });
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            POP.with(|c| {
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
                    if let Some(drag) = st.dragging {
                        apply_slider_drag(st, drag, x);
                        paint_popover(st);
                        return;
                    }
                    let hit = st.hits.iter().position(|b| x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h);
                    if hit != st.hovered {
                        st.hovered = hit;
                        paint_popover(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    st.tracking_mouse = false;
                    if st.hovered.take().is_some() {
                        paint_popover(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut post = PopPost::Stay;
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    let (x, y) = st.surface.client_to_content(px, py);
                    let sl_hit = st.sliders.iter().find(|s| x >= s.x && x <= s.x + s.w && y >= s.y && y <= s.y + s.h).map(|s| s.kind);
                    if let Some(drag) = sl_hit {
                        st.dragging = Some(drag);
                        SetCapture(hwnd);
                        apply_slider_drag(st, drag, x);
                        paint_popover(st);
                        return;
                    }
                    let act = st.hits.iter().find(|b| x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h).map(|b| b.action.clone());
                    if let Some(a) = act {
                        post = execute_action(st, a);
                        if matches!(post, PopPost::Stay) {
                            paint_popover(st);
                        }
                    }
                }
            });
            match post {
                PopPost::Stay => {}
                PopPost::CloseOnly => { let _ = DestroyWindow(hwnd); }
                PopPost::CloseAndStudio => {
                    let _ = DestroyWindow(hwnd);
                    studio::open_studio_window();
                }
                PopPost::CloseAndPalette => {
                    let _ = DestroyWindow(hwnd);
                    palette_ui::open_palette_window();
                }
                PopPost::CloseAndSnap(zone, og, ig) => {
                    let _ = DestroyWindow(hwnd);
                    snap::snap_foreground_window(zone, og, ig);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    if st.dragging.take().is_some() {
                        let _ = ReleaseCapture();
                    }
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().take() {
                    LAST_CLOSED.with(|lc| {
                        let keep_existing = lc.borrow().is_some_and(|(k, t)| k == st.kind && t.elapsed() < Duration::from_millis(320));
                        if !keep_existing {
                            *lc.borrow_mut() = Some((st.kind, Instant::now()));
                        }
                    });
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
