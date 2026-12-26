//! Glaze v3.0 GPU Frosted-Crystal Popovers & Native Rust Windows 10 Flyouts.
//!
//! 10 complete GPU-composited modals (zero Win32 gray dialogs, tight 8px bar gap):
//! - Memory (ring + Top 6 RAM processes + full "Task Manager" button)
//! - Processor (live sparkline + Top 6 CPU processes + full "Task Manager" button)
//! - AI Limits (Codex / Antigravity / OpenCode glowing quota meters)
//! - Home Panel (boot ms & uptime, SMTC media, REAL Pause/Resume/+5m/Stop Timer, Stash/To-Do/Clipboard)
//! - Native Rust Start Menu (`Win` key, borderless floating 24-app grid, 64-app live search, Settings/Lock/Power)
//! - Dedicated Power Menu (`Lock`, `Sleep`, `Sign Out`, `Restart`, `Shut Down` with 2-click confirm)
//! - Quick Settings (2x2 cards, zero-overlap Display 1 & Display 2 DDC/CI sliders, Volume, Eyedropper)
//! - Date, Live Ticking Clock & Navigable Month Calendar (`Win+Alt+D` or Clock click)
//! - Right-Side Action Center & Notifications Drawer (`Win+Alt+N` or Bell icon)
//! - Background Processes & System Tray Manager (`Win+Alt+B` or Tray `^` icon)
//! - Two-Pane Frosted Clipboard History (`Win+Alt+V`, Smooth-inspired preview + filters + pin/clean)

use crate::bar::TimerState;
use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::paint_crystal_chrome_cfg;
use crate::{bar, config_io, palette_ui, studio};
use smooth_compose::{Align, Bitmap, Gfx, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use win10ui_core::config::{parse_hex_rgb, BackdropMode, ColorPalettePreset, Config, ThemeMode};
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
    notifications::ShellNotification,
    screenshot_stash::RecentScreenshot,
    snap, stats::SystemStats,
    taskbar,
    tray_procs::{self, BackgroundApp},
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_DELETE,
    VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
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
const IC_STOP: char = '\u{E71A}';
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
const IC_SIGNOUT: char = '\u{F3B1}';
const IC_BELL: char = '\u{EA8F}';
const IC_FOLDER: char = '\u{ED25}';
const IC_PIN: char = '\u{E718}';
const IC_TRASH: char = '\u{E74D}';
const IC_COPY: char = '\u{E8C8}';
const IC_LOC: char = '\u{E707}';
const IC_AIRPLANE: char = '\u{E709}';
const IC_DISPLAY: char = '\u{E7F4}';
const IC_VPN: char = '\u{E705}';
const IC_APP_FALLBACK: char = '\u{E737}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverKind {
    Memory,
    Processor,
    AiLimits,
    HomePanel,
    StartSearch,
    PowerMenu,
    QuickSettings,
    Calendar,
    ActionCenter,
    TrayManager,
    Clipboard,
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
    pub background_apps: Vec<BackgroundApp>,
    pub notifications: Vec<ShellNotification>,
    pub timer: TimerState,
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
    SignOut,
    Restart,
    Shutdown,
}

#[derive(Clone)]
enum PopAction {
    Close,
    OpenStudio,
    OpenPalette,
    OpenPowerMenu,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    StartTimer(u32, String),
    PauseResumeTimer,
    AddTimerMins(u32),
    StopTimer,
    SetHomeTab(usize),
    CopyText(String),
    ToggleMute,
    SetVolume(u32),
    SetBrightness(isize, u32),
    ToggleTheme,
    ToggleDnd,
    CycleProfile,
    Snap(SnapZone),
    SmartClip(SmartPasteMode),
    PickColor,
    OpenUri(String),
    LaunchApp(String),
    Power(PowerOp),
    CalShiftMonth(i32),
    CalToday,
    CalSelectDay(u32),
    DismissNotif(u64),
    ClearNotifs,
    OpenProcFolder(String),
    EndProc(u32),
    ClipSetFilter(usize),
    ClipSelect(usize),
    ClipTogglePin(String),
    ClipDelete(String),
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
    borderless: bool,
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
    confirm_end_pid: Option<u32>,
    cal_year: i32,
    cal_month: u32,
    cal_selected_day: u32,
    clip_filter: usize,
    clip_selected: usize,
    clip_pinned: Vec<String>,
    anchor_cx: i32,
    anchor_top: i32,
    mon_left: i32,
    mon_right: i32,
    scale: f32,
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
    static PINNED_CLIPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn is_popover_open() -> bool {
    POP.with(|c| c.borrow().is_some())
}

pub fn open_popover_kind() -> Option<PopoverKind> {
    POP.with(|c| c.borrow().as_ref().map(|s| s.kind))
}

fn popover_dims(kind: PopoverKind, display_count: usize) -> (f32, f32) {
    match kind {
        PopoverKind::Memory => (336.0, 344.0),
        PopoverKind::Processor => (336.0, 344.0),
        PopoverKind::AiLimits => (356.0, 420.0),
        PopoverKind::HomePanel => (382.0, 520.0),
        PopoverKind::StartSearch => (736.0, 560.0),
        PopoverKind::PowerMenu => (268.0, 296.0),
        PopoverKind::QuickSettings => {
            let extra_disp = display_count.clamp(1, 2) as f32 * 52.0;
            (378.0, 412.0 + extra_disp)
        }
        PopoverKind::Calendar => (368.0, 492.0),
        PopoverKind::ActionCenter => (376.0, 548.0),
        PopoverKind::TrayManager => (438.0, 464.0),
        PopoverKind::Clipboard => (668.0, 416.0),
    }
}

pub fn refresh_open_popover(data: PopoverData, palette: Palette) {
    POP.with(|c| {
        if let Some(st) = c.borrow_mut().as_mut() {
            if st.dragging.is_none() {
                // Keep lazy-extracted Start Menu icons intact across live ticks!
                let prev_apps = if st.kind == PopoverKind::StartSearch && !st.data.installed_apps.is_empty() {
                    Some(st.data.installed_apps.clone())
                } else {
                    None
                };
                let prev_bg = if st.kind == PopoverKind::TrayManager && !st.data.background_apps.is_empty() {
                    Some(st.data.background_apps.clone())
                } else {
                    None
                };
                st.data = data;
                if let Some(apps) = prev_apps {
                    st.data.installed_apps = apps;
                }
                if let Some(bg) = prev_bg {
                    st.data.background_apps = bg;
                }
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

    open_popover_inner(
        gfx,
        palette,
        kind,
        anchor_cx,
        anchor_top,
        mon_left,
        mon_right,
        scale,
        auto_close,
        data,
    );
}

#[allow(clippy::too_many_arguments)]
fn open_popover_inner(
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
    let (cw, ch) = popover_dims(kind, data.displays.len());
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((cw + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((ch + SHADOW_PAD * 2.0) * scale).round() as i32;

    // Right-docked Action Center hugs the monitor's right edge cleanly; all other popovers anchor to island cx
    let content_x = if matches!(kind, PopoverKind::ActionCenter | PopoverKind::Calendar) && anchor_cx == 0 {
        (mon_right - (cw * scale).round() as i32 - 14).max(mon_left + 12)
    } else {
        (anchor_cx - (cw * scale * 0.5).round() as i32)
            .clamp(mon_left + 12, (mon_right - (cw * scale).round() as i32 - 12).max(mon_left + 12))
    };

    // Tight, intentional 8px architectural gap directly above the floating bar!
    let gap_px = (8.0 * scale).round() as i32;
    let content_y = (anchor_top - (ch * scale).round() as i32 - gap_px).max(14);

    let win_x = content_x - pad_px;
    let win_y = content_y - pad_px;

    let lt = unsafe { GetLocalTime() };
    let pinned_snapshot = PINNED_CLIPS.with(|p| p.borrow().clone());

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let cls = w!("GlazeV3GpuGlassPopover");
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
            confirm_end_pid: None,
            cal_year: lt.wYear as i32,
            cal_month: lt.wMonth as u32,
            cal_selected_day: lt.wDay as u32,
            clip_filter: 0,
            clip_selected: 0,
            clip_pinned: pinned_snapshot,
            anchor_cx,
            anchor_top,
            mon_left,
            mon_right,
            scale,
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
        let _ = ShowWindow(hwnd, if auto_close { SW_SHOW } else { SW_SHOWNOACTIVATE });
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            win_x,
            win_y,
            total_w,
            total_h,
            if auto_close { SWP_SHOWWINDOW } else { SWP_NOACTIVATE | SWP_SHOWWINDOW },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_btn(
    hits: &mut Vec<HitBtn>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    icon: Option<char>,
    label: String,
    sub: String,
    active: bool,
    radius: f32,
    action: PopAction,
) {
    hits.push(HitBtn {
        x,
        y,
        w,
        h,
        icon,
        bitmap: None,
        label,
        sub,
        active,
        borderless: false,
        radius,
        action,
    });
}

fn filtered_clips(st: &PopState) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for p in &st.clip_pinned {
        if clip_matches_filter(p, st.clip_filter) {
            out.push((p.clone(), true));
        }
    }
    for item in &st.data.clipboard_items {
        if !st.clip_pinned.contains(item) && clip_matches_filter(item, st.clip_filter) {
            out.push((item.clone(), false));
        }
    }
    out
}

fn clip_matches_filter(txt: &str, filter: usize) -> bool {
    let t = txt.trim();
    match filter {
        1 => t.starts_with("http://") || t.starts_with("https://"),
        2 => !t.starts_with("http://") && !t.starts_with("https://") && parse_hex_rgb(t).is_none(),
        3 => parse_hex_rgb(t).is_some(),
        _ => true,
    }
}

fn rebuild_hits(st: &mut PopState) {
    st.hits.clear();
    st.sliders.clear();
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    match st.kind {
        PopoverKind::Memory | PopoverKind::Processor => {
            // Full un-truncated "Task Manager" button!
            push_btn(
                &mut st.hits,
                w - 156.0,
                h - 44.0,
                138.0,
                30.0,
                Some(IC_TASKMGR),
                "Task Manager".into(),
                String::new(),
                false,
                9.0,
                PopAction::LaunchApp("taskmgr.exe".into()),
            );
        }
        PopoverKind::AiLimits => {
            push_btn(&mut st.hits, w - 46.0, 14.0, 28.0, 28.0, Some(IC_GEAR), String::new(), String::new(), false, 8.0, PopAction::OpenStudio);
        }
        PopoverKind::HomePanel => {
            push_btn(&mut st.hits, w - 46.0, 14.0, 28.0, 28.0, Some(IC_GEAR), String::new(), String::new(), false, 8.0, PopAction::OpenStudio);
            push_btn(&mut st.hits, 28.0, 126.0, 38.0, 30.0, Some(IC_PREV), String::new(), String::new(), false, 9.0, PopAction::MediaPrev);
            let playing = st.data.media.as_ref().is_some_and(|m| m.is_playing);
            push_btn(&mut st.hits, 72.0, 126.0, 44.0, 30.0, Some(if playing { IC_PAUSE } else { IC_PLAY }), String::new(), String::new(), true, 9.0, PopAction::MediaPlayPause);
            push_btn(&mut st.hits, 122.0, 126.0, 38.0, 30.0, Some(IC_NEXT), String::new(), String::new(), false, 9.0, PopAction::MediaNext);

            // Real working Timer / Pomodoro row: shows Pause/+5m/Stop when active, or 5m/15m/Focus 25 presets when idle!
            match &st.data.timer {
                TimerState::Idle => {
                    push_btn(&mut st.hits, 18.0, 174.0, 96.0, 32.0, Some(IC_TIMER), "5 min".into(), String::new(), false, 10.0, PopAction::StartTimer(5, "Timer".into()));
                    push_btn(&mut st.hits, 122.0, 174.0, 102.0, 32.0, Some(IC_TIMER), "15 min".into(), String::new(), false, 10.0, PopAction::StartTimer(15, "Timer".into()));
                    let fm = st.data.cfg.home_panel.focus_minutes;
                    push_btn(&mut st.hits, 232.0, 174.0, w - 250.0, 32.0, Some(IC_SPARKLE), format!("Focus {fm}"), String::new(), true, 10.0, PopAction::StartTimer(fm, "Focus".into()));
                }
                TimerState::Running { .. } | TimerState::Paused { .. } => {
                    let is_paused = matches!(st.data.timer, TimerState::Paused { .. });
                    push_btn(&mut st.hits, 18.0, 174.0, 126.0, 32.0, Some(if is_paused { IC_PLAY } else { IC_PAUSE }), if is_paused { "Resume" } else { "Pause" }.into(), String::new(), true, 10.0, PopAction::PauseResumeTimer);
                    push_btn(&mut st.hits, 152.0, 174.0, 96.0, 32.0, Some(IC_TIMER), "+5 min".into(), String::new(), false, 10.0, PopAction::AddTimerMins(5));
                    push_btn(&mut st.hits, 256.0, 174.0, w - 274.0, 32.0, Some(IC_STOP), "Stop".into(), String::new(), false, 10.0, PopAction::StopTimer);
                }
                TimerState::Done { .. } => {
                    push_btn(&mut st.hits, 18.0, 174.0, w - 136.0, 32.0, Some(IC_SPARKLE), "Restart Focus".into(), String::new(), true, 10.0, PopAction::StartTimer(st.data.cfg.home_panel.focus_minutes, "Focus".into()));
                    push_btn(&mut st.hits, w - 110.0, 174.0, 92.0, 32.0, Some(IC_STOP), "Dismiss".into(), String::new(), false, 10.0, PopAction::StopTimer);
                }
            }

            let tw = (w - 48.0) / 3.0;
            for (i, lbl) in ["Stash", "To do", "Clipboard"].iter().enumerate() {
                push_btn(&mut st.hits, 18.0 + i as f32 * (tw + 6.0), 218.0, tw, 28.0, None, (*lbl).into(), String::new(), st.home_tab == i, 9.0, PopAction::SetHomeTab(i));
            }

            if st.home_tab == 0 {
                for (i, sc) in st.data.screenshots.iter().take(4).enumerate() {
                    let short: String = sc.name.chars().take(28).collect();
                    push_btn(&mut st.hits, 18.0, 256.0 + i as f32 * 36.0, w - 36.0, 30.0, Some(IC_CAM), short, "Copy path".into(), false, 9.0, PopAction::CopyText(sc.path.to_string_lossy().to_string()));
                }
            } else if st.home_tab == 2 {
                for (i, item) in st.data.clipboard_items.iter().take(4).enumerate() {
                    let preview: String = item.replace('\n', " ").chars().take(34).collect();
                    push_btn(&mut st.hits, 18.0, 256.0 + i as f32 * 36.0, w - 36.0, 30.0, Some(IC_CLIP), preview, "Copy".into(), false, 9.0, PopAction::CopyText(item.clone()));
                }
            }
        }
        PopoverKind::StartSearch => {
            let search_lbl = if st.search_query.is_empty() {
                "Type to search apps, math, units or web (g / yt / gh / wiki)...".into()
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
                12.0,
                PopAction::OpenPalette,
            );

            // Live-filtered 6x4 = 24 borderless floating app tiles (Smooth-grade clean!)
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
                    borderless: true,
                    radius: 12.0,
                    action: PopAction::LaunchApp(app.path.clone()),
                });
            }

            // Quiet Start footer: Studio, Lock, and Power (opens dedicated Power Menu modal!)
            push_btn(&mut st.hits, w - 160.0, h - 46.0, 38.0, 32.0, Some(IC_GEAR), String::new(), String::new(), false, 10.0, PopAction::OpenStudio);
            push_btn(&mut st.hits, w - 114.0, h - 46.0, 38.0, 32.0, Some(IC_LOCK), String::new(), String::new(), false, 10.0, PopAction::Power(PowerOp::Lock));
            push_btn(&mut st.hits, w - 68.0, h - 46.0, 48.0, 32.0, Some(IC_POWER), String::new(), String::new(), true, 10.0, PopAction::OpenPowerMenu);
        }
        PopoverKind::PowerMenu => {
            // Dedicated Power Menu modal (keeps destructive power actions isolated & safe!)
            let items: &[(char, &str, &str, PowerOp)] = &[
                (IC_LOCK, "Lock Screen", "Win+L", PowerOp::Lock),
                (IC_MOON, "Sleep", "Low power", PowerOp::Sleep),
                (IC_SIGNOUT, "Sign Out", "End session", PowerOp::SignOut),
                (IC_RESTART, if st.confirm_power == Some(PowerOp::Restart) { "Confirm Restart?" } else { "Restart" }, "2-click", PowerOp::Restart),
                (IC_POWER, if st.confirm_power == Some(PowerOp::Shutdown) { "Confirm Shut Down?" } else { "Shut Down" }, "2-click", PowerOp::Shutdown),
            ];
            for (i, &(ic, lbl, sub, op)) in items.iter().enumerate() {
                let active = st.confirm_power == Some(op);
                push_btn(
                    &mut st.hits,
                    16.0,
                    48.0 + i as f32 * 46.0,
                    w - 32.0,
                    38.0,
                    Some(ic),
                    lbl.into(),
                    sub.into(),
                    active,
                    10.0,
                    PopAction::Power(op),
                );
            }
            push_btn(&mut st.hits, w - 42.0, 12.0, 26.0, 26.0, Some(IC_CLOSE), String::new(), String::new(), false, 8.0, PopAction::Close);
        }
        PopoverKind::QuickSettings => {
            let cw = (w - 44.0) / 2.0;
            push_btn(&mut st.hits, 18.0, 18.0, cw, 54.0, Some(IC_WIFI), "Network".into(), "Wi-Fi / Ethernet".into(), true, 13.0, PopAction::OpenUri("ms-settings:network".into()));
            push_btn(&mut st.hits, 26.0 + cw, 18.0, cw, 54.0, Some(IC_BT), "Bluetooth".into(), "Devices".into(), false, 13.0, PopAction::OpenUri("ms-settings:bluetooth".into()));
            push_btn(&mut st.hits, 18.0, 80.0, cw, 54.0, Some(if st.data.audio.muted { IC_MUTE } else { IC_VOL }), if st.data.audio.muted { "Muted" } else { "Sound" }.into(), format!("Output {}%", st.data.audio.volume_percent), !st.data.audio.muted, 13.0, PopAction::ToggleMute);
            push_btn(&mut st.hits, 26.0 + cw, 80.0, cw, 54.0, Some(IC_POWER), "Power".into(), st.data.cfg.active_profile.clone(), false, 13.0, PopAction::OpenPowerMenu);

            let mut sy = 144.0;
            for (idx, d) in st.data.displays.iter().take(2).enumerate() {
                let lbl = if d.supported { d.label.clone() } else { format!("{} (DDC)", d.label) };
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
                || matches!(st.data.cfg.glass.palette_preset, ColorPalettePreset::CrystalWhite | ColorPalettePreset::NordicIce);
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
        PopoverKind::Calendar => {
            // Month navigation arrows & Today button
            push_btn(&mut st.hits, w - 122.0, 102.0, 30.0, 26.0, Some(IC_SNAP_L), String::new(), String::new(), false, 8.0, PopAction::CalShiftMonth(-1));
            push_btn(&mut st.hits, w - 88.0, 102.0, 44.0, 26.0, None, "Now".into(), String::new(), false, 8.0, PopAction::CalToday);
            push_btn(&mut st.hits, w - 40.0, 102.0, 26.0, 26.0, Some(IC_SNAP_R), String::new(), String::new(), false, 8.0, PopAction::CalShiftMonth(1));

            // Clickable day grid cells
            let (first_wd, dim) = month_layout(st.cal_year, st.cal_month);
            let cell_w = (w - 36.0) / 7.0;
            let cell_h = 30.0;
            let lt = unsafe { GetLocalTime() };
            let is_cur_month = st.cal_year == lt.wYear as i32 && st.cal_month == lt.wMonth as u32;
            for day in 1..=dim {
                let idx = first_wd + (day - 1) as usize;
                let col = idx % 7;
                let row = idx / 7;
                let is_today = is_cur_month && day == lt.wDay as u32;
                let is_sel = day == st.cal_selected_day;
                st.hits.push(HitBtn {
                    x: 18.0 + col as f32 * cell_w + 2.0,
                    y: 162.0 + row as f32 * cell_h,
                    w: cell_w - 4.0,
                    h: cell_h - 3.0,
                    icon: None,
                    bitmap: None,
                    label: day.to_string(),
                    sub: String::new(),
                    active: is_today || is_sel,
                    borderless: !(is_today || is_sel),
                    radius: 8.0,
                    action: PopAction::CalSelectDay(day),
                });
            }

            push_btn(&mut st.hits, 18.0, h - 42.0, 140.0, 28.0, Some(IC_TIMER), "Start Focus 25".into(), String::new(), true, 8.0, PopAction::StartTimer(25, "Focus".into()));
            push_btn(&mut st.hits, w - 150.0, h - 42.0, 132.0, 28.0, Some(IC_GEAR), "Date Settings".into(), String::new(), false, 8.0, PopAction::OpenUri("ms-settings:dateandtime".into()));
        }
        PopoverKind::ActionCenter => {
            // Header buttons: DND toggle + Clear All
            push_btn(&mut st.hits, w - 166.0, 14.0, 68.0, 26.0, Some(IC_MOON), if st.data.cfg.dnd { "DND" } else { "Quiet" }.into(), String::new(), st.data.cfg.dnd, 8.0, PopAction::ToggleDnd);
            push_btn(&mut st.hits, w - 92.0, 14.0, 74.0, 26.0, None, "Clear all".into(), String::new(), false, 8.0, PopAction::ClearNotifs);

            // Notification dismiss buttons
            for (i, n) in st.data.notifications.iter().take(4).enumerate() {
                let ny = 56.0 + i as f32 * 64.0;
                push_btn(&mut st.hits, w - 48.0, ny + 8.0, 24.0, 24.0, Some(IC_CLOSE), String::new(), String::new(), false, 7.0, PopAction::DismissNotif(n.id));
            }

            // Windows 10 Action Center 4x2 Quick Action grid at the bottom (rewrites Screenshot 2648!)
            let qtiles: &[(char, &str, bool, PopAction)] = &[
                (IC_LOC, "Location", false, PopAction::OpenUri("ms-settings:privacy-location".into())),
                (IC_SUN, "Night light", false, PopAction::OpenUri("ms-settings:nightlight".into())),
                (IC_WIFI, "Network", true, PopAction::OpenUri("ms-settings:network".into())),
                (IC_AIRPLANE, "Airplane", false, PopAction::OpenUri("ms-settings:network-airplanemode".into())),
                (IC_GEAR, "All settings", false, PopAction::OpenUri("ms-settings:".into())),
                (IC_DISPLAY, "Project", false, PopAction::OpenUri("ms-settings:display".into())),
                (IC_VPN, "VPN", false, PopAction::OpenUri("ms-settings:network-vpn".into())),
                (IC_CAM, "Screen snip", false, PopAction::TriggerScreenshot),
            ];
            let tw = (w - 54.0) / 4.0;
            let qy = h - 170.0;
            for (i, (ic, lbl, act_st, act)) in qtiles.iter().enumerate() {
                let col = i % 4;
                let row = i / 4;
                push_btn(&mut st.hits, 18.0 + col as f32 * (tw + 6.0), qy + row as f32 * 58.0, tw, 50.0, Some(*ic), (*lbl).into(), String::new(), *act_st, 11.0, act.clone());
            }

            push_btn(&mut st.hits, 18.0, h - 44.0, 152.0, 28.0, Some(IC_BELL), "Manage alerts".into(), String::new(), false, 8.0, PopAction::OpenUri("ms-settings:notifications".into()));
            push_btn(&mut st.hits, w - 118.0, h - 44.0, 100.0, 28.0, Some(IC_GEAR), "Studio".into(), String::new(), true, 8.0, PopAction::OpenStudio);
        }
        PopoverKind::TrayManager => {
            // Active Background Processes & Tray Apps (rewrites Screenshot 2650!)
            for (i, app) in st.data.background_apps.iter().take(7).enumerate() {
                let ry = 54.0 + i as f32 * 48.0;
                push_btn(&mut st.hits, w - 134.0, ry + 8.0, 32.0, 28.0, Some(IC_FOLDER), String::new(), String::new(), false, 8.0, PopAction::OpenProcFolder(app.exe_path.clone()));
                let confirming = st.confirm_end_pid == Some(app.pid);
                push_btn(
                    &mut st.hits,
                    w - 96.0,
                    ry + 8.0,
                    78.0,
                    28.0,
                    None,
                    if confirming { "Confirm" } else { "End task" }.into(),
                    String::new(),
                    confirming,
                    8.0,
                    PopAction::EndProc(app.pid),
                );
            }
            push_btn(&mut st.hits, 18.0, h - 44.0, 144.0, 30.0, Some(IC_TASKMGR), "Task Manager".into(), String::new(), true, 9.0, PopAction::LaunchApp("taskmgr.exe".into()));
            push_btn(&mut st.hits, 170.0, h - 44.0, 134.0, 30.0, Some(IC_GEAR), "Startup Apps".into(), String::new(), false, 9.0, PopAction::OpenUri("ms-settings:startupapps".into()));
            push_btn(&mut st.hits, w - 48.0, h - 44.0, 30.0, 30.0, Some(IC_CLOSE), String::new(), String::new(), false, 9.0, PopAction::Close);
        }
        PopoverKind::Clipboard => {
            // Smooth-inspired Two-Pane Clipboard History (Win+Alt+V)
            let filters = ["All", "Links", "Text", "Colors"];
            for (i, lbl) in filters.iter().enumerate() {
                push_btn(&mut st.hits, 18.0 + i as f32 * 66.0, 16.0, 60.0, 28.0, None, (*lbl).into(), String::new(), st.clip_filter == i, 8.0, PopAction::ClipSetFilter(i));
            }
            push_btn(&mut st.hits, w - 46.0, 16.0, 28.0, 28.0, Some(IC_CLOSE), String::new(), String::new(), false, 8.0, PopAction::Close);

            let items = filtered_clips(st);
            if st.clip_selected >= items.len() && !items.is_empty() {
                st.clip_selected = items.len() - 1;
            }
            for (i, (txt, pinned)) in items.iter().take(7).enumerate() {
                let preview: String = txt.replace('\n', " ").chars().take(34).collect();
                push_btn(
                    &mut st.hits,
                    18.0,
                    56.0 + i as f32 * 44.0,
                    310.0,
                    38.0,
                    Some(if *pinned { IC_PIN } else { IC_CLIP }),
                    preview,
                    if *pinned { "Pinned".into() } else { String::new() },
                    st.clip_selected == i,
                    10.0,
                    PopAction::ClipSelect(i),
                );
            }

            if let Some((sel_txt, is_pinned)) = items.get(st.clip_selected).cloned() {
                let rx = 344.0;
                push_btn(&mut st.hits, rx, h - 84.0, 92.0, 32.0, Some(IC_COPY), "Copy".into(), String::new(), true, 9.0, PopAction::CopyText(sel_txt.clone()));
                push_btn(&mut st.hits, rx + 98.0, h - 84.0, 78.0, 32.0, Some(IC_PIN), if is_pinned { "Unpin" } else { "Pin" }.into(), String::new(), is_pinned, 9.0, PopAction::ClipTogglePin(sel_txt.clone()));
                push_btn(&mut st.hits, rx + 182.0, h - 84.0, 84.0, 32.0, Some(IC_LINK), "Clean".into(), String::new(), false, 9.0, PopAction::SmartClip(SmartPasteMode::StripUrlTrackers));
                push_btn(&mut st.hits, w - 52.0, h - 84.0, 34.0, 32.0, Some(IC_TRASH), String::new(), String::new(), false, 9.0, PopAction::ClipDelete(sel_txt));
            }
        }
    }
}

fn paint_popover(st: &PopState) {
    let pal = st.palette;
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, w, h, 18.0, pal, &st.data.cfg);

        match st.kind {
            PopoverKind::Memory => paint_memory(p, st, pal, w),
            PopoverKind::Processor => paint_processor(p, st, pal, w),
            PopoverKind::AiLimits => paint_ai_limits(p, st, pal, w),
            PopoverKind::HomePanel => paint_home(p, st, pal, w, h),
            PopoverKind::StartSearch => paint_start(p, st, pal, w, h),
            PopoverKind::PowerMenu => paint_power_menu(p, pal, w),
            PopoverKind::QuickSettings => paint_quick_sliders(p, st, pal),
            PopoverKind::Calendar => paint_calendar(p, st, pal, w, h),
            PopoverKind::ActionCenter => paint_action_center(p, st, pal, w),
            PopoverKind::TrayManager => paint_tray_manager(p, st, pal, w),
            PopoverKind::Clipboard => paint_clipboard(p, st, pal, w, h),
        }

        for (i, b) in st.hits.iter().enumerate() {
            let hov = st.hovered == Some(i);
            let r = rect(b.x, b.y, b.w, b.h);
            let show_fill = !b.borderless || hov || b.active;
            if show_fill {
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
            }

            // Floating Start App Icon Tile (6x4 grid — borderless at rest, crisp hover highlight!)
            if b.h >= 76.0 {
                let icon_rc = rect(b.x + (b.w - 32.0) * 0.5, b.y + 8.0, 32.0, 32.0);
                if let Some(ref bmp) = b.bitmap {
                    p.image_fit(bmp, icon_rc, 1.0);
                } else if let Some(ic) = b.icon {
                    p.icon(ic, icon_rc, 22.0, pal.accent);
                }
                let font_sz = if b.label.len() > 22 { 9.5 } else { 10.6 };
                p.text(
                    &b.label,
                    rect(b.x + 4.0, b.y + 43.0, b.w - 8.0, b.h - 46.0),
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
            p.fill(rect(18.0, h - 30.0, w - 36.0, 22.0), 7.0, pal.accent.alpha(0.28));
            p.text(msg, rect(22.0, h - 29.0, w - 44.0, 20.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
        }
    });
}

fn paint_power_menu(p: &mut Painter, pal: Palette, w: f32) {
    p.text("Power Options", rect(18.0, 14.0, w - 60.0, 24.0), TextStyle { size: 14.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
}

fn paint_quick_sliders(p: &mut Painter, st: &PopState, pal: Palette) {
    for sl in &st.sliders {
        let card = rect(sl.x, sl.y, sl.w, sl.h);
        p.fill(card, 12.0, pal.card);
        p.stroke(card, 12.0, 1.0, pal.line);

        p.icon(sl.icon, rect(sl.x + 9.0, sl.y + 4.0, 18.0, 18.0), 12.5, pal.accent);
        p.text(&sl.label, rect(sl.x + 31.0, sl.y + 3.0, sl.w - 82.0, 20.0), TextStyle { size: 11.2, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        p.text(&format!("{}%", sl.pct), rect(sl.x + sl.w - 50.0, sl.y + 3.0, 38.0, 20.0), TextStyle { size: 11.2, weight: 700, align: Align::Right, color: pal.text, wrap: false });

        let tx = sl.x + 12.0;
        let tw = sl.w - 24.0;
        let ty = sl.y + 28.0;
        p.fill(rect(tx, ty, tw, 7.0), 3.5, pal.track);
        let fill_w = (tw * (sl.pct as f32 / 100.0)).max(8.0);
        p.fill_gradient(rect(tx, ty, fill_w, 7.0), 3.5, &[(0.0, pal.accent.alpha(0.75)), (1.0, pal.accent)], true);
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
        "" | "HP" | "User" | "Admin" | "Administrator" => greet.to_string(),
        name => format!("{greet}, {name}"),
    };
    p.text(&heading, rect(18.0, 14.0, w - 130.0, 26.0), TextStyle { size: 16.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{:02}:{:02}", lt.wHour, lt.wMinute), rect(w - 118.0, 14.0, 68.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Right, color: pal.text, wrap: false });

    // Show live timer readout in sub-header when a timer/Pomodoro is active!
    let sub_line = match &st.data.timer {
        TimerState::Running { end, label, .. } => {
            let rem = end.saturating_duration_since(Instant::now()).as_secs();
            format!("{label} running • {:02}:{:02} left", rem / 60, rem % 60)
        }
        TimerState::Paused { remaining_secs, label, .. } => {
            format!("{label} paused • {:02}:{:02} remaining", remaining_secs / 60, remaining_secs % 60)
        }
        TimerState::Done { label, .. } => format!("{label} complete!"),
        TimerState::Idle => format!(
            "Boot {} ms • Active {} • C: {:.1} GB free",
            st.data.startup_ms,
            format_uptime(st.data.uptime_secs),
            st.data.disk.free_gb
        ),
    };
    p.text(&sub_line, rect(18.0, 42.0, w - 36.0, 18.0), TextStyle { size: 11.0, weight: 600, align: Align::Left, color: pal.dim, wrap: false });

    let mcard = rect(18.0, 70.0, w - 36.0, 94.0);
    p.fill(mcard, 13.0, pal.card);
    p.stroke(mcard, 13.0, 1.0, pal.line);
    let (mt, ma) = match &st.data.media {
        Some(m) => (m.title.as_str(), if m.artist.is_empty() { "Now Playing" } else { m.artist.as_str() }),
        None => ("Media Player", "Press Play to control active audio"),
    };
    p.text(mt, rect(28.0, 78.0, w - 56.0, 22.0), TextStyle { size: 13.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(ma, rect(28.0, 99.0, w - 56.0, 18.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    if st.home_tab == 1 {
        for (i, td) in st.data.cfg.todos.iter().take(4).enumerate() {
            let r = rect(18.0, 256.0 + i as f32 * 36.0, w - 36.0, 30.0);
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
        format!("Installed Apps ({})", st.data.installed_apps.len())
    } else {
        format!("Matching Apps ({match_count}) — Enter to launch")
    };
    p.text(&heading, rect(20.0, 66.0, 360.0, 20.0), TextStyle { size: 11.5, weight: 700, align: Align::Left, color: pal.dim, wrap: false });
    p.text("Win key • Type anywhere to search", rect(w - 260.0, 66.0, 240.0, 20.0), TextStyle { size: 11.0, weight: 500, align: Align::Right, color: pal.faint, wrap: false });

    p.fill(rect(20.0, h - 56.0, w - 40.0, 1.0), 0.5, pal.line);
    p.circle(34.0, h - 30.0, 13.0, pal.accent.alpha(0.26));
    p.icon(IC_USER, rect(21.0, h - 43.0, 26.0, 26.0), 13.0, pal.accent);
    let user_lbl = match st.data.cfg.user_name.as_str() {
        "" | "HP" | "User" | "Admin" | "Administrator" => "Glaze Start",
        name => name,
    };
    p.text(user_lbl, rect(54.0, h - 43.0, 200.0, 26.0), TextStyle { size: 12.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
}

fn paint_calendar(p: &mut Painter, st: &PopState, pal: Palette, w: f32, _h: f32) {
    let lt = unsafe { GetLocalTime() };
    let dow = match lt.wDayOfWeek {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    };
    let month_full = month_name(lt.wMonth as u32);
    // Live big ticking clock with seconds (rewrites Screenshot 2649!)
    p.text(
        &format!("{:02}:{:02}:{:02}", lt.wHour, lt.wMinute, lt.wSecond),
        rect(18.0, 14.0, w - 36.0, 42.0),
        TextStyle { size: 32.0, weight: 700, align: Align::Left, color: pal.text, wrap: false },
    );
    p.text(
        &format!("{dow}, {month_full} {}, {}", lt.wDay, lt.wYear),
        rect(18.0, 58.0, w - 36.0, 20.0),
        TextStyle { size: 12.5, weight: 500, align: Align::Left, color: pal.accent, wrap: false },
    );
    p.fill(rect(18.0, 88.0, w - 36.0, 1.0), 0.5, pal.line);

    // Month heading
    p.text(
        &format!("{} {}", month_name(st.cal_month), st.cal_year),
        rect(18.0, 102.0, 200.0, 26.0),
        TextStyle { size: 13.5, weight: 700, align: Align::Left, color: pal.text, wrap: false },
    );

    // Weekday headers (Mo .. Su)
    let cell_w = (w - 36.0) / 7.0;
    for (i, d) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
        p.text(
            d,
            rect(18.0 + i as f32 * cell_w, 136.0, cell_w, 20.0),
            TextStyle { size: 11.0, weight: 600, align: Align::Center, color: pal.dim, wrap: false },
        );
    }

    // Agenda card below calendar (restores the Win10 agenda feature Win11 deleted!)
    let ay = 352.0;
    p.fill(rect(18.0, ay, w - 36.0, 86.0), 12.0, pal.card);
    p.stroke(rect(18.0, ay, w - 36.0, 86.0), 12.0, 1.0, pal.line);
    p.text(
        &format!("Agenda • {} {}", month_name(st.cal_month), st.cal_selected_day),
        rect(28.0, ay + 8.0, w - 56.0, 20.0),
        TextStyle { size: 11.5, weight: 700, align: Align::Left, color: pal.dim, wrap: false },
    );
    for (i, td) in st.data.cfg.todos.iter().take(2).enumerate() {
        let ty = ay + 32.0 + i as f32 * 24.0;
        p.circle(36.0, ty + 9.0, 3.0, pal.accent);
        p.text(td, rect(46.0, ty, w - 72.0, 20.0), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: pal.text, wrap: false });
    }
}

fn paint_action_center(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Notifications", rect(18.0, 14.0, 160.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

    if st.data.notifications.is_empty() {
        p.fill(rect(18.0, 56.0, w - 36.0, 276.0), 14.0, pal.card);
        p.icon(IC_BELL, rect(18.0, 148.0, w - 36.0, 32.0), 24.0, pal.dim);
        p.text("No new notifications", rect(18.0, 186.0, w - 36.0, 22.0), TextStyle { size: 13.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
        p.text(
            if st.data.cfg.dnd { "Focus Assist is on — alerts silenced" } else { "Timers, screenshots & shell alerts appear here" },
            rect(28.0, 210.0, w - 56.0, 20.0),
            TextStyle { size: 11.0, weight: 400, align: Align::Center, color: pal.dim, wrap: false },
        );
    } else {
        for (i, n) in st.data.notifications.iter().take(4).enumerate() {
            let ny = 56.0 + i as f32 * 64.0;
            let nr = rect(18.0, ny, w - 36.0, 56.0);
            p.fill(nr, 12.0, pal.card);
            p.stroke(nr, 12.0, 1.0, pal.line);
            p.text(&format!("{} • {}", n.app, n.time_label), rect(28.0, ny + 6.0, w - 92.0, 16.0), TextStyle { size: 10.5, weight: 600, align: Align::Left, color: pal.accent, wrap: false });
            p.text(&n.title, rect(28.0, ny + 21.0, w - 92.0, 16.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
            p.text(&n.body, rect(28.0, ny + 36.0, w - 64.0, 16.0), TextStyle { size: 10.5, weight: 400, align: Align::Left, color: pal.dim, wrap: false });
        }
    }

    p.text("Quick Actions", rect(18.0, 352.0, 160.0, 20.0), TextStyle { size: 11.5, weight: 700, align: Align::Left, color: pal.dim, wrap: false });
}

fn paint_tray_manager(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Background Processes & Tray", rect(18.0, 14.0, w - 120.0, 26.0), TextStyle { size: 14.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{} active", st.data.background_apps.len()), rect(w - 110.0, 16.0, 92.0, 22.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false });

    for (i, app) in st.data.background_apps.iter().take(7).enumerate() {
        let ry = 54.0 + i as f32 * 48.0;
        let rr = rect(18.0, ry, w - 36.0, 42.0);
        p.fill(rr, 10.0, pal.card);
        p.stroke(rr, 10.0, 1.0, pal.line);

        let icon_rc = rect(26.0, ry + 8.0, 26.0, 26.0);
        if let Some(ref bmp) = app.icon {
            p.image_fit(bmp, icon_rc, 1.0);
        } else {
            p.icon(IC_APP_FALLBACK, icon_rc, 16.0, pal.accent);
        }
        let title = if app.instance_count > 1 {
            format!("{} (×{})", app.name, app.instance_count)
        } else {
            app.name.clone()
        };
        p.text(&title, rect(60.0, ry + 5.0, w - 210.0, 18.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        let mem_s = if app.mem_mb >= 1024.0 {
            format!("{:.1} GB RAM • PID {}", app.mem_mb / 1024.0, app.pid)
        } else {
            format!("{:.0} MB RAM • PID {}", app.mem_mb, app.pid)
        };
        p.text(&mem_s, rect(60.0, ry + 22.0, w - 210.0, 16.0), TextStyle { size: 10.5, weight: 400, align: Align::Left, color: pal.dim, wrap: false });
    }
}

fn paint_clipboard(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let items = filtered_clips(st);
    let rx = 344.0;
    let rw = w - rx - 18.0;
    let preview_box = rect(rx, 56.0, rw, h - 152.0);
    p.fill(preview_box, 14.0, pal.card);
    p.stroke(preview_box, 14.0, 1.0, pal.line);

    if let Some((txt, _)) = items.get(st.clip_selected) {
        if let Some((r, g, b)) = parse_hex_rgb(txt.trim()) {
            p.fill(rect(rx + 18.0, 74.0, rw - 36.0, 96.0), 12.0, Color { r, g, b, a: 1.0 });
            p.text(txt.trim(), rect(rx + 18.0, 182.0, rw - 36.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Center, color: pal.text, wrap: false });
        } else {
            let shown: String = txt.chars().take(420).collect();
            p.text(&shown, rect(rx + 14.0, 68.0, rw - 28.0, preview_box.h - 24.0), TextStyle { size: 12.0, weight: 400, align: Align::Left, color: pal.text, wrap: true });
        }
    } else {
        p.text("Nothing copied yet", rect(rx + 14.0, 130.0, rw - 28.0, 26.0), TextStyle { size: 13.0, weight: 600, align: Align::Center, color: pal.dim, wrap: false });
    }

    p.text(
        &format!("Enter Copy • Esc Close • {} items", items.len()),
        rect(18.0, h - 32.0, w - 36.0, 20.0),
        TextStyle { size: 10.8, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
    );
}

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) { 29 } else { 28 }
        }
        _ => 30,
    }
}

/// Returns `(monday_based_weekday_of_day_1, days_in_month)`.
fn month_layout(year: i32, month: u32) -> (usize, u32) {
    // Sakamoto's algorithm: 0=Sun..6=Sat -> convert to 0=Mon..6=Sun
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let sun0 = ((y + y / 4 - y / 100 + y / 400 + t[(month.clamp(1, 12) - 1) as usize] + 1) % 7 + 7) % 7;
    let mon0 = if sun0 == 0 { 6 } else { (sun0 - 1) as usize };
    (mon0, days_in_month(year, month))
}

fn apply_slider_drag(st: &mut PopState, sl: DragSlider, x: f32) {
    match sl {
        DragSlider::Volume(sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(0.0, 100.0) as u32;
            let _ = execute_action(st, PopAction::SetVolume(pct));
        }
        DragSlider::Brightness(idx, hmon, sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(5.0, 100.0) as u32;
            if let Some(d) = st.data.displays.get_mut(idx) {
                d.brightness_pct = pct;
            }
            let _ = execute_action(st, PopAction::SetBrightness(hmon, pct));
        }
    }
}

enum PopPost {
    Stay,
    CloseOnly,
    CloseAndStudio,
    CloseAndPalette,
    CloseAndPowerMenu(i32, i32, i32, i32, f32, Palette, PopoverData),
    CloseAndSnap(SnapZone, i32, i32),
}

fn execute_action(st: &mut PopState, act: PopAction) -> PopPost {
    match act {
        PopAction::Close => return PopPost::CloseOnly,
        PopAction::OpenStudio => return PopPost::CloseAndStudio,
        PopAction::OpenPalette => return PopPost::CloseAndPalette,
        PopAction::OpenPowerMenu => {
            return PopPost::CloseAndPowerMenu(
                st.anchor_cx,
                st.anchor_top,
                st.mon_left,
                st.mon_right,
                st.scale,
                st.palette,
                st.data.clone(),
            );
        }
        PopAction::MediaPrev => audio::media_prev(),
        PopAction::MediaPlayPause => audio::media_play_pause(),
        PopAction::MediaNext => audio::media_next(),
        PopAction::StartTimer(mins, lbl) => {
            bar::trigger_timer_from_palette(mins, lbl);
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
        }
        PopAction::PauseResumeTimer => {
            bar::pause_or_resume_timer();
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
        }
        PopAction::AddTimerMins(mins) => {
            bar::add_timer_minutes(mins);
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
        }
        PopAction::StopTimer => {
            bar::stop_timer();
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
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
                || matches!(cfg.glass.palette_preset, ColorPalettePreset::CrystalWhite | ColorPalettePreset::NordicIce);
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
        PopAction::ToggleDnd => {
            let mut cfg = config_io::load_or_create_config();
            cfg.dnd = !cfg.dnd;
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
            PowerOp::SignOut => {
                let _ = std::process::Command::new("shutdown.exe").args(["/l"]).spawn();
                return PopPost::CloseOnly;
            }
            PowerOp::Restart => {
                if st.confirm_power == Some(PowerOp::Restart) {
                    let _ = std::process::Command::new("shutdown.exe").args(["/r", "/t", "0"]).spawn();
                    return PopPost::CloseOnly;
                } else {
                    st.confirm_power = Some(PowerOp::Restart);
                    st.toast = Some("Click again to confirm Restart".into());
                    rebuild_hits(st);
                }
            }
            PowerOp::Shutdown => {
                if st.confirm_power == Some(PowerOp::Shutdown) {
                    let _ = std::process::Command::new("shutdown.exe").args(["/s", "/t", "0"]).spawn();
                    return PopPost::CloseOnly;
                } else {
                    st.confirm_power = Some(PowerOp::Shutdown);
                    st.toast = Some("Click again to confirm Shut Down".into());
                    rebuild_hits(st);
                }
            }
        },
        PopAction::CalShiftMonth(delta) => {
            let m = st.cal_month as i32 + delta;
            if m < 1 {
                st.cal_month = 12;
                st.cal_year -= 1;
            } else if m > 12 {
                st.cal_month = 1;
                st.cal_year += 1;
            } else {
                st.cal_month = m as u32;
            }
            st.cal_selected_day = st.cal_selected_day.min(days_in_month(st.cal_year, st.cal_month));
            rebuild_hits(st);
        }
        PopAction::CalToday => {
            let lt = unsafe { GetLocalTime() };
            st.cal_year = lt.wYear as i32;
            st.cal_month = lt.wMonth as u32;
            st.cal_selected_day = lt.wDay as u32;
            rebuild_hits(st);
        }
        PopAction::CalSelectDay(d) => {
            st.cal_selected_day = d;
            rebuild_hits(st);
        }
        PopAction::DismissNotif(id) => {
            bar::dismiss_notification(id);
            st.data.notifications.retain(|n| n.id != id);
            rebuild_hits(st);
        }
        PopAction::ClearNotifs => {
            bar::clear_all_notifications();
            st.data.notifications.clear();
            rebuild_hits(st);
        }
        PopAction::OpenProcFolder(path) => {
            tray_procs::open_process_folder(&path);
            st.toast = Some("Opened executable folder".into());
        }
        PopAction::EndProc(pid) => {
            if st.confirm_end_pid == Some(pid) {
                let ok = tray_procs::end_process_pid(pid);
                st.confirm_end_pid = None;
                if ok {
                    st.data.background_apps.retain(|a| a.pid != pid);
                    st.toast = Some(format!("Ended process PID {pid}"));
                } else {
                    st.toast = Some("Access denied (elevated process)".into());
                }
                rebuild_hits(st);
            } else {
                st.confirm_end_pid = Some(pid);
                st.toast = Some("Click Confirm to end process".into());
                rebuild_hits(st);
            }
        }
        PopAction::ClipSetFilter(f) => {
            st.clip_filter = f;
            st.clip_selected = 0;
            rebuild_hits(st);
        }
        PopAction::ClipSelect(idx) => {
            st.clip_selected = idx;
            rebuild_hits(st);
        }
        PopAction::ClipTogglePin(txt) => {
            if let Some(pos) = st.clip_pinned.iter().position(|x| x == &txt) {
                st.clip_pinned.remove(pos);
            } else {
                st.clip_pinned.insert(0, txt);
            }
            PINNED_CLIPS.with(|p| *p.borrow_mut() = st.clip_pinned.clone());
            rebuild_hits(st);
        }
        PopAction::ClipDelete(txt) => {
            st.clip_pinned.retain(|x| x != &txt);
            st.data.clipboard_items.retain(|x| x != &txt);
            PINNED_CLIPS.with(|p| *p.borrow_mut() = st.clip_pinned.clone());
            rebuild_hits(st);
        }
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
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pop_proc_inner(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wparam, lparam))
}

unsafe fn pop_proc_inner(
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
                    c.borrow().as_ref().filter(|s| s.auto_close).map(|s| s.kind)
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
            } else if vk == VK_UP.0 || vk == VK_DOWN.0 {
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::Clipboard {
                            let len = filtered_clips(st).len().min(7);
                            if len > 0 {
                                if vk == VK_UP.0 {
                                    st.clip_selected = st.clip_selected.saturating_sub(1);
                                } else {
                                    st.clip_selected = (st.clip_selected + 1).min(len - 1);
                                }
                                rebuild_hits(st);
                                paint_popover(st);
                            }
                        }
                    }
                });
            } else if vk == VK_DELETE.0 {
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::Clipboard {
                            if let Some((txt, _)) = filtered_clips(st).get(st.clip_selected).cloned() {
                                let _ = execute_action(st, PopAction::ClipDelete(txt));
                                paint_popover(st);
                            }
                        }
                    }
                });
            } else if vk == VK_RETURN.0 {
                let mut launch: Option<String> = None;
                let mut fallback_query: Option<String> = None;
                let mut clip_copy: Option<String> = None;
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
                        } else if st.kind == PopoverKind::Clipboard {
                            if let Some((txt, _)) = filtered_clips(st).get(st.clip_selected) {
                                clip_copy = Some(txt.clone());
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
                } else if let Some(txt) = clip_copy {
                    let _ = clipboard::set_clipboard_text(&txt);
                    let _ = DestroyWindow(hwnd);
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
                PopPost::CloseAndPowerMenu(ax, ay, ml, mr, sc, pal, data) => {
                    let _ = DestroyWindow(hwnd);
                    if let Some((gfx, _, _)) = bar::shared_gfx_and_palette() {
                        open_popover_inner(&gfx, pal, PopoverKind::PowerMenu, ax, ay, ml, mr, sc, true, data);
                    }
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
