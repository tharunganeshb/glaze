//! Glaze v5.0 Decluttered Liquid Glassmorphism Popovers & Native Rust Windows 10 Flyouts.
//!
//! 14 GPU-composited modals (zero Win32 gray dialogs, single-rim Liquid Glass with subsurface
//! caustic orbs, strict `p.clip()` scrolling, non-overlapping layouts, and full OLE drag-and-drop):
//! - Disks / Storage, Memory, Processor, AI Limits, Home Panel, Screenshot Preview,
//!   Start Menu, Power Menu, Quick Settings, Calendar, Action Center, Tray Manager,
//!   Clipboard History, and Safe Dock App Context Menu.

use crate::bar::TimerState;
use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::{build_glaze_palette, paint_crystal_chrome_cfg};
use crate::{bar, clipboard_ui, config_io, palette_ui, studio};
use smooth_compose::{Align, Bitmap, Gfx, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use win10ui_core::config::{
    parse_hex_rgb, BackdropMode, BarEdge, ColorPalettePreset, Config, ThemeMode, TodoItem,
};
use win10ui_core::transform::{smart_paste, SmartPasteMode};
use win10ui_platform::{
    ai_limits::AiAccount,
    apps::InstalledApp,
    audio::{self, AppAudioSession},
    brightness::{self, DisplayBrightness},
    clipboard,
    disks::{DiskInfo, DriveEntry, ProcEntry},
    drag_drop, eyedropper, icons,
    media::MediaNowPlaying,
    notifications::ShellNotification,
    open_image_editor, open_shell_target, run_as_admin,
    screenshot_stash::RecentScreenshot,
    stats::SystemStats,
    taskbar,
    tray_procs::{self, BackgroundApp},
    windows as win_enum,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_BACK, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT,
    VK_SHIFT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, IsWindow,
    KillTimer, LoadCursorW, RegisterClassW, SetTimer, SetWindowPos, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_TIMER,
    WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_TOAST: usize = 201;
const TIMER_HOVER_CLOSE: usize = 202;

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
const IC_CHEV_L: char = '\u{E76B}';
const IC_CHEV_R: char = '\u{E76C}';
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
const IC_DISK: char = '\u{EDA2}';
const IC_ADD: char = '\u{E710}';
const IC_CHECK: char = '\u{E73E}';
const IC_EDIT: char = '\u{E70F}';
const IC_MIXER: char = '\u{E9E9}';
const IC_APPS_ALL: char = '\u{F0E2}';
const IC_ACCESS: char = '\u{E776}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverKind {
    Disks,
    Memory,
    Processor,
    AiLimits,
    HomePanel,
    ScreenshotPreview,
    StartSearch,
    PowerMenu,
    QuickSettings,
    Calendar,
    ActionCenter,
    TrayManager,
    Clipboard,
    AppContext,
}

#[derive(Clone, Copy, Debug)]
pub struct PopoverAnchor {
    pub cx: i32,
    pub bar_top: i32,
    pub bar_bottom: i32,
    pub mon_left: i32,
    pub mon_top: i32,
    pub mon_right: i32,
    pub mon_bottom: i32,
    pub scale: f32,
    pub edge: BarEdge,
}

#[derive(Clone, Debug)]
pub struct AppContextTarget {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub exe_path: String,
}

#[derive(Clone)]
pub struct PopoverData {
    pub cfg: Config,
    pub disk: DiskInfo,
    pub drives: Vec<DriveEntry>,
    pub stats: SystemStats,
    pub cpu_history: Vec<f32>,
    pub top_ram: Vec<ProcEntry>,
    pub top_cpu: Vec<ProcEntry>,
    pub ai_accounts: Vec<AiAccount>,
    pub audio: audio::AudioState,
    pub audio_peak: f32,
    pub app_sessions: Vec<AppAudioSession>,
    pub displays: Vec<DisplayBrightness>,
    pub active_monitor_hmon: isize,
    pub installed_apps: Vec<InstalledApp>,
    pub background_apps: Vec<BackgroundApp>,
    pub notifications: Vec<ShellNotification>,
    pub timer: TimerState,
    pub media: Option<MediaNowPlaying>,
    pub screenshots: Vec<RecentScreenshot>,
    pub clipboard_items: Vec<String>,
    pub startup_ms: u64,
    #[allow(dead_code)]
    pub uptime_secs: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PowerOp {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    Shutdown,
}

#[derive(Clone)]
enum PopAction {
    Close,
    OpenStudio,
    OpenPalette(String),
    OpenPowerMenu,
    OpenScreenshot(PathBuf),
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    FocusMediaPlayer,
    StartTimer(u32, String),
    ToggleFocusTile,
    PauseResumeTimer,
    RestartTimer,
    AddTimerMins(u32),
    StopTimer,
    SetHomeTab(usize),
    TodoFocusInput,
    TodoSubmit,
    TodoToggle(u64),
    TodoDelete(u64),
    StartToggleAllApps(bool),
    CopyText(String),
    CopyShotImage(PathBuf),
    ToggleMute,
    SetVolume(u32),
    ToggleMixer,
    ToggleAppMute(u32),
    SetAppVolume(u32, u32),
    ToggleAllDisplays,
    SetBrightness(isize, u32),
    ToggleTheme,
    ToggleDnd,
    CleanClipText(String),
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
    EndProc(u32, Vec<u32>),
    ClipSetFilter(usize),
    ClipSelect(usize),
    ClipTogglePin(String),
    ClipDelete(String),
    ClipClearUnpinned,
    TriggerScreenshot,
    EditScreenshot(PathBuf),
    DeleteScreenshot(PathBuf),
    AppFocus(isize),
    AppNewWindow(String),
    AppRunAdmin(String),
    AppClose(isize),
    #[allow(dead_code)]
    RestoreTaskbar,
}

#[derive(Clone, Copy)]
enum DragSlider {
    Volume(f32, f32),
    AppVolume(usize, u32, f32, f32),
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
    clip_rect: Option<Rect>,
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
    hover_opened: bool,
    home_tab: usize,
    todo_draft: String,
    todo_input_active: bool,
    search_query: String,
    start_show_all: bool,
    start_selected: usize,
    power_selected: usize,
    quick_show_mixer: bool,
    quick_show_all_displays: bool,
    scroll_offset: f32,
    scroll_max: f32,
    confirm_power: Option<PowerOp>,
    restart_winre: bool,
    confirm_end_pid: Option<u32>,
    cal_year: i32,
    cal_month: u32,
    cal_selected_day: u32,
    clip_filter: usize,
    clip_query: String,
    clip_selected: usize,
    clip_pinned: Vec<String>,
    shot_path: Option<PathBuf>,
    shot_bitmap: Option<(Rc<Bitmap>, u32, u32)>,
    shot_image_rect: Rect,
    shot_hovered: bool,
    shot_drag_start: Option<(f32, f32)>,
    in_ole_drag: bool,
    app_context: Option<AppContextTarget>,
    proc_icons: HashMap<String, Option<Rc<Bitmap>>>,
    attempted_app_icons: HashSet<String>,
    anchor: PopoverAnchor,
    data: PopoverData,
    hits: Vec<HitBtn>,
    sliders: Vec<SliderBar>,
    hovered: Option<usize>,
    dragging: Option<DragSlider>,
    last_ddc_write: Option<Instant>,
    tracking_mouse: bool,
    toast: Option<(String, Instant)>,
}

thread_local! {
    static POP: RefCell<Option<PopState>> = const { RefCell::new(None) };
    static LAST_CLOSED: RefCell<Option<(PopoverKind, Instant)>> = const { RefCell::new(None) };
    static PINNED_CLIPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn is_popover_open() -> bool {
    POP.with(|c| c.borrow().is_some())
}

pub fn is_dragging_slider() -> bool {
    POP.with(|c| c.borrow().as_ref().is_some_and(|s| s.dragging.is_some()))
}

pub fn open_popover_kind() -> Option<PopoverKind> {
    POP.with(|c| c.borrow().as_ref().map(|s| s.kind))
}

fn popover_dims(
    kind: PopoverKind,
    display_count: usize,
    drives_count: usize,
    show_all_displays: bool,
    show_mixer: bool,
    sessions_count: usize,
) -> (f32, f32) {
    match kind {
        PopoverKind::Disks => {
            let rows = drives_count.clamp(1, 5) as f32;
            (388.0, (112.0 + rows * 76.0).clamp(220.0, 510.0))
        }
        PopoverKind::Memory => (368.0, 416.0),
        PopoverKind::Processor => (368.0, 416.0),
        PopoverKind::AiLimits => (414.0, 488.0),
        PopoverKind::HomePanel => (434.0, 582.0),
        PopoverKind::ScreenshotPreview => (412.0, 324.0),
        PopoverKind::StartSearch => (748.0, 588.0),
        PopoverKind::PowerMenu => (292.0, 344.0),
        PopoverKind::QuickSettings => {
            let disp_rows = if show_all_displays {
                display_count.clamp(1, 4)
            } else {
                display_count.min(1)
            };
            let base = 148.0 + disp_rows as f32 * 52.0 + 54.0;
            let body = if show_mixer {
                (sessions_count.clamp(1, 5) as f32 * 48.0).max(62.0)
            } else {
                122.0
            };
            (396.0, (base + body + 56.0).clamp(396.0, 620.0))
        }
        PopoverKind::Calendar => (380.0, 510.0),
        PopoverKind::ActionCenter => (392.0, 558.0),
        PopoverKind::TrayManager => (456.0, 480.0),
        PopoverKind::Clipboard => (768.0, 504.0),
        PopoverKind::AppContext => (256.0, 254.0),
    }
}

fn compute_window_rect(kind: PopoverKind, anchor: PopoverAnchor, cw: f32, ch: f32) -> (i32, i32, i32, i32) {
    let scale = anchor.scale;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let cw_px = (cw * scale).round() as i32;
    let ch_px = (ch * scale).round() as i32;
    let total_w = ((cw + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((ch + SHADOW_PAD * 2.0) * scale).round() as i32;

    let min_x = anchor.mon_left + 12;
    let max_x = (anchor.mon_right - cw_px - 12).max(min_x);
    let content_x = if matches!(kind, PopoverKind::ActionCenter | PopoverKind::Calendar) && anchor.cx == 0 {
        (anchor.mon_right - cw_px - 14).max(min_x)
    } else {
        (anchor.cx - cw_px / 2).clamp(min_x, max_x)
    };

    let gap_px = (8.0 * scale).round() as i32;
    let min_y = anchor.mon_top + 12;
    let max_y = (anchor.mon_bottom - ch_px - 12).max(min_y);
    let content_y = match anchor.edge {
        BarEdge::Top => (anchor.bar_bottom + gap_px).clamp(min_y, max_y),
        BarEdge::Left | BarEdge::Right => {
            ((anchor.mon_top + anchor.mon_bottom - ch_px) / 2).clamp(min_y, max_y)
        }
        BarEdge::Bottom => (anchor.bar_top - ch_px - gap_px).clamp(min_y, max_y),
    };
    (content_x - pad_px, content_y - pad_px, total_w, total_h)
}

fn resize_popover_if_needed(st: &mut PopState) {
    let (cw, ch) = popover_dims(
        st.kind,
        st.data.displays.len(),
        st.data.drives.len(),
        st.quick_show_all_displays,
        st.quick_show_mixer,
        st.data.app_sessions.len(),
    );
    if (st.surface.content_w - cw).abs() < 0.5 && (st.surface.content_h - ch).abs() < 0.5 {
        return;
    }
    let (wx, wy, tw, th) = compute_window_rect(st.kind, st.anchor, cw, ch);
    unsafe {
        let _ = SetWindowPos(st.hwnd, Some(HWND_TOPMOST), wx, wy, tw, th, SWP_NOACTIVATE);
    }
    let live = !matches!(st.data.cfg.glass.backdrop, BackdropMode::Solid);
    let shadow_s = if st.data.cfg.glass.shadow_enabled {
        st.data.cfg.glass.shadow_strength
    } else {
        0.0
    };
    let _ = st.surface.resize_and_rescale(
        cw,
        ch,
        st.anchor.scale,
        &st.palette,
        live,
        shadow_s,
        st.data.cfg.glass.blur_radius,
    );
}

fn ensure_proc_icons(st: &mut PopState) {
    let paths: Vec<String> = match st.kind {
        PopoverKind::Memory => st
            .data
            .top_ram
            .iter()
            .take(8)
            .filter(|p| !p.exe_path.is_empty())
            .map(|p| p.exe_path.clone())
            .collect(),
        PopoverKind::Processor => st
            .data
            .top_cpu
            .iter()
            .take(8)
            .filter(|p| !p.exe_path.is_empty())
            .map(|p| p.exe_path.clone())
            .collect(),
        _ => Vec::new(),
    };
    for p in paths {
        st.proc_icons
            .entry(p.clone())
            .or_insert_with(|| icons::extract_file_icon(&p));
    }
}

fn set_toast(st: &mut PopState, msg: impl Into<String>) {
    st.toast = Some((msg.into(), Instant::now()));
    unsafe {
        let _ = SetTimer(Some(st.hwnd), TIMER_TOAST, 2400, None);
    }
}

pub fn refresh_open_popover(data: PopoverData, palette: Palette) {
    POP.with(|c| {
        if let Some(st) = c.borrow_mut().as_mut() {
            if st.dragging.is_some() || st.shot_drag_start.is_some() || st.in_ole_drag {
                return;
            }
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
            let keep_quick_state = st.kind == PopoverKind::QuickSettings;
            let prev_hmon = st.data.active_monitor_hmon;
            let prev_displays = if keep_quick_state && !st.data.displays.is_empty() {
                Some(st.data.displays.clone())
            } else {
                None
            };
            let prev_sessions = if keep_quick_state && !st.data.app_sessions.is_empty() {
                Some(st.data.app_sessions.clone())
            } else {
                None
            };

            st.data = data;
            st.data.active_monitor_hmon = prev_hmon;
            if let Some(apps) = prev_apps {
                st.data.installed_apps = apps;
            }
            if let Some(bg) = prev_bg {
                st.data.background_apps = bg;
            }
            if let Some(disp) = prev_displays {
                st.data.displays = disp;
            }
            if let Some(sess) = prev_sessions {
                st.data.app_sessions = sess;
            }
            ensure_proc_icons(st);

            st.palette = palette;
            let live = !matches!(st.data.cfg.glass.backdrop, BackdropMode::Solid);
            let shadow_s = if st.data.cfg.glass.shadow_enabled {
                st.data.cfg.glass.shadow_strength
            } else {
                0.0
            };
            // Memoized inside GlassSurface::restyle_with_blur — zero GPU churn when style is unchanged!
            st.surface.restyle_with_blur(
                &st.palette,
                live,
                shadow_s,
                st.data.cfg.glass.blur_radius,
            );
            rebuild_hits(st);
            paint_popover(st);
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

pub fn toggle_popover(
    gfx: &Rc<Gfx>,
    palette: Palette,
    kind: PopoverKind,
    anchor: PopoverAnchor,
    auto_close: bool,
    data: PopoverData,
) {
    let already_same = POP.with(|c| c.borrow().as_ref().is_some_and(|s| s.kind == kind));
    let recently_closed_same = LAST_CLOSED.with(|lc| {
        lc.borrow()
            .is_some_and(|(k, t)| k == kind && t.elapsed() < Duration::from_millis(300))
    });
    close_popover();
    if already_same || recently_closed_same {
        LAST_CLOSED.with(|lc| *lc.borrow_mut() = None);
        return;
    }

    open_popover_inner(gfx, palette, kind, anchor, auto_close, false, data, None, None);
}

pub fn open_screenshot_preview(
    gfx: &Rc<Gfx>,
    palette: Palette,
    path: PathBuf,
    anchor: PopoverAnchor,
    auto_close: bool,
    hover_opened: bool,
    data: PopoverData,
) {
    let same_shot = POP.with(|c| {
        c.borrow().as_ref().is_some_and(|s| {
            s.kind == PopoverKind::ScreenshotPreview && s.shot_path.as_ref() == Some(&path)
        })
    });
    if same_shot {
        return;
    }
    close_popover();
    open_popover_inner(
        gfx,
        palette,
        PopoverKind::ScreenshotPreview,
        anchor,
        auto_close,
        hover_opened,
        data,
        Some(path),
        None,
    );
}

pub fn open_app_context(
    gfx: &Rc<Gfx>,
    palette: Palette,
    anchor: PopoverAnchor,
    data: PopoverData,
    target: AppContextTarget,
) {
    close_popover();
    open_popover_inner(
        gfx,
        palette,
        PopoverKind::AppContext,
        anchor,
        true,
        false,
        data,
        None,
        Some(target),
    );
}

#[allow(clippy::too_many_arguments)]
fn open_popover_inner(
    gfx: &Rc<Gfx>,
    palette: Palette,
    kind: PopoverKind,
    anchor: PopoverAnchor,
    auto_close: bool,
    hover_opened: bool,
    mut data: PopoverData,
    override_shot_path: Option<PathBuf>,
    app_context: Option<AppContextTarget>,
) {
    if data.cfg.todo_items.is_empty() && !data.cfg.todos.is_empty() {
        for (idx, txt) in data.cfg.todos.iter().enumerate() {
            data.cfg.todo_items.push(TodoItem {
                id: (idx as u64) + 1,
                text: txt.clone(),
                done: false,
            });
        }
    }

    let (cw, ch) = popover_dims(
        kind,
        data.displays.len(),
        data.drives.len(),
        false,
        false,
        data.app_sessions.len(),
    );
    let (win_x, win_y, total_w, total_h) = compute_window_rect(kind, anchor, cw, ch);

    let lt = unsafe { GetLocalTime() };
    let pinned_snapshot = PINNED_CLIPS.with(|p| p.borrow().clone());

    let shot_path = if kind == PopoverKind::ScreenshotPreview {
        override_shot_path.or_else(|| data.screenshots.first().map(|s| s.path.clone()))
    } else {
        None
    };
    let shot_bitmap = shot_path
        .as_ref()
        .and_then(|p| icons::load_image_bitmap(p, 780, 500));

    let pop_anchor_norm = match anchor.edge {
        BarEdge::Top => (0.5, 0.0),
        BarEdge::Left => (0.0, 0.5),
        BarEdge::Right => (1.0, 0.5),
        BarEdge::Bottom => (0.5, 1.0),
    };

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return;
        };
        let cls = w!("GlazeV5GpuGlassPopover");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pop_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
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
        let shadow_s = if data.cfg.glass.shadow_enabled {
            data.cfg.glass.shadow_strength
        } else {
            0.0
        };
        let Ok(surface) = GlassSurface::attach_with_blur(
            gfx,
            hwnd,
            cw,
            ch,
            22.0,
            anchor.scale,
            &palette,
            live_glass,
            shadow_s,
            data.cfg.glass.blur_radius,
            pop_anchor_norm,
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };

        let initial_home_tab = if data.cfg.home_panel.stash {
            0
        } else if data.cfg.home_panel.todo {
            1
        } else {
            2
        };

        let mut st = PopState {
            hwnd,
            surface,
            palette,
            kind,
            auto_close,
            hover_opened,
            home_tab: initial_home_tab,
            todo_draft: String::new(),
            todo_input_active: false,
            search_query: String::new(),
            start_show_all: false,
            start_selected: 0,
            power_selected: 0,
            quick_show_mixer: false,
            quick_show_all_displays: false,
            scroll_offset: 0.0,
            scroll_max: 0.0,
            confirm_power: None,
            restart_winre: false,
            confirm_end_pid: None,
            cal_year: lt.wYear as i32,
            cal_month: lt.wMonth as u32,
            cal_selected_day: lt.wDay as u32,
            clip_filter: 0,
            clip_query: String::new(),
            clip_selected: 0,
            clip_pinned: pinned_snapshot,
            shot_path,
            shot_bitmap,
            shot_image_rect: rect(12.0, 12.0, cw - 24.0, ch - 76.0),
            shot_hovered: false,
            shot_drag_start: None,
            in_ole_drag: false,
            app_context,
            proc_icons: HashMap::new(),
            attempted_app_icons: HashSet::new(),
            anchor,
            data,
            hits: Vec::new(),
            sliders: Vec::new(),
            hovered: None,
            dragging: None,
            last_ddc_write: None,
            tracking_mouse: false,
            toast: None,
        };
        ensure_proc_icons(&mut st);
        rebuild_hits(&mut st);
        paint_popover(&st);

        POP.with(|c| *c.borrow_mut() = Some(st));
        let activate = auto_close && !hover_opened;
        let _ = ShowWindow(hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            win_x,
            win_y,
            total_w,
            total_h,
            if activate {
                SWP_SHOWWINDOW
            } else {
                SWP_NOACTIVATE | SWP_SHOWWINDOW
            },
        );
        if hover_opened {
            let _ = SetTimer(Some(hwnd), TIMER_HOVER_CLOSE, 900, None);
        }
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
        clip_rect: None,
        action,
    });
}

#[allow(clippy::too_many_arguments)]
fn push_clipped_btn(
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
    clip_rect: Rect,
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
        clip_rect: Some(clip_rect),
        action,
    });
}

fn filtered_clips(st: &PopState) -> Vec<(String, bool)> {
    let q = win10ui_core::fold_ascii_lower(st.clip_query.trim());
    let mut out = Vec::new();
    for p in &st.clip_pinned {
        if clip_matches_filter(p, st.clip_filter)
            && (q.is_empty() || win10ui_core::fold_ascii_lower(p).contains(&q))
        {
            out.push((p.clone(), true));
        }
    }
    for item in &st.data.clipboard_items {
        if !st.clip_pinned.contains(item)
            && clip_matches_filter(item, st.clip_filter)
            && (q.is_empty() || win10ui_core::fold_ascii_lower(item).contains(&q))
        {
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

fn format_gb(gb: f32) -> String {
    if gb >= 1000.0 {
        format!("{:.2} TB", gb / 1024.0)
    } else {
        format!("{:.1} GB", gb)
    }
}

fn format_hm(hour: u16, minute: u16, clock_24h: bool) -> String {
    if clock_24h {
        format!("{hour:02}:{minute:02}")
    } else {
        let (h12, ap) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            h => (h - 12, "PM"),
        };
        format!("{h12}:{minute:02} {ap}")
    }
}

fn format_hms(hour: u16, minute: u16, second: u16, clock_24h: bool) -> String {
    if clock_24h {
        format!("{hour:02}:{minute:02}:{second:02}")
    } else {
        let (h12, ap) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            h => (h - 12, "PM"),
        };
        format!("{h12}:{minute:02}:{second:02} {ap}")
    }
}

/// Computes exact `(year, month, day)` offset by `delta_days` across month & year boundaries.
fn offset_calendar_date(mut year: i32, mut month: u32, mut day: i32, delta_days: i32) -> (i32, u32, u32) {
    day += delta_days;
    while day < 1 {
        if month == 1 {
            month = 12;
            year -= 1;
        } else {
            month -= 1;
        }
        day += days_in_month(year, month) as i32;
    }
    loop {
        let dim = days_in_month(year, month) as i32;
        if day <= dim {
            break;
        }
        day -= dim;
        if month == 12 {
            month = 1;
            year += 1;
        } else {
            month += 1;
        }
    }
    (year, month, day as u32)
}

fn paint_scrollbar(p: &mut Painter, pal: Palette, x: f32, y: f32, h: f32, scroll: f32, max_scroll: f32) {
    if max_scroll <= 1.0 || h < 24.0 {
        return;
    }
    p.fill(rect(x, y, 4.0, h), 2.0, pal.track);
    let thumb_h = (h * (h / (h + max_scroll))).clamp(22.0, h - 4.0);
    let frac = (scroll / max_scroll).clamp(0.0, 1.0);
    let ty = y + (h - thumb_h) * frac;
    p.fill(rect(x, ty, 4.0, thumb_h), 2.0, pal.accent.alpha(0.78));
}

fn hit_contains(b: &HitBtn, x: f32, y: f32) -> bool {
    if let Some(c) = b.clip_rect {
        if x < c.x || x > c.right() || y < c.y || y > c.bottom() {
            return false;
        }
    }
    x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h
}

fn rebuild_hits(st: &mut PopState) {
    st.hits.clear();
    st.sliders.clear();
    st.scroll_max = 0.0;
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    match st.kind {
        PopoverKind::Disks => {
            // Fixed footer FIRST so scrolled cards never steal footer clicks
            push_btn(
                &mut st.hits,
                18.0,
                h - 42.0,
                150.0,
                30.0,
                Some(IC_DISK),
                "Free up space".into(),
                String::new(),
                true,
                10.0,
                PopAction::OpenUri("ms-settings:storagesense".into()),
            );
            push_btn(
                &mut st.hits,
                w - 134.0,
                h - 42.0,
                116.0,
                30.0,
                Some(IC_FOLDER),
                "This PC".into(),
                String::new(),
                false,
                10.0,
                PopAction::LaunchApp("explorer.exe".into()),
            );

            let vp = rect(14.0, 50.0, w - 32.0, h - 102.0);
            let row_h = 74.0;
            let total_h = st.data.drives.len() as f32 * row_h;
            st.scroll_max = (total_h - vp.h).max(0.0);
            st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);

            for (i, d) in st.data.drives.iter().enumerate() {
                let y = vp.y + i as f32 * row_h - st.scroll_offset;
                if y + 66.0 < vp.y || y > vp.bottom() {
                    continue;
                }
                push_clipped_btn(
                    &mut st.hits,
                    18.0,
                    y,
                    w - 40.0,
                    66.0,
                    None,
                    String::new(),
                    String::new(),
                    false,
                    13.0,
                    vp,
                    PopAction::LaunchApp(d.root.clone()),
                );
            }
        }
        PopoverKind::Memory | PopoverKind::Processor => {
            let procs = if st.kind == PopoverKind::Memory {
                &st.data.top_ram
            } else {
                &st.data.top_cpu
            };
            push_btn(
                &mut st.hits,
                w - 156.0,
                h - 44.0,
                138.0,
                30.0,
                Some(IC_TASKMGR),
                "Task Manager".into(),
                String::new(),
                true,
                10.0,
                PopAction::LaunchApp("taskmgr.exe".into()),
            );
            for (i, pr) in procs.iter().take(6).enumerate() {
                let y = 138.0 + i as f32 * 36.0;
                let confirming = st.confirm_end_pid == Some(pr.pid);
                push_btn(
                    &mut st.hits,
                    w - 68.0,
                    y + 4.0,
                    50.0,
                    24.0,
                    None,
                    if confirming { "Sure?" } else { "End" }.into(),
                    String::new(),
                    confirming,
                    8.0,
                    PopAction::EndProc(pr.pid, vec![pr.pid]),
                );
            }
        }
        PopoverKind::AiLimits => {
            push_btn(
                &mut st.hits,
                w - 46.0,
                14.0,
                28.0,
                28.0,
                Some(IC_GEAR),
                String::new(),
                String::new(),
                false,
                9.0,
                PopAction::OpenStudio,
            );
            let mut total_h = 0.0f32;
            for acc in &st.data.ai_accounts {
                total_h += 42.0 + acc.windows.len().max(1) as f32 * 40.0 + 12.0;
            }
            let view_h = h - 68.0;
            st.scroll_max = (total_h - view_h).max(0.0);
            st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);
        }
        PopoverKind::HomePanel => {
            let hp = st.data.cfg.home_panel.clone();
            push_btn(
                &mut st.hits,
                w - 46.0,
                14.0,
                28.0,
                28.0,
                Some(IC_GEAR),
                String::new(),
                String::new(),
                false,
                9.0,
                PopAction::OpenStudio,
            );

            let mut cy = 68.0;
            if hp.music {
                // Clickable media title/cover area jumps directly to the active player app!
                st.hits.push(HitBtn {
                    x: 24.0,
                    y: cy + 4.0,
                    w: w - 120.0,
                    h: 46.0,
                    icon: None,
                    bitmap: None,
                    label: String::new(),
                    sub: String::new(),
                    active: false,
                    borderless: true,
                    radius: 10.0,
                    clip_rect: None,
                    action: PopAction::FocusMediaPlayer,
                });
                push_btn(&mut st.hits, 28.0, cy + 56.0, 38.0, 30.0, Some(IC_PREV), String::new(), String::new(), false, 9.0, PopAction::MediaPrev);
                let playing = st.data.media.as_ref().is_some_and(|m| m.is_playing);
                push_btn(&mut st.hits, 72.0, cy + 56.0, 44.0, 30.0, Some(if playing { IC_PAUSE } else { IC_PLAY }), String::new(), String::new(), true, 9.0, PopAction::MediaPlayPause);
                push_btn(&mut st.hits, 122.0, cy + 56.0, 38.0, 30.0, Some(IC_NEXT), String::new(), String::new(), false, 9.0, PopAction::MediaNext);
                cy += 104.0;
            }

            if hp.timer_focus {
                match &st.data.timer {
                    TimerState::Idle => {
                        push_btn(&mut st.hits, 18.0, cy, 96.0, 34.0, Some(IC_TIMER), "5 min".into(), String::new(), false, 10.0, PopAction::StartTimer(5, "Timer".into()));
                        push_btn(&mut st.hits, 122.0, cy, 102.0, 34.0, Some(IC_TIMER), "15 min".into(), String::new(), false, 10.0, PopAction::StartTimer(15, "Timer".into()));
                        let fm = hp.focus_minutes;
                        push_btn(&mut st.hits, 232.0, cy, w - 250.0, 34.0, Some(IC_SPARKLE), format!("Focus {fm}m"), String::new(), true, 10.0, PopAction::StartTimer(fm, "Focus".into()));
                    }
                    TimerState::Running { .. } | TimerState::Paused { .. } => {
                        let is_paused = matches!(st.data.timer, TimerState::Paused { .. });
                        push_btn(&mut st.hits, 18.0, cy, 114.0, 34.0, Some(if is_paused { IC_PLAY } else { IC_PAUSE }), if is_paused { "Resume" } else { "Pause" }.into(), String::new(), true, 10.0, PopAction::PauseResumeTimer);
                        push_btn(&mut st.hits, 138.0, cy, 98.0, 34.0, Some(IC_RESTART), "Restart".into(), String::new(), false, 10.0, PopAction::RestartTimer);
                        push_btn(&mut st.hits, 242.0, cy, 74.0, 34.0, None, "+5m".into(), String::new(), false, 10.0, PopAction::AddTimerMins(5));
                        push_btn(&mut st.hits, 322.0, cy, w - 340.0, 34.0, Some(IC_STOP), "Stop".into(), String::new(), false, 10.0, PopAction::StopTimer);
                    }
                    TimerState::Done { .. } => {
                        push_btn(&mut st.hits, 18.0, cy, w - 136.0, 34.0, Some(IC_SPARKLE), "Restart Timer".into(), String::new(), true, 10.0, PopAction::RestartTimer);
                        push_btn(&mut st.hits, w - 110.0, cy, 92.0, 34.0, Some(IC_STOP), "Dismiss".into(), String::new(), false, 10.0, PopAction::StopTimer);
                    }
                }
                cy += 44.0;
            }

            // Build only enabled tabs (honoring `cfg.home_panel.*`!)
            let pending_todos = st.data.cfg.todo_items.iter().filter(|t| !t.done).count();
            let notif_cnt = st.data.notifications.len();
            let mut tabs: Vec<(usize, String)> = Vec::new();
            if hp.stash {
                tabs.push((0, "Stash".into()));
            }
            if hp.todo {
                tabs.push((
                    1,
                    if pending_todos > 0 {
                        format!("To do ({pending_todos})")
                    } else {
                        "To do".into()
                    },
                ));
            }
            if hp.notifications {
                tabs.push((
                    2,
                    if notif_cnt > 0 {
                        format!("Alerts ({notif_cnt})")
                    } else {
                        "Notifications".into()
                    },
                ));
            }
            if !tabs.is_empty() && !tabs.iter().any(|(id, _)| *id == st.home_tab) {
                st.home_tab = tabs[0].0;
            }
            if !tabs.is_empty() {
                let tw = (w - 36.0 - 6.0 * (tabs.len() as f32 - 1.0)) / tabs.len() as f32;
                for (i, (tid, lbl)) in tabs.iter().enumerate() {
                    push_btn(
                        &mut st.hits,
                        18.0 + i as f32 * (tw + 6.0),
                        cy,
                        tw,
                        30.0,
                        None,
                        lbl.clone(),
                        String::new(),
                        st.home_tab == *tid,
                        10.0,
                        PopAction::SetHomeTab(*tid),
                    );
                }
                cy += 38.0;
            }

            let list_top = cy;
            let list_bottom = if hp.calendar { h - 134.0 } else { h - 18.0 };
            let view_h = (list_bottom - list_top).max(60.0);

            if !tabs.is_empty() {
                if st.home_tab == 0 {
                    let vp = rect(14.0, list_top, w - 32.0, view_h);
                    let row_h = 38.0;
                    st.scroll_max = (st.data.screenshots.len() as f32 * row_h - view_h).max(0.0);
                    st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);
                    for (i, sc) in st.data.screenshots.iter().enumerate() {
                        let y = list_top + i as f32 * row_h - st.scroll_offset;
                        if y + 32.0 < vp.y || y > vp.bottom() {
                            continue;
                        }
                        let short: String = sc.name.chars().take(28).collect();
                        push_clipped_btn(
                            &mut st.hits,
                            18.0,
                            y,
                            w - 42.0,
                            32.0,
                            Some(IC_CAM),
                            short,
                            "Preview & Drag".into(),
                            false,
                            9.0,
                            vp,
                            PopAction::OpenScreenshot(sc.path.clone()),
                        );
                    }
                } else if st.home_tab == 1 {
                    let input_y = list_bottom - 34.0;
                    // Fixed input box & Add button FIRST so scrolled rows never steal clicks!
                    let draft_lbl = if st.todo_draft.is_empty() {
                        if st.todo_input_active {
                            "Type task & press Enter|".into()
                        } else {
                            "Add a to-do...".into()
                        }
                    } else {
                        format!("{}|", st.todo_draft)
                    };
                    push_btn(
                        &mut st.hits,
                        18.0,
                        input_y,
                        w - 94.0,
                        32.0,
                        Some(IC_EDIT),
                        draft_lbl,
                        String::new(),
                        st.todo_input_active,
                        10.0,
                        PopAction::TodoFocusInput,
                    );
                    push_btn(
                        &mut st.hits,
                        w - 70.0,
                        input_y,
                        52.0,
                        32.0,
                        Some(IC_ADD),
                        "Add".into(),
                        String::new(),
                        true,
                        10.0,
                        PopAction::TodoSubmit,
                    );

                    let items_h = (input_y - list_top - 6.0).max(40.0);
                    let vp = rect(14.0, list_top, w - 32.0, items_h);
                    let row_h = 36.0;
                    st.scroll_max = (st.data.cfg.todo_items.len() as f32 * row_h - items_h).max(0.0);
                    st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);

                    for (i, td) in st.data.cfg.todo_items.iter().enumerate() {
                        let y = list_top + i as f32 * row_h - st.scroll_offset;
                        if y + 30.0 < vp.y || y > vp.bottom() {
                            continue;
                        }
                        push_clipped_btn(
                            &mut st.hits,
                            18.0,
                            y,
                            w - 78.0,
                            30.0,
                            Some(if td.done { IC_CHECK } else { IC_SPARKLE }),
                            td.text.clone(),
                            if td.done { "Done".into() } else { String::new() },
                            td.done,
                            9.0,
                            vp,
                            PopAction::TodoToggle(td.id),
                        );
                        push_clipped_btn(
                            &mut st.hits,
                            w - 54.0,
                            y,
                            30.0,
                            30.0,
                            Some(IC_CLOSE),
                            String::new(),
                            String::new(),
                            false,
                            8.0,
                            vp,
                            PopAction::TodoDelete(td.id),
                        );
                    }
                } else {
                    let vp = rect(14.0, list_top, w - 32.0, view_h);
                    let row_h = 54.0;
                    st.scroll_max = (st.data.notifications.len() as f32 * row_h - view_h).max(0.0);
                    st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);
                    for (i, n) in st.data.notifications.iter().enumerate() {
                        let y = list_top + i as f32 * row_h - st.scroll_offset;
                        if y + 48.0 < vp.y || y > vp.bottom() {
                            continue;
                        }
                        push_clipped_btn(
                            &mut st.hits,
                            w - 52.0,
                            y + 8.0,
                            26.0,
                            26.0,
                            Some(IC_CLOSE),
                            String::new(),
                            String::new(),
                            false,
                            7.0,
                            vp,
                            PopAction::DismissNotif(n.id),
                        );
                    }
                }
            }
        }
        PopoverKind::ScreenshotPreview => {
            st.shot_image_rect = rect(12.0, 12.0, w - 24.0, h - 76.0);
            if let Some(path) = st.shot_path.clone() {
                let by = h - 48.0;
                push_btn(&mut st.hits, w - 160.0, by, 32.0, 32.0, Some(IC_EDIT), String::new(), String::new(), true, 10.0, PopAction::EditScreenshot(path.clone()));
                push_btn(&mut st.hits, w - 122.0, by, 32.0, 32.0, Some(IC_COPY), String::new(), String::new(), false, 10.0, PopAction::CopyShotImage(path.clone()));
                push_btn(&mut st.hits, w - 84.0, by, 32.0, 32.0, Some(IC_FOLDER), String::new(), String::new(), false, 10.0, PopAction::OpenProcFolder(path.to_string_lossy().to_string()));
                push_btn(&mut st.hits, w - 46.0, by, 32.0, 32.0, Some(IC_TRASH), String::new(), String::new(), false, 10.0, PopAction::DeleteScreenshot(path));
            }
        }
        PopoverKind::StartSearch => {
            // Fixed header & footer controls FIRST so scrolled icons never intercept clicks!
            let search_lbl = if st.search_query.is_empty() {
                "Type to search apps, math, units or web (g / yt / gh / wiki)...".into()
            } else {
                format!("{}|", st.search_query)
            };
            push_btn(
                &mut st.hits,
                20.0,
                16.0,
                w - 40.0,
                40.0,
                Some(IC_SEARCH),
                search_lbl,
                String::new(),
                !st.search_query.is_empty(),
                13.0,
                PopAction::OpenPalette(st.search_query.clone()),
            );

            push_btn(&mut st.hits, 20.0, 64.0, 104.0, 26.0, None, "Pinned".into(), String::new(), !st.start_show_all, 9.0, PopAction::StartToggleAllApps(false));
            push_btn(
                &mut st.hits,
                130.0,
                64.0,
                142.0,
                26.0,
                Some(IC_APPS_ALL),
                format!("All Apps ({})", st.data.installed_apps.len()),
                String::new(),
                st.start_show_all,
                9.0,
                PopAction::StartToggleAllApps(true),
            );

            push_btn(&mut st.hits, w - 284.0, h - 46.0, 120.0, 32.0, Some(IC_GEAR), "Win Settings".into(), String::new(), false, 10.0, PopAction::OpenUri("ms-settings:".into()));
            push_btn(&mut st.hits, w - 158.0, h - 46.0, 38.0, 32.0, Some(IC_SPARKLE), String::new(), String::new(), false, 10.0, PopAction::OpenStudio);
            push_btn(&mut st.hits, w - 114.0, h - 46.0, 38.0, 32.0, Some(IC_LOCK), String::new(), String::new(), false, 10.0, PopAction::Power(PowerOp::Lock));
            push_btn(&mut st.hits, w - 70.0, h - 46.0, 50.0, 32.0, Some(IC_POWER), String::new(), String::new(), true, 10.0, PopAction::OpenPowerMenu);

            let q = win10ui_core::fold_ascii_lower(st.search_query.trim());
            let mut matched_indices = Vec::new();
            for (idx, a) in st.data.installed_apps.iter().enumerate() {
                if q.is_empty() || win10ui_core::fold_ascii_lower(&a.name).contains(&q) {
                    matched_indices.push(idx);
                    if !st.start_show_all && q.is_empty() && matched_indices.len() >= 24 {
                        break;
                    }
                }
            }
            if !matched_indices.is_empty() && st.start_selected >= matched_indices.len() {
                st.start_selected = matched_indices.len() - 1;
            }

            let cols = 6usize;
            let gap = 8.0;
            let vp = rect(16.0, 98.0, w - 36.0, h - 160.0);
            let cell_w = (w - 48.0 - gap * (cols as f32 - 1.0)) / cols as f32;
            let cell_h = 88.0;
            let total_rows = matched_indices.len().div_ceil(cols);
            let total_h = total_rows as f32 * (cell_h + gap);
            st.scroll_max = (total_h - vp.h).max(0.0);
            st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);

            for (i, &app_idx) in matched_indices.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let y = vp.y + row as f32 * (cell_h + gap) - st.scroll_offset;
                if y + cell_h < vp.y || y > vp.bottom() {
                    continue;
                }
                if st.data.installed_apps[app_idx].icon.is_none() {
                    let path = st.data.installed_apps[app_idx].path.clone();
                    if st.attempted_app_icons.insert(path.clone()) {
                        st.data.installed_apps[app_idx].icon = icons::extract_file_icon(&path);
                    }
                }
                let app = &st.data.installed_apps[app_idx];
                // Clean single-line/compact label so long Chrome PWA titles never wrap 3 lines!
                let clean_lbl: String = if app.name.chars().count() > 22 {
                    format!("{}…", app.name.chars().take(21).collect::<String>().trim_end())
                } else {
                    app.name.clone()
                };
                st.hits.push(HitBtn {
                    x: 20.0 + col as f32 * (cell_w + gap),
                    y,
                    w: cell_w,
                    h: cell_h,
                    icon: if app.icon.is_none() { Some(IC_APP_FALLBACK) } else { None },
                    bitmap: app.icon.clone(),
                    label: clean_lbl,
                    sub: String::new(),
                    active: (!q.is_empty() || st.start_selected > 0) && i == st.start_selected,
                    borderless: true,
                    radius: 13.0,
                    clip_rect: Some(vp),
                    action: PopAction::LaunchApp(app.path.clone()),
                });
            }
        }
        PopoverKind::PowerMenu => {
            let items: &[(char, &str, &str, PowerOp)] = &[
                (IC_LOCK, "Lock Screen", "Win+L", PowerOp::Lock),
                (IC_MOON, "Sleep", "Low power", PowerOp::Sleep),
                (IC_DISK, "Hibernate", "Save RAM", PowerOp::Hibernate),
                (IC_SIGNOUT, "Sign Out", "End session", PowerOp::SignOut),
                (
                    IC_RESTART,
                    if st.confirm_power == Some(PowerOp::Restart) {
                        if st.restart_winre { "Confirm WinRE?" } else { "Confirm Restart?" }
                    } else {
                        "Restart"
                    },
                    "Shift=WinRE",
                    PowerOp::Restart,
                ),
                (
                    IC_POWER,
                    if st.confirm_power == Some(PowerOp::Shutdown) {
                        "Confirm Shut Down?"
                    } else {
                        "Shut Down"
                    },
                    "2-click",
                    PowerOp::Shutdown,
                ),
            ];
            for (i, &(ic, lbl, sub, op)) in items.iter().enumerate() {
                let active = st.confirm_power == Some(op) || st.power_selected == i;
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
                    11.0,
                    PopAction::Power(op),
                );
            }
            push_btn(&mut st.hits, w - 42.0, 12.0, 26.0, 26.0, Some(IC_CLOSE), String::new(), String::new(), false, 8.0, PopAction::Close);
        }
        PopoverKind::QuickSettings => {
            let cw = (w - 44.0) / 2.0;
            push_btn(&mut st.hits, 18.0, 18.0, cw, 54.0, Some(IC_WIFI), "Network".into(), "Wi-Fi / Ethernet".into(), true, 14.0, PopAction::OpenUri("ms-settings:network".into()));
            push_btn(&mut st.hits, 26.0 + cw, 18.0, cw, 54.0, Some(IC_BT), "Bluetooth".into(), "Devices".into(), false, 14.0, PopAction::OpenUri("ms-settings:bluetooth".into()));
            push_btn(&mut st.hits, 18.0, 80.0, cw, 54.0, Some(if st.data.audio.muted { IC_MUTE } else { IC_VOL }), if st.data.audio.muted { "Muted" } else { "Sound" }.into(), format!("Output {}%", st.data.audio.volume_percent), !st.data.audio.muted, 14.0, PopAction::ToggleMute);
            push_btn(&mut st.hits, 26.0 + cw, 80.0, cw, 54.0, Some(IC_POWER), "Power".into(), st.data.cfg.active_profile.clone(), false, 14.0, PopAction::OpenPowerMenu);

            let mut sy = 146.0;
            let active_idx = st
                .data
                .displays
                .iter()
                .position(|d| d.hmon == st.data.active_monitor_hmon)
                .unwrap_or(0);
            let shown_displays: Vec<(usize, &DisplayBrightness)> = if st.quick_show_all_displays {
                st.data.displays.iter().enumerate().take(4).collect()
            } else {
                st.data
                    .displays
                    .get(active_idx)
                    .map(|d| vec![(active_idx, d)])
                    .unwrap_or_default()
            };

            let has_multi = st.data.displays.len() > 1;
            for (row_i, (idx, d)) in shown_displays.into_iter().enumerate() {
                let tag = if d.supported { "DDC" } else { "Soft" };
                let lbl = format!("{} ({tag})", d.label);
                let sl_w = if has_multi && row_i == 0 { w - 102.0 } else { w - 36.0 };
                st.sliders.push(SliderBar {
                    x: 18.0,
                    y: sy,
                    w: sl_w,
                    h: 44.0,
                    icon: IC_SUN,
                    label: lbl,
                    pct: d.brightness_pct,
                    kind: DragSlider::Brightness(idx, d.hmon, 30.0, sl_w - 24.0),
                });
                if has_multi && row_i == 0 {
                    push_btn(
                        &mut st.hits,
                        w - 78.0,
                        sy,
                        60.0,
                        44.0,
                        Some(IC_DISPLAY),
                        if st.quick_show_all_displays { "1" } else { "All" }.into(),
                        String::new(),
                        st.quick_show_all_displays,
                        12.0,
                        PopAction::ToggleAllDisplays,
                    );
                }
                sy += 52.0;
            }

            st.sliders.push(SliderBar {
                x: 18.0,
                y: sy,
                w: w - 92.0,
                h: 44.0,
                icon: if st.data.audio.muted { IC_MUTE } else { IC_VOL },
                label: "Master Volume".into(),
                pct: st.data.audio.volume_percent,
                kind: DragSlider::Volume(30.0, w - 116.0),
            });
            push_btn(
                &mut st.hits,
                w - 68.0,
                sy,
                50.0,
                44.0,
                Some(IC_MIXER),
                String::new(),
                String::new(),
                st.quick_show_mixer,
                12.0,
                PopAction::ToggleMixer,
            );
            sy += 54.0;

            if st.quick_show_mixer {
                for (i, sess) in st.data.app_sessions.iter().take(5).enumerate() {
                    let ry = sy + i as f32 * 48.0;
                    push_btn(
                        &mut st.hits,
                        18.0,
                        ry,
                        36.0,
                        42.0,
                        Some(if sess.muted { IC_MUTE } else { IC_VOL }),
                        String::new(),
                        String::new(),
                        !sess.muted,
                        10.0,
                        PopAction::ToggleAppMute(sess.pid),
                    );
                    st.sliders.push(SliderBar {
                        x: 60.0,
                        y: ry,
                        w: w - 78.0,
                        h: 42.0,
                        icon: IC_VOL,
                        label: sess.name.clone(),
                        pct: sess.volume_percent,
                        kind: DragSlider::AppVolume(i, sess.pid, 72.0, w - 102.0),
                    });
                }
            } else {
                let is_light = !st.palette.dark;
                let tiles: Vec<(char, &str, bool, PopAction)> = vec![
                    (IC_BELL, "Quiet", st.data.cfg.dnd, PopAction::ToggleDnd),
                    (IC_TIMER, "Focus", !matches!(st.data.timer, TimerState::Idle), PopAction::ToggleFocusTile),
                    (if is_light { IC_SUN } else { IC_MOON }, if is_light { "Light" } else { "Dark" }, true, PopAction::ToggleTheme),
                    (IC_CAM, "Shot", false, PopAction::TriggerScreenshot),
                    (IC_PICKER, "Color", false, PopAction::PickColor),
                    (IC_SUN, "Night", false, PopAction::OpenUri("ms-settings:nightlight".into())),
                    (IC_DISPLAY, "Project", false, PopAction::OpenUri("ms-settings:display".into())),
                    (IC_ACCESS, "Access", false, PopAction::OpenUri("ms-settings:easeofaccess".into())),
                ];
                let tw = (w - 54.0) / 4.0;
                for (i, (ic, lbl, act_st, act)) in tiles.into_iter().enumerate() {
                    let col = i % 4;
                    let row = i / 4;
                    push_btn(&mut st.hits, 18.0 + col as f32 * (tw + 6.0), sy + row as f32 * 58.0, tw, 50.0, Some(ic), lbl.into(), String::new(), act_st, 12.0, act);
                }
            }

            push_btn(&mut st.hits, 18.0, h - 44.0, 114.0, 30.0, Some(IC_GEAR), "Glaze Studio".into(), String::new(), true, 10.0, PopAction::OpenStudio);
            push_btn(&mut st.hits, 138.0, h - 44.0, 124.0, 30.0, None, "Win Settings".into(), String::new(), false, 10.0, PopAction::OpenUri("ms-settings:".into()));
            push_btn(&mut st.hits, w - 110.0, h - 44.0, 92.0, 30.0, Some(IC_POWER), "Power".into(), String::new(), false, 10.0, PopAction::OpenPowerMenu);
        }
        PopoverKind::Calendar => {
            push_btn(&mut st.hits, w - 122.0, 102.0, 30.0, 26.0, Some(IC_CHEV_L), String::new(), String::new(), false, 8.0, PopAction::CalShiftMonth(-1));
            push_btn(&mut st.hits, w - 88.0, 102.0, 44.0, 26.0, None, "Today".into(), String::new(), false, 8.0, PopAction::CalToday);
            push_btn(&mut st.hits, w - 40.0, 102.0, 26.0, 26.0, Some(IC_CHEV_R), String::new(), String::new(), false, 8.0, PopAction::CalShiftMonth(1));

            let (first_wd, dim) = month_layout(st.cal_year, st.cal_month);
            let cell_w = (w - 36.0) / 7.0;
            let cell_h = 30.0;
            for day in 1..=dim {
                let idx = first_wd + (day - 1) as usize;
                let col = idx % 7;
                let row = idx / 7;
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
                    active: is_sel,
                    borderless: !is_sel,
                    radius: 8.0,
                    clip_rect: None,
                    action: PopAction::CalSelectDay(day),
                });
            }

            let fm = st.data.cfg.home_panel.focus_minutes;
            push_btn(&mut st.hits, 18.0, h - 42.0, 148.0, 28.0, Some(IC_TIMER), format!("Start Focus {fm}m"), String::new(), true, 9.0, PopAction::StartTimer(fm, "Focus".into()));
            push_btn(&mut st.hits, w - 150.0, h - 42.0, 132.0, 28.0, Some(IC_GEAR), "Date Settings".into(), String::new(), false, 9.0, PopAction::OpenUri("ms-settings:dateandtime".into()));
        }
        PopoverKind::ActionCenter => {
            // Fixed header & quick actions FIRST so scrolled notifications never steal clicks!
            push_btn(&mut st.hits, w - 166.0, 14.0, 68.0, 26.0, Some(IC_MOON), if st.data.cfg.dnd { "DND" } else { "Quiet" }.into(), String::new(), st.data.cfg.dnd, 9.0, PopAction::ToggleDnd);
            push_btn(&mut st.hits, w - 92.0, 14.0, 74.0, 26.0, None, "Clear all".into(), String::new(), false, 9.0, PopAction::ClearNotifs);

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
                push_btn(&mut st.hits, 18.0 + col as f32 * (tw + 6.0), qy + row as f32 * 58.0, tw, 50.0, Some(*ic), (*lbl).into(), String::new(), *act_st, 12.0, act.clone());
            }

            push_btn(&mut st.hits, 18.0, h - 44.0, 152.0, 28.0, Some(IC_BELL), "Manage alerts".into(), String::new(), false, 9.0, PopAction::OpenUri("ms-settings:notifications".into()));
            push_btn(&mut st.hits, w - 118.0, h - 44.0, 100.0, 28.0, Some(IC_GEAR), "Studio".into(), String::new(), true, 9.0, PopAction::OpenStudio);

            // Scrollable notifications list (removes old .take(4) cap!)
            let vp = rect(14.0, 54.0, w - 32.0, qy - 82.0);
            let row_h = 64.0;
            st.scroll_max = (st.data.notifications.len() as f32 * row_h - vp.h).max(0.0);
            st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);
            for (i, n) in st.data.notifications.iter().enumerate() {
                let ny = vp.y + i as f32 * row_h - st.scroll_offset;
                if ny + 56.0 < vp.y || ny > vp.bottom() {
                    continue;
                }
                push_clipped_btn(
                    &mut st.hits,
                    w - 52.0,
                    ny + 8.0,
                    24.0,
                    24.0,
                    Some(IC_CLOSE),
                    String::new(),
                    String::new(),
                    false,
                    7.0,
                    vp,
                    PopAction::DismissNotif(n.id),
                );
            }
        }
        PopoverKind::TrayManager => {
            // Fixed footer FIRST
            push_btn(&mut st.hits, 18.0, h - 44.0, 144.0, 30.0, Some(IC_TASKMGR), "Task Manager".into(), String::new(), true, 10.0, PopAction::LaunchApp("taskmgr.exe".into()));
            push_btn(&mut st.hits, 170.0, h - 44.0, 134.0, 30.0, Some(IC_GEAR), "Startup Apps".into(), String::new(), false, 10.0, PopAction::OpenUri("ms-settings:startupapps".into()));
            push_btn(&mut st.hits, w - 48.0, h - 44.0, 30.0, 30.0, Some(IC_CLOSE), String::new(), String::new(), false, 9.0, PopAction::Close);

            let vp = rect(14.0, 52.0, w - 32.0, h - 106.0);
            let row_h = 48.0;
            st.scroll_max = (st.data.background_apps.len() as f32 * row_h - vp.h).max(0.0);
            st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);

            for (i, app) in st.data.background_apps.iter().enumerate() {
                let ry = vp.y + i as f32 * row_h - st.scroll_offset;
                if ry + 42.0 < vp.y || ry > vp.bottom() {
                    continue;
                }
                push_clipped_btn(&mut st.hits, w - 138.0, ry + 7.0, 32.0, 28.0, Some(IC_FOLDER), String::new(), String::new(), false, 8.0, vp, PopAction::OpenProcFolder(app.exe_path.clone()));
                let confirming = st.confirm_end_pid == Some(app.pid);
                push_clipped_btn(
                    &mut st.hits,
                    w - 100.0,
                    ry + 7.0,
                    78.0,
                    28.0,
                    None,
                    if confirming { "Confirm" } else { "End task" }.into(),
                    String::new(),
                    confirming,
                    8.0,
                    vp,
                    PopAction::EndProc(app.pid, app.pids.clone()),
                );
            }
        }
        PopoverKind::Clipboard => {
            // Fixed header & right-pane action buttons FIRST
            let filters = ["All", "Links", "Text", "Colors"];
            for (i, lbl) in filters.iter().enumerate() {
                push_btn(&mut st.hits, 18.0 + i as f32 * 64.0, 16.0, 58.0, 28.0, None, (*lbl).into(), String::new(), st.clip_filter == i, 9.0, PopAction::ClipSetFilter(i));
            }
            push_btn(&mut st.hits, w - 114.0, 16.0, 62.0, 28.0, None, "Clear".into(), String::new(), false, 9.0, PopAction::ClipClearUnpinned);
            push_btn(&mut st.hits, w - 46.0, 16.0, 28.0, 28.0, Some(IC_CLOSE), String::new(), String::new(), false, 9.0, PopAction::Close);

            let items = filtered_clips(st);
            if st.clip_selected >= items.len() && !items.is_empty() {
                st.clip_selected = items.len() - 1;
            }
            if let Some((sel_txt, is_pinned)) = items.get(st.clip_selected).cloned() {
                let rx = 384.0;
                push_btn(&mut st.hits, rx, h - 84.0, 88.0, 32.0, Some(IC_COPY), "Copy".into(), String::new(), true, 10.0, PopAction::CopyText(sel_txt.clone()));
                push_btn(&mut st.hits, rx + 94.0, h - 84.0, 80.0, 32.0, Some(IC_PIN), if is_pinned { "Unpin" } else { "Keep" }.into(), String::new(), is_pinned, 10.0, PopAction::ClipTogglePin(sel_txt.clone()));
                push_btn(&mut st.hits, rx + 180.0, h - 84.0, 114.0, 32.0, Some(IC_LINK), "Clean URL".into(), String::new(), false, 10.0, PopAction::CleanClipText(sel_txt.clone()));
                push_btn(&mut st.hits, w - 52.0, h - 84.0, 34.0, 32.0, Some(IC_TRASH), String::new(), String::new(), false, 10.0, PopAction::ClipDelete(sel_txt));
            }

            let vp = rect(14.0, 54.0, 350.0, h - 94.0);
            let row_h = 44.0;
            st.scroll_max = (items.len() as f32 * row_h - vp.h).max(0.0);
            st.scroll_offset = st.scroll_offset.clamp(0.0, st.scroll_max);

            for (i, (txt, pinned)) in items.iter().enumerate() {
                let y = vp.y + i as f32 * row_h - st.scroll_offset;
                if y + 38.0 < vp.y || y > vp.bottom() {
                    continue;
                }
                let preview: String = txt.replace('\n', " ").chars().take(36).collect();
                push_clipped_btn(
                    &mut st.hits,
                    18.0,
                    y,
                    342.0,
                    38.0,
                    Some(if *pinned { IC_PIN } else { IC_CLIP }),
                    preview,
                    if *pinned { "Kept".into() } else { String::new() },
                    st.clip_selected == i,
                    10.0,
                    vp,
                    PopAction::ClipSelect(i),
                );
            }
        }
        PopoverKind::AppContext => {
            if let Some(ref target) = st.app_context {
                push_btn(&mut st.hits, 14.0, 48.0, w - 28.0, 34.0, Some(IC_PLAY), "Switch to Window".into(), String::new(), true, 10.0, PopAction::AppFocus(target.hwnd));
                if !target.exe_path.is_empty() {
                    push_btn(&mut st.hits, 14.0, 88.0, w - 28.0, 34.0, Some(IC_ADD), "New Window".into(), String::new(), false, 10.0, PopAction::AppNewWindow(target.exe_path.clone()));
                    push_btn(&mut st.hits, 14.0, 128.0, w - 28.0, 34.0, Some(IC_SPARKLE), "Run as Administrator".into(), String::new(), false, 10.0, PopAction::AppRunAdmin(target.exe_path.clone()));
                    push_btn(&mut st.hits, 14.0, 168.0, w - 28.0, 34.0, Some(IC_FOLDER), "Open File Location".into(), String::new(), false, 10.0, PopAction::OpenProcFolder(target.exe_path.clone()));
                }
                let cy = if target.exe_path.is_empty() { 88.0 } else { 208.0 };
                push_btn(&mut st.hits, 14.0, cy, w - 28.0, 34.0, Some(IC_CLOSE), "Close Window".into(), String::new(), false, 10.0, PopAction::AppClose(target.hwnd));
            }
        }
    }
}

fn draw_hit_btn(p: &mut Painter, st: &PopState, pal: Palette, i: usize, b: &HitBtn) {
    let hov = st.hovered == Some(i);
    let r = rect(b.x, b.y, b.w, b.h);
    let show_fill = !b.borderless || hov || b.active;
    if show_fill && !(st.kind == PopoverKind::Disks && b.label.is_empty() && b.icon.is_none()) {
        // Decluttered Liquid Glass pills: whisper-soft fill with NO heavy wireframe box borders
        // except crisp specular highlight on active/hovered controls!
        let bg = if b.active {
            pal.accent.alpha(if hov { 0.36 } else { 0.25 })
        } else if hov {
            pal.raised
        } else {
            pal.card
        };
        p.fill(r, b.radius, bg);
        if b.active || hov {
            let border = if b.active {
                pal.accent.alpha(0.82)
            } else {
                pal.rim.alpha(0.55)
            };
            p.stroke(r, b.radius, 1.0, border);
        }
    } else if st.kind == PopoverKind::Disks && b.label.is_empty() && b.icon.is_none() && hov {
        p.stroke(r, b.radius, 1.3, pal.accent.alpha(0.80));
    }

    if b.h >= 76.0 {
        let icon_rc = rect(b.x + (b.w - 32.0) * 0.5, b.y + 10.0, 32.0, 32.0);
        if let Some(ref bmp) = b.bitmap {
            p.image_fit(bmp, icon_rc, 1.0);
        } else if let Some(ic) = b.icon {
            p.icon(ic, icon_rc, 22.0, pal.accent);
        }
        p.text(
            &b.label,
            rect(b.x + 4.0, b.y + 46.0, b.w - 8.0, b.h - 50.0),
            TextStyle {
                size: 10.4,
                weight: 600,
                align: Align::Center,
                color: pal.text,
                wrap: true,
            },
        );
        return;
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
        p.text(&b.label, rect(tx, b.y, (b.w - (tx - b.x) - 88.0).max(20.0), b.h), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: pal.text, wrap: false });
        p.text(&b.sub, rect(b.x + b.w - 86.0, b.y, 78.0, b.h), TextStyle { size: 10.2, weight: 600, align: Align::Right, color: pal.accent, wrap: false });
    } else if b.h >= 48.0 && b.icon.is_some() {
        if let Some(ic) = b.icon {
            p.icon(ic, rect(b.x, b.y + 5.0, b.w, 24.0), 14.5, if b.active { pal.accent } else { pal.text });
        }
        p.text(&b.label, rect(b.x + 4.0, b.y + 28.0, b.w - 8.0, 18.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: if b.active { pal.text } else { pal.dim }, wrap: false });
    } else if let Some(ic) = b.icon {
        p.icon(ic, rect(b.x + 8.0, b.y, 20.0, b.h), 12.5, if b.active { pal.accent } else { pal.dim });
        p.text(&b.label, rect(b.x + 30.0, b.y, b.w - 36.0, b.h), TextStyle { size: 11.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
    } else {
        p.text(&b.label, r, TextStyle { size: 11.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
    }
}

fn paint_popover(st: &PopState) {
    let pal = st.palette;
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, w, h, 22.0, pal, &st.data.cfg);

        match st.kind {
            PopoverKind::Disks => paint_disks(p, st, pal, w, h),
            PopoverKind::Memory => paint_memory(p, st, pal, w),
            PopoverKind::Processor => paint_processor(p, st, pal, w),
            PopoverKind::AiLimits => paint_ai_limits(p, st, pal, w, h),
            PopoverKind::HomePanel => paint_home(p, st, pal, w, h),
            PopoverKind::ScreenshotPreview => paint_screenshot_preview(p, st, pal, w, h),
            PopoverKind::StartSearch => paint_start(p, st, pal, w, h),
            PopoverKind::PowerMenu => paint_power_menu(p, pal, w),
            PopoverKind::QuickSettings => paint_quick_sliders(p, st, pal, w),
            PopoverKind::Calendar => paint_calendar(p, st, pal, w, h),
            PopoverKind::ActionCenter => paint_action_center(p, st, pal, w, h),
            PopoverKind::TrayManager => paint_tray_manager(p, st, pal, w, h),
            PopoverKind::Clipboard => paint_clipboard(p, st, pal, w, h),
            PopoverKind::AppContext => paint_app_context(p, st, pal, w),
        }

        // Draw clipped (scrolled) hit buttons FIRST inside their viewport clip, then fixed header/footer buttons ON TOP!
        for (i, b) in st.hits.iter().enumerate() {
            if let Some(vp) = b.clip_rect {
                p.clip(vp);
                draw_hit_btn(p, st, pal, i, b);
                p.unclip();
            }
        }
        for (i, b) in st.hits.iter().enumerate() {
            if b.clip_rect.is_none() {
                draw_hit_btn(p, st, pal, i, b);
            }
        }

        // Floating glass toast pill at top-center (NEVER overlaps footers, auto-clears in 2.4s!)
        if let Some((ref msg, ts)) = st.toast {
            if ts.elapsed() < Duration::from_millis(2600) {
                let tw = (msg.len() as f32 * 6.8 + 28.0).clamp(140.0, w - 36.0);
                let tr = rect((w - tw) * 0.5, 10.0, tw, 24.0);
                p.fill(tr, 12.0, if pal.dark { Color { r: 0.08, g: 0.05, b: 0.16, a: 0.92 } } else { Color::WHITE.alpha(0.95) });
                p.stroke(tr, 12.0, 1.0, pal.accent.alpha(0.85));
                p.text(msg, tr, TextStyle { size: 10.8, weight: 600, align: Align::Center, color: pal.text, wrap: false });
            }
        }
    });
}

fn paint_disks(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let total_free: f32 = st.data.drives.iter().map(|d| d.free_gb).sum();
    let total_cap: f32 = st.data.drives.iter().map(|d| d.total_gb).sum();
    p.text("Storage & Disks", rect(18.0, 14.0, 150.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(
        &format!("{} free / {}", format_gb(total_free), format_gb(total_cap)),
        rect(174.0, 16.0, w - 192.0, 22.0),
        TextStyle { size: 11.0, weight: 600, align: Align::Right, color: pal.dim, wrap: false },
    );

    let vp = rect(14.0, 50.0, w - 32.0, h - 102.0);
    p.clip(vp);
    let row_h = 74.0;
    for (i, d) in st.data.drives.iter().enumerate() {
        let y = vp.y + i as f32 * row_h - st.scroll_offset;
        if y + 66.0 < vp.y || y > vp.bottom() {
            continue;
        }
        let card = rect(18.0, y, w - 40.0, 66.0);
        p.fill(card, 13.0, pal.card);

        let pct = (d.used_fraction * 100.0).round() as u32;
        let col = if d.used_fraction >= 0.92 {
            pal.bad
        } else if d.used_fraction >= 0.82 {
            pal.warn
        } else {
            pal.accent
        };

        p.icon(IC_DISK, rect(28.0, y + 8.0, 22.0, 22.0), 14.5, col);
        // Zero horizontal overlap: left rect ends at w - 172, right rect starts at w - 166
        let right_w = 136.0;
        let name_w = (w - 54.0 - right_w - 36.0).max(80.0);
        p.text(
            &format!("{} ({})", d.label, d.letter),
            rect(54.0, y + 8.0, name_w, 20.0),
            TextStyle { size: 12.6, weight: 700, align: Align::Left, color: pal.text, wrap: false },
        );
        p.text(
            &format!("{pct}% • {}", d.drive_type),
            rect(w - right_w - 32.0, y + 9.0, right_w, 18.0),
            TextStyle { size: 10.6, weight: 600, align: Align::Right, color: col, wrap: false },
        );

        let bx = 30.0;
        let bw = w - 66.0;
        p.fill(rect(bx, y + 34.0, bw, 6.5), 3.25, pal.track);
        let fw = (bw * d.used_fraction).max(8.0);
        p.fill_gradient(rect(bx, y + 34.0, fw, 6.5), 3.25, &[(0.0, col.alpha(0.75)), (1.0, col)], true);

        p.text(
            &format!("{} used of {}", format_gb(d.used_gb), format_gb(d.total_gb)),
            rect(30.0, y + 45.0, 178.0, 16.0),
            TextStyle { size: 10.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
        );
        p.text(
            &format!("{} free", format_gb(d.free_gb)),
            rect(w - 150.0, y + 45.0, 118.0, 16.0),
            TextStyle { size: 10.6, weight: 600, align: Align::Right, color: pal.text, wrap: false },
        );
    }
    p.unclip();
    paint_scrollbar(p, pal, w - 12.0, vp.y, vp.h, st.scroll_offset, st.scroll_max);
}

fn paint_power_menu(p: &mut Painter, pal: Palette, w: f32) {
    p.text("Power Options", rect(18.0, 14.0, w - 60.0, 24.0), TextStyle { size: 14.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
}

fn paint_app_context(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    let title = st
        .app_context
        .as_ref()
        .map(|t| {
            let clean = if t.title.is_empty() { &t.process_name } else { &t.title };
            clean.chars().take(28).collect::<String>()
        })
        .unwrap_or_else(|| "Application".into());
    p.text(&title, rect(16.0, 14.0, w - 32.0, 22.0), TextStyle { size: 13.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.fill(rect(16.0, 40.0, w - 32.0, 0.75), 0.4, pal.line);
}

fn paint_quick_sliders(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    for sl in &st.sliders {
        let card = rect(sl.x, sl.y, sl.w, sl.h);
        p.fill(card, 13.0, pal.card);

        p.icon(sl.icon, rect(sl.x + 9.0, sl.y + 4.0, 18.0, 18.0), 12.5, pal.accent);
        p.text(&sl.label, rect(sl.x + 31.0, sl.y + 3.0, sl.w - 84.0, 20.0), TextStyle { size: 11.2, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        p.text(&format!("{}%", sl.pct), rect(sl.x + sl.w - 50.0, sl.y + 3.0, 38.0, 20.0), TextStyle { size: 11.2, weight: 700, align: Align::Right, color: pal.text, wrap: false });

        let tx = sl.x + 12.0;
        let tw = sl.w - 24.0;
        let ty = sl.y + 28.0;
        p.fill(rect(tx, ty, tw, 6.5), 3.25, pal.track);
        let fill_w = (tw * (sl.pct as f32 / 100.0)).max(8.0);
        p.fill_gradient(rect(tx, ty, fill_w, 6.5), 3.25, &[(0.0, pal.accent.alpha(0.75)), (1.0, pal.accent)], true);
        let kx = (tx + fill_w).clamp(tx + 6.0, tx + tw - 6.0);
        p.circle(kx, ty + 3.25, 6.0, Color::WHITE);
    }

    if st.quick_show_mixer && st.data.app_sessions.is_empty() {
        let disp_rows = if st.quick_show_all_displays {
            st.data.displays.len().clamp(1, 4)
        } else {
            st.data.displays.len().min(1)
        };
        let sy = 146.0 + disp_rows as f32 * 52.0 + 54.0;
        p.fill(rect(18.0, sy, w - 36.0, 52.0), 12.0, pal.card);
        p.text("No apps are currently playing audio", rect(24.0, sy + 14.0, w - 48.0, 24.0), TextStyle { size: 11.5, weight: 500, align: Align::Center, color: pal.dim, wrap: false });
    }
}

fn paint_memory(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Memory", rect(18.0, 14.0, 120.0, 24.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{:.1} GB / {:.1} GB", st.data.stats.ram_used_gb, st.data.stats.ram_total_gb), rect(126.0, 14.0, w - 144.0, 24.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false });

    let frac = (st.data.stats.ram_percent as f32 / 100.0).clamp(0.0, 1.0);
    let col = if st.data.stats.ram_percent >= 85 { pal.warn } else { pal.accent };
    p.fill(rect(18.0, 44.0, w - 36.0, 62.0), 14.0, pal.card);
    p.ring(48.0, 75.0, 19.0, 4.8, frac, col, pal.track);
    p.text(&format!("{}%", st.data.stats.ram_percent), rect(80.0, 50.0, 100.0, 26.0), TextStyle { size: 20.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text("in use", rect(80.0, 77.0, 100.0, 18.0), TextStyle { size: 11.2, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    p.text("Top memory processes", rect(18.0, 114.0, w - 36.0, 18.0), TextStyle { size: 11.2, weight: 600, align: Align::Left, color: pal.dim, wrap: false });
    let max_mb = st.data.top_ram.first().map(|x| x.mem_mb).unwrap_or(1024.0).max(1.0);
    for (i, proc) in st.data.top_ram.iter().take(6).enumerate() {
        let y = 138.0 + i as f32 * 36.0;
        let row_r = rect(18.0, y, w - 92.0, 32.0);
        p.fill(row_r, 10.0, pal.card);
        let bar_w = (row_r.w * (proc.mem_mb / max_mb)).clamp(12.0, row_r.w);
        p.fill(rect(18.0, y, bar_w, 32.0), 10.0, pal.accent.alpha(0.16));
        if let Some(Some(bmp)) = st.proc_icons.get(&proc.exe_path) {
            p.image_fit(bmp, rect(24.0, y + 6.0, 20.0, 20.0), 1.0);
        } else {
            p.icon(IC_APP_FALLBACK, rect(24.0, y + 6.0, 20.0, 20.0), 13.0, pal.accent);
        }
        p.text(&proc.name, rect(50.0, y + 5.0, (row_r.w - 114.0).max(40.0), 22.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        let lbl = if proc.mem_mb >= 1024.0 { format!("{:.1} GB", proc.mem_mb / 1024.0) } else { format!("{:.0} MB", proc.mem_mb) };
        p.text(&lbl, rect(18.0 + row_r.w - 72.0, y + 5.0, 64.0, 22.0), TextStyle { size: 11.2, weight: 600, align: Align::Right, color: pal.dim, wrap: false });
    }
}

fn paint_processor(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Processor", rect(18.0, 14.0, 140.0, 24.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

    p.fill(rect(18.0, 44.0, w - 36.0, 62.0), 14.0, pal.card);
    p.text(&format!("{:.0}%", st.data.stats.cpu_percent), rect(28.0, 50.0, 74.0, 48.0), TextStyle { size: 22.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.chart(rect(104.0, 54.0, w - 134.0, 42.0), &st.data.cpu_history, 2.0, pal.accent, true);

    p.text("Top CPU processes", rect(18.0, 114.0, w - 36.0, 18.0), TextStyle { size: 11.2, weight: 600, align: Align::Left, color: pal.dim, wrap: false });
    let max_cpu = st.data.top_cpu.first().map(|x| x.cpu_pct).unwrap_or(10.0).max(1.0);
    for (i, proc) in st.data.top_cpu.iter().take(6).enumerate() {
        let y = 138.0 + i as f32 * 36.0;
        let row_r = rect(18.0, y, w - 92.0, 32.0);
        p.fill(row_r, 10.0, pal.card);
        let bar_w = (row_r.w * (proc.cpu_pct / max_cpu)).clamp(8.0, row_r.w);
        p.fill(rect(18.0, y, bar_w, 32.0), 10.0, pal.accent.alpha(0.16));
        if let Some(Some(bmp)) = st.proc_icons.get(&proc.exe_path) {
            p.image_fit(bmp, rect(24.0, y + 6.0, 20.0, 20.0), 1.0);
        } else {
            p.icon(IC_APP_FALLBACK, rect(24.0, y + 6.0, 20.0, 20.0), 13.0, pal.accent);
        }
        p.text(&proc.name, rect(50.0, y + 5.0, (row_r.w - 104.0).max(40.0), 22.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        p.text(&format!("{:.1}%", proc.cpu_pct), rect(18.0 + row_r.w - 62.0, y + 5.0, 54.0, 22.0), TextStyle { size: 11.2, weight: 600, align: Align::Right, color: pal.dim, wrap: false });
    }
}

fn paint_ai_limits(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    p.text("AI limits", rect(18.0, 14.0, 90.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text("remaining quota • scroll", rect(94.0, 16.0, 210.0, 24.0), TextStyle { size: 11.2, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    if st.data.ai_accounts.is_empty() {
        p.fill(rect(18.0, 54.0, w - 36.0, 88.0), 14.0, pal.card);
        p.text("No local AI limit files detected yet.", rect(28.0, 74.0, w - 56.0, 24.0), TextStyle { size: 12.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
        p.text("Connect T3 Code, Codex, or custom JSON in Studio → AI Limits", rect(28.0, 100.0, w - 56.0, 22.0), TextStyle { size: 11.0, weight: 400, align: Align::Center, color: pal.dim, wrap: false });
        return;
    }

    let vp = rect(14.0, 50.0, w - 30.0, h - 66.0);
    p.clip(vp);
    let mut y = vp.y - st.scroll_offset;
    for acc in &st.data.ai_accounts {
        let card_h = 42.0 + acc.windows.len().max(1) as f32 * 40.0;
        if y + card_h >= vp.y && y <= vp.bottom() {
            let card_r = rect(18.0, y, w - 42.0, card_h);
            p.fill(card_r, 14.0, pal.card);

            let dot_col = if acc.min_left_pct() <= 25.0 { pal.warn } else { pal.accent };
            p.circle(32.0, y + 19.0, 4.5, dot_col);
            p.text(&acc.name, rect(44.0, y + 8.0, w - 100.0, 22.0), TextStyle { size: 13.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

            for (wi, win) in acc.windows.iter().enumerate() {
                let wy = y + 36.0 + wi as f32 * 40.0;
                // Strictly non-overlapping label (30..146) and reset+pct (152..w-36)
                p.text(&win.label, rect(30.0, wy, 116.0, 18.0), TextStyle { size: 11.3, weight: 600, align: Align::Left, color: pal.dim, wrap: false });
                p.text(&format!("{}  {:.0}%", win.reset_text, win.left_pct), rect(152.0, wy, (w - 188.0).max(80.0), 18.0), TextStyle { size: 11.3, weight: 600, align: Align::Right, color: pal.text, wrap: false });
                let bx = 30.0;
                let bw = w - 66.0;
                p.fill(rect(bx, wy + 22.0, bw, 6.5), 3.25, pal.track);
                let fw = (bw * (win.left_pct / 100.0)).max(5.0);
                let bar_col = if win.left_pct <= 25.0 { pal.warn } else { pal.accent };
                p.fill_gradient(rect(bx, wy + 22.0, fw, 6.5), 3.25, &[(0.0, bar_col.alpha(0.75)), (1.0, bar_col)], true);
                // Real even-pace marker tick (omitted when unknown — NEVER hardcoded to 50%!)
                if let Some(pace) = win.pace_fraction {
                    let pace_x = bx + bw * pace.clamp(0.02, 0.98);
                    p.fill(rect(pace_x - 1.0, wy + 20.0, 2.0, 10.5), 1.0, pal.text.alpha(0.60));
                }
            }
        }
        y += card_h + 12.0;
    }
    p.unclip();
    paint_scrollbar(p, pal, w - 12.0, vp.y, vp.h, st.scroll_offset, st.scroll_max);
}

fn paint_screenshot_preview(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let img_r = st.shot_image_rect;
    p.fill(img_r, 15.0, pal.card);

    let mut dim_txt = "No recent screenshot".to_string();
    if let Some((ref bmp, ow, oh)) = st.shot_bitmap {
        // Edge-to-edge rounded glass preview (zero opaque dark box letterbox!)
        p.clip(img_r);
        p.image_fit(bmp, img_r, 1.0);
        p.unclip();
        p.stroke(img_r, 15.0, 1.0, pal.rim.alpha(0.45));
        dim_txt = format!("{ow} × {oh} px");
    } else {
        p.icon(IC_CAM, img_r, 34.0, pal.dim);
    }

    if st.shot_hovered && st.shot_bitmap.is_some() {
        let ov_r = rect(img_r.x + 12.0, img_r.y + img_r.h - 38.0, img_r.w - 24.0, 28.0);
        p.fill(ov_r, 14.0, Color { r: 0.06, g: 0.04, b: 0.14, a: 0.80 });
        p.stroke(ov_r, 14.0, 0.9, Color::WHITE.alpha(0.35));
        p.text(
            "Drag image into any app • Copy puts real image on clipboard",
            ov_r,
            TextStyle { size: 10.2, weight: 600, align: Align::Center, color: Color::WHITE, wrap: false },
        );
    }

    let fname = st
        .shot_path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("Screenshot");
    let short_n: String = fname.chars().take(24).collect();
    p.text(&short_n, rect(16.0, h - 50.0, w - 184.0, 20.0), TextStyle { size: 12.2, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{dim_txt} • Drag it anywhere"), rect(16.0, h - 30.0, w - 184.0, 18.0), TextStyle { size: 10.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
}

fn paint_home(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let hp = &st.data.cfg.home_panel;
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
    p.text(&heading, rect(18.0, 14.0, w - 150.0, 26.0), TextStyle { size: 16.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(
        &format_hm(lt.wHour, lt.wMinute, st.data.cfg.clock_24h),
        rect(w - 134.0, 12.0, 82.0, 30.0),
        TextStyle { size: 17.0, weight: 700, align: Align::Right, color: pal.text, wrap: false },
    );

    let sub_line = match &st.data.timer {
        TimerState::Running { end, label, .. } => {
            let rem = end.saturating_duration_since(Instant::now()).as_secs();
            format!("{label}: alerts quiet  •  {:02}:{:02} left", rem / 60, rem % 60)
        }
        TimerState::Paused { remaining_secs, label, .. } => {
            format!("{label} paused  •  {:02}:{:02} remaining", remaining_secs / 60, remaining_secs % 60)
        }
        TimerState::Done { label, .. } => format!("{label} complete!"),
        TimerState::Idle => format!(
            "{} {}, {}  •  Boot {}ms • {} free",
            month_name(lt.wMonth as u32),
            lt.wDay,
            lt.wYear,
            st.data.startup_ms,
            format_gb(st.data.disk.free_gb)
        ),
    };
    p.text(&sub_line, rect(18.0, 42.0, w - 36.0, 18.0), TextStyle { size: 11.2, weight: 600, align: Align::Left, color: pal.dim, wrap: false });

    let mut cy = 68.0;
    if hp.music {
        let mcard = rect(18.0, cy, w - 36.0, 94.0);
        p.fill_gradient(mcard, 15.0, &[(0.0, pal.accent.alpha(0.22)), (1.0, pal.card)], true);
        let (mt, ma, is_playing) = match &st.data.media {
            Some(m) => (m.title.as_str(), if m.artist.is_empty() { "Now Playing" } else { m.artist.as_str() }, m.is_playing),
            None => ("Nothing Playing", "Press Play to control active media", false),
        };
        p.text(mt, rect(28.0, cy + 8.0, w - 120.0, 22.0), TextStyle { size: 13.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
        p.text(ma, rect(28.0, cy + 30.0, w - 120.0, 18.0), TextStyle { size: 11.2, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

        // Live WASAPI audio-reactive wave bars (responds even at quiet volume!)
        let peak_boost = if st.data.audio_peak > 0.002 {
            st.data.audio_peak.powf(0.50).clamp(0.18, 1.0)
        } else if is_playing {
            0.42
        } else {
            0.0
        };
        let phase = (lt.wMilliseconds as f32 / 1000.0 + lt.wSecond as f32) * 5.2;
        for bi in 0..5usize {
            let bx = w - 68.0 + bi as f32 * 7.0;
            let bh = if peak_boost > 0.01 {
                let wave = 0.45 + 0.55 * (phase + bi as f32 * 1.15).sin().abs();
                (5.0 + peak_boost * wave * 24.0).clamp(5.0, 29.0)
            } else {
                4.0
            };
            p.fill(rect(bx, cy + 46.0 - bh, 4.0, bh), 2.0, if peak_boost > 0.01 { pal.accent } else { pal.track });
        }
        cy += 104.0;
    }

    if hp.timer_focus {
        cy += 44.0;
    }
    let has_tabs = hp.stash || hp.todo || hp.notifications;
    if has_tabs {
        cy += 38.0;
    }

    let list_top = cy;
    let list_bottom = if hp.calendar { h - 134.0 } else { h - 18.0 };
    if has_tabs {
        let vp = rect(14.0, list_top, w - 32.0, (list_bottom - list_top).max(40.0));
        if st.home_tab == 2 {
            if st.data.notifications.is_empty() {
                p.fill(rect(18.0, list_top, w - 36.0, vp.h), 13.0, pal.card);
                p.icon(IC_BELL, rect(18.0, list_top + 32.0, w - 36.0, 26.0), 20.0, pal.dim);
                p.text("All caught up — no notifications", rect(18.0, list_top + 64.0, w - 36.0, 20.0), TextStyle { size: 12.0, weight: 600, align: Align::Center, color: pal.dim, wrap: false });
            } else {
                p.clip(vp);
                let row_h = 54.0;
                for (i, n) in st.data.notifications.iter().enumerate() {
                    let y = list_top + i as f32 * row_h - st.scroll_offset;
                    if y + 48.0 < vp.y || y > vp.bottom() {
                        continue;
                    }
                    let r = rect(18.0, y, w - 42.0, 48.0);
                    p.fill(r, 11.0, pal.card);
                    p.text(&format!("{} • {}", n.app, n.time_label), rect(28.0, y + 5.0, w - 110.0, 16.0), TextStyle { size: 10.2, weight: 600, align: Align::Left, color: pal.accent, wrap: false });
                    p.text(&n.title, rect(28.0, y + 20.0, w - 110.0, 20.0), TextStyle { size: 11.8, weight: 600, align: Align::Left, color: pal.text, wrap: false });
                }
                p.unclip();
            }
        } else if st.home_tab == 0 && st.data.screenshots.is_empty() {
            p.fill(rect(18.0, list_top, w - 36.0, vp.h), 13.0, pal.card);
            p.text("No recent screenshots yet — press Win+Shift+S", rect(18.0, list_top + 54.0, w - 36.0, 22.0), TextStyle { size: 11.5, weight: 500, align: Align::Center, color: pal.dim, wrap: false });
        }
        let sb_h = if st.home_tab == 1 { (vp.h - 40.0).max(24.0) } else { vp.h };
        paint_scrollbar(p, pal, w - 12.0, list_top, sb_h, st.scroll_offset, st.scroll_max);
    }

    // Bottom Calendar + exact date-filtered Agenda section (fixed month/year rollover math!)
    if hp.calendar {
        let ccard = rect(18.0, h - 122.0, w - 36.0, 106.0);
        p.fill(ccard, 14.0, pal.card);
        let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let today_idx = if lt.wDayOfWeek == 0 { 6 } else { (lt.wDayOfWeek - 1) as usize };
        let dw = (ccard.w - 12.0) / 7.0;
        for (i, d) in days.iter().enumerate() {
            let dx = ccard.x + 6.0 + i as f32 * dw;
            if i == today_idx {
                p.fill(rect(dx + 3.0, ccard.y + 6.0, dw - 6.0, 48.0), 10.0, pal.accent.alpha(0.28));
                p.stroke(rect(dx + 3.0, ccard.y + 6.0, dw - 6.0, 48.0), 10.0, 1.0, pal.accent.alpha(0.75));
            }
            p.text(d, rect(dx, ccard.y + 8.0, dw, 18.0), TextStyle { size: 10.2, weight: 600, align: Align::Center, color: if i == today_idx { pal.accent } else { pal.dim }, wrap: false });
            let (_, _, day_num) = offset_calendar_date(
                lt.wYear as i32,
                lt.wMonth as u32,
                lt.wDay as i32,
                i as i32 - today_idx as i32,
            );
            p.text(&day_num.to_string(), rect(dx, ccard.y + 27.0, dw, 22.0), TextStyle { size: 12.5, weight: 700, align: Align::Center, color: pal.text, wrap: false });
        }
        p.fill(rect(ccard.x + 12.0, ccard.y + 60.0, ccard.w - 24.0, 0.75), 0.4, pal.line);
        let today_ev = st.data.cfg.calendar_events.iter().find(|e| {
            e.year == lt.wYear as i32 && e.month == lt.wMonth as u32 && e.day == lt.wDay as u32
        });
        if let Some(ev) = today_ev {
            p.text(&format!("{}  •  {}", ev.time, ev.title), rect(ccard.x + 14.0, ccard.y + 70.0, ccard.w - 28.0, 22.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        } else {
            p.text("Nothing planned today", rect(ccard.x + 12.0, ccard.y + 70.0, ccard.w - 24.0, 22.0), TextStyle { size: 12.0, weight: 500, align: Align::Center, color: pal.dim, wrap: false });
        }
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
    let right_hint = if !q.is_empty() {
        format!("{match_count} matches • Arrows + Enter")
    } else if st.start_show_all {
        "Scroll wheel or Arrows to browse all apps".into()
    } else {
        "Win key • Click All Apps to scroll full catalog".into()
    };
    p.text(&right_hint, rect(w - 340.0, 66.0, 320.0, 22.0), TextStyle { size: 11.0, weight: 500, align: Align::Right, color: pal.dim, wrap: false });

    paint_scrollbar(p, pal, w - 12.0, 98.0, h - 160.0, st.scroll_offset, st.scroll_max);

    p.fill(rect(20.0, h - 56.0, w - 40.0, 0.75), 0.4, pal.line);
    p.circle(34.0, h - 30.0, 13.0, pal.accent.alpha(0.26));
    p.icon(IC_USER, rect(21.0, h - 43.0, 26.0, 26.0), 13.0, pal.accent);
    let user_lbl = match st.data.cfg.user_name.as_str() {
        "" | "HP" | "User" | "Admin" | "Administrator" => "Glaze Start",
        name => name,
    };
    p.text(user_lbl, rect(54.0, h - 43.0, 200.0, 26.0), TextStyle { size: 12.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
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
    p.text(
        &format_hms(lt.wHour, lt.wMinute, lt.wSecond, st.data.cfg.clock_24h),
        rect(18.0, 14.0, w - 36.0, 42.0),
        TextStyle { size: 30.0, weight: 700, align: Align::Left, color: pal.text, wrap: false },
    );
    p.text(
        &format!("{dow}, {month_full} {}, {}", lt.wDay, lt.wYear),
        rect(18.0, 58.0, w - 36.0, 20.0),
        TextStyle { size: 12.5, weight: 600, align: Align::Left, color: pal.accent, wrap: false },
    );
    p.fill(rect(18.0, 88.0, w - 36.0, 0.75), 0.4, pal.line);

    p.text(
        &format!("{} {}", month_name(st.cal_month), st.cal_year),
        rect(18.0, 102.0, 200.0, 26.0),
        TextStyle { size: 13.5, weight: 700, align: Align::Left, color: pal.text, wrap: false },
    );

    let cell_w = (w - 36.0) / 7.0;
    for (i, d) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
        p.text(
            d,
            rect(18.0 + i as f32 * cell_w, 136.0, cell_w, 20.0),
            TextStyle { size: 11.0, weight: 600, align: Align::Center, color: pal.dim, wrap: false },
        );
    }

    // Distinct subtle accent ring around Today even when another day is selected!
    let is_cur_month = st.cal_year == lt.wYear as i32 && st.cal_month == lt.wMonth as u32;
    if is_cur_month && lt.wDay as u32 != st.cal_selected_day {
        let (first_wd, _) = month_layout(st.cal_year, st.cal_month);
        let idx = first_wd + (lt.wDay as usize).saturating_sub(1);
        let col = idx % 7;
        let row = idx / 7;
        let tr = rect(18.0 + col as f32 * cell_w + 2.0, 162.0 + row as f32 * 30.0, cell_w - 4.0, 27.0);
        p.stroke(tr, 8.0, 1.3, pal.accent.alpha(0.75));
    }

    let ay = 354.0;
    p.fill(rect(18.0, ay, w - 36.0, 96.0), 13.0, pal.card);
    p.text(
        &format!("Agenda • {} {}", month_name(st.cal_month), st.cal_selected_day),
        rect(28.0, ay + 8.0, w - 56.0, 20.0),
        TextStyle { size: 11.5, weight: 700, align: Align::Left, color: pal.dim, wrap: false },
    );
    let day_events: Vec<&win10ui_core::config::CalendarEvent> = st
        .data
        .cfg
        .calendar_events
        .iter()
        .filter(|e| e.year == st.cal_year && e.month == st.cal_month && e.day == st.cal_selected_day)
        .take(2)
        .collect();
    if !day_events.is_empty() {
        for (i, ev) in day_events.iter().enumerate() {
            let ty = ay + 34.0 + i as f32 * 24.0;
            p.circle(36.0, ty + 9.0, 3.0, pal.accent);
            p.text(&format!("{}  •  {}", ev.time, ev.title), rect(46.0, ty, w - 72.0, 20.0), TextStyle { size: 11.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        }
    } else {
        let pending: Vec<&TodoItem> = if is_cur_month && st.cal_selected_day == lt.wDay as u32 {
            st.data.cfg.todo_items.iter().filter(|t| !t.done).take(2).collect()
        } else {
            Vec::new()
        };
        if pending.is_empty() {
            p.text("Nothing planned", rect(28.0, ay + 44.0, w - 56.0, 22.0), TextStyle { size: 12.0, weight: 500, align: Align::Center, color: pal.dim, wrap: false });
        } else {
            for (i, td) in pending.iter().enumerate() {
                let ty = ay + 34.0 + i as f32 * 24.0;
                p.circle(36.0, ty + 9.0, 3.0, pal.accent);
                p.text(&td.text, rect(46.0, ty, w - 72.0, 20.0), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: pal.text, wrap: false });
            }
        }
    }
}

fn paint_action_center(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    p.text("Notifications", rect(18.0, 14.0, 160.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });

    let qy = h - 170.0;
    let vp = rect(14.0, 54.0, w - 32.0, qy - 82.0);
    if st.data.notifications.is_empty() {
        p.fill(rect(18.0, vp.y, w - 36.0, vp.h), 14.0, pal.card);
        p.icon(IC_BELL, rect(18.0, vp.y + vp.h * 0.30, w - 36.0, 32.0), 24.0, pal.dim);
        p.text("No new notifications", rect(18.0, vp.y + vp.h * 0.45, w - 36.0, 22.0), TextStyle { size: 13.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
        p.text(
            if st.data.cfg.dnd { "Focus Assist is on — alerts silenced" } else { "Timers, AI alerts & shell notifications appear here" },
            rect(28.0, vp.y + vp.h * 0.56, w - 56.0, 20.0),
            TextStyle { size: 11.0, weight: 400, align: Align::Center, color: pal.dim, wrap: false },
        );
    } else {
        p.clip(vp);
        let row_h = 64.0;
        for (i, n) in st.data.notifications.iter().enumerate() {
            let ny = vp.y + i as f32 * row_h - st.scroll_offset;
            if ny + 56.0 < vp.y || ny > vp.bottom() {
                continue;
            }
            let nr = rect(18.0, ny, w - 42.0, 56.0);
            p.fill(nr, 12.0, pal.card);
            p.text(&format!("{} • {}", n.app, n.time_label), rect(28.0, ny + 6.0, w - 96.0, 16.0), TextStyle { size: 10.5, weight: 600, align: Align::Left, color: pal.accent, wrap: false });
            p.text(&n.title, rect(28.0, ny + 21.0, w - 96.0, 16.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
            p.text(&n.body, rect(28.0, ny + 36.0, w - 68.0, 16.0), TextStyle { size: 10.5, weight: 400, align: Align::Left, color: pal.dim, wrap: false });
        }
        p.unclip();
        paint_scrollbar(p, pal, w - 12.0, vp.y, vp.h, st.scroll_offset, st.scroll_max);
    }

    p.text("Quick Actions", rect(18.0, qy - 22.0, 160.0, 18.0), TextStyle { size: 11.2, weight: 700, align: Align::Left, color: pal.dim, wrap: false });
}

fn paint_tray_manager(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    p.text("Background Processes & Tray", rect(18.0, 14.0, w - 120.0, 26.0), TextStyle { size: 14.5, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(&format!("{} active", st.data.background_apps.len()), rect(w - 110.0, 16.0, 92.0, 22.0), TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false });

    let vp = rect(14.0, 52.0, w - 32.0, h - 106.0);
    p.clip(vp);
    let row_h = 48.0;
    for (i, app) in st.data.background_apps.iter().enumerate() {
        let ry = vp.y + i as f32 * row_h - st.scroll_offset;
        if ry + 42.0 < vp.y || ry > vp.bottom() {
            continue;
        }
        let rr = rect(18.0, ry, w - 40.0, 42.0);
        p.fill(rr, 11.0, pal.card);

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
        p.text(&title, rect(60.0, ry + 5.0, w - 216.0, 18.0), TextStyle { size: 12.0, weight: 600, align: Align::Left, color: pal.text, wrap: false });
        let mem_s = if app.mem_mb >= 1024.0 {
            format!("{:.1} GB RAM • PID {}", app.mem_mb / 1024.0, app.pid)
        } else {
            format!("{:.0} MB RAM • PID {}", app.mem_mb, app.pid)
        };
        p.text(&mem_s, rect(60.0, ry + 22.0, w - 216.0, 16.0), TextStyle { size: 10.5, weight: 400, align: Align::Left, color: pal.dim, wrap: false });
    }
    p.unclip();
    paint_scrollbar(p, pal, w - 12.0, vp.y, vp.h, st.scroll_offset, st.scroll_max);
}

fn paint_clipboard(p: &mut Painter, st: &PopState, pal: Palette, w: f32, h: f32) {
    let items = filtered_clips(st);

    // Inline search box indicator right of filter tabs (leaves clean room for Clear + Close)
    let sbox = rect(280.0, 16.0, w - 404.0, 28.0);
    p.fill(sbox, 9.0, pal.card);
    p.icon(IC_SEARCH, rect(sbox.x + 8.0, sbox.y, 18.0, sbox.h), 11.5, pal.dim);
    let q_lbl = if st.clip_query.is_empty() {
        "Type to filter clipboard…".to_string()
    } else {
        format!("{}|", st.clip_query)
    };
    p.text(&q_lbl, rect(sbox.x + 28.0, sbox.y, sbox.w - 36.0, sbox.h), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: if st.clip_query.is_empty() { pal.dim } else { pal.text }, wrap: false });

    paint_scrollbar(p, pal, 366.0, 54.0, h - 94.0, st.scroll_offset, st.scroll_max);

    let rx = 384.0;
    let rw = w - rx - 18.0;
    let preview_box = rect(rx, 54.0, rw, h - 150.0);
    p.fill(preview_box, 14.0, pal.card);

    if let Some((txt, _)) = items.get(st.clip_selected) {
        if let Some((r, g, b)) = parse_hex_rgb(txt.trim()) {
            p.fill(rect(rx + 18.0, 72.0, rw - 36.0, 106.0), 12.0, Color { r, g, b, a: 1.0 });
            p.text(txt.trim(), rect(rx + 18.0, 192.0, rw - 36.0, 26.0), TextStyle { size: 16.0, weight: 700, align: Align::Center, color: pal.text, wrap: false });
        } else {
            let shown: String = txt.chars().take(640).collect();
            p.text(&shown, rect(rx + 14.0, 66.0, rw - 28.0, preview_box.h - 24.0), TextStyle { size: 12.2, weight: 400, align: Align::Left, color: pal.text, wrap: true });
        }
    } else {
        p.text("Nothing matched", rect(rx + 14.0, 150.0, rw - 28.0, 26.0), TextStyle { size: 13.0, weight: 600, align: Align::Center, color: pal.dim, wrap: false });
    }

    p.text(
        &format!("Type to filter  •  ↑↓ Browse  •  Enter Copy  •  Del Remove  •  Esc Close  •  {} items", items.len()),
        rect(18.0, h - 28.0, w - 36.0, 20.0),
        TextStyle { size: 10.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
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

fn month_layout(year: i32, month: u32) -> (usize, u32) {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let sun0 = ((y + y / 4 - y / 100 + y / 400 + t[(month.clamp(1, 12) - 1) as usize] + 1) % 7 + 7) % 7;
    let mon0 = if sun0 == 0 { 6 } else { (sun0 - 1) as usize };
    (mon0, days_in_month(year, month))
}

fn apply_slider_drag(st: &mut PopState, sl: DragSlider, x: f32, force_commit: bool) {
    match sl {
        DragSlider::Volume(sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(0.0, 100.0) as u32;
            let _ = execute_action(st, PopAction::SetVolume(pct));
        }
        DragSlider::AppVolume(idx, pid, sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(0.0, 100.0) as u32;
            if let Some(s) = st.data.app_sessions.get_mut(idx) {
                s.volume_percent = pct;
            }
            let _ = execute_action(st, PopAction::SetAppVolume(pid, pct));
        }
        DragSlider::Brightness(idx, hmon, sx, sw) => {
            let pct = (((x - sx) / sw) * 100.0).round().clamp(10.0, 100.0) as u32;
            if let Some(d) = st.data.displays.get_mut(idx) {
                d.brightness_pct = pct;
            }
            // Debounce DDC/CI I2C writes to 45 ms during smooth dragging
            let ready = force_commit
                || st
                    .last_ddc_write
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(45));
            if ready {
                st.last_ddc_write = Some(Instant::now());
                let _ = execute_action(st, PopAction::SetBrightness(hmon, pct));
            } else {
                rebuild_hits(st);
            }
        }
    }
}

enum PopPost {
    Stay,
    CloseOnly,
    CloseAndStudio,
    CloseAndPalette(String),
    CloseAndPowerMenu(PopoverAnchor, Palette, PopoverData),
    CloseAndScreenshot(PathBuf, PopoverAnchor, Palette, PopoverData),
    AppFocus(isize),
    AppNewWindow(String),
    AppClose(isize),
}

fn persist_todos(cfg: &mut Config) {
    cfg.todos = cfg.todo_items.iter().map(|t| t.text.clone()).collect();
    let _ = config_io::save_config(cfg);
}

fn execute_action(st: &mut PopState, act: PopAction) -> PopPost {
    match act {
        PopAction::Close => return PopPost::CloseOnly,
        PopAction::OpenStudio => return PopPost::CloseAndStudio,
        PopAction::OpenPalette(q) => return PopPost::CloseAndPalette(q),
        PopAction::OpenPowerMenu => {
            return PopPost::CloseAndPowerMenu(st.anchor, st.palette, st.data.clone());
        }
        PopAction::OpenScreenshot(path) => {
            return PopPost::CloseAndScreenshot(path, st.anchor, st.palette, st.data.clone());
        }
        PopAction::MediaPrev => audio::media_prev(),
        PopAction::MediaPlayPause => audio::media_play_pause(),
        PopAction::MediaNext => audio::media_next(),
        PopAction::FocusMediaPlayer => {
            if audio::focus_active_audio_app() {
                return PopPost::CloseOnly;
            }
            set_toast(st, "No active media player window found");
        }
        PopAction::StartTimer(mins, lbl) => {
            bar::trigger_timer_from_palette(mins, lbl);
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
        }
        PopAction::ToggleFocusTile => {
            if matches!(st.data.timer, TimerState::Idle | TimerState::Done { .. }) {
                let mins = st.data.cfg.home_panel.focus_minutes;
                bar::trigger_timer_from_palette(mins, "Focus".into());
            } else {
                bar::stop_timer();
            }
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
        }
        PopAction::PauseResumeTimer => {
            bar::pause_or_resume_timer();
            st.data.timer = bar::current_timer_state();
            rebuild_hits(st);
        }
        PopAction::RestartTimer => {
            // Preserve the current timer's original total duration & label!
            let (mins, lbl) = match &st.data.timer {
                TimerState::Running { total_secs, label, .. }
                | TimerState::Paused { total_secs, label, .. } => {
                    ((*total_secs / 60).max(1) as u32, label.clone())
                }
                TimerState::Done { label, .. } => {
                    (st.data.cfg.home_panel.focus_minutes, label.clone())
                }
                TimerState::Idle => (st.data.cfg.home_panel.focus_minutes, "Focus".into()),
            };
            bar::trigger_timer_from_palette(mins, lbl);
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
            st.scroll_offset = 0.0;
            st.todo_input_active = t == 1;
            rebuild_hits(st);
        }
        PopAction::TodoFocusInput => {
            st.todo_input_active = true;
            rebuild_hits(st);
        }
        PopAction::TodoSubmit => {
            let txt = st.todo_draft.trim().to_string();
            if !txt.is_empty() {
                let lt = unsafe { GetLocalTime() };
                // Natural-language event scheduling ("Dentist tomorrow 3pm" -> Calendar Event + Pill countdown!)
                if let Some(ev) = win10ui_core::parse_natural_event(
                    &txt,
                    lt.wYear as i32,
                    lt.wMonth as u32,
                    lt.wDay as u32,
                ) {
                    let next_ev_id = st.data.cfg.calendar_events.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                    st.data.cfg.calendar_events.push(win10ui_core::CalendarEvent {
                        id: next_ev_id,
                        year: ev.year,
                        month: ev.month,
                        day: ev.day,
                        time: ev.time_label.clone(),
                        title: ev.title.clone(),
                    });
                    st.todo_draft.clear();
                    persist_todos(&mut st.data.cfg);
                    set_toast(st, format!("Scheduled '{}' at {}", ev.title, ev.time_label));
                    rebuild_hits(st);
                } else {
                    let next_id = st.data.cfg.todo_items.iter().map(|t| t.id).max().unwrap_or(0) + 1;
                    st.data.cfg.todo_items.insert(0, TodoItem { id: next_id, text: txt, done: false });
                    st.todo_draft.clear();
                    persist_todos(&mut st.data.cfg);
                    set_toast(st, "To-do added");
                    rebuild_hits(st);
                }
            } else {
                st.todo_input_active = true;
                set_toast(st, "Type a task or 'Dentist tomorrow 3pm' & press Enter");
                rebuild_hits(st);
            }
        }
        PopAction::TodoToggle(id) => {
            if let Some(item) = st.data.cfg.todo_items.iter_mut().find(|t| t.id == id) {
                item.done = !item.done;
            }
            persist_todos(&mut st.data.cfg);
            rebuild_hits(st);
        }
        PopAction::TodoDelete(id) => {
            st.data.cfg.todo_items.retain(|t| t.id != id);
            persist_todos(&mut st.data.cfg);
            set_toast(st, "To-do removed");
            rebuild_hits(st);
        }
        PopAction::StartToggleAllApps(all) => {
            st.start_show_all = all;
            st.start_selected = 0;
            st.scroll_offset = 0.0;
            rebuild_hits(st);
        }
        PopAction::CopyText(txt) => {
            let _ = clipboard::set_clipboard_text(&txt);
            set_toast(st, "Copied to clipboard");
        }
        PopAction::CopyShotImage(path) => {
            if clipboard::set_clipboard_image_from_file(&path) {
                set_toast(st, "Image copied to clipboard");
            } else {
                let _ = clipboard::set_clipboard_text(&path.to_string_lossy());
                set_toast(st, "Copied screenshot path");
            }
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
        PopAction::ToggleMixer => {
            st.quick_show_mixer = !st.quick_show_mixer;
            if st.quick_show_mixer {
                st.data.app_sessions = audio::list_app_sessions();
            }
            resize_popover_if_needed(st);
            rebuild_hits(st);
        }
        PopAction::ToggleAppMute(pid) => {
            let _ = audio::toggle_app_session_mute(pid);
            st.data.app_sessions = audio::list_app_sessions();
            if let Some(s) = st.data.app_sessions.iter().find(|s| s.pid == pid) {
                bar::update_cached_session(pid, Some(s.volume_percent), Some(s.muted));
            }
            rebuild_hits(st);
        }
        PopAction::SetAppVolume(pid, pct) => {
            let _ = audio::set_app_session_volume(pid, pct);
            bar::update_cached_session(pid, Some(pct), None);
            rebuild_hits(st);
        }
        PopAction::ToggleAllDisplays => {
            st.quick_show_all_displays = !st.quick_show_all_displays;
            resize_popover_if_needed(st);
            rebuild_hits(st);
        }
        PopAction::SetBrightness(hmon, pct) => {
            let actual = brightness::set_monitor_brightness(hmon, pct).unwrap_or(pct);
            if let Some(d) = st.data.displays.iter_mut().find(|d| d.hmon == hmon) {
                d.brightness_pct = actual;
            }
            bar::update_cached_brightness(hmon, actual);
            rebuild_hits(st);
        }
        PopAction::ToggleTheme => {
            let mut cfg = config_io::load_or_create_config();
            if !st.palette.dark {
                cfg.glass.mode = ThemeMode::Dark;
                cfg.glass.palette_preset = ColorPalettePreset::LiquidPink;
            } else {
                cfg.glass.mode = ThemeMode::Light;
                cfg.glass.palette_preset = ColorPalettePreset::PinkQuartz;
            }
            let _ = config_io::save_config(&cfg);
            st.data.cfg = cfg;
            // Immediately restyle this popover without waiting for the 1s bar tick!
            st.palette = build_glaze_palette(&st.data.cfg, bar::wallpaper_accent_cached());
            let live = !matches!(st.data.cfg.glass.backdrop, BackdropMode::Solid);
            let shadow_s = if st.data.cfg.glass.shadow_enabled { st.data.cfg.glass.shadow_strength } else { 0.0 };
            st.surface.restyle_with_blur(&st.palette, live, shadow_s, st.data.cfg.glass.blur_radius);
            rebuild_hits(st);
        }
        PopAction::ToggleDnd => {
            let mut cfg = config_io::load_or_create_config();
            cfg.dnd = !cfg.dnd;
            let _ = config_io::save_config(&cfg);
            st.data.cfg = cfg;
            rebuild_hits(st);
        }
        PopAction::CleanClipText(txt) => {
            let cleaned = smart_paste(&txt, SmartPasteMode::StripUrlTrackers);
            let _ = clipboard::set_clipboard_text(&cleaned);
            set_toast(st, "Cleaned URL copied to clipboard");
        }
        PopAction::PickColor => {
            // Briefly hide QuickSettings so eyedropper samples the real desktop pixel beneath (NOT our own button!)
            unsafe {
                let _ = ShowWindow(st.hwnd, SW_HIDE);
            }
            std::thread::sleep(Duration::from_millis(80));
            let picked = eyedropper::pick_color_at_cursor();
            unsafe {
                let _ = ShowWindow(st.hwnd, SW_SHOWNOACTIVATE);
            }
            if let Some(hex) = picked {
                let _ = clipboard::set_clipboard_text(&hex);
                set_toast(st, format!("Picked {hex} → copied"));
            }
        }
        PopAction::OpenUri(uri) => {
            open_shell_target(&uri);
            return PopPost::CloseOnly;
        }
        PopAction::LaunchApp(app) => {
            open_shell_target(&app);
            return PopPost::CloseOnly;
        }
        PopAction::Power(op) => match op {
            PowerOp::Lock => {
                let _ = std::process::Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).spawn();
                return PopPost::CloseOnly;
            }
            PowerOp::Sleep => {
                // Real Win32 SetSuspendState(hibernate=false, force=false, wakeup_events_disabled=false)
                unsafe {
                    let _ = SetSuspendState(false, false, false);
                }
                return PopPost::CloseOnly;
            }
            PowerOp::Hibernate => {
                let _ = std::process::Command::new("shutdown.exe").args(["/h"]).spawn();
                return PopPost::CloseOnly;
            }
            PowerOp::SignOut => {
                let _ = std::process::Command::new("shutdown.exe").args(["/l"]).spawn();
                return PopPost::CloseOnly;
            }
            PowerOp::Restart => {
                let shift = unsafe { (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
                if st.confirm_power == Some(PowerOp::Restart) {
                    if st.restart_winre || shift {
                        let _ = std::process::Command::new("shutdown.exe").args(["/r", "/o", "/t", "0"]).spawn();
                    } else {
                        let _ = std::process::Command::new("shutdown.exe").args(["/r", "/t", "0"]).spawn();
                    }
                    return PopPost::CloseOnly;
                } else {
                    st.confirm_power = Some(PowerOp::Restart);
                    st.restart_winre = shift;
                    set_toast(st, if shift { "Click again → WinRE Restart" } else { "Click again to confirm Restart" });
                    rebuild_hits(st);
                }
            }
            PowerOp::Shutdown => {
                if st.confirm_power == Some(PowerOp::Shutdown) {
                    let _ = std::process::Command::new("shutdown.exe").args(["/s", "/t", "0"]).spawn();
                    return PopPost::CloseOnly;
                } else {
                    st.confirm_power = Some(PowerOp::Shutdown);
                    set_toast(st, "Click again to confirm Shut Down");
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
            set_toast(st, "Opened folder in Explorer");
        }
        PopAction::EndProc(pid, pids) => {
            if st.confirm_end_pid == Some(pid) {
                let ended = if pids.len() > 1 {
                    tray_procs::end_process_group(&pids)
                } else if tray_procs::end_process_pid(pid) {
                    1
                } else {
                    0
                };
                st.confirm_end_pid = None;
                if ended > 0 {
                    st.data.top_ram.retain(|a| a.pid != pid);
                    st.data.top_cpu.retain(|a| a.pid != pid);
                    if st.kind == PopoverKind::TrayManager {
                        st.data.background_apps = tray_procs::snapshot_background_apps(16);
                    } else {
                        st.data.background_apps.retain(|a| a.pid != pid);
                    }
                    set_toast(st, if ended > 1 { format!("Ended {ended} instances") } else { format!("Ended PID {pid}") });
                } else {
                    set_toast(st, "Access denied (elevated process)");
                }
                rebuild_hits(st);
            } else {
                st.confirm_end_pid = Some(pid);
                set_toast(st, "Click again to confirm End Task");
                rebuild_hits(st);
            }
        }
        PopAction::ClipSetFilter(f) => {
            st.clip_filter = f;
            st.clip_selected = 0;
            st.scroll_offset = 0.0;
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
                st.clip_pinned.insert(0, txt.clone());
            }
            PINNED_CLIPS.with(|p| *p.borrow_mut() = st.clip_pinned.clone());
            // Keep selection on the exact item just pinned/unpinned!
            let items = filtered_clips(st);
            if let Some(new_idx) = items.iter().position(|(t, _)| t == &txt) {
                st.clip_selected = new_idx;
            }
            rebuild_hits(st);
        }
        PopAction::ClipDelete(txt) => {
            clipboard_ui::delete_item(&txt);
            st.clip_pinned.retain(|x| x != &txt);
            st.data.clipboard_items.retain(|x| x != &txt);
            PINNED_CLIPS.with(|p| *p.borrow_mut() = st.clip_pinned.clone());
            set_toast(st, "Removed from clipboard history");
            rebuild_hits(st);
        }
        PopAction::ClipClearUnpinned => {
            clipboard_ui::clear_unpinned(&st.clip_pinned);
            let pins = st.clip_pinned.clone();
            st.data.clipboard_items.retain(|x| pins.contains(x));
            st.clip_selected = 0;
            st.scroll_offset = 0.0;
            set_toast(st, "Cleared all unpinned items");
            rebuild_hits(st);
        }
        PopAction::TriggerScreenshot => {
            open_shell_target("ms-screenclip:");
            return PopPost::CloseOnly;
        }
        PopAction::EditScreenshot(path) => {
            let _ = open_image_editor(&path);
            return PopPost::CloseOnly;
        }
        PopAction::DeleteScreenshot(path) => {
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    bar::remove_screenshot(&path);
                    bar::note_screenshot_hover_dismissed();
                    return PopPost::CloseOnly;
                }
                Err(_) => {
                    set_toast(st, "Could not delete file (in use)");
                }
            }
        }
        PopAction::AppFocus(h) => return PopPost::AppFocus(h),
        PopAction::AppNewWindow(exe) => return PopPost::AppNewWindow(exe),
        PopAction::AppRunAdmin(exe) => {
            let _ = run_as_admin(&exe);
            return PopPost::CloseOnly;
        }
        PopAction::AppClose(h) => return PopPost::AppClose(h),
        PopAction::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            set_toast(st, "Windows 10 taskbar & work area restored");
        }
    }
    PopPost::Stay
}

fn dispatch_pop_post(hwnd: HWND, post: PopPost) {
    match post {
        PopPost::Stay => {}
        PopPost::CloseOnly => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        PopPost::CloseAndStudio => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            studio::open_studio_window();
        }
        PopPost::CloseAndPalette(q) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            palette_ui::open_palette_with_options(true, q);
        }
        PopPost::CloseAndPowerMenu(anchor, pal, data) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            if let Some((gfx, _, _)) = bar::shared_gfx_and_palette() {
                open_popover_inner(&gfx, pal, PopoverKind::PowerMenu, anchor, true, false, data, None, None);
            }
        }
        PopPost::CloseAndScreenshot(path, anchor, pal, data) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            if let Some((gfx, _, _)) = bar::shared_gfx_and_palette() {
                open_popover_inner(&gfx, pal, PopoverKind::ScreenshotPreview, anchor, true, false, data, Some(path), None);
            }
        }
        PopPost::AppFocus(h) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            win_enum::activate_window(h);
        }
        PopPost::AppNewWindow(exe) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            let _ = std::process::Command::new(exe).spawn();
        }
        PopPost::AppClose(h) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            win_enum::close_window(h);
        }
    }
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
                    c.borrow()
                        .as_ref()
                        .filter(|s| s.auto_close && !s.in_ole_drag)
                        .map(|s| s.kind)
                });
                if let Some(k) = close_kind {
                    if k == PopoverKind::ScreenshotPreview {
                        bar::note_screenshot_hover_dismissed();
                    }
                    LAST_CLOSED.with(|lc| *lc.borrow_mut() = Some((k, Instant::now())));
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_TOAST {
                let _ = KillTimer(Some(hwnd), TIMER_TOAST);
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st
                            .toast
                            .as_ref()
                            .is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(2200))
                        {
                            st.toast = None;
                            paint_popover(st);
                        }
                    }
                });
                return LRESULT(0);
            }
            if wparam.0 == TIMER_HOVER_CLOSE {
                let should_close = POP.with(|c| {
                    let borrow = c.borrow();
                    let Some(st) = borrow.as_ref() else {
                        return false;
                    };
                    if !st.hover_opened || st.in_ole_drag || st.shot_drag_start.is_some() {
                        return false;
                    }
                    let mut cur = POINT::default();
                    if GetCursorPos(&mut cur).is_err() {
                        return false;
                    }
                    let mut wr = RECT::default();
                    let over_pop = GetWindowRect(hwnd, &mut wr).is_ok()
                        && cur.x >= wr.left
                        && cur.x <= wr.right
                        && cur.y >= wr.top
                        && cur.y <= wr.bottom;
                    let over_bar_strip = cur.y >= st.anchor.bar_top - 12 && cur.y <= st.anchor.bar_bottom + 12;
                    !over_pop && !over_bar_strip
                });
                if should_close {
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    let _ = DestroyWindow(hwnd);
                }
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let step = -(delta / 120.0) * 52.0;
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    if st.scroll_max > 0.0 {
                        let next = (st.scroll_offset + step).clamp(0.0, st.scroll_max);
                        if (next - st.scroll_offset).abs() > 0.5 {
                            st.scroll_offset = next;
                            rebuild_hits(st);
                            paint_popover(st);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let mut cleared = false;
                let mut was_shot = false;
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        was_shot = st.kind == PopoverKind::ScreenshotPreview;
                        if st.kind == PopoverKind::StartSearch && !st.search_query.is_empty() {
                            st.search_query.clear();
                            st.start_selected = 0;
                            rebuild_hits(st);
                            paint_popover(st);
                            cleared = true;
                        } else if st.kind == PopoverKind::Clipboard && !st.clip_query.is_empty() {
                            st.clip_query.clear();
                            st.clip_selected = 0;
                            rebuild_hits(st);
                            paint_popover(st);
                            cleared = true;
                        } else if st.kind == PopoverKind::HomePanel && st.home_tab == 1 && !st.todo_draft.is_empty() {
                            st.todo_draft.clear();
                            rebuild_hits(st);
                            paint_popover(st);
                            cleared = true;
                        }
                    }
                });
                if !cleared {
                    if was_shot {
                        bar::note_screenshot_hover_dismissed();
                    }
                    let _ = DestroyWindow(hwnd);
                }
            } else if vk == VK_BACK.0 {
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::StartSearch && !st.search_query.is_empty() {
                            st.search_query.pop();
                            st.start_selected = 0;
                            rebuild_hits(st);
                            paint_popover(st);
                        } else if st.kind == PopoverKind::Clipboard && !st.clip_query.is_empty() {
                            st.clip_query.pop();
                            st.clip_selected = 0;
                            rebuild_hits(st);
                            paint_popover(st);
                        } else if st.kind == PopoverKind::HomePanel && st.home_tab == 1 && !st.todo_draft.is_empty() {
                            st.todo_draft.pop();
                            rebuild_hits(st);
                            paint_popover(st);
                        }
                    }
                });
            } else if vk == VK_UP.0
                || vk == VK_DOWN.0
                || vk == VK_LEFT.0
                || vk == VK_RIGHT.0
                || vk == VK_PRIOR.0
                || vk == VK_NEXT.0
            {
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::PowerMenu {
                            if vk == VK_UP.0 {
                                st.power_selected = st.power_selected.saturating_sub(1);
                            } else if vk == VK_DOWN.0 {
                                st.power_selected = (st.power_selected + 1).min(5);
                            }
                            rebuild_hits(st);
                            paint_popover(st);
                        } else if st.kind == PopoverKind::StartSearch {
                            let q = st.search_query.trim().to_ascii_lowercase();
                            let count = st
                                .data
                                .installed_apps
                                .iter()
                                .filter(|a| q.is_empty() || a.name.to_ascii_lowercase().contains(&q))
                                .count();
                            let max_n = if !st.start_show_all && q.is_empty() { count.min(24) } else { count };
                            if max_n > 0 {
                                if vk == VK_RIGHT.0 {
                                    st.start_selected = (st.start_selected + 1).min(max_n - 1);
                                } else if vk == VK_LEFT.0 {
                                    st.start_selected = st.start_selected.saturating_sub(1);
                                } else if vk == VK_DOWN.0 {
                                    st.start_selected = (st.start_selected + 6).min(max_n - 1);
                                } else if vk == VK_UP.0 {
                                    st.start_selected = st.start_selected.saturating_sub(6);
                                }
                                let row = st.start_selected / 6;
                                let ty = row as f32 * 96.0;
                                let vh = st.surface.content_h - 160.0;
                                if ty < st.scroll_offset {
                                    st.scroll_offset = ty;
                                } else if ty + 96.0 > st.scroll_offset + vh {
                                    st.scroll_offset = (ty + 96.0 - vh).clamp(0.0, st.scroll_max);
                                }
                                rebuild_hits(st);
                                paint_popover(st);
                            }
                        } else if st.kind == PopoverKind::Clipboard {
                            let len = filtered_clips(st).len();
                            if len > 0 {
                                if vk == VK_UP.0 {
                                    st.clip_selected = st.clip_selected.saturating_sub(1);
                                } else if vk == VK_DOWN.0 {
                                    st.clip_selected = (st.clip_selected + 1).min(len - 1);
                                } else if vk == VK_PRIOR.0 {
                                    st.clip_selected = st.clip_selected.saturating_sub(5);
                                } else if vk == VK_NEXT.0 {
                                    st.clip_selected = (st.clip_selected + 5).min(len - 1);
                                }
                                let target_y = st.clip_selected as f32 * 44.0;
                                let vh = st.surface.content_h - 94.0;
                                if target_y < st.scroll_offset {
                                    st.scroll_offset = target_y;
                                } else if target_y + 44.0 > st.scroll_offset + vh {
                                    st.scroll_offset = (target_y + 44.0 - vh).clamp(0.0, st.scroll_max);
                                }
                                rebuild_hits(st);
                                paint_popover(st);
                            }
                        } else if st.scroll_max > 0.0 {
                            let delta = if vk == VK_UP.0 || vk == VK_PRIOR.0 { -72.0 } else { 72.0 };
                            st.scroll_offset = (st.scroll_offset + delta).clamp(0.0, st.scroll_max);
                            rebuild_hits(st);
                            paint_popover(st);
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
                let mut post = PopPost::Stay;
                let mut launch: Option<String> = None;
                let mut fallback_query: Option<String> = None;
                let mut clip_copy: Option<String> = None;
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.kind == PopoverKind::HomePanel && st.home_tab == 1 {
                            let _ = execute_action(st, PopAction::TodoSubmit);
                            paint_popover(st);
                            return;
                        }
                        if st.kind == PopoverKind::PowerMenu {
                            let ops = [PowerOp::Lock, PowerOp::Sleep, PowerOp::Hibernate, PowerOp::SignOut, PowerOp::Restart, PowerOp::Shutdown];
                            if let Some(&op) = ops.get(st.power_selected) {
                                post = execute_action(st, PopAction::Power(op));
                                if matches!(post, PopPost::Stay) {
                                    paint_popover(st);
                                }
                            }
                        } else if st.kind == PopoverKind::StartSearch {
                            let q = st.search_query.trim().to_ascii_lowercase();
                            let matches: Vec<&InstalledApp> = st
                                .data
                                .installed_apps
                                .iter()
                                .filter(|a| q.is_empty() || a.name.to_ascii_lowercase().contains(&q))
                                .collect();
                            if let Some(app) = matches.get(st.start_selected).or_else(|| matches.first()) {
                                launch = Some(app.path.clone());
                            } else if !q.is_empty() {
                                fallback_query = Some(st.search_query.clone());
                            }
                        } else if st.kind == PopoverKind::Clipboard {
                            if let Some((txt, _)) = filtered_clips(st).get(st.clip_selected) {
                                clip_copy = Some(txt.clone());
                            }
                        }
                    }
                });
                if let Some(path) = launch {
                    open_shell_target(&path);
                    let _ = DestroyWindow(hwnd);
                } else if let Some(q) = fallback_query {
                    let _ = DestroyWindow(hwnd);
                    palette_ui::open_palette_with_options(true, q);
                } else if let Some(txt) = clip_copy {
                    let _ = clipboard::set_clipboard_text(&txt);
                    let _ = DestroyWindow(hwnd);
                } else {
                    dispatch_pop_post(hwnd, post);
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    POP.with(|c| {
                        if let Ok(mut b) = c.try_borrow_mut() {
                            if let Some(st) = b.as_mut() {
                                // Ignore leading Space when user isn't mid-query (prevents Space on buttons typing into search!)
                                if st.kind == PopoverKind::StartSearch
                                    && st.search_query.len() < 48
                                    && !(ch == ' ' && st.search_query.is_empty())
                                {
                                    st.search_query.push(ch);
                                    st.start_selected = 0;
                                    st.scroll_offset = 0.0;
                                    st.confirm_power = None;
                                    rebuild_hits(st);
                                    paint_popover(st);
                                } else if st.kind == PopoverKind::Clipboard
                                    && st.clip_query.len() < 40
                                    && !(ch == ' ' && st.clip_query.is_empty())
                                {
                                    st.clip_query.push(ch);
                                    st.clip_selected = 0;
                                    st.scroll_offset = 0.0;
                                    rebuild_hits(st);
                                    paint_popover(st);
                                } else if st.kind == PopoverKind::HomePanel
                                    && st.home_tab == 1
                                    && st.todo_draft.len() < 64
                                {
                                    st.todo_input_active = true;
                                    st.todo_draft.push(ch);
                                    rebuild_hits(st);
                                    paint_popover(st);
                                }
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
            let mut trigger_drag_path: Option<PathBuf> = None;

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

                    if let Some((sx, sy)) = st.shot_drag_start {
                        if (x - sx).hypot(y - sy) >= 6.0 {
                            st.shot_drag_start = None;
                            if st.shot_path.is_some() && st.shot_bitmap.is_some() {
                                st.in_ole_drag = true;
                                trigger_drag_path = st.shot_path.clone();
                            }
                            return;
                        }
                    }

                    if let Some(drag) = st.dragging {
                        apply_slider_drag(st, drag, x, false);
                        paint_popover(st);
                        return;
                    }

                    let mut dirty = false;
                    if st.kind == PopoverKind::ScreenshotPreview {
                        let ir = st.shot_image_rect;
                        let over_img = x >= ir.x && x <= ir.x + ir.w && y >= ir.y && y <= ir.y + ir.h;
                        if over_img != st.shot_hovered {
                            st.shot_hovered = over_img;
                            dirty = true;
                        }
                    }

                    let hit = st.hits.iter().position(|b| hit_contains(b, x, y));
                    if hit != st.hovered {
                        st.hovered = hit;
                        dirty = true;
                    }
                    if dirty {
                        paint_popover(st);
                    }
                }
            });

            if let Some(path) = trigger_drag_path {
                let _ = ReleaseCapture();
                let dropped = drag_drop::start_file_drag(&path);
                POP.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        st.in_ole_drag = false;
                    }
                });
                if dropped && IsWindow(Some(hwnd)).as_bool() {
                    bar::note_screenshot_hover_dismissed();
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let mut start_hover_close = false;
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    st.tracking_mouse = false;
                    let mut dirty = st.hovered.take().is_some();
                    if st.shot_hovered {
                        st.shot_hovered = false;
                        dirty = true;
                    }
                    if st.hover_opened && !st.in_ole_drag && st.shot_drag_start.is_none() {
                        start_hover_close = true;
                    }
                    if dirty {
                        paint_popover(st);
                    }
                }
            });
            if start_hover_close {
                let _ = SetTimer(Some(hwnd), TIMER_HOVER_CLOSE, 450, None);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut post = PopPost::Stay;
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    let (x, y) = st.surface.client_to_content(px, py);

                    if st.kind == PopoverKind::ScreenshotPreview
                        && st.shot_path.is_some()
                        && st.shot_bitmap.is_some()
                    {
                        let ir = st.shot_image_rect;
                        if x >= ir.x && x <= ir.x + ir.w && y >= ir.y && y <= ir.y + ir.h {
                            st.shot_drag_start = Some((x, y));
                            SetCapture(hwnd);
                            return;
                        }
                    }

                    let sl_hit = st
                        .sliders
                        .iter()
                        .find(|s| x >= s.x && x <= s.x + s.w && y >= s.y && y <= s.y + s.h)
                        .map(|s| s.kind);
                    if let Some(drag) = sl_hit {
                        st.dragging = Some(drag);
                        SetCapture(hwnd);
                        apply_slider_drag(st, drag, x, true);
                        paint_popover(st);
                        return;
                    }
                    let act = st
                        .hits
                        .iter()
                        .find(|b| hit_contains(b, x, y))
                        .map(|b| b.action.clone());
                    if let Some(a) = act {
                        post = execute_action(st, a);
                        if matches!(post, PopPost::Stay) {
                            paint_popover(st);
                        }
                    }
                }
            });
            dispatch_pop_post(hwnd, post);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    if let Some(drag) = st.dragging.take() {
                        let (x, _) = st.surface.client_to_content(px, py);
                        apply_slider_drag(st, drag, x, true);
                        paint_popover(st);
                        let _ = ReleaseCapture();
                    } else if st.shot_drag_start.take().is_some() {
                        let _ = ReleaseCapture();
                    }
                }
            });
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    st.dragging = None;
                    st.shot_drag_start = None;
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TIMER_TOAST);
            let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().take() {
                    LAST_CLOSED.with(|lc| {
                        let keep_existing = lc
                            .borrow()
                            .is_some_and(|(k, t)| k == st.kind && t.elapsed() < Duration::from_millis(300));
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
