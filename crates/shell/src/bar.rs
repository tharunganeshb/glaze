//! GPU DirectComposition floating Liquid Glassmorphism island bar for Windows 10 (19045+) & Windows 11.
//!
//! Glaze v5.0 Architecture:
//! - Non-blocking background worker thread (`glaze-bg-worker`) for drives, processes, AI limits,
//!   DDC/CI display queries, custom islands, and Start Menu catalog scanning (zero UI/hook hitch!).
//! - Single-rim Liquid Glass islands (`glass.set_rim_visible(false)` + cached `GlassStyle`) with
//!   subsurface caustic orbs, frosted grain, and exact rounded pixel parity.
//! - Real `DockMode::AutoHideSmart` & `AutoHideMode` with instant edge-hover reveal.
//! - Live `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, and `WM_SETTINGCHANGE` monitor/wallpaper hot-plug.
//! - Dynamic `cfg.hotkeys` registration with `MOD_NOREPEAT`, including `Ctrl+Alt+X` Click-Through.
//! - Real `AiBarDisplayMode` (`RingsOnly`, `WithNumbers`, `WithNames`) + low-quota notifications.
//! - Safe right-click Liquid Glass App Context Menu on dock icons (zero accidental instant close).

use crate::config_io;
use crate::hover_preview::{self, PreviewWindowItem};
use crate::popovers::{self, AppContextTarget, PopoverAnchor, PopoverData, PopoverKind};
use crate::theme_palettes::{build_glaze_palette, paint_crystal_chrome_cfg};
use crate::{clipboard_ui, palette_ui, studio, switcher};
use smooth_compose::{Align, Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Shape, TextStyle};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use win10ui_core::config::{
    AiBarDisplayMode, AutoHideMode, BackdropMode, BarEdge, BarScrollAction, Config, CustomIslandDef,
    DockMode, HoverAnimationStyle, IslandId, MiddleClickAction, MonitorAppFilter,
};
use win10ui_core::layout::{compute_bar_layout, BarLayout, IslandSize};
use win10ui_platform::{
    ai_limits::{self, AiAccount},
    apps::{self, InstalledApp},
    audio::{self, AppAudioSession},
    brightness::{self, DisplayBrightness},
    custom_islands,
    disks::{self, DiskInfo, DriveEntry, ProcEntry, ProcessSampler},
    fullscreen,
    icons::{self, IconCache},
    ime,
    media::{self, MediaNowPlaying},
    monitors,
    network::{self, NetworkSampler, NetworkSpeed},
    notifications::NotificationStore,
    probe,
    screenshot_stash::ScreenshotWatcher,
    stats, taskbar,
    tray_procs::{self, BackgroundApp},
    wallpaper, win_key,
    windows as win_enum,
};
use windows::core::{w, Interface};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, ScreenToClient, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent,
    UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_OEM_COMMA, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowRect, KillTimer, LoadCursorW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetTimer, SetWindowPos, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW,
    MSG, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows_numerics::Vector3;

const WM_MOUSELEAVE: u32 = 0x02A3;
// Distinct from win_key::WM_APP_WIN_KEY (WM_APP + 42)!
const WM_APP_WORKER_READY: u32 = WM_APP + 100;
const TIMER_TICK: usize = 1;
const TIMER_SMOKE: usize = 2;
const TIMER_ANIM: usize = 3;
const TIMER_HOVER_SHOT: usize = 4;
const TIMER_HOVER_PREVIEW: usize = 5;

// Hotkey IDs (parsed dynamically from `cfg.hotkeys` with `MOD_NOREPEAT`)
const HK_STUDIO: i32 = 101;
const HK_STUDIO_ALT: i32 = 102;
const HK_PROFILE: i32 = 103;
const HK_PALETTE: i32 = 104;
const HK_CLIPBOARD: i32 = 105;
const HK_QUICK_SETTINGS: i32 = 106;
const HK_TOGGLE_BAR: i32 = 107;
const HK_ACTION_CENTER: i32 = 108;
const HK_TRAY_MANAGER: i32 = 109;
const HK_CALENDAR: i32 = 110;
const HK_FOCUS_TOGGLE: i32 = 111;
const HK_SHOW_DESKTOP: i32 = 112;
const HK_CLICK_THROUGH: i32 = 113;
const HK_APP_BASE: i32 = 120; // 120..=128 for Ctrl+Alt+1..9

// Segoe MDL2 Assets glyphs (native on every Win10 & Win11)
const ICON_GRID: char = '\u{F0E2}';
const ICON_SEARCH: char = '\u{E721}';
const ICON_PLAY_PAUSE: char = '\u{E768}';
const ICON_MUSIC: char = '\u{E8D6}';
const ICON_CAMERA: char = '\u{E722}';
const ICON_VOLUME: char = '\u{E767}';
const ICON_MUTE: char = '\u{E74F}';
const ICON_GEAR: char = '\u{E713}';
const ICON_TIMER: char = '\u{E916}';
const ICON_NET: char = '\u{E839}';
const ICON_CHEVRON_UP: char = '\u{E70E}';
const ICON_BELL: char = '\u{EA8F}';
const ICON_APP_FALLBACK: char = '\u{E737}';
const ICON_DISK: char = '\u{EDA2}';
const ICON_CPU: char = '\u{E950}';
const ICON_MEM: char = '\u{E964}';
const ICON_CLOCK: char = '\u{E823}';

#[derive(Clone, Debug, Default)]
pub enum TimerState {
    #[default]
    Idle,
    Running {
        end: Instant,
        total_secs: u64,
        label: String,
    },
    Paused {
        remaining_secs: u64,
        total_secs: u64,
        label: String,
    },
    Done {
        label: String,
        finished_at: Instant,
    },
}

// --- Background Worker Protocol (Zero UI / Hook Blocking) ---

#[derive(Clone)]
struct WorkerAiCfg {
    enabled: bool,
    read_t3: bool,
    read_codex: bool,
    read_claude_app: bool,
    custom_json: Option<String>,
    custom_islands: Vec<CustomIslandDef>,
}

enum WorkerCmd {
    UpdateCfg(WorkerAiCfg),
    RefreshSlow,
    RefreshDrives,
    RefreshDisplays,
}

#[derive(Default)]
struct WorkerResult {
    disk: Option<DiskInfo>,
    drives: Option<Vec<DriveEntry>>,
    top_ram: Option<Vec<ProcEntry>>,
    top_cpu: Option<Vec<ProcEntry>>,
    ai_accounts: Option<Vec<AiAccount>>,
    displays: Option<Vec<DisplayBrightness>>,
    installed_paths: Option<Vec<(String, String)>>,
    custom_values: Option<Vec<(String, String, bool)>>,
}

struct IslandSlot {
    id: IslandId,
    glass: Glass,
    layer: Layer,
    local_rect: smooth_shapes::Rect,
}

struct AppHit {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    hwnd: isize,
    title: String,
    process_name: String,
}

#[derive(Clone, PartialEq)]
struct OverlayStyleKey {
    backdrop_solid: bool,
    scale_bits: u32,
    shadow_bits: u32,
    blur_bits: u32,
    palette: Palette,
}

struct MonitorOverlay {
    hwnd: HWND,
    monitor: monitors::MonitorInfo,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    slots: Vec<IslandSlot>,
    cached_style: Option<(OverlayStyleKey, GlassStyle)>,
    start_btn_x1: f32,
    start_btn_y1: f32,
    app_hits: Vec<AppHit>,
    overlay_origin_dip: (f32, f32),
    overlay_size_px: (f32, f32),
    bar_rect_dip: smooth_shapes::Rect,
    hovered_idx: Option<usize>,
    hovered_app_idx: Option<usize>,
    pressed_idx: Option<usize>,
    hidden_for_game: bool,
    auto_hidden: bool,
    last_bar_interaction: Instant,
    island_glow: Vec<Animated>,
    icon_scales: [Animated; 10],
    tracking_mouse: bool,
}

struct QuickSettingsZones {
    tray_x0: f32,
    tray_x1: f32,
    ime_x0: Option<f32>,
    ime_x1: Option<f32>,
    vol_x0: f32,
    vol_x1: f32,
    bell_x0: f32,
    bell_x1: f32,
    desktop_x0: Option<f32>,
}

fn quick_settings_zones(cfg: &Config, w: f32) -> QuickSettingsZones {
    let desktop_w = if cfg.geometry.show_desktop_strip { 12.0 } else { 0.0 };
    let right_limit = w - desktop_w;
    let tray_x0 = 4.0;
    let tray_x1 = 30.0;
    let mut x = 35.0;

    let (ime_x0, ime_x1) = if cfg.geometry.show_ime_indicator {
        let a = x;
        let b = a + 32.0;
        x = b + 7.0;
        (Some(a), Some(b))
    } else {
        (None, None)
    };

    let bell_w = 28.0;
    let bell_x1 = (right_limit - 2.0).max(x + 48.0);
    let bell_x0 = (bell_x1 - bell_w).max(x + 40.0);
    let vol_x0 = x;
    let vol_x1 = (bell_x0 - 5.0).max(vol_x0 + 36.0);

    QuickSettingsZones {
        tray_x0,
        tray_x1,
        ime_x0,
        ime_x1,
        vol_x0,
        vol_x1,
        bell_x0,
        bell_x1,
        desktop_x0: cfg.geometry.show_desktop_strip.then_some(right_limit),
    }
}

struct ShellState {
    _dq: DispatcherQueueController,
    gfx: Rc<Gfx>,
    try_mode: bool,
    theme_cli_override: bool,
    cfg: Config,
    palette: Palette,
    wallpaper_accent: Option<Color>,
    last_cfg_mtime: Option<std::time::SystemTime>,
    started_at: Instant,
    startup_ms: u64,
    primary_hwnd: HWND,
    overlays: Vec<MonitorOverlay>,
    sampler: stats::StatsSampler,
    net_sampler: NetworkSampler,
    net_speed: NetworkSpeed,
    stats: stats::SystemStats,
    disk: DiskInfo,
    drives: Vec<DriveEntry>,
    top_ram: Vec<ProcEntry>,
    top_cpu: Vec<ProcEntry>,
    cpu_history: Vec<f32>,
    ai_accounts: Vec<AiAccount>,
    notified_low_ai: HashSet<String>,
    displays: Vec<DisplayBrightness>,
    app_sessions: Vec<AppAudioSession>,
    ime_code: String,
    installed_apps: Vec<InstalledApp>,
    background_apps: Vec<BackgroundApp>,
    notifications: NotificationStore,
    media: Option<MediaNowPlaying>,
    screenshots: ScreenshotWatcher,
    pill_shot_thumb: Option<(PathBuf, Rc<Bitmap>)>,
    hover_shot_pending: Option<(HWND, PathBuf)>,
    hover_preview_pending: Option<(HWND, usize)>,
    shot_hover_cooldown: Option<Instant>,
    startup_progress: Animated,
    audio: audio::AudioState,
    audio_peak: f32,
    windows: Vec<win_enum::AppWindow>,
    icons: IconCache,
    custom_values: Vec<(String, String, bool)>,
    timer: TimerState,
    win_cycle_idx: usize,
    manual_hidden: bool,
    in_fullscreen_yield: bool,
    anim_timer_on: bool,
    last_render_sig: String,
    last_slow_poll: Instant,
    last_very_slow_poll: Instant,
    last_taskbar_guard: Instant,
    taskbar_settled: bool,
    worker_tx: mpsc::Sender<WorkerCmd>,
    worker_out: Arc<Mutex<WorkerResult>>,
    worker_stop: Arc<AtomicBool>,
    reg_app_nums: bool,
}

static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static STATE: RefCell<Option<ShellState>> = const { RefCell::new(None) };
}

pub fn shared_gfx_and_palette() -> Option<(Rc<Gfx>, Palette, Config)> {
    STATE.with(|c| {
        c.borrow()
            .as_ref()
            .map(|sh| (sh.gfx.clone(), sh.palette, sh.cfg.clone()))
    })
}

pub fn wallpaper_accent_cached() -> Option<Color> {
    STATE.with(|c| c.borrow().as_ref().and_then(|sh| sh.wallpaper_accent))
}

pub fn installed_apps_snapshot() -> Vec<InstalledApp> {
    STATE.with(|c| {
        c.borrow()
            .as_ref()
            .map(|sh| sh.installed_apps.clone())
            .unwrap_or_default()
    })
}

pub fn remove_screenshot(path: &Path) {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            sh.screenshots.remove_path(path);
            if sh
                .pill_shot_thumb
                .as_ref()
                .is_some_and(|(p, _)| p.as_path() == path)
            {
                sh.pill_shot_thumb = None;
            }
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

pub fn note_screenshot_hover_dismissed() {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            sh.shot_hover_cooldown = Some(Instant::now());
        }
    });
}

pub fn update_cached_brightness(hmon: isize, pct: u32) {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            if let Some(d) = sh.displays.iter_mut().find(|d| d.hmon == hmon) {
                d.brightness_pct = pct;
            }
        }
    });
}

pub fn update_cached_session(pid: u32, pct: Option<u32>, muted: Option<bool>) {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            if let Some(s) = sh.app_sessions.iter_mut().find(|s| s.pid == pid) {
                if let Some(v) = pct {
                    s.volume_percent = v;
                }
                if let Some(m) = muted {
                    s.muted = m;
                }
            }
        }
    });
}

pub fn session_telemetry() -> (u64, u64) {
    STATE.with(|c| {
        c.borrow()
            .as_ref()
            .map(|sh| (sh.startup_ms, sh.started_at.elapsed().as_secs()))
            .unwrap_or((0, 0))
    })
}

pub fn toggle_bar_visibility() {
    let hwnds: Vec<(HWND, bool)> = STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            sh.manual_hidden = !sh.manual_hidden;
            let hidden = sh.manual_hidden;
            sh.overlays.iter().map(|o| (o.hwnd, hidden)).collect()
        } else {
            Vec::new()
        }
    });
    for (h, hidden) in hwnds {
        unsafe {
            let _ = ShowWindow(h, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
        if hidden {
            popovers::close_popover();
        }
    }
}

pub fn current_timer_state() -> TimerState {
    STATE.with(|c| c.borrow().as_ref().map(|s| s.timer.clone()).unwrap_or_default())
}

pub fn pause_or_resume_timer() {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            let now = Instant::now();
            sh.timer = match &sh.timer {
                TimerState::Running {
                    end,
                    total_secs,
                    label,
                } => TimerState::Paused {
                    remaining_secs: end.saturating_duration_since(now).as_secs().max(1),
                    total_secs: *total_secs,
                    label: label.clone(),
                },
                TimerState::Paused {
                    remaining_secs,
                    total_secs,
                    label,
                } => TimerState::Running {
                    end: now + Duration::from_secs(*remaining_secs),
                    total_secs: *total_secs,
                    label: label.clone(),
                },
                other => other.clone(),
            };
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

pub fn add_timer_minutes(minutes: u32) {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            let add = minutes as u64 * 60;
            sh.timer = match &sh.timer {
                TimerState::Running {
                    end,
                    total_secs,
                    label,
                } => TimerState::Running {
                    end: *end + Duration::from_secs(add),
                    total_secs: *total_secs + add,
                    label: label.clone(),
                },
                TimerState::Paused {
                    remaining_secs,
                    total_secs,
                    label,
                } => TimerState::Paused {
                    remaining_secs: *remaining_secs + add,
                    total_secs: *total_secs + add,
                    label: label.clone(),
                },
                other => other.clone(),
            };
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

pub fn stop_timer() {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            sh.timer = TimerState::Idle;
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

pub fn dismiss_notification(id: u64) {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            sh.notifications.dismiss(id);
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

pub fn clear_all_notifications() {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            sh.notifications.clear_all();
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

/// Closes all shell windows cleanly. Does NOT call `taskbar::restore_taskbar` directly —
/// `main.rs` owns the single clean-exit restore after signaling `CleanExitEvent`.
pub fn shutdown_all() {
    win_key::uninstall();
    hover_preview::close_preview();
    switcher::close_switcher();
    popovers::close_popover();
    palette_ui::close_palette();
    studio::close_studio();
    let hwnds: Vec<HWND> = STATE.with(|cell| {
        if let Some(sh) = cell.borrow().as_ref() {
            sh.worker_stop.store(true, Ordering::SeqCst);
            sh.overlays.iter().map(|o| o.hwnd).collect()
        } else {
            Vec::new()
        }
    });
    for h in hwnds {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
    unsafe {
        PostQuitMessage(0);
    }
}

fn ensure_anim_timer(sh: &mut ShellState) {
    if !sh.anim_timer_on {
        if let Some(ov) = sh.overlays.first() {
            unsafe {
                let _ = SetTimer(Some(ov.hwnd), TIMER_ANIM, 16, None);
            }
            sh.anim_timer_on = true;
        }
    }
}

fn retarget_dock_wave(ov: &mut MonitorOverlay, cfg: &Config) {
    let now = Instant::now();
    let spring = match cfg.motion.hover_style {
        HoverAnimationStyle::Bounce => Some(Spring::new(24.0, 0.50)),
        _ => active_spring(cfg).or(Some(Spring::new(26.0, 0.80))),
    };
    let peak = match cfg.motion.hover_style {
        HoverAnimationStyle::Wave => cfg.motion.hover_magnify.clamp(1.0, 1.35),
        HoverAnimationStyle::Bounce => (cfg.motion.hover_magnify * 1.06).clamp(1.05, 1.40),
        HoverAnimationStyle::Lift => 1.12,
        HoverAnimationStyle::Glow | HoverAnimationStyle::Minimal => 1.0,
    };
    let neighbor = match cfg.motion.hover_style {
        HoverAnimationStyle::Wave | HoverAnimationStyle::Bounce => 1.0 + (peak - 1.0) * 0.45,
        _ => 1.0,
    };
    for (i, anim) in ov.icon_scales.iter_mut().enumerate() {
        let target = match ov.hovered_app_idx {
            Some(h) if h == i => peak,
            Some(h) if h.abs_diff(i) == 1 => neighbor,
            _ => 1.0,
        };
        anim.go(now, target, spring);
    }
}

fn retarget_island_glow(ov: &mut MonitorOverlay, cfg: &Config) {
    let now = Instant::now();
    let spring = active_spring(cfg).or(Some(Spring::new(24.0, 0.88)));
    for (i, anim) in ov.island_glow.iter_mut().enumerate() {
        let target = if ov.hovered_idx == Some(i) { 1.0 } else { 0.0 };
        anim.go(now, target, spring);
    }
}

fn make_worker_cfg(cfg: &Config) -> WorkerAiCfg {
    WorkerAiCfg {
        enabled: cfg.ai_limits.enabled,
        read_t3: cfg.ai_limits.read_t3_code,
        read_codex: cfg.ai_limits.read_codex,
        read_claude_app: cfg.ai_limits.read_claude_app,
        custom_json: cfg.ai_limits.custom_json_path.clone(),
        custom_islands: cfg.custom_islands.clone(),
    }
}

fn spawn_bg_worker(
    primary_hwnd_raw: isize,
    initial_cfg: WorkerAiCfg,
    out: Arc<Mutex<WorkerResult>>,
    stop: Arc<AtomicBool>,
) -> mpsc::Sender<WorkerCmd> {
    let (tx, rx) = mpsc::channel::<WorkerCmd>();
    let _ = std::thread::Builder::new()
        .name("glaze-bg-worker".to_string())
        .spawn(move || {
            let mut cfg = initial_cfg;
            let mut proc_sampler = ProcessSampler::default();
            let _ = proc_sampler.sample_top();

            let notify = || unsafe {
                let _ = PostMessageW(
                    Some(HWND(primary_hwnd_raw as *mut _)),
                    WM_APP_WORKER_READY,
                    WPARAM(0),
                    LPARAM(0),
                );
            };

            // Initial non-blocking hydration right after first visible bar paint
            let init_drives = disks::sample_all_drives();
            let init_disk = disks::sample_system_disk();
            let init_displays = brightness::query_all_monitors_brightness();
            let init_apps = apps::scan_installed_apps_paths(200);
            let init_ai = if cfg.enabled {
                ai_limits::read_ai_limits(
                    cfg.read_t3,
                    cfg.read_codex,
                    cfg.read_claude_app,
                    cfg.custom_json.as_deref(),
                )
            } else {
                Vec::new()
            };
            let (init_ram, init_cpu) = proc_sampler.sample_top();
            if let Ok(mut guard) = out.lock() {
                guard.disk = Some(init_disk);
                guard.drives = Some(init_drives);
                guard.displays = Some(init_displays);
                guard.installed_paths = Some(init_apps);
                guard.ai_accounts = Some(init_ai);
                guard.top_ram = Some(init_ram);
                guard.top_cpu = Some(init_cpu);
            }
            notify();

            while !stop.load(Ordering::Relaxed) {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(WorkerCmd::UpdateCfg(next)) => {
                        cfg = next;
                    }
                    Ok(WorkerCmd::RefreshSlow) => {
                        let d = disks::sample_system_disk();
                        let dr = disks::sample_all_drives();
                        let (ram, cpu) = proc_sampler.sample_top();
                        let ai = if cfg.enabled {
                            ai_limits::read_ai_limits(
                                cfg.read_t3,
                                cfg.read_codex,
                                cfg.read_claude_app,
                                cfg.custom_json.as_deref(),
                            )
                        } else {
                            Vec::new()
                        };
                        let mut customs = Vec::new();
                        for def in &cfg.custom_islands {
                            if let Some(reading) = custom_islands::poll_custom_island(def) {
                                customs.push((
                                    reading.label.unwrap_or_else(|| def.label.clone()),
                                    reading.value,
                                    reading.alert,
                                ));
                            }
                        }
                        if let Ok(mut guard) = out.lock() {
                            guard.disk = Some(d);
                            guard.drives = Some(dr);
                            guard.top_ram = Some(ram);
                            guard.top_cpu = Some(cpu);
                            guard.ai_accounts = Some(ai);
                            guard.custom_values = Some(customs);
                        }
                        notify();
                    }
                    Ok(WorkerCmd::RefreshDrives) => {
                        let dr = disks::sample_all_drives();
                        let d = disks::sample_system_disk();
                        if let Ok(mut guard) = out.lock() {
                            guard.drives = Some(dr);
                            guard.disk = Some(d);
                        }
                        notify();
                    }
                    Ok(WorkerCmd::RefreshDisplays) => {
                        let disp = brightness::query_all_monitors_brightness();
                        if let Ok(mut guard) = out.lock() {
                            guard.displays = Some(disp);
                        }
                        notify();
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });
    tx
}

/// Parses a human-readable hotkey combo like `"Ctrl+Alt+,"`, `"Alt+Space"`, `"Ctrl+Shift+V"`, `"Ctrl+Alt+X"`.
fn parse_hotkey_combo(combo: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = MOD_NOREPEAT.0;
    let mut vk: Option<u32> = None;
    for raw in combo.split('+') {
        let tok = raw.trim();
        if tok.is_empty() {
            continue;
        }
        let lower = tok.to_ascii_lowercase();
        match lower.as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL.0,
            "alt" => mods |= MOD_ALT.0,
            "shift" => mods |= MOD_SHIFT.0,
            "win" | "super" | "meta" => mods |= MOD_WIN.0,
            "space" => vk = Some(VK_SPACE.0 as u32),
            "," | "comma" => vk = Some(VK_OEM_COMMA.0 as u32),
            "." | "period" => vk = Some(0xBE),
            "/" | "slash" => vk = Some(0xBF),
            ";" | "semicolon" => vk = Some(0xBA),
            "tab" => vk = Some(0x09),
            "esc" | "escape" => vk = Some(0x1B),
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_alphanumeric() {
                    vk = Some(b.to_ascii_uppercase() as u32);
                }
            }
            s if s.starts_with('f') && s.len() <= 3 => {
                if let Ok(n) = s[1..].parse::<u32>() {
                    if (1..=12).contains(&n) {
                        vk = Some(0x70 + (n - 1));
                    }
                }
            }
            _ => {}
        }
    }
    let key = vk?;
    if (mods & !MOD_NOREPEAT.0) == 0 {
        return None;
    }
    Some((HOT_KEY_MODIFIERS(mods), key))
}

unsafe fn unregister_all_hotkeys(hwnd: HWND) {
    for hk in [
        HK_STUDIO,
        HK_STUDIO_ALT,
        HK_PROFILE,
        HK_PALETTE,
        HK_CLIPBOARD,
        HK_QUICK_SETTINGS,
        HK_TOGGLE_BAR,
        HK_ACTION_CENTER,
        HK_TRAY_MANAGER,
        HK_CALENDAR,
        HK_FOCUS_TOGGLE,
        HK_SHOW_DESKTOP,
        HK_CLICK_THROUGH,
    ] {
        let _ = UnregisterHotKey(Some(hwnd), hk);
    }
    for idx in 0..9i32 {
        let _ = UnregisterHotKey(Some(hwnd), HK_APP_BASE + idx);
    }
}

unsafe fn register_configured_hotkeys(hwnd: HWND, cfg: &Config, reg_app_nums: bool) {
    unregister_all_hotkeys(hwnd);
    let hk = &cfg.hotkeys;
    let specs: &[(i32, &str, &str)] = &[
        (HK_STUDIO, &hk.studio_editor, "Ctrl+Alt+,"),
        (HK_STUDIO_ALT, "Win+Alt+E", "Win+Alt+E"),
        (HK_PROFILE, &hk.cycle_profile, "Ctrl+Alt+P"),
        (HK_PALETTE, &hk.command_palette, "Alt+Space"),
        (HK_CLIPBOARD, &hk.clipboard, "Ctrl+Shift+V"),
        (HK_QUICK_SETTINGS, &hk.quick_settings, "Ctrl+Alt+Q"),
        (HK_TOGGLE_BAR, &hk.toggle_bar, "Ctrl+Alt+H"),
        (HK_ACTION_CENTER, &hk.action_center, "Ctrl+Alt+N"),
        (HK_TRAY_MANAGER, &hk.tray_manager, "Ctrl+Alt+T"),
        (HK_CALENDAR, &hk.calendar, "Ctrl+Alt+D"),
        (HK_FOCUS_TOGGLE, &hk.focus_toggle, "Ctrl+Alt+F"),
        (HK_SHOW_DESKTOP, &hk.show_desktop, "Ctrl+Alt+M"),
        (HK_CLICK_THROUGH, &hk.click_through, "Ctrl+Alt+X"),
    ];
    for &(id, configured, fallback) in specs {
        if let Some((mods, vk)) =
            parse_hotkey_combo(configured).or_else(|| parse_hotkey_combo(fallback))
        {
            let _ = RegisterHotKey(Some(hwnd), id, mods, vk);
        }
    }
    if reg_app_nums {
        let mod_ca = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0);
        for idx in 0..9i32 {
            let vk = 0x31u32 + idx as u32;
            let _ = RegisterHotKey(Some(hwnd), HK_APP_BASE + idx, mod_ca, vk);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_bar(
    cfg: Config,
    startup_t0: Instant,
    try_mode: bool,
    theme_cli_override: bool,
    open_studio: bool,
    studio_tab: studio::StudioTab,
    open_palette: bool,
    palette_query: String,
    open_popover: Option<PopoverKind>,
    open_switcher: bool,
    no_autoclose: bool,
    smoke_ms: Option<u64>,
    on_bar_ready: impl FnOnce(),
) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dq = probe::create_dispatcher_queue().map_err(|e| format!("DispatcherQueue: {e}"))?;
        let gfx = Gfx::new().map_err(|e| format!("Gfx::new: {e}"))?;
        gfx.shared.set_family(&cfg.glass.font_family);

        let hinst = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class_name = w!("Win10BetterUIGlassOverlay");

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let wallpaper_accent = wallpaper::extract_wallpaper_accent();
        let palette = build_glaze_palette(&cfg, wallpaper_accent);

        let mut sampler = stats::StatsSampler::default();
        let _ = sampler.sample();
        let mut net_sampler = NetworkSampler::default();
        let _ = net_sampler.sample();

        let sample_t0 = Instant::now();
        let disk = disks::sample_system_disk();
        let ime_code = ime::current_layout_code();
        let wm_taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        WM_TASKBAR_CREATED.store(wm_taskbar_created, Ordering::SeqCst);
        let media = media::poll_now_playing();
        let screenshots = ScreenshotWatcher::new();
        if cfg.clipboard.enabled && cfg.remember_clipboard {
            clipboard_ui::poll_clipboard_history(cfg.clipboard.max_items);
        }
        let aud = audio::get_audio_state().unwrap_or_default();
        let wins = win_enum::list_windows();
        let elapsed_ms = sample_t0.elapsed().as_millis() as u64;
        if elapsed_ms < 55 {
            std::thread::sleep(Duration::from_millis(55 - elapsed_ms));
        }
        let st = sampler.sample();
        let net_speed = net_sampler.sample();
        let mtime = std::fs::metadata(config_io::config_path())
            .ok()
            .and_then(|m| m.modified().ok());

        let all_mons = monitors::list_monitors();
        if all_mons.is_empty() {
            return Err("No monitors found".into());
        }
        let target_mons: Vec<monitors::MonitorInfo> = if cfg.geometry.all_monitors {
            all_mons
        } else {
            all_mons.into_iter().take(1).collect()
        };

        let mut overlays = Vec::with_capacity(target_mons.len());
        for mon in target_mons {
            let ov = create_monitor_overlay(&gfx, hinst.into(), class_name, mon)?;
            overlays.push(ov);
        }

        let primary_hwnd = overlays[0].hwnd;
        let worker_out = Arc::new(Mutex::new(WorkerResult::default()));
        let worker_stop = Arc::new(AtomicBool::new(false));
        let worker_tx = spawn_bg_worker(
            primary_hwnd.0 as isize,
            make_worker_cfg(&cfg),
            worker_out.clone(),
            worker_stop.clone(),
        );

        let reg_app_nums = !try_mode && smoke_ms.is_none();

        let mut shell = ShellState {
            _dq: dq,
            gfx,
            try_mode,
            theme_cli_override,
            cfg,
            palette,
            wallpaper_accent,
            last_cfg_mtime: mtime,
            started_at: Instant::now(),
            startup_ms: 0,
            primary_hwnd,
            overlays,
            sampler,
            net_sampler,
            net_speed,
            stats: st,
            disk,
            drives: Vec::new(),
            top_ram: Vec::new(),
            top_cpu: Vec::new(),
            cpu_history: vec![(st.cpu_percent / 100.0).clamp(0.05, 1.0); 20],
            ai_accounts: Vec::new(),
            notified_low_ai: HashSet::new(),
            displays: Vec::new(),
            app_sessions: Vec::new(),
            ime_code,
            installed_apps: Vec::new(),
            background_apps: Vec::new(),
            notifications: NotificationStore::default(),
            media,
            screenshots,
            pill_shot_thumb: None,
            hover_shot_pending: None,
            hover_preview_pending: None,
            shot_hover_cooldown: None,
            startup_progress: Animated::new(0.0),
            audio: aud,
            audio_peak: 0.0,
            windows: wins,
            icons: IconCache::default(),
            custom_values: Vec::new(),
            timer: TimerState::Idle,
            win_cycle_idx: 0,
            manual_hidden: false,
            in_fullscreen_yield: false,
            anim_timer_on: false,
            last_render_sig: String::new(),
            last_slow_poll: Instant::now() - Duration::from_secs(2),
            last_very_slow_poll: Instant::now(),
            last_taskbar_guard: Instant::now(),
            taskbar_settled: false,
            worker_tx,
            worker_out,
            worker_stop,
            reg_app_nums,
        };

        rebuild_all_overlays(&mut shell, false);
        // Position offscreen & invisible BEFORE hiding the old taskbar so the transition is seamless!
        for ov in &shell.overlays {
            let sc = ov.monitor.rect.scale;
            let slide = (shell.cfg.geometry.height + 24.0) * sc;
            let (ox, oy) = match shell.cfg.geometry.edge {
                BarEdge::Bottom => (0.0, slide),
                BarEdge::Top => (0.0, -slide),
                BarEdge::Left => (-slide, 0.0),
                BarEdge::Right => (slide, 0.0),
            };
            let _ = ov.root.SetOffset(Vector3 { X: ox, Y: oy, Z: 0.0 });
            let _ = ov.root.SetOpacity(0.0);
        }
        // Smooth handoff: hide old taskbar now that Glaze is painted & ready, then spring-glide in!
        on_bar_ready();
        for ov in &shell.overlays {
            let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE);
        }
        let now = Instant::now();
        shell
            .startup_progress
            .go(now, 1.0, Some(Spring::new(24.0, 0.88)));
        ensure_anim_timer(&mut shell);
        // True time-to-first-visible-bar (<350ms including smooth handoff!)
        shell.startup_ms = startup_t0.elapsed().as_millis() as u64;

        // If user specifically asked to open a popover on launch (CLI --popover), pre-populate synchronously
        if let Some(pk) = open_popover {
            match pk {
                PopoverKind::Disks => shell.drives = disks::sample_all_drives(),
                PopoverKind::QuickSettings => {
                    shell.displays = brightness::query_all_monitors_brightness();
                    shell.app_sessions = audio::list_app_sessions();
                }
                PopoverKind::TrayManager => {
                    shell.background_apps = tray_procs::snapshot_background_apps(16);
                }
                PopoverKind::StartSearch => {
                    shell.installed_apps = apps::scan_installed_apps_paths(200)
                        .into_iter()
                        .map(|(name, path)| InstalledApp { name, path, icon: None })
                        .collect();
                }
                PopoverKind::Memory | PopoverKind::Processor => {
                    let mut ps = ProcessSampler::default();
                    let _ = ps.sample_top();
                    std::thread::sleep(Duration::from_millis(80));
                    let (r, c) = ps.sample_top();
                    shell.top_ram = r;
                    shell.top_cpu = c;
                }
                PopoverKind::AiLimits => {
                    shell.ai_accounts = ai_limits::read_ai_limits(
                        shell.cfg.ai_limits.read_t3_code,
                        shell.cfg.ai_limits.read_codex,
                        shell.cfg.ai_limits.read_claude_app,
                        shell.cfg.ai_limits.custom_json_path.as_deref(),
                    );
                }
                _ => {}
            }
        }

        let enable_win_hook = !shell.try_mode && shell.cfg.replace_win_key && smoke_ms.is_none();
        let enable_alt_tab = !shell.try_mode && shell.cfg.replace_alt_tab && smoke_ms.is_none();
        if enable_win_hook || enable_alt_tab {
            win_key::install(primary_hwnd.0 as isize, enable_win_hook, enable_alt_tab);
        }

        register_configured_hotkeys(primary_hwnd, &shell.cfg, reg_app_nums);

        STATE.with(|cell| *cell.borrow_mut() = Some(shell));

        // 1 Hz timer (ultra-low idle CPU) + dirty-flag repainting
        let _ = SetTimer(Some(primary_hwnd), TIMER_TICK, 1000, None);
        if let Some(ms) = smoke_ms {
            let _ = SetTimer(Some(primary_hwnd), TIMER_SMOKE, ms.max(100) as u32, None);
        }

        if open_studio {
            studio::open_studio_on_tab(studio_tab, !no_autoclose);
        }
        if open_palette {
            palette_ui::open_palette_with_options(!no_autoclose, palette_query);
        }
        if open_switcher {
            switcher::open_switcher(false, !no_autoclose);
        }
        if let Some(pk) = open_popover {
            let open_info = STATE.with(|cell| {
                cell.borrow().as_ref().map(|sh| {
                    let ov = &sh.overlays[0];
                    let anchor = make_anchor_for_overlay(ov, None, pk == PopoverKind::ActionCenter, sh.cfg.geometry.edge);
                    (
                        sh.gfx.clone(),
                        sh.palette,
                        anchor,
                        snapshot_popover_data(sh, ov.monitor.handle),
                    )
                })
            });
            if let Some((gfx, pal, anchor, data)) = open_info {
                popovers::toggle_popover(&gfx, pal, pk, anchor, !no_autoclose, data);
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        win_key::uninstall();
        unregister_all_hotkeys(primary_hwnd);
        let _ = KillTimer(Some(primary_hwnd), TIMER_TICK);
        let _ = KillTimer(Some(primary_hwnd), TIMER_ANIM);
        let _ = KillTimer(Some(primary_hwnd), TIMER_HOVER_SHOT);
        let _ = KillTimer(Some(primary_hwnd), TIMER_HOVER_PREVIEW);
        hover_preview::close_preview();
        STATE.with(|cell| {
            if let Some(sh) = cell.borrow().as_ref() {
                sh.worker_stop.store(true, Ordering::SeqCst);
            }
            *cell.borrow_mut() = None;
        });
    }
    Ok(())
}

fn make_anchor_for_overlay(
    ov: &MonitorOverlay,
    slot_idx: Option<usize>,
    align_right: bool,
    edge: BarEdge,
) -> PopoverAnchor {
    let mon = &ov.monitor;
    let scale = mon.rect.scale;
    let (cx, bar_top, bar_bottom) = if let Some(s) = slot_idx.and_then(|i| ov.slots.get(i)) {
        let sx = ((ov.overlay_origin_dip.0 + s.local_rect.cx()) * scale).round() as i32;
        let top = ((ov.overlay_origin_dip.1 + s.local_rect.y) * scale).round() as i32;
        let bot = ((ov.overlay_origin_dip.1 + s.local_rect.bottom()) * scale).round() as i32;
        (sx, top, bot)
    } else {
        let sx = (mon.physical_rect.left + mon.physical_rect.right) / 2;
        let top = ov
            .slots
            .first()
            .map(|s| ((ov.overlay_origin_dip.1 + s.local_rect.y) * scale).round() as i32)
            .unwrap_or(mon.physical_rect.bottom - 58);
        let bot = ov
            .slots
            .first()
            .map(|s| ((ov.overlay_origin_dip.1 + s.local_rect.bottom()) * scale).round() as i32)
            .unwrap_or(mon.physical_rect.bottom - 8);
        (sx, top, bot)
    };
    PopoverAnchor {
        cx: if align_right { 0 } else { cx },
        bar_top,
        bar_bottom,
        mon_left: mon.physical_rect.left,
        mon_top: mon.physical_rect.top,
        mon_right: mon.physical_rect.right,
        mon_bottom: mon.physical_rect.bottom,
        scale,
        edge,
    }
}

pub fn trigger_timer_from_palette(minutes: u32, label: String) {
    STATE.with(|cell| {
        if let Some(sh) = cell.borrow_mut().as_mut() {
            let secs = minutes as u64 * 60;
            sh.timer = TimerState::Running {
                end: Instant::now() + Duration::from_secs(secs),
                total_secs: secs,
                label,
            };
            sh.last_render_sig.clear();
            repaint_all_overlays(sh);
        }
    });
}

fn snapshot_popover_data(sh: &ShellState, active_monitor_hmon: isize) -> PopoverData {
    PopoverData {
        cfg: sh.cfg.clone(),
        disk: sh.disk,
        drives: sh.drives.clone(),
        stats: sh.stats,
        cpu_history: sh.cpu_history.clone(),
        top_ram: sh.top_ram.clone(),
        top_cpu: sh.top_cpu.clone(),
        ai_accounts: sh.ai_accounts.clone(),
        audio: sh.audio,
        audio_peak: sh.audio_peak,
        app_sessions: sh.app_sessions.clone(),
        displays: sh.displays.clone(),
        active_monitor_hmon,
        installed_apps: sh.installed_apps.clone(),
        background_apps: sh.background_apps.clone(),
        notifications: sh.notifications.items.clone(),
        timer: sh.timer.clone(),
        media: sh.media.clone(),
        screenshots: sh.screenshots.history.clone(),
        clipboard_items: clipboard_ui::snapshot_history(),
        startup_ms: sh.startup_ms,
        uptime_secs: sh.started_at.elapsed().as_secs(),
    }
}

fn create_monitor_overlay(
    gfx: &Rc<Gfx>,
    hinst: windows::Win32::Foundation::HINSTANCE,
    class_name: windows::core::PCWSTR,
    mon: monitors::MonitorInfo,
) -> Result<MonitorOverlay, String> {
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            class_name,
            w!("Glaze Glass Bar"),
            WS_POPUP,
            mon.physical_rect.left,
            mon.physical_rect.top,
            mon.physical_rect.width(),
            160,
            None,
            None,
            Some(hinst),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?;

        let interop: ICompositorDesktopInterop =
            gfx.compositor.cast().map_err(|e| format!("DesktopInterop: {e}"))?;
        let target = interop
            .CreateDesktopWindowTarget(hwnd, true)
            .map_err(|e| format!("CreateDesktopWindowTarget: {e}"))?;

        let root = gfx
            .compositor
            .CreateContainerVisual()
            .map_err(|e| e.to_string())?;
        target.SetRoot(&root).map_err(|e| e.to_string())?;

        Ok(MonitorOverlay {
            hwnd,
            monitor: mon,
            _target: target,
            root,
            slots: Vec::new(),
            cached_style: None,
            start_btn_x1: 0.0,
            start_btn_y1: 0.0,
            app_hits: Vec::new(),
            overlay_origin_dip: (0.0, 0.0),
            overlay_size_px: (800.0, 140.0),
            bar_rect_dip: rect(0.0, 0.0, 800.0, 46.0),
            hovered_idx: None,
            hovered_app_idx: None,
            pressed_idx: None,
            hidden_for_game: false,
            auto_hidden: false,
            last_bar_interaction: Instant::now(),
            island_glow: Vec::new(),
            icon_scales: [Animated::new(1.0); 10],
            tracking_mouse: false,
        })
    }
}

/// Reconciles `sh.overlays` against live attached monitors and `cfg.geometry.all_monitors`.
fn reconcile_monitor_overlays(sh: &mut ShellState) {
    let all_mons = monitors::list_monitors();
    if all_mons.is_empty() {
        return;
    }
    let desired: Vec<monitors::MonitorInfo> = if sh.cfg.geometry.all_monitors {
        all_mons
    } else {
        all_mons.into_iter().take(1).collect()
    };

    let same_handles = sh.overlays.len() == desired.len()
        && sh
            .overlays
            .iter()
            .zip(desired.iter())
            .all(|(o, m)| o.monitor.handle == m.handle);

    if same_handles {
        for (ov, mon) in sh.overlays.iter_mut().zip(desired.into_iter()) {
            ov.monitor = mon;
        }
        return;
    }

    // Keep primary_hwnd alive (timers/hotkeys/win_key are anchored to it!), update its monitor,
    // and destroy/recreate secondary monitor overlays cleanly.
    if let Some(first_mon) = desired.first() {
        if let Some(first_ov) = sh.overlays.first_mut() {
            first_ov.monitor = first_mon.clone();
            first_ov.cached_style = None;
        }
    }
    while sh.overlays.len() > 1 {
        if let Some(extra) = sh.overlays.pop() {
            unsafe {
                let _ = DestroyWindow(extra.hwnd);
            }
        }
    }

    if let Ok(hinst) = unsafe { GetModuleHandleW(None) } {
        let class_name = w!("Win10BetterUIGlassOverlay");
        for mon in desired.into_iter().skip(1) {
            if let Ok(ov) = create_monitor_overlay(&sh.gfx, hinst.into(), class_name, mon) {
                if !sh.manual_hidden {
                    unsafe {
                        let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                sh.overlays.push(ov);
            }
        }
    }
}

fn filter_windows_for_monitor<'a>(
    wins: &'a [win_enum::AppWindow],
    mon: &monitors::MonitorInfo,
    mon_idx: usize,
    cfg: &Config,
) -> Vec<&'a win_enum::AppWindow> {
    let pinned = cfg.monitor_pinned.get(&mon_idx);
    let matches_pinned = |w: &win_enum::AppWindow| -> bool {
        pinned.is_some_and(|list| {
            let pname = w.process_name.to_ascii_lowercase();
            list.iter().any(|p| pname.contains(&p.to_ascii_lowercase()))
        })
    };
    match cfg.geometry.monitor_app_filter {
        MonitorAppFilter::AllMonitors => wins.iter().collect(),
        MonitorAppFilter::ThisMonitorOnly => wins
            .iter()
            .filter(|w| w.monitor_handle == mon.handle || matches_pinned(w))
            .collect(),
        MonitorAppFilter::PrimaryOnly => {
            if mon.is_primary {
                wins.iter().collect()
            } else {
                wins.iter().filter(|w| matches_pinned(w)).collect()
            }
        }
    }
}

fn active_spring(cfg: &Config) -> Option<Spring> {
    cfg.motion.effective_spring().map(|(w, z)| Spring::new(w, z))
}

fn compute_island_sizes(
    cfg: &Config,
    win_count: usize,
    ai_count: usize,
    custom: &[(String, String, bool)],
) -> Vec<IslandSize> {
    let visible = cfg.visible_islands();
    let app_slots = win_count.clamp(1, 10);
    let icon_pitch = cfg.geometry.icon_size + 10.0;
    let mut sizes = Vec::new();
    for id in &visible {
        let w = match id {
            IslandId::Disks => 112.0,
            IslandId::Memory => 118.0,
            IslandId::Processor => 104.0,
            IslandId::Network => 102.0,
            IslandId::Clock => {
                if cfg.show_seconds {
                    142.0
                } else {
                    118.0
                }
            }
            IslandId::Pill => 214.0,
            IslandId::Start => cfg.geometry.height,
            IslandId::Apps => (44.0 + app_slots as f32 * icon_pitch + 14.0).min(490.0),
            IslandId::Stats => 172.0,
            IslandId::AiLimits => match cfg.ai_limits.bar_display {
                AiBarDisplayMode::RingsOnly => (ai_count.clamp(1, 4) as f32 * 24.0 + 22.0).max(50.0),
                AiBarDisplayMode::WithNumbers => {
                    (ai_count.clamp(1, 3) as f32 * 56.0 + 18.0).max(74.0)
                }
                AiBarDisplayMode::WithNames => {
                    (ai_count.clamp(1, 2) as f32 * 96.0 + 18.0).max(96.0)
                }
            },
            IslandId::QuickSettings => {
                let mut q = 136.0;
                if cfg.geometry.show_ime_indicator {
                    q += 38.0;
                }
                if cfg.geometry.show_desktop_strip {
                    q += 12.0;
                }
                q
            }
            IslandId::Tray => 42.0,
            IslandId::Notifications => 42.0,
            IslandId::Profile => 78.0,
            IslandId::Studio => 46.0,
            IslandId::Custom(_) => 108.0,
        };
        sizes.push(IslandSize {
            id: id.clone(),
            width: w,
        });
    }
    for (label, val, _) in custom {
        sizes.push(IslandSize {
            id: IslandId::Custom(label.clone()),
            width: ((label.len() + val.len()) as f32 * 7.0 + 30.0).clamp(84.0, 170.0),
        });
    }
    sizes
}

fn effective_auto_hide_mode(cfg: &Config) -> AutoHideMode {
    if cfg.geometry.auto_hide == AutoHideMode::Always {
        return AutoHideMode::Always;
    }
    if cfg.geometry.dock_mode == DockMode::AutoHideSmart {
        return AutoHideMode::Smart;
    }
    if let Some(m) = cfg.active_profile_ref().and_then(|p| p.auto_hide) {
        return m;
    }
    cfg.geometry.auto_hide
}

fn foreground_overlaps_bar(ov: &MonitorOverlay, edge: BarEdge) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut cls_buf = [0u16; 64];
        let clen = GetClassNameW(fg, &mut cls_buf);
        if clen > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Win10BetterUIGlassOverlay"
                    | "GlazeV4GpuGlassPopover"
                    | "GlazeV5GpuGlassPopover"
                    | "GlazeV3GpuStudio"
                    | "GlazeV4AltTabSwitcher"
                    | "GlazeV3GpuPalette"
            ) {
                return false;
            }
        }
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST).0 as isize;
        if fg_mon != ov.monitor.handle {
            return false;
        }
        let mut wr = RECT::default();
        if GetWindowRect(fg, &mut wr).is_err() {
            return false;
        }
        let sc = ov.monitor.rect.scale;
        let bar_l = (ov.bar_rect_dip.x * sc).round() as i32;
        let bar_t = (ov.bar_rect_dip.y * sc).round() as i32;
        let bar_r = (ov.bar_rect_dip.right() * sc).round() as i32;
        let bar_b = (ov.bar_rect_dip.bottom() * sc).round() as i32;
        let overlaps = wr.right > bar_l && wr.left < bar_r && wr.bottom > bar_t && wr.top < bar_b;
        match edge {
            BarEdge::Bottom | BarEdge::Top | BarEdge::Left | BarEdge::Right => overlaps,
        }
    }
}

fn cursor_in_reveal_zone(ov: &MonitorOverlay, cfg: &Config, cur: POINT) -> bool {
    let m = ov.monitor.physical_rect;
    if cur.x < m.left || cur.x >= m.right || cur.y < m.top || cur.y >= m.bottom {
        return false;
    }
    let zone = (cfg.geometry.reveal_zone_px.max(4.0) * ov.monitor.rect.scale).round() as i32;
    match cfg.geometry.edge {
        BarEdge::Bottom => cur.y >= m.bottom - zone,
        BarEdge::Top => cur.y <= m.top + zone,
        BarEdge::Left => cur.x <= m.left + zone,
        BarEdge::Right => cur.x >= m.right - zone,
    }
}

fn apply_auto_hide_visual(ov: &MonitorOverlay, cfg: &Config) {
    let sc = ov.monitor.rect.scale;
    let slide = (cfg.geometry.height + cfg.geometry.edge_margin + 28.0) * sc;
    let (ox, oy, op) = if ov.auto_hidden {
        match cfg.geometry.edge {
            BarEdge::Bottom => (0.0, slide, 0.0),
            BarEdge::Top => (0.0, -slide, 0.0),
            BarEdge::Left => (-slide, 0.0, 0.0),
            BarEdge::Right => (slide, 0.0, 0.0),
        }
    } else {
        (0.0, 0.0, cfg.glass.bar_opacity.clamp(0.15, 1.0))
    };
    let _ = ov.root.SetOffset(Vector3 { X: ox, Y: oy, Z: 0.0 });
    let _ = ov.root.SetOpacity(op);
}

fn update_auto_hide(sh: &mut ShellState) {
    let mode = effective_auto_hide_mode(&sh.cfg);
    if mode == AutoHideMode::Never || sh.try_mode {
        for ov in &mut sh.overlays {
            if ov.auto_hidden {
                ov.auto_hidden = false;
                apply_auto_hide_visual(ov, &sh.cfg);
            }
        }
        return;
    }

    let mut cur = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cur);
    }
    let pop_open = popovers::is_popover_open();

    for ov in &mut sh.overlays {
        let in_zone = cursor_in_reveal_zone(ov, &sh.cfg, cur);
        let hovering_bar = ov.hovered_idx.is_some();
        if in_zone || hovering_bar || pop_open {
            ov.last_bar_interaction = Instant::now();
            if ov.auto_hidden {
                ov.auto_hidden = false;
                apply_auto_hide_visual(ov, &sh.cfg);
            }
            continue;
        }
        if ov.last_bar_interaction.elapsed() < Duration::from_millis(450) {
            continue;
        }
        let want_hide = match mode {
            AutoHideMode::Never => false,
            AutoHideMode::Always => true,
            AutoHideMode::Smart => foreground_overlaps_bar(ov, sh.cfg.geometry.edge),
        };
        if want_hide != ov.auto_hidden {
            ov.auto_hidden = want_hide;
            apply_auto_hide_visual(ov, &sh.cfg);
        }
    }
}

fn rebuild_all_overlays(sh: &mut ShellState, animate: bool) {
    sh.palette = build_glaze_palette(&sh.cfg, sh.wallpaper_accent);
    sh.gfx.shared.set_family(&sh.cfg.glass.font_family);
    let spring = if animate { active_spring(&sh.cfg) } else { None };
    let backdrop_solid = matches!(sh.cfg.glass.backdrop, BackdropMode::Solid);
    let backdrop = if backdrop_solid {
        Backdrop::Solid
    } else {
        Backdrop::Live
    };
    let native_edge = taskbar::native_taskbar_edge();

    for idx in 0..sh.overlays.len() {
        let mon = sh.overlays[idx].monitor.clone();
        let mon_win_count = filter_windows_for_monitor(&sh.windows, &mon, idx, &sh.cfg).len();
        let sizes = compute_island_sizes(
            &sh.cfg,
            mon_win_count,
            sh.ai_accounts.len(),
            &sh.custom_values,
        );
        let scale = mon.rect.scale;
        // Apply native taskbar clearance ONLY when bar shares the native taskbar's actual edge!
        let try_offset = if (sh.try_mode || !sh.cfg.replace_taskbar)
            && sh.cfg.geometry.edge == native_edge
        {
            46.0
        } else {
            0.0
        };
        let layout: BarLayout = compute_bar_layout(mon.rect, &sh.cfg.geometry, &sizes, try_offset);

        let pad_dip = 46.0f32;
        let ov_x_dip = (layout.bar_x - pad_dip).max(mon.rect.x);
        let ov_y_dip = (layout.bar_y - pad_dip).max(mon.rect.y);
        let ov_r_dip = (layout.bar_x + layout.bar_width + pad_dip).min(mon.rect.x + mon.rect.width);
        let ov_b_dip =
            (layout.bar_y + layout.bar_height + pad_dip).min(mon.rect.y + mon.rect.height);
        let ov_w_dip = (ov_r_dip - ov_x_dip).max(96.0);
        let ov_h_dip = (ov_b_dip - ov_y_dip).max(96.0);
        // Re-clamp origin if width/height bumped against right/bottom edge
        let ov_x_dip = ov_x_dip.min(mon.rect.x + mon.rect.width - ov_w_dip).max(mon.rect.x);
        let ov_y_dip = ov_y_dip.min(mon.rect.y + mon.rect.height - ov_h_dip).max(mon.rect.y);

        let px_x = (ov_x_dip * scale).round() as i32;
        let px_y = (ov_y_dip * scale).round() as i32;
        let px_w = (ov_w_dip * scale).round() as i32;
        let px_h = (ov_h_dip * scale).round() as i32;

        let ov = &mut sh.overlays[idx];
        ov.overlay_origin_dip = (ov_x_dip, ov_y_dip);
        ov.overlay_size_px = (px_w as f32, px_h as f32);
        ov.bar_rect_dip = rect(layout.bar_x, layout.bar_y, layout.bar_width, layout.bar_height);

        unsafe {
            let _ = SetWindowPos(
                ov.hwnd,
                Some(HWND_TOPMOST),
                px_x,
                px_y,
                px_w,
                px_h,
                SWP_NOACTIVATE,
            );
        }

        let shadow_s = if sh.cfg.glass.shadow_enabled {
            sh.cfg.glass.shadow_strength
        } else {
            0.0
        };
        let style_key = OverlayStyleKey {
            backdrop_solid,
            scale_bits: scale.to_bits(),
            shadow_bits: shadow_s.to_bits(),
            blur_bits: sh.cfg.glass.blur_radius.to_bits(),
            palette: sh.palette,
        };
        let style_changed = ov
            .cached_style
            .as_ref()
            .is_none_or(|(k, _)| *k != style_key);
        if style_changed {
            let Ok(new_style) = GlassStyle::new_with_blur(
                &sh.gfx,
                backdrop.clone(),
                scale,
                shadow_s,
                sh.cfg.glass.blur_radius,
            ) else {
                continue;
            };
            ov.cached_style = Some((style_key, new_style));
        }

        let ids_match = ov.slots.len() == layout.islands.len()
            && ov
                .slots
                .iter()
                .zip(layout.islands.iter())
                .all(|(s, i)| s.id == i.id);

        if !ids_match {
            if let Ok(kids) = ov.root.Children() {
                let _ = kids.RemoveAll();
            }
            ov.slots.clear();
            for isl in &layout.islands {
                if let (Ok(glass), Ok(layer)) =
                    (Glass::new(&sh.gfx, ov.overlay_size_px), sh.gfx.layer())
                {
                    // Single crisp D2D bevel rim only — eliminates blurry double-rim halo!
                    let _ = glass.set_rim_visible(false);
                    let _ = glass.content.Children().and_then(|c| c.InsertAtTop(&layer.visual));
                    let _ = ov.root.Children().and_then(|c| c.InsertAtTop(&glass.root));
                    let _ = glass.show();
                    ov.slots.push(IslandSlot {
                        id: isl.id.clone(),
                        glass,
                        layer,
                        local_rect: rect(0.0, 0.0, 0.0, 0.0),
                    });
                }
            }
            ov.island_glow = vec![Animated::new(0.0); ov.slots.len()];
        }

        let style_ref = ov.cached_style.as_ref().map(|(_, s)| s);
        for (slot, isl) in ov.slots.iter_mut().zip(layout.islands.iter()) {
            let lx_dip = isl.x - ov_x_dip;
            let ly_dip = isl.y - ov_y_dip;
            slot.local_rect = rect(lx_dip, ly_dip, isl.width, isl.height);

            let _ = slot
                .glass
                .resize_overlay(ov.overlay_size_px.0, ov.overlay_size_px.1);
            if style_changed || !ids_match {
                if let Some(st_ref) = style_ref {
                    let _ = slot.glass.style(st_ref, &sh.palette);
                }
            }

            let sx_px = (lx_dip * scale).round();
            let sy_px = (ly_dip * scale).round();
            let sw_px = (isl.width * scale).round();
            let sh_px = (isl.height * scale).round();
            let shape = Shape {
                rect: rect(sx_px, sy_px, sw_px, sh_px),
                radius: sh.cfg.geometry.corner_radius * scale,
            };
            let _ = slot.glass.move_to(shape, spring);
            let _ = slot.layer.visual.SetOffset(Vector3 {
                X: sx_px,
                Y: sy_px,
                Z: 0.0,
            });
        }
        apply_auto_hide_visual(ov, &sh.cfg);
    }

    repaint_all_overlays(sh);
}

fn repaint_all_overlays(sh: &mut ShellState) {
    let clock_str = format_clock(sh.cfg.clock_24h, sh.cfg.show_seconds);
    let pal = sh.palette;
    let icon_size = sh.cfg.geometry.icon_size;
    let ui_scale = sh.cfg.glass.ui_scale;
    let hover_style = sh.cfg.motion.hover_style;
    let is_vertical = matches!(sh.cfg.geometry.edge, BarEdge::Left | BarEdge::Right);

    // Lazily load compact pill screenshot thumbnail once per captured path
    if let Some(ref sc) = sh.screenshots.latest {
        let need_load = sh
            .pill_shot_thumb
            .as_ref()
            .is_none_or(|(p, _)| *p != sc.path);
        if need_load {
            sh.pill_shot_thumb = icons::load_image_bitmap(&sc.path, 96, 64)
                .map(|(bmp, _, _)| (sc.path.clone(), bmp));
        }
    } else if sh.pill_shot_thumb.is_some() {
        sh.pill_shot_thumb = None;
    }

    let pill_thumb = sh.pill_shot_thumb.as_ref().map(|(_, b)| b.clone());

    let all_wins: Vec<(win_enum::AppWindow, Option<Rc<Bitmap>>)> = sh
        .windows
        .iter()
        .map(|w| {
            let bmp = sh.icons.get_for_window(w.hwnd, &w.process_name);
            (w.clone(), bmp)
        })
        .collect();

    let now = Instant::now();
    for (mon_idx, ov) in sh.overlays.iter_mut().enumerate() {
        let scale = ov.monitor.rect.scale;
        let pinned = sh.cfg.monitor_pinned.get(&mon_idx);
        let shown_wins: Vec<&(win_enum::AppWindow, Option<Rc<Bitmap>>)> = all_wins
            .iter()
            .filter(|(w, _)| {
                let matches_pin = pinned.is_some_and(|list| {
                    let pn = w.process_name.to_ascii_lowercase();
                    list.iter().any(|p| pn.contains(&p.to_ascii_lowercase()))
                });
                match sh.cfg.geometry.monitor_app_filter {
                    MonitorAppFilter::AllMonitors => true,
                    MonitorAppFilter::ThisMonitorOnly => {
                        w.monitor_handle == ov.monitor.handle || matches_pin
                    }
                    MonitorAppFilter::PrimaryOnly => ov.monitor.is_primary || matches_pin,
                }
            })
            .take(10)
            .collect();

        let hov_app_title = ov
            .hovered_app_idx
            .and_then(|i| shown_wins.get(i))
            .map(|(w, _)| w.title.clone());
        let hov_app_idx = ov.hovered_app_idx;
        let hov_island = ov.hovered_idx;
        let glows: Vec<f32> = ov
            .island_glow
            .iter()
            .map(|a| a.value(now).clamp(0.0, 1.0))
            .collect();
        let scales: [f32; 10] =
            std::array::from_fn(|i| ov.icon_scales[i].value(now).clamp(1.0, 1.42));

        ov.app_hits.clear();

        for (slot_idx, slot) in ov.slots.iter().enumerate() {
            let w = slot.local_rect.w;
            let h = slot.local_rect.h;
            let is_hov = hov_island == Some(slot_idx);
            let glow_t = glows.get(slot_idx).copied().unwrap_or(0.0);
            let id = slot.id.clone();

            if matches!(id, IslandId::Apps) {
                if is_vertical {
                    ov.start_btn_x1 = slot.local_rect.right();
                    ov.start_btn_y1 = slot.local_rect.y + 40.0;
                    if !shown_wins.is_empty() {
                        let avail = (h - 46.0).max(32.0);
                        let pitch = (avail / shown_wins.len() as f32).min(icon_size + 8.0);
                        let start_y = slot.local_rect.y + 44.0;
                        for (i, (win, _)) in shown_wins.iter().enumerate() {
                            let y0 = start_y + i as f32 * pitch;
                            ov.app_hits.push(AppHit {
                                x0: slot.local_rect.x,
                                y0,
                                x1: slot.local_rect.right(),
                                y1: y0 + pitch,
                                hwnd: win.hwnd,
                                title: win.title.clone(),
                                process_name: win.process_name.clone(),
                            });
                        }
                    }
                } else {
                    ov.start_btn_x1 = slot.local_rect.x + 42.0;
                    ov.start_btn_y1 = slot.local_rect.bottom();
                    if !shown_wins.is_empty() {
                        let avail = (w - 50.0).max(32.0);
                        let pitch = (avail / shown_wins.len() as f32).min(icon_size + 10.0);
                        let start_x = slot.local_rect.x + 46.0;
                        for (i, (win, _)) in shown_wins.iter().enumerate() {
                            let x0 = start_x + i as f32 * pitch;
                            ov.app_hits.push(AppHit {
                                x0,
                                y0: slot.local_rect.y,
                                x1: x0 + pitch,
                                y1: slot.local_rect.bottom(),
                                hwnd: win.hwnd,
                                title: win.title.clone(),
                                process_name: win.process_name.clone(),
                            });
                        }
                    }
                }
            }

            let paint_res = slot.layer.paint(w, h, scale, |p| {
                // Glaze v5.0 Liquid Glassmorphism chrome (subsurface caustic orbs + grain + single bevel rim)
                paint_crystal_chrome_cfg(p, w, h, sh.cfg.geometry.corner_radius, pal, &sh.cfg);

                if glow_t > 0.01 {
                    let (fill_a, stroke_a) = match hover_style {
                        HoverAnimationStyle::Glow => (0.20, 0.78),
                        HoverAnimationStyle::Minimal => (0.06, 0.24),
                        _ => (0.12, 0.48),
                    };
                    p.fill(
                        rect(0.0, 0.0, w, h),
                        sh.cfg.geometry.corner_radius,
                        pal.accent.alpha(fill_a * glow_t),
                    );
                    p.stroke(
                        rect(0.5, 0.5, w - 1.0, h - 1.0),
                        sh.cfg.geometry.corner_radius,
                        1.15,
                        pal.accent.alpha(stroke_a * glow_t),
                    );
                }

                // Compact vertical rendering for Left / Right docked edges
                if is_vertical {
                    match &id {
                        IslandId::Disks => {
                            let col = if sh.disk.used_fraction > 0.90 { pal.warn } else { pal.accent };
                            p.icon(ICON_DISK, rect(0.0, 5.0, w, 20.0), 13.0, col);
                            p.text(&format!("{:.0}G", sh.disk.free_gb), rect(2.0, 24.0, w - 4.0, 16.0), TextStyle { size: 9.8 * ui_scale, weight: 700, align: Align::Center, color: pal.text, wrap: false });
                        }
                        IslandId::Memory => {
                            let col = if sh.stats.ram_percent >= 85 { pal.warn } else { pal.accent };
                            p.icon(ICON_MEM, rect(0.0, 5.0, w, 20.0), 13.0, col);
                            p.text(&format!("{}%", sh.stats.ram_percent), rect(2.0, 24.0, w - 4.0, 16.0), TextStyle { size: 9.8 * ui_scale, weight: 700, align: Align::Center, color: pal.text, wrap: false });
                        }
                        IslandId::Processor | IslandId::Stats => {
                            p.icon(ICON_CPU, rect(0.0, 5.0, w, 20.0), 13.0, pal.accent);
                            p.text(&format!("{:.0}%", sh.stats.cpu_percent), rect(2.0, 24.0, w - 4.0, 16.0), TextStyle { size: 9.8 * ui_scale, weight: 700, align: Align::Center, color: pal.text, wrap: false });
                        }
                        IslandId::Network => {
                            p.icon(ICON_NET, rect(0.0, 5.0, w, 20.0), 13.0, pal.accent);
                            p.text(&network::format_speed(sh.net_speed.down_kbps), rect(2.0, 24.0, w - 4.0, 16.0), TextStyle { size: 8.8 * ui_scale, weight: 600, align: Align::Center, color: pal.text, wrap: false });
                        }
                        IslandId::Clock => {
                            let lt = unsafe { GetLocalTime() };
                            p.icon(ICON_CLOCK, rect(0.0, 6.0, w, 18.0), 12.0, pal.accent);
                            p.text(&format!("{:02}:{:02}", lt.wHour, lt.wMinute), rect(2.0, 24.0, w - 4.0, 18.0), TextStyle { size: 10.5 * ui_scale, weight: 700, align: Align::Center, color: pal.text, wrap: false });
                        }
                        IslandId::Pill => {
                            let ic = if sh.screenshots.latest.is_some() {
                                ICON_CAMERA
                            } else if !matches!(sh.timer, TimerState::Idle) {
                                ICON_TIMER
                            } else if sh.media.as_ref().is_some_and(|m| m.is_playing) {
                                ICON_MUSIC
                            } else {
                                ICON_GRID
                            };
                            p.icon(ic, rect(0.0, 0.0, w, h), 16.0, pal.accent);
                        }
                        IslandId::Start => {
                            p.icon(ICON_SEARCH, rect(0.0, 0.0, w, h), 15.0 * ui_scale, pal.accent);
                        }
                        IslandId::Apps => {
                            p.icon(ICON_GRID, rect(0.0, 8.0, w, 26.0), 15.0, pal.text);
                            p.fill(rect(10.0, 38.0, w - 20.0, 1.0), 0.5, pal.line);
                            if !shown_wins.is_empty() {
                                let avail = (h - 46.0).max(32.0);
                                let pitch = (avail / shown_wins.len() as f32).min(icon_size + 8.0);
                                let start_y = 44.0;
                                for (i, (win, bmp)) in shown_wins.iter().enumerate() {
                                    let cy = start_y + i as f32 * pitch + pitch * 0.5;
                                    let cx = w * 0.5;
                                    let draw_sz = icon_size.min(w - 10.0).min(pitch - 4.0);
                                    if win.is_foreground || (is_hov && hov_app_idx == Some(i)) {
                                        let bg = if win.is_foreground { pal.accent.alpha(0.24) } else { pal.card };
                                        p.fill(rect(4.0, cy - pitch * 0.44, w - 8.0, pitch * 0.88), 10.0, bg);
                                    }
                                    let icon_rc = rect(cx - draw_sz * 0.5, cy - draw_sz * 0.5, draw_sz, draw_sz);
                                    if let Some(b) = bmp {
                                        p.image_fit(b, icon_rc, if win.is_minimized { 0.58 } else { 1.0 });
                                    } else {
                                        p.icon(ICON_APP_FALLBACK, icon_rc, 16.0, pal.text);
                                    }
                                    let ind_h = if win.is_foreground { 14.0 } else { 4.0 };
                                    p.fill(rect(3.0, cy - ind_h * 0.5, 2.5, ind_h), 1.2, if win.is_foreground { pal.accent } else { pal.faint });
                                }
                            }
                        }
                        IslandId::AiLimits => {
                            let left = sh.ai_accounts.first().map(|a| a.min_left_pct() / 100.0).unwrap_or(0.0);
                            p.ring(w * 0.5, h * 0.5, 9.0, 2.2, left, if left <= 0.25 && !sh.ai_accounts.is_empty() { pal.warn } else { pal.accent }, pal.track);
                        }
                        IslandId::QuickSettings => {
                            let glyph = if sh.audio.muted { ICON_MUTE } else { ICON_VOLUME };
                            p.icon(glyph, rect(0.0, 8.0, w, 24.0), 14.0, if sh.audio.muted { pal.warn } else { pal.text });
                            p.icon(ICON_BELL, rect(0.0, h - 32.0, w, 24.0), 13.0, if !sh.notifications.items.is_empty() && !sh.cfg.dnd { pal.accent } else { pal.dim });
                        }
                        IslandId::Tray => p.icon(ICON_CHEVRON_UP, rect(0.0, 0.0, w, h), 13.0, pal.text),
                        IslandId::Notifications => p.icon(ICON_BELL, rect(0.0, 0.0, w, h), 13.5, pal.accent),
                        IslandId::Profile => p.circle(w * 0.5, h * 0.5, 5.0, pal.accent),
                        IslandId::Studio => p.icon(ICON_GEAR, rect(0.0, 0.0, w, h), 15.0, pal.accent),
                        IslandId::Custom(_) => p.circle(w * 0.5, h * 0.5, 4.5, pal.accent),
                    }
                    return;
                }

                // Sleek Horizontal Liquid Glass Bar Islands
                match &id {
                    IslandId::Disks => {
                        let cy = h * 0.5;
                        let col = if sh.disk.used_fraction > 0.90 { pal.warn } else { pal.accent };
                        p.ring(18.0, cy, 7.8, 2.3, sh.disk.used_fraction, col, pal.track);
                        p.text(
                            &format!("{:.1}G", sh.disk.free_gb),
                            rect(31.0, 0.0, 48.0, h),
                            TextStyle { size: 11.6 * ui_scale, weight: 700, align: Align::Left, color: pal.text, wrap: false },
                        );
                        p.text(
                            "free",
                            rect(76.0, 0.0, w - 82.0, h),
                            TextStyle { size: 10.4 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                        );
                    }
                    IslandId::Memory => {
                        let cy = h * 0.5;
                        let frac = (sh.stats.ram_percent as f32 / 100.0).clamp(0.0, 1.0);
                        let col = if sh.stats.ram_percent >= 85 { pal.warn } else { pal.accent };
                        p.ring(18.0, cy, 7.8, 2.3, frac, col, pal.track);
                        p.text(
                            &format!("{}%", sh.stats.ram_percent),
                            rect(31.0, 0.0, 34.0, h),
                            TextStyle { size: 11.6 * ui_scale, weight: 700, align: Align::Left, color: pal.text, wrap: false },
                        );
                        p.text(
                            &format!("{:.1}G", sh.stats.ram_used_gb),
                            rect(65.0, 0.0, w - 72.0, h),
                            TextStyle { size: 10.8 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                        );
                    }
                    IslandId::Processor => {
                        p.text(
                            &format!("{:2.0}%", sh.stats.cpu_percent),
                            rect(12.0, 0.0, 34.0, h),
                            TextStyle { size: 11.6 * ui_scale, weight: 700, align: Align::Left, color: pal.text, wrap: false },
                        );
                        p.chart(rect(46.0, 12.0, (w - 58.0).max(16.0), (h - 24.0).max(8.0)), &sh.cpu_history, 1.8, pal.accent, true);
                    }
                    IslandId::Network => {
                        let active = sh.net_speed.down_kbps > 50.0 || sh.net_speed.up_kbps > 50.0;
                        p.icon(ICON_NET, rect(9.0, 0.0, 20.0, h), 12.5, if active { pal.accent } else { pal.dim });
                        p.text(
                            &network::format_speed(sh.net_speed.down_kbps),
                            rect(30.0, 0.0, w - 36.0, h),
                            TextStyle { size: 11.2 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );
                    }
                    IslandId::Clock => {
                        p.text(
                            &clock_str,
                            rect(8.0, 0.0, w - 16.0, h),
                            TextStyle { size: 12.0 * ui_scale, weight: 600, align: Align::Center, color: pal.text, wrap: false },
                        );
                    }
                    IslandId::Pill => {
                        if let Some(ref title) = hov_app_title {
                            let short: String = title.chars().take(26).collect();
                            p.text(
                                &short,
                                rect(12.0, 0.0, w - 24.0, h),
                                TextStyle { size: 12.0 * ui_scale, weight: 600, align: Align::Center, color: pal.text, wrap: false },
                            );
                        } else if let Some(ref sc) = sh.screenshots.latest {
                            let text_x = if let Some(ref thumb) = pill_thumb {
                                let th = (h - 12.0).max(18.0);
                                let tw = (th * 1.45).min(46.0);
                                let tr = rect(8.0, (h - th) * 0.5, tw, th);
                                p.clip(tr);
                                p.image_fit(thumb, tr, 1.0);
                                p.unclip();
                                p.stroke(tr, 6.0, 0.8, pal.rim.alpha(0.55));
                                14.0 + tw
                            } else {
                                p.icon(ICON_CAMERA, rect(12.0, 0.0, 24.0, h), 14.0, pal.accent);
                                38.0
                            };
                            let short: String = sc.name.chars().take(20).collect();
                            p.text(
                                &short,
                                rect(text_x, 4.0, (w - text_x - 10.0).max(20.0), h * 0.5),
                                TextStyle { size: 11.2 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                            p.text(
                                "Hover preview • Click drag",
                                rect(text_x, h * 0.48, (w - text_x - 10.0).max(20.0), h * 0.44),
                                TextStyle { size: 9.8 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                            );
                        } else if !matches!(sh.timer, TimerState::Idle) {
                            let (txt, col) = match &sh.timer {
                                TimerState::Running { end, label, .. } => {
                                    let rem = end.saturating_duration_since(Instant::now()).as_secs();
                                    (format!("{label}  {:02}:{:02}", rem / 60, rem % 60), pal.accent)
                                }
                                TimerState::Paused { remaining_secs, label, .. } => (
                                    format!("{label} (Paused) {:02}:{:02}", remaining_secs / 60, remaining_secs % 60),
                                    pal.dim,
                                ),
                                TimerState::Done { label, .. } => (format!("{label} Done!"), pal.warn),
                                TimerState::Idle => (String::new(), pal.accent),
                            };
                            p.icon(ICON_TIMER, rect(12.0, 0.0, 24.0, h), 14.0, col);
                            p.text(
                                &txt,
                                rect(38.0, 0.0, w - 48.0, h),
                                TextStyle { size: 12.0 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                        } else if let Some(ref m) = sh.media {
                            p.icon(
                                if m.is_playing { ICON_MUSIC } else { ICON_PLAY_PAUSE },
                                rect(12.0, 0.0, 24.0, h),
                                14.0,
                                pal.accent,
                            );
                            let short_t: String = m.title.chars().take(22).collect();
                            let short_a: String = if m.artist.is_empty() {
                                "Playing".into()
                            } else {
                                m.artist.chars().take(22).collect()
                            };
                            p.text(
                                &short_t,
                                rect(38.0, 4.0, w - 48.0, h * 0.50),
                                TextStyle { size: 11.4 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                            p.text(
                                &short_a,
                                rect(38.0, h * 0.48, w - 48.0, h * 0.45),
                                TextStyle { size: 10.0 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                            );
                        } else if let Some(ev_txt) = upcoming_event_countdown(&sh.cfg) {
                            p.icon(ICON_CLOCK, rect(12.0, 0.0, 24.0, h), 13.5, pal.accent);
                            p.text(
                                &ev_txt,
                                rect(38.0, 0.0, w - 48.0, h),
                                TextStyle { size: 11.8 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                        } else {
                            p.circle(18.0, h * 0.5, 3.8, pal.accent);
                            let mode_badge = if sh.cfg.geometry.click_through {
                                "Click-Through (Ctrl)"
                            } else {
                                sh.cfg.active_profile.as_str()
                            };
                            p.text(
                                &format!("Glaze  •  {mode_badge}"),
                                rect(29.0, 0.0, w - 38.0, h),
                                TextStyle { size: 12.0 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                        }
                    }
                    IslandId::Start => {
                        p.icon(ICON_SEARCH, rect(0.0, 0.0, w, h), 15.0 * ui_scale, pal.accent);
                    }
                    IslandId::Apps => {
                        p.icon(ICON_GRID, rect(8.0, 0.0, 28.0, h), 15.0, pal.text);
                        p.fill(rect(40.0, 12.0, 1.0, h - 24.0), 0.5, pal.line);

                        if !shown_wins.is_empty() {
                            let avail = (w - 50.0).max(32.0);
                            let pitch = (avail / shown_wins.len() as f32).min(icon_size + 10.0);
                            let start_x = 46.0;
                            for (i, (win, bmp)) in shown_wins.iter().enumerate() {
                                let cx = start_x + i as f32 * pitch + pitch * 0.5;
                                let cy = h * 0.5;
                                let item_hov = is_hov && hov_app_idx == Some(i);
                                let wave = scales.get(i).copied().unwrap_or(1.0);
                                let draw_sz = match hover_style {
                                    HoverAnimationStyle::Lift
                                    | HoverAnimationStyle::Glow
                                    | HoverAnimationStyle::Minimal => icon_size.min(h - 8.0),
                                    _ => (icon_size * wave).min(h - 8.0),
                                };
                                let y_lift = match hover_style {
                                    HoverAnimationStyle::Bounce => (wave - 1.0) * 14.0,
                                    HoverAnimationStyle::Lift => (wave - 1.0) * 18.0,
                                    HoverAnimationStyle::Glow | HoverAnimationStyle::Minimal => 0.0,
                                    HoverAnimationStyle::Wave => (wave - 1.0) * 10.0,
                                };

                                if win.is_foreground || item_hov {
                                    let bg = if win.is_foreground {
                                        pal.accent.alpha(0.24)
                                    } else {
                                        pal.raised.alpha(0.75)
                                    };
                                    p.fill(
                                        rect(cx - pitch * 0.43, 5.0, pitch * 0.86, h - 10.0),
                                        10.0,
                                        bg,
                                    );
                                }

                                // Clamp icon_y >= 2.5 so Bounce/Lift NEVER clips the top of app icons!
                                let icon_y = (cy - draw_sz * 0.5 - 1.5 - y_lift).max(2.5);
                                let icon_rc = rect(cx - draw_sz * 0.5, icon_y, draw_sz, draw_sz);
                                if let Some(b) = bmp {
                                    p.image_fit(b, icon_rc, if win.is_minimized { 0.58 } else { 1.0 });
                                } else {
                                    p.icon(ICON_APP_FALLBACK, icon_rc, 18.0, pal.text);
                                }

                                let bar_w = if win.is_foreground { 14.0 } else { 4.0 };
                                let bar_col = if win.is_foreground { pal.accent } else { pal.faint };
                                p.fill(rect(cx - bar_w * 0.5, h - 5.2, bar_w, 2.5), 1.3, bar_col);
                            }
                        }
                    }
                    IslandId::AiLimits => {
                        let cy = h * 0.5;
                        if sh.ai_accounts.is_empty() {
                            // Subtle empty muted ring (NOT a misleading fake 100% ring!)
                            p.ring(w * 0.5, cy, 7.5, 2.1, 0.0, pal.dim, pal.track);
                        } else {
                            match sh.cfg.ai_limits.bar_display {
                                AiBarDisplayMode::RingsOnly => {
                                    let n = sh.ai_accounts.len().min(4);
                                    let spacing = 22.0;
                                    let total_span = (n.saturating_sub(1)) as f32 * spacing;
                                    let start_x = (w - total_span) * 0.5;
                                    for (i, acc) in sh.ai_accounts.iter().take(n).enumerate() {
                                        let left = acc.min_left_pct() / 100.0;
                                        let col = if left <= 0.25 { pal.warn } else { pal.accent };
                                        p.ring(start_x + i as f32 * spacing, cy, 7.4, 2.2, left, col, pal.track);
                                    }
                                }
                                AiBarDisplayMode::WithNumbers => {
                                    let n = sh.ai_accounts.len().min(3);
                                    let cell_w = (w - 16.0) / n as f32;
                                    for (i, acc) in sh.ai_accounts.iter().take(n).enumerate() {
                                        let x0 = 8.0 + i as f32 * cell_w;
                                        let pct = acc.min_left_pct();
                                        let col = if pct <= 25.0 { pal.warn } else { pal.accent };
                                        p.ring(x0 + 10.0, cy, 6.5, 2.0, pct / 100.0, col, pal.track);
                                        p.text(
                                            &format!("{:.0}%", pct),
                                            rect(x0 + 20.0, 0.0, (cell_w - 22.0).max(20.0), h),
                                            TextStyle { size: 10.8 * ui_scale, weight: 700, align: Align::Left, color: pal.text, wrap: false },
                                        );
                                    }
                                }
                                AiBarDisplayMode::WithNames => {
                                    let n = sh.ai_accounts.len().min(2);
                                    let cell_w = (w - 16.0) / n as f32;
                                    for (i, acc) in sh.ai_accounts.iter().take(n).enumerate() {
                                        let x0 = 8.0 + i as f32 * cell_w;
                                        let pct = acc.min_left_pct();
                                        let col = if pct <= 25.0 { pal.warn } else { pal.accent };
                                        p.ring(x0 + 10.0, cy, 6.5, 2.0, pct / 100.0, col, pal.track);
                                        let short: String = acc.name.chars().take(6).collect();
                                        p.text(
                                            &format!("{short} {:.0}%", pct),
                                            rect(x0 + 20.0, 0.0, (cell_w - 22.0).max(28.0), h),
                                            TextStyle { size: 10.4 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                                        );
                                    }
                                }
                            }
                        }
                    }
                    IslandId::QuickSettings => {
                        // Single source of truth for sub-zone bounds (zero overlap at any DPI!)
                        let z = quick_settings_zones(&sh.cfg, w);
                        p.icon(ICON_CHEVRON_UP, rect(z.tray_x0, 0.0, z.tray_x1 - z.tray_x0, h), 11.5, pal.dim);
                        p.fill(rect(z.tray_x1 + 2.0, 13.0, 1.0, h - 26.0), 0.5, pal.line);

                        if let (Some(ix0), Some(ix1)) = (z.ime_x0, z.ime_x1) {
                            p.text(
                                &sh.ime_code,
                                rect(ix0, 0.0, ix1 - ix0, h),
                                TextStyle { size: 10.2 * ui_scale, weight: 700, align: Align::Center, color: pal.dim, wrap: false },
                            );
                            p.fill(rect(ix1 + 3.0, 13.0, 1.0, h - 26.0), 0.5, pal.line);
                        }

                        let glyph = if sh.audio.muted { ICON_MUTE } else { ICON_VOLUME };
                        let col = if sh.audio.muted { pal.warn } else { pal.text };
                        p.icon(glyph, rect(z.vol_x0, 0.0, 20.0, h), 13.5, col);
                        p.text(
                            &format!("{}%", sh.audio.volume_percent),
                            rect(z.vol_x0 + 21.0, 0.0, (z.vol_x1 - z.vol_x0 - 21.0).max(20.0), h),
                            TextStyle { size: 11.0 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );

                        p.fill(rect(z.bell_x0 - 3.0, 13.0, 1.0, h - 26.0), 0.5, pal.line);
                        let bell_col = if sh.cfg.dnd {
                            pal.dim
                        } else if !sh.notifications.items.is_empty() {
                            pal.accent
                        } else {
                            pal.text
                        };
                        p.icon(ICON_BELL, rect(z.bell_x0, 0.0, z.bell_x1 - z.bell_x0, h), 13.0, bell_col);
                        if !sh.notifications.items.is_empty() && !sh.cfg.dnd {
                            p.circle(z.bell_x0 + (z.bell_x1 - z.bell_x0) * 0.72, 13.0, 3.0, pal.accent);
                        }

                        if let Some(dx0) = z.desktop_x0 {
                            p.fill(rect(dx0 + 1.0, 12.0, 1.0, h - 24.0), 0.5, pal.line);
                            p.fill(rect(dx0 + 5.0, 14.0, 3.0, h - 28.0), 1.5, pal.accent.alpha(0.55));
                        }
                    }
                    IslandId::Tray => {
                        p.icon(ICON_CHEVRON_UP, rect(0.0, 0.0, w, h), 13.0, pal.text);
                    }
                    IslandId::Notifications => {
                        p.icon(
                            ICON_BELL,
                            rect(0.0, 0.0, w, h),
                            13.5,
                            if !sh.notifications.items.is_empty() { pal.accent } else { pal.text },
                        );
                    }
                    IslandId::Stats => {
                        p.text(
                            &format!("{:.0}% / {}%", sh.stats.cpu_percent, sh.stats.ram_percent),
                            rect(8.0, 0.0, w - 16.0, h),
                            TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Center, color: pal.text, wrap: false },
                        );
                    }
                    IslandId::Profile => {
                        p.circle(14.0, h * 0.5, 3.5, pal.accent);
                        p.text(
                            &sh.cfg.active_profile,
                            rect(22.0, 0.0, w - 28.0, h),
                            TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );
                    }
                    IslandId::Studio => {
                        p.icon(ICON_GEAR, rect(0.0, 0.0, w, h), 15.0, pal.accent);
                    }
                    IslandId::Custom(name) => {
                        if let Some((_, val, alert)) = sh.custom_values.iter().find(|(k, _, _)| k == name) {
                            p.text(
                                &format!("{name} {val}"),
                                rect(8.0, 0.0, w - 16.0, h),
                                TextStyle {
                                    size: 11.5 * ui_scale,
                                    weight: 600,
                                    align: Align::Center,
                                    color: if *alert { pal.warn } else { pal.text },
                                    wrap: false,
                                },
                            );
                        }
                    }
                }
            });
            if paint_res.is_err() {
                let _ = sh.gfx.force_recover();
            }
        }
    }
}

fn upcoming_event_countdown(cfg: &Config) -> Option<String> {
    let lt = unsafe { GetLocalTime() };
    let now_mins = lt.wHour as i32 * 60 + lt.wMinute as i32;
    let mut best: Option<(i32, &str)> = None;
    for ev in &cfg.calendar_events {
        if ev.year != lt.wYear as i32 || ev.month != lt.wMonth as u32 || ev.day != lt.wDay as u32 {
            continue;
        }
        let mut parts = ev.time.split(':');
        let h = parts.next().and_then(|s| s.trim().parse::<i32>().ok());
        let m = parts.next().and_then(|s| s.trim().parse::<i32>().ok());
        if let (Some(hh), Some(mm)) = (h, m) {
            let diff = (hh * 60 + mm) - now_mins;
            if (0..=30).contains(&diff) && best.is_none_or(|(bd, _)| diff < bd) {
                best = Some((diff, ev.title.as_str()));
            }
        }
    }
    best.map(|(diff, title)| {
        let short: String = title.chars().take(18).collect();
        if diff == 0 {
            format!("{short}  •  now")
        } else {
            format!("{short}  •  in {diff}m")
        }
    })
}

fn build_hover_preview_for(
    sh: &mut ShellState,
    ov_hwnd: HWND,
    app_idx: usize,
) -> Option<(Rc<Gfx>, Palette, Config, PopoverAnchor, Vec<PreviewWindowItem>)> {
    if popovers::is_popover_open() {
        return None;
    }
    let ov_i = sh.overlays.iter().position(|o| o.hwnd == ov_hwnd)?;
    let (target_hwnd, target_proc, anchor) = {
        let ov = &sh.overlays[ov_i];
        let hit = ov.app_hits.get(app_idx)?;
        let scale = ov.monitor.rect.scale;
        let mut anc = make_anchor_for_overlay(ov, None, false, sh.cfg.geometry.edge);
        anc.cx = ((ov.overlay_origin_dip.0 + (hit.x0 + hit.x1) * 0.5) * scale).round() as i32;
        (hit.hwnd, hit.process_name.clone(), anc)
    };
    let mut items = Vec::new();
    // Put hovered window first, plus up to 2 sibling windows from the same app!
    if let Some(primary_w) = sh.windows.iter().find(|w| w.hwnd == target_hwnd).cloned() {
        let ic = sh.icons.get_for_window(primary_w.hwnd, &primary_w.process_name);
        items.push(PreviewWindowItem {
            hwnd: primary_w.hwnd,
            title: primary_w.title,
            process_name: primary_w.process_name,
            is_minimized: primary_w.is_minimized,
            icon: ic,
        });
    }
    for w in sh.windows.clone() {
        if items.len() >= 3 {
            break;
        }
        if w.hwnd != target_hwnd
            && !target_proc.is_empty()
            && w.process_name.eq_ignore_ascii_case(&target_proc)
        {
            let ic = sh.icons.get_for_window(w.hwnd, &w.process_name);
            items.push(PreviewWindowItem {
                hwnd: w.hwnd,
                title: w.title,
                process_name: w.process_name,
                is_minimized: w.is_minimized,
                icon: ic,
            });
        }
    }
    if items.is_empty() {
        return None;
    }
    Some((sh.gfx.clone(), sh.palette, sh.cfg.clone(), anchor, items))
}

fn format_clock(clock_24h: bool, show_seconds: bool) -> String {
    let st = unsafe { GetLocalTime() };
    let dow = match st.wDayOfWeek {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        _ => "Sat",
    };
    let time = if clock_24h {
        if show_seconds {
            format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
        } else {
            format!("{:02}:{:02}", st.wHour, st.wMinute)
        }
    } else {
        let (h12, ampm) = match st.wHour {
            0 => (12, "AM"),
            1..=11 => (st.wHour, "AM"),
            12 => (12, "PM"),
            h => (h - 12, "PM"),
        };
        if show_seconds {
            format!("{h12}:{:02}:{:02} {ampm}", st.wMinute, st.wSecond)
        } else {
            format!("{h12}:{:02} {ampm}", st.wMinute)
        }
    };
    format!("{dow} {}  {time}", st.wDay)
}

fn hit_test_island(ov: &MonitorOverlay, x_dip: f32, y_dip: f32, lift_pad_top: f32, lift_pad_bot: f32) -> Option<usize> {
    ov.slots.iter().position(|s| {
        x_dip >= s.local_rect.x
            && x_dip <= s.local_rect.right()
            && y_dip >= s.local_rect.y - lift_pad_top
            && y_dip <= s.local_rect.bottom() + lift_pad_bot
    })
}

fn hit_test_app(ov: &MonitorOverlay, x_dip: f32, y_dip: f32) -> Option<usize> {
    ov.app_hits
        .iter()
        .position(|a| x_dip >= a.x0 && x_dip <= a.x1 && y_dip >= a.y0 - 8.0 && y_dip <= a.y1 + 4.0)
}

fn compute_render_sig(sh: &ShellState) -> String {
    let clk = format_clock(sh.cfg.clock_24h, sh.cfg.show_seconds);
    let fg = sh
        .windows
        .iter()
        .find(|w| w.is_foreground)
        .map(|w| w.hwnd)
        .unwrap_or(0);
    let t_sig = match &sh.timer {
        TimerState::Idle => 0u64,
        TimerState::Running { end, .. } => {
            10_000 + end.saturating_duration_since(Instant::now()).as_secs()
        }
        TimerState::Paused { remaining_secs, .. } => 20_000 + *remaining_secs,
        TimerState::Done { .. } => 99_999,
    };
    let sc_name = sh
        .screenshots
        .latest
        .as_ref()
        .map(|s| s.name.as_str())
        .unwrap_or("");
    let media_sig = sh
        .media
        .as_ref()
        .map(|m| format!("{}:{}", m.title, m.is_playing as u8))
        .unwrap_or_default();
    let ai_sig: u32 = sh
        .ai_accounts
        .iter()
        .map(|a| a.min_left_pct().round() as u32)
        .sum();
    let custom_sig = sh.custom_values.len();
    format!(
        "{clk}|{:.0}|{}|{:.0}|{:.1}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        sh.stats.cpu_percent,
        sh.stats.ram_percent,
        sh.net_speed.down_kbps,
        sh.disk.free_gb,
        sh.audio.volume_percent,
        sh.audio.muted as u8,
        sh.windows.len(),
        fg,
        t_sig,
        sh.notifications.items.len(),
        sh.cfg.dnd as u8,
        sh.cfg.geometry.click_through as u8,
        sh.ime_code,
        sc_name,
        media_sig,
        ai_sig,
        custom_sig,
    )
}

fn drain_worker_results(sh: &mut ShellState) -> bool {
    let mut updated = false;
    let mut need_rebuild = false;
    let result = {
        let Ok(mut guard) = sh.worker_out.lock() else {
            return false;
        };
        std::mem::take(&mut *guard)
    };
    if let Some(d) = result.disk {
        sh.disk = d;
        updated = true;
    }
    if let Some(dr) = result.drives {
        sh.drives = dr;
        updated = true;
    }
    if let Some(ram) = result.top_ram {
        sh.top_ram = ram;
        updated = true;
    }
    if let Some(cpu) = result.top_cpu {
        sh.top_cpu = cpu;
        updated = true;
    }
    if let Some(ai) = result.ai_accounts {
        let prev_len = sh.ai_accounts.len();
        if sh.cfg.ai_limits.enabled {
            if sh.cfg.ai_limits.notify_low && !sh.cfg.dnd {
                for acc in &ai {
                    let left = acc.min_left_pct();
                    if left <= 20.0 && sh.notified_low_ai.insert(acc.name.clone()) {
                        sh.notifications.push(
                            "AI Plan Limit",
                            format!("{} is low ({:.0}% left)", acc.name, left),
                            "Click AI Limits on the bar to see reset time.",
                        );
                    } else if left > 30.0 {
                        sh.notified_low_ai.remove(&acc.name);
                    }
                }
            }
            sh.ai_accounts = ai;
        } else {
            sh.ai_accounts.clear();
        }
        if sh.ai_accounts.len() != prev_len {
            need_rebuild = true;
        }
        updated = true;
    }
    if let Some(disp) = result.displays {
        // Only populate displays when empty or not actively being dragged in QuickSettings
        if !popovers::is_dragging_slider() {
            sh.displays = disp;
            updated = true;
        }
    }
    if let Some(paths) = result.installed_paths {
        sh.installed_apps = paths
            .into_iter()
            .map(|(name, path)| InstalledApp {
                name,
                path,
                icon: None,
            })
            .collect();
        updated = true;
    }
    if let Some(cv) = result.custom_values {
        if cv.len() != sh.custom_values.len() {
            need_rebuild = true;
        }
        sh.custom_values = cv;
        updated = true;
    }
    if need_rebuild {
        sh.last_render_sig.clear();
        rebuild_all_overlays(sh, true);
    } else if updated {
        let sig = compute_render_sig(sh);
        if sig != sh.last_render_sig {
            sh.last_render_sig = sig;
            repaint_all_overlays(sh);
        }
    }
    updated
}

struct TickWork {
    refresh_pop: Option<(PopoverData, Palette)>,
    reapply_work_area: Option<(DockMode, BarEdge, f32, f32, bool)>,
}

fn handle_tick(sh: &mut ShellState) -> TickWork {
    let mut work = TickWork {
        refresh_pop: None,
        reapply_work_area: None,
    };
    let now = Instant::now();
    match &sh.timer {
        TimerState::Running { end, label, .. } if *end <= now => {
            let lbl = label.clone();
            sh.timer = TimerState::Done {
                label: lbl.clone(),
                finished_at: now,
            };
            if !sh.cfg.dnd {
                sh.notifications.push(
                    "Glaze Timer",
                    format!("{lbl} finished"),
                    "Click Home Panel to restart or dismiss.",
                );
            }
            sh.last_render_sig.clear();
        }
        TimerState::Done { finished_at, .. } if finished_at.elapsed() >= Duration::from_secs(15) => {
            sh.timer = TimerState::Idle;
            sh.last_render_sig.clear();
        }
        _ => {}
    }

    // Hot-reload config.toml cleanly
    if let Ok(meta) = std::fs::metadata(config_io::config_path()) {
        if let Ok(mtime) = meta.modified() {
            if sh.last_cfg_mtime != Some(mtime) {
                sh.last_cfg_mtime = Some(mtime);
                let prev_cfg = sh.cfg.clone();
                let mut next = config_io::load_or_create_config();
                if sh.theme_cli_override {
                    next.glass.mode = prev_cfg.glass.mode;
                    next.glass.palette_preset = prev_cfg.glass.palette_preset;
                    next.glass.accent_override = prev_cfg.glass.accent_override.clone();
                }
                // Apply profile DND override when active profile changed
                if next.active_profile != prev_cfg.active_profile {
                    if let Some(prof) = next.active_profile_ref() {
                        next.dnd = prof.dnd;
                    }
                }
                if !next.ai_limits.enabled {
                    sh.ai_accounts.clear();
                }
                if !next.show_screenshots_in_pill {
                    sh.screenshots.latest = None;
                    sh.pill_shot_thumb = None;
                }
                let hk_changed = next.hotkeys != prev_cfg.hotkeys;
                let work_area_changed = next.geometry.dock_mode != prev_cfg.geometry.dock_mode
                    || next.geometry.edge != prev_cfg.geometry.edge
                    || (next.geometry.height - prev_cfg.geometry.height).abs() > 0.5
                    || (next.geometry.edge_margin - prev_cfg.geometry.edge_margin).abs() > 0.5
                    || next.geometry.all_monitors != prev_cfg.geometry.all_monitors;
                let mons_changed = next.geometry.all_monitors != prev_cfg.geometry.all_monitors;

                sh.cfg = next;
                win_key::set_enabled(
                    !sh.try_mode && sh.cfg.replace_win_key,
                    !sh.try_mode && sh.cfg.replace_alt_tab,
                );
                if hk_changed {
                    unsafe {
                        register_configured_hotkeys(sh.primary_hwnd, &sh.cfg, sh.reg_app_nums);
                    }
                }
                let _ = sh.worker_tx.send(WorkerCmd::UpdateCfg(make_worker_cfg(&sh.cfg)));
                if mons_changed {
                    reconcile_monitor_overlays(sh);
                }
                if work_area_changed && !sh.try_mode && sh.cfg.replace_taskbar {
                    work.reapply_work_area = Some((
                        sh.cfg.geometry.dock_mode,
                        sh.cfg.geometry.edge,
                        sh.cfg.geometry.height,
                        sh.cfg.geometry.edge_margin,
                        sh.cfg.geometry.all_monitors,
                    ));
                }
                sh.last_render_sig.clear();
                rebuild_all_overlays(sh, true);
                let hmon = sh.overlays.first().map(|o| o.monitor.handle).unwrap_or(0);
                work.refresh_pop = popovers::is_popover_open()
                    .then(|| (snapshot_popover_data(sh, hmon), sh.palette));
                return work;
            }
        }
    }

    if sh.manual_hidden {
        return work;
    }

    // One-shot post-settle re-apply (~900ms after boot) defeats Explorer's delayed ABS_AUTOHIDE rcWork reset!
    // Deferred via TickWork so STATE.borrow_mut() is DROPPED before SPIF_SENDCHANGE broadcasts WM_SETTINGCHANGE!
    if !sh.try_mode && sh.cfg.replace_taskbar && !sh.taskbar_settled
        && sh.started_at.elapsed() >= Duration::from_millis(850)
    {
        sh.taskbar_settled = true;
        taskbar::ensure_taskbar_hidden();
        work.reapply_work_area = Some((
            sh.cfg.geometry.dock_mode,
            sh.cfg.geometry.edge,
            sh.cfg.geometry.height,
            sh.cfg.geometry.edge_margin,
            sh.cfg.geometry.all_monitors,
        ));
    }

    // Periodically keep native Shell_TrayWnd hidden if Windows popped it on a notification toast
    if !sh.try_mode
        && sh.cfg.replace_taskbar
        && sh.last_taskbar_guard.elapsed() >= Duration::from_secs(6)
    {
        sh.last_taskbar_guard = Instant::now();
        taskbar::ensure_taskbar_hidden();
    }

    if sh.cfg.game_mode.auto_yield_fullscreen {
        let fs = fullscreen::detect_fullscreen_with_games(&sh.cfg.game_mode.game_processes);
        sh.in_fullscreen_yield = !matches!(fs.state, fullscreen::FullscreenState::Normal);
        for ov in &mut sh.overlays {
            let yield_here = !sh.try_mode && fs.should_yield_on(ov.monitor.handle);
            if yield_here && !ov.hidden_for_game {
                ov.hidden_for_game = true;
                unsafe {
                    let _ = ShowWindow(ov.hwnd, SW_HIDE);
                }
            } else if !yield_here && ov.hidden_for_game {
                ov.hidden_for_game = false;
                unsafe {
                    let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }
    } else {
        sh.in_fullscreen_yield = false;
        for ov in &mut sh.overlays {
            if ov.hidden_for_game {
                ov.hidden_for_game = false;
                unsafe {
                    let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }
    }

    update_auto_hide(sh);

    let mut refresh_pop = None;
    if sh.last_slow_poll.elapsed() >= Duration::from_secs(2) {
        sh.last_slow_poll = Instant::now();
        if !(sh.in_fullscreen_yield && sh.cfg.game_mode.pause_stats_in_game) {
            if sh.cfg.clipboard.enabled && sh.cfg.remember_clipboard {
                clipboard_ui::poll_clipboard_history(sh.cfg.clipboard.max_items);
            }
            if sh.cfg.show_screenshots_in_pill && sh.screenshots.poll() {
                sh.last_render_sig.clear();
            }
            if sh.cfg.geometry.show_ime_indicator {
                sh.ime_code = ime::current_layout_code();
            }
            sh.stats = sh.sampler.sample();
            sh.net_speed = sh.net_sampler.sample();
            if sh.cpu_history.len() >= 20 {
                sh.cpu_history.remove(0);
            }
            sh.cpu_history
                .push((sh.stats.cpu_percent / 100.0).clamp(0.05, 1.0));
            if let Some(a) = audio::get_audio_state() {
                sh.audio = a;
            }
            sh.media = media::poll_now_playing();
            if sh.media.as_ref().is_some_and(|m| m.is_playing)
                || matches!(popovers::open_popover_kind(), Some(PopoverKind::HomePanel))
            {
                sh.audio_peak = audio::get_audio_peak();
            } else {
                sh.audio_peak = 0.0;
            }

            let prev_count = sh.windows.len().min(10);
            sh.windows = win_enum::list_windows();

            // Dispatch heavy disk / process / AI / custom-island polling to background worker (0ms UI block!)
            if sh.last_very_slow_poll.elapsed() >= Duration::from_secs(8) {
                sh.last_very_slow_poll = Instant::now();
                let _ = sh.worker_tx.send(WorkerCmd::RefreshSlow);
            }

            let hmon = sh.overlays.first().map(|o| o.monitor.handle).unwrap_or(0);
            if popovers::is_popover_open() {
                refresh_pop = Some((snapshot_popover_data(sh, hmon), sh.palette));
            }

            if sh.windows.len().min(10) != prev_count {
                sh.last_render_sig.clear();
                rebuild_all_overlays(sh, true);
                work.refresh_pop = refresh_pop;
                return work;
            }
        }
    } else if matches!(
        popovers::open_popover_kind(),
        Some(PopoverKind::Calendar | PopoverKind::HomePanel)
    ) {
        if matches!(popovers::open_popover_kind(), Some(PopoverKind::HomePanel)) {
            sh.audio_peak = audio::get_audio_peak();
        }
        let hmon = sh.overlays.first().map(|o| o.monitor.handle).unwrap_or(0);
        refresh_pop = Some((snapshot_popover_data(sh, hmon), sh.palette));
    }

    let sig = compute_render_sig(sh);
    if sig != sh.last_render_sig {
        sh.last_render_sig = sig;
        repaint_all_overlays(sh);
    }
    work.refresh_pop = refresh_pop;
    work
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wnd_proc_inner(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wparam, lparam))
}

unsafe fn wnd_proc_inner(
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

            let ctrl_held = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let is_hit = STATE.with(|cell| {
                let Ok(borrow) = cell.try_borrow() else {
                    return false;
                };
                let Some(sh) = borrow.as_ref() else {
                    return false;
                };
                if sh.cfg.geometry.click_through && !ctrl_held {
                    return false;
                }
                let Some(ov) = sh.overlays.iter().find(|o| o.hwnd == hwnd) else {
                    return false;
                };
                if ov.auto_hidden {
                    return cursor_in_reveal_zone(ov, &sh.cfg, POINT { x: sx, y: sy });
                }
                let scale = ov.monitor.rect.scale;
                let (top_pad, bot_pad) = match sh.cfg.geometry.edge {
                    BarEdge::Top => (2.0, 8.0),
                    _ => (8.0, 2.0),
                };
                hit_test_island(ov, pt.x as f32 / scale, pt.y as f32 / scale, top_pad, bot_pad)
                    .is_some()
            });

            LRESULT(if is_hit {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            })
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut arm_hover_timer: Option<(HWND, u32)> = None;
            let mut cancel_hover_timer = false;
            let mut arm_preview_timer: Option<(HWND, u32)> = None;
            let mut cancel_preview_timer: Option<HWND> = None;
            let mut immediate_preview: Option<(Rc<Gfx>, Palette, Config, PopoverAnchor, Vec<PreviewWindowItem>)> = None;

            STATE.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(sh) = borrow.as_mut() {
                        let spring = active_spring(&sh.cfg);
                        let cfg_clone = sh.cfg.clone();
                        let latest_shot = sh.screenshots.latest.as_ref().map(|s| s.path.clone());
                        let cool_ok = sh
                            .shot_hover_cooldown
                            .is_none_or(|t| t.elapsed() >= Duration::from_millis(1400));
                        let mut changed = false;
                        let primary = sh.primary_hwnd;
                        let mut new_pending: Option<(HWND, PathBuf)> = None;
                        let mut new_app_hover: Option<Option<usize>> = None;

                        if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                            ov.last_bar_interaction = Instant::now();
                            if ov.auto_hidden {
                                ov.auto_hidden = false;
                                apply_auto_hide_visual(ov, &cfg_clone);
                            }
                            if !ov.tracking_mouse {
                                let mut tme = TRACKMOUSEEVENT {
                                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                    dwFlags: TME_LEAVE,
                                    hwndTrack: hwnd,
                                    dwHoverTime: 0,
                                };
                                let _ = TrackMouseEvent(&mut tme);
                                ov.tracking_mouse = true;
                            }
                            let scale = ov.monitor.rect.scale;
                            let xd = x as f32 / scale;
                            let yd = y as f32 / scale;
                            let (top_pad, bot_pad) = match cfg_clone.geometry.edge {
                                BarEdge::Top => (2.0, 8.0),
                                _ => (8.0, 2.0),
                            };
                            let hit = hit_test_island(ov, xd, yd, top_pad, bot_pad);
                            if hit != ov.hovered_idx {
                                if let Some(old) = ov.hovered_idx {
                                    if let Some(s) = ov.slots.get(old) {
                                        let _ = s.glass.lift(0.0, spring);
                                        if matches!(s.id, IslandId::Pill) {
                                            cancel_hover_timer = true;
                                        }
                                    }
                                }
                                if let Some(new_i) = hit {
                                    if let Some(s) = ov.slots.get(new_i) {
                                        let lift_mag = match cfg_clone.motion.hover_style {
                                            HoverAnimationStyle::Bounce => 5.5,
                                            HoverAnimationStyle::Lift => 4.8,
                                            HoverAnimationStyle::Wave => 3.5,
                                            HoverAnimationStyle::Glow | HoverAnimationStyle::Minimal => 0.0,
                                        };
                                        let lift_dip = match cfg_clone.geometry.edge {
                                            BarEdge::Top => lift_mag,
                                            _ => -lift_mag,
                                        };
                                        let lift_spring = match cfg_clone.motion.hover_style {
                                            HoverAnimationStyle::Bounce => Some(Spring::new(24.0, 0.50)),
                                            _ => spring,
                                        };
                                        if lift_dip != 0.0 {
                                            let _ = s.glass.lift(lift_dip * scale, lift_spring);
                                        }
                                        if matches!(s.id, IslandId::Pill) && cool_ok {
                                            if let Some(path) = latest_shot {
                                                new_pending = Some((hwnd, path));
                                                arm_hover_timer = Some((
                                                    primary,
                                                    cfg_clone.geometry.hover_preview_delay_ms.clamp(90, 1200),
                                                ));
                                            }
                                        }
                                    }
                                }
                                ov.hovered_idx = hit;
                                retarget_island_glow(ov, &cfg_clone);
                                changed = true;
                            }
                            let app_hit = hit_test_app(ov, xd, yd);
                            if app_hit != ov.hovered_app_idx {
                                ov.hovered_app_idx = app_hit;
                                new_app_hover = Some(app_hit);
                                retarget_dock_wave(ov, &cfg_clone);
                                changed = true;
                            }
                        }
                        if let Some(p) = new_pending {
                            sh.hover_shot_pending = Some(p);
                        } else if cancel_hover_timer {
                            sh.hover_shot_pending = None;
                        }
                        if let Some(app_opt) = new_app_hover {
                            match app_opt {
                                Some(ai) => {
                                    sh.hover_preview_pending = Some((hwnd, ai));
                                    if hover_preview::is_open() {
                                        // Smooth instant glide when preview is already visible!
                                        immediate_preview = build_hover_preview_for(sh, hwnd, ai);
                                    } else {
                                        arm_preview_timer = Some((
                                            primary,
                                            cfg_clone.geometry.hover_preview_delay_ms.clamp(90, 800),
                                        ));
                                    }
                                }
                                None => {
                                    sh.hover_preview_pending = None;
                                    cancel_preview_timer = Some(primary);
                                }
                            }
                        }
                        if changed {
                            ensure_anim_timer(sh);
                            repaint_all_overlays(sh);
                        }
                    }
                }
            });

            if cancel_hover_timer {
                let primary = STATE.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|s| s.primary_hwnd)));
                if let Some(ph) = primary {
                    let _ = KillTimer(Some(ph), TIMER_HOVER_SHOT);
                }
            }
            if let Some((ph, delay_ms)) = arm_hover_timer {
                let _ = SetTimer(Some(ph), TIMER_HOVER_SHOT, delay_ms, None);
            }
            if let Some(ph) = cancel_preview_timer {
                let _ = KillTimer(Some(ph), TIMER_HOVER_PREVIEW);
                hover_preview::schedule_bridge_close();
            }
            if let Some((ph, delay_ms)) = arm_preview_timer {
                let _ = SetTimer(Some(ph), TIMER_HOVER_PREVIEW, delay_ms, None);
            }
            if let Some((gfx, pal, cfg, anc, items)) = immediate_preview {
                hover_preview::show_or_update(&gfx, pal, cfg, anc, items);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let primary = STATE.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return None;
                };
                if let Some(sh) = borrow.as_mut() {
                    let spring = active_spring(&sh.cfg);
                    let cfg_clone = sh.cfg.clone();
                    sh.hover_shot_pending = None;
                    sh.hover_preview_pending = None;
                    if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                        ov.tracking_mouse = false;
                        if let Some(old) = ov.hovered_idx.take() {
                            if let Some(s) = ov.slots.get(old) {
                                let _ = s.glass.lift(0.0, spring);
                                let _ = s.glass.press(false, spring);
                            }
                        }
                        ov.hovered_app_idx = None;
                        ov.pressed_idx = None;
                        retarget_island_glow(ov, &cfg_clone);
                        retarget_dock_wave(ov, &cfg_clone);
                    }
                    ensure_anim_timer(sh);
                    repaint_all_overlays(sh);
                    Some(sh.primary_hwnd)
                } else {
                    None
                }
            });
            if let Some(ph) = primary {
                let _ = KillTimer(Some(ph), TIMER_HOVER_SHOT);
                let _ = KillTimer(Some(ph), TIMER_HOVER_PREVIEW);
            }
            hover_preview::schedule_bridge_close();
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            hover_preview::close_preview();
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut captured = false;
            STATE.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(sh) = borrow.as_mut() {
                        let spring = active_spring(&sh.cfg);
                        let edge = sh.cfg.geometry.edge;
                        if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                            let scale = ov.monitor.rect.scale;
                            let (tp, bp) = match edge {
                                BarEdge::Top => (2.0, 8.0),
                                _ => (8.0, 2.0),
                            };
                            let hit = hit_test_island(ov, x as f32 / scale, y as f32 / scale, tp, bp);
                            if let Some(i) = hit {
                                if let Some(s) = ov.slots.get(i) {
                                    let _ = s.glass.press(true, spring);
                                }
                                ov.pressed_idx = Some(i);
                                captured = true;
                            }
                        }
                    }
                }
            });
            if captured {
                SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            STATE.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(sh) = borrow.as_mut() {
                        let spring = active_spring(&sh.cfg);
                        if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                            if let Some(pi) = ov.pressed_idx.take() {
                                if let Some(s) = ov.slots.get(pi) {
                                    let _ = s.glass.press(false, spring);
                                }
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let shift_held = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;

            enum ClickPost {
                None,
                OpenStudio,
                CycleIme,
                ShowDesktop,
                FocusWindow(isize),
                LaunchNewInstance(isize),
                ToggleScreenshot(Rc<Gfx>, Palette, PathBuf, PopoverAnchor, PopoverData),
                TogglePopover(Rc<Gfx>, Palette, PopoverKind, PopoverAnchor, PopoverData),
            }

            let post = STATE.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return ClickPost::None;
                };
                let Some(sh) = borrow.as_mut() else {
                    return ClickPost::None;
                };
                let spring = active_spring(&sh.cfg);
                let edge = sh.cfg.geometry.edge;
                let is_vertical = matches!(edge, BarEdge::Left | BarEdge::Right);
                let mut hit_data: Option<(IslandId, f32, f32, PopoverAnchor, isize, bool, Option<isize>)> = None;

                if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                    let pressed = ov.pressed_idx.take();
                    if let Some(pi) = pressed {
                        if let Some(s) = ov.slots.get(pi) {
                            let _ = s.glass.press(false, spring);
                        }
                    }
                    let scale = ov.monitor.rect.scale;
                    let xd = x as f32 / scale;
                    let yd = y as f32 / scale;
                    let (tp, bp) = match edge {
                        BarEdge::Top => (2.0, 8.0),
                        _ => (8.0, 2.0),
                    };
                    if let Some(i) = hit_test_island(ov, xd, yd, tp, bp) {
                        // Only fire click when releasing on the same island that was pressed
                        if pressed.is_some() && pressed != Some(i) {
                            return ClickPost::None;
                        }
                        let s = &ov.slots[i];
                        let local_x = xd - s.local_rect.x;
                        let anchor = make_anchor_for_overlay(ov, Some(i), false, edge);
                        let hit_start_in_apps = matches!(s.id, IslandId::Apps)
                            && if is_vertical {
                                yd <= ov.start_btn_y1
                            } else {
                                xd <= ov.start_btn_x1
                            };
                        let app_hwnd = hit_test_app(ov, xd, yd).map(|ai| ov.app_hits[ai].hwnd);
                        hit_data = Some((
                            s.id.clone(),
                            local_x,
                            s.local_rect.w,
                            anchor,
                            ov.monitor.handle,
                            hit_start_in_apps,
                            app_hwnd,
                        ));
                    }
                }

                let Some((id, local_x, slot_w, mut anchor, hmon, hit_start, app_hwnd)) = hit_data
                else {
                    return ClickPost::None;
                };

                match id {
                    IslandId::Profile => {
                        sh.cfg.cycle_profile();
                        if let Some(prof) = sh.cfg.active_profile_ref() {
                            sh.cfg.dnd = prof.dnd;
                        }
                        let _ = config_io::save_config(&sh.cfg);
                        rebuild_all_overlays(sh, true);
                        ClickPost::None
                    }
                    IslandId::Studio => ClickPost::OpenStudio,
                    IslandId::Apps if !hit_start => {
                        if let Some(h) = app_hwnd {
                            if shift_held {
                                ClickPost::LaunchNewInstance(h)
                            } else {
                                ClickPost::FocusWindow(h)
                            }
                        } else {
                            ClickPost::None
                        }
                    }
                    IslandId::Pill if sh.screenshots.latest.is_some() => {
                        let path = sh.screenshots.latest.as_ref().unwrap().path.clone();
                        ClickPost::ToggleScreenshot(
                            sh.gfx.clone(),
                            sh.palette,
                            path,
                            anchor,
                            snapshot_popover_data(sh, hmon),
                        )
                    }
                    IslandId::Custom(_) => ClickPost::None,
                    other => {
                        if matches!(other, IslandId::QuickSettings) && !is_vertical {
                            let z = quick_settings_zones(&sh.cfg, slot_w);
                            if let Some(dx0) = z.desktop_x0 {
                                if local_x >= dx0 {
                                    return ClickPost::ShowDesktop;
                                }
                            }
                            if let (Some(ix0), Some(ix1)) = (z.ime_x0, z.ime_x1) {
                                if local_x >= ix0 && local_x <= ix1 + 3.0 {
                                    return ClickPost::CycleIme;
                                }
                            }
                        }
                        let pk = match other {
                            IslandId::Disks => PopoverKind::Disks,
                            IslandId::Memory => PopoverKind::Memory,
                            IslandId::Processor | IslandId::Stats | IslandId::Network => {
                                PopoverKind::Processor
                            }
                            IslandId::AiLimits => PopoverKind::AiLimits,
                            IslandId::Clock => PopoverKind::Calendar,
                            IslandId::Pill => PopoverKind::HomePanel,
                            IslandId::Start | IslandId::Apps => PopoverKind::StartSearch,
                            IslandId::Tray => PopoverKind::TrayManager,
                            IslandId::Notifications => PopoverKind::ActionCenter,
                            IslandId::QuickSettings => {
                                if is_vertical {
                                    PopoverKind::QuickSettings
                                } else {
                                    let z = quick_settings_zones(&sh.cfg, slot_w);
                                    if local_x <= z.tray_x1 + 2.0 {
                                        PopoverKind::TrayManager
                                    } else if local_x >= z.bell_x0 - 3.0 {
                                        PopoverKind::ActionCenter
                                    } else {
                                        PopoverKind::QuickSettings
                                    }
                                }
                            }
                            _ => PopoverKind::HomePanel,
                        };
                        if pk == PopoverKind::Disks {
                            if sh.drives.is_empty() {
                                sh.drives = disks::sample_all_drives();
                            } else {
                                let _ = sh.worker_tx.send(WorkerCmd::RefreshDrives);
                            }
                        } else if pk == PopoverKind::QuickSettings {
                            if sh.displays.is_empty() {
                                sh.displays = brightness::query_all_monitors_brightness();
                            } else {
                                let _ = sh.worker_tx.send(WorkerCmd::RefreshDisplays);
                            }
                            sh.app_sessions = audio::list_app_sessions();
                        } else if pk == PopoverKind::TrayManager {
                            sh.background_apps = tray_procs::snapshot_background_apps(16);
                        }
                        if pk == PopoverKind::ActionCenter {
                            anchor.cx = 0;
                        }
                        ClickPost::TogglePopover(
                            sh.gfx.clone(),
                            sh.palette,
                            pk,
                            anchor,
                            snapshot_popover_data(sh, hmon),
                        )
                    }
                }
            });

            match post {
                ClickPost::None => {}
                ClickPost::OpenStudio => studio::open_studio_window(),
                ClickPost::CycleIme => ime::cycle_keyboard_layout(),
                ClickPost::ShowDesktop => taskbar::toggle_show_desktop(),
                ClickPost::FocusWindow(h) => win_enum::focus_or_toggle(h),
                ClickPost::LaunchNewInstance(h) => {
                    if let Some(exe) = query_hwnd_exe_path(h) {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                }
                ClickPost::ToggleScreenshot(gfx, pal, path, anchor, data) => {
                    if popovers::open_popover_kind() == Some(PopoverKind::ScreenshotPreview) {
                        popovers::close_popover();
                        note_screenshot_hover_dismissed();
                    } else {
                        popovers::open_screenshot_preview(&gfx, pal, path, anchor, true, false, data);
                    }
                }
                ClickPost::TogglePopover(gfx, pal, pk, anchor, data) => {
                    popovers::toggle_popover(&gfx, pal, pk, anchor, true, data);
                }
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let verb = STATE.with(|cell| {
                let borrow = cell.try_borrow().ok()?;
                let sh = borrow.as_ref()?;
                let ov = sh.overlays.iter().find(|o| o.hwnd == hwnd)?;
                let scale = ov.monitor.rect.scale;
                let idx = hit_test_app(ov, x as f32 / scale, y as f32 / scale)?;
                Some((ov.app_hits[idx].hwnd, sh.cfg.geometry.middle_click_action))
            });
            if let Some((app_hwnd, action)) = verb {
                match action {
                    MiddleClickAction::CloseWindow => win_enum::close_window(app_hwnd),
                    MiddleClickAction::NewInstance => {
                        if let Some(exe) = query_hwnd_exe_path(app_hwnd) {
                            let _ = std::process::Command::new(exe).spawn();
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            hover_preview::close_preview();
            // Right-click on an app icon opens the safe Liquid Glass App Context Menu (NEVER instant-closes!);
            // right-click on any other island opens Glaze Studio.
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let ctx_info = STATE.with(|cell| {
                let borrow = cell.try_borrow().ok()?;
                let sh = borrow.as_ref()?;
                let ov = sh.overlays.iter().find(|o| o.hwnd == hwnd)?;
                let scale = ov.monitor.rect.scale;
                let xd = x as f32 / scale;
                let yd = y as f32 / scale;
                let idx = hit_test_app(ov, xd, yd)?;
                let hit = &ov.app_hits[idx];
                let exe_path = query_hwnd_exe_path(hit.hwnd).unwrap_or_default();
                let mut anchor = make_anchor_for_overlay(ov, None, false, sh.cfg.geometry.edge);
                anchor.cx = ((ov.overlay_origin_dip.0 + (hit.x0 + hit.x1) * 0.5) * scale).round() as i32;
                Some((
                    sh.gfx.clone(),
                    sh.palette,
                    anchor,
                    snapshot_popover_data(sh, ov.monitor.handle),
                    AppContextTarget {
                        hwnd: hit.hwnd,
                        title: hit.title.clone(),
                        process_name: hit.process_name.clone(),
                        exe_path,
                    },
                ))
            });
            if let Some((gfx, pal, anchor, data, target)) = ctx_info {
                popovers::open_app_context(&gfx, pal, anchor, data, target);
            } else {
                studio::open_studio_window();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            let step = if delta > 0 { 5 } else { -5 };
            let focus_hwnd = STATE.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return None;
                };
                let Some(sh) = borrow.as_mut() else {
                    return None;
                };
                match sh.cfg.geometry.scroll_action {
                    BarScrollAction::Volume => {
                        if let Some(a) = audio::adjust_volume(step) {
                            sh.audio = a;
                            sh.last_render_sig.clear();
                            repaint_all_overlays(sh);
                        }
                        None
                    }
                    BarScrollAction::Brightness => {
                        let hmon = sh
                            .overlays
                            .iter()
                            .find(|o| o.hwnd == hwnd)
                            .map(|o| o.monitor.handle);
                        if let Some(hm) = hmon {
                            if let Some(d) = sh.displays.iter_mut().find(|d| d.hmon == hm) {
                                let next = (d.brightness_pct as i32 + step).clamp(5, 100) as u32;
                                if let Some(applied) = brightness::set_monitor_brightness(hm, next) {
                                    d.brightness_pct = applied;
                                }
                            }
                        }
                        None
                    }
                    BarScrollAction::SwitchWindows => {
                        let mon_idx = sh.overlays.iter().position(|o| o.hwnd == hwnd).unwrap_or(0);
                        let mon = sh.overlays[mon_idx].monitor.clone();
                        let wins = filter_windows_for_monitor(&sh.windows, &mon, mon_idx, &sh.cfg);
                        if !wins.is_empty() {
                            if delta > 0 {
                                sh.win_cycle_idx = (sh.win_cycle_idx + 1) % wins.len();
                            } else {
                                sh.win_cycle_idx = (sh.win_cycle_idx + wins.len() - 1) % wins.len();
                            }
                            Some(wins[sh.win_cycle_idx].hwnd)
                        } else {
                            None
                        }
                    }
                    BarScrollAction::CycleProfile => {
                        sh.cfg.cycle_profile();
                        if let Some(prof) = sh.cfg.active_profile_ref() {
                            sh.cfg.dnd = prof.dnd;
                        }
                        let _ = config_io::save_config(&sh.cfg);
                        rebuild_all_overlays(sh, true);
                        None
                    }
                }
            });
            if let Some(target) = focus_hwnd {
                // Always activate (NEVER minimize!) when scrolling through windows on the bar
                win_enum::activate_window(target);
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            let reapply = STATE.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return None;
                };
                let sh = borrow.as_mut()?;
                reconcile_monitor_overlays(sh);
                sh.last_render_sig.clear();
                rebuild_all_overlays(sh, false);
                (!sh.try_mode && sh.cfg.replace_taskbar).then(|| {
                    (
                        sh.cfg.geometry.dock_mode,
                        sh.cfg.geometry.edge,
                        sh.cfg.geometry.height,
                        sh.cfg.geometry.edge_margin,
                        sh.cfg.geometry.all_monitors,
                    )
                })
            });
            if let Some((dm, edge, h, m_dip, all_m)) = reapply {
                taskbar::apply_work_area(dm, edge, h, m_dip, all_m);
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            // Only re-extract wallpaper on SPI_SETDESKWALLPAPER (0x0014); ignore SPI_SETWORKAREA (0x002F)!
            if wparam.0 == 0x0014 {
                STATE.with(|cell| {
                    if let Ok(mut borrow) = cell.try_borrow_mut() {
                        if let Some(sh) = borrow.as_mut() {
                            let next_wp = wallpaper::extract_wallpaper_accent();
                            if next_wp != sh.wallpaper_accent {
                                sh.wallpaper_accent = next_wp;
                                sh.last_render_sig.clear();
                                rebuild_all_overlays(sh, false);
                            }
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_APP_WORKER_READY => {
            let refresh = STATE.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return None;
                };
                let sh = borrow.as_mut()?;
                if drain_worker_results(sh) && popovers::is_popover_open() {
                    let hmon = sh.overlays.first().map(|o| o.monitor.handle).unwrap_or(0);
                    Some((snapshot_popover_data(sh, hmon), sh.palette))
                } else {
                    None
                }
            });
            if let Some((data, pal)) = refresh {
                popovers::refresh_open_popover(data, pal);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_SMOKE {
                hover_preview::close_preview();
                switcher::close_switcher();
                popovers::close_popover();
                palette_ui::close_palette();
                studio::close_studio();
                let hwnds: Vec<HWND> = STATE.with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|b| b.as_ref().map(|sh| sh.overlays.iter().map(|o| o.hwnd).collect()))
                        .unwrap_or_default()
                });
                for h in hwnds {
                    let _ = DestroyWindow(h);
                }
                PostQuitMessage(0);
                return LRESULT(0);
            }
            if wparam.0 == TIMER_HOVER_PREVIEW {
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_PREVIEW);
                let prev_req = STATE.with(|cell| {
                    let Ok(mut borrow) = cell.try_borrow_mut() else {
                        return None;
                    };
                    let sh = borrow.as_mut()?;
                    let (ov_hwnd, app_idx) = sh.hover_preview_pending.take()?;
                    let still_on = sh
                        .overlays
                        .iter()
                        .find(|o| o.hwnd == ov_hwnd)
                        .is_some_and(|o| o.hovered_app_idx == Some(app_idx));
                    if !still_on {
                        return None;
                    }
                    build_hover_preview_for(sh, ov_hwnd, app_idx)
                });
                if let Some((gfx, pal, cfg, anc, items)) = prev_req {
                    hover_preview::show_or_update(&gfx, pal, cfg, anc, items);
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_HOVER_SHOT {
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_SHOT);
                let hover_open = STATE.with(|cell| {
                    let Ok(mut borrow) = cell.try_borrow_mut() else {
                        return None;
                    };
                    let sh = borrow.as_mut()?;
                    let (ov_hwnd, path) = sh.hover_shot_pending.take()?;
                    if popovers::open_popover_kind() == Some(PopoverKind::ScreenshotPreview) {
                        return None;
                    }
                    let ov = sh.overlays.iter().find(|o| o.hwnd == ov_hwnd)?;
                    let hi = ov.hovered_idx?;
                    let s = ov.slots.get(hi)?;
                    if !matches!(s.id, IslandId::Pill) {
                        return None;
                    }
                    let anchor = make_anchor_for_overlay(ov, Some(hi), false, sh.cfg.geometry.edge);
                    Some((
                        sh.gfx.clone(),
                        sh.palette,
                        path,
                        anchor,
                        snapshot_popover_data(sh, ov.monitor.handle),
                    ))
                });
                if let Some((gfx, pal, path, anchor, data)) = hover_open {
                    popovers::open_screenshot_preview(&gfx, pal, path, anchor, true, true, data);
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_ANIM {
                STATE.with(|cell| {
                    if let Ok(mut borrow) = cell.try_borrow_mut() {
                        if let Some(sh) = borrow.as_mut() {
                            let now = Instant::now();
                            // Smooth 220ms startup glide-in & fade-in from screen edge!
                            let sp = sh.startup_progress.value(now).clamp(0.0, 1.0);
                            if !sh.startup_progress.settled(now) || sp < 0.999 {
                                let rem = 1.0 - sp;
                                let bar_op = sh.cfg.glass.bar_opacity.clamp(0.15, 1.0);
                                for ov in &sh.overlays {
                                    if !ov.auto_hidden {
                                        let slide = (sh.cfg.geometry.height + 24.0) * ov.monitor.rect.scale * rem;
                                        let (ox, oy) = match sh.cfg.geometry.edge {
                                            BarEdge::Bottom => (0.0, slide),
                                            BarEdge::Top => (0.0, -slide),
                                            BarEdge::Left => (-slide, 0.0),
                                            BarEdge::Right => (slide, 0.0),
                                        };
                                        let _ = ov.root.SetOffset(Vector3 { X: ox, Y: oy, Z: 0.0 });
                                        let _ = ov.root.SetOpacity(bar_op * sp);
                                    }
                                }
                            } else {
                                for ov in &sh.overlays {
                                    if !ov.auto_hidden {
                                        apply_auto_hide_visual(ov, &sh.cfg);
                                    }
                                }
                            }
                            repaint_all_overlays(sh);
                            let settled = sh.startup_progress.settled(now)
                                && sh.overlays.iter().all(|ov| {
                                    ov.island_glow.iter().all(|a| a.settled(now))
                                        && ov.icon_scales.iter().all(|a| a.settled(now))
                                });
                            if settled && sh.anim_timer_on {
                                if let Some(ov) = sh.overlays.first() {
                                    let _ = KillTimer(Some(ov.hwnd), TIMER_ANIM);
                                }
                                sh.anim_timer_on = false;
                            }
                        }
                    }
                });
                return LRESULT(0);
            }
            let tick_work = STATE.with(|cell| {
                cell.try_borrow_mut()
                    .ok()
                    .and_then(|mut b| b.as_mut().map(handle_tick))
            });
            if let Some(tw) = tick_work {
                if let Some((dm, edge, h, m_dip, all_m)) = tw.reapply_work_area {
                    taskbar::apply_work_area(dm, edge, h, m_dip, all_m);
                }
                if let Some((data, pal)) = tw.refresh_pop {
                    popovers::refresh_open_popover(data, pal);
                }
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            enum HkPost {
                None,
                OpenStudio,
                OpenPalette,
                ShowDesktop,
                HideBar(Vec<HWND>, bool),
                FocusWindow(isize),
                TogglePopover(Rc<Gfx>, Palette, PopoverKind, PopoverAnchor, PopoverData),
            }

            let post = STATE.with(|cell| {
                let Ok(mut borrow) = cell.try_borrow_mut() else {
                    return HkPost::None;
                };
                let Some(sh) = borrow.as_mut() else {
                    return HkPost::None;
                };
                if sh.in_fullscreen_yield && sh.cfg.game_mode.suppress_hotkeys_in_game {
                    return HkPost::None;
                }

                let mut cur = POINT::default();
                let _ = GetCursorPos(&mut cur);
                let ov_idx = sh
                    .overlays
                    .iter()
                    .position(|o| {
                        cur.x >= o.monitor.physical_rect.left
                            && cur.x < o.monitor.physical_rect.right
                            && cur.y >= o.monitor.physical_rect.top
                            && cur.y < o.monitor.physical_rect.bottom
                    })
                    .unwrap_or(0);
                let mon_clone = sh.overlays[ov_idx].monitor.clone();
                let anchor = make_anchor_for_overlay(
                    &sh.overlays[ov_idx],
                    None,
                    id == HK_ACTION_CENTER,
                    sh.cfg.geometry.edge,
                );

                if (HK_APP_BASE..HK_APP_BASE + 9).contains(&id) {
                    let app_idx = (id - HK_APP_BASE) as usize;
                    let filtered =
                        filter_windows_for_monitor(&sh.windows, &mon_clone, ov_idx, &sh.cfg);
                    return filtered
                        .get(app_idx)
                        .map(|w| HkPost::FocusWindow(w.hwnd))
                        .unwrap_or(HkPost::None);
                }

                match id {
                    HK_STUDIO | HK_STUDIO_ALT => HkPost::OpenStudio,
                    HK_PALETTE => HkPost::OpenPalette,
                    HK_SHOW_DESKTOP => HkPost::ShowDesktop,
                    HK_CLICK_THROUGH => {
                        sh.cfg.geometry.click_through = !sh.cfg.geometry.click_through;
                        let _ = config_io::save_config(&sh.cfg);
                        sh.last_render_sig.clear();
                        repaint_all_overlays(sh);
                        HkPost::None
                    }
                    HK_CLIPBOARD => HkPost::TogglePopover(
                        sh.gfx.clone(),
                        sh.palette,
                        PopoverKind::Clipboard,
                        anchor,
                        snapshot_popover_data(sh, mon_clone.handle),
                    ),
                    HK_QUICK_SETTINGS => {
                        if sh.displays.is_empty() {
                            sh.displays = brightness::query_all_monitors_brightness();
                        } else {
                            let _ = sh.worker_tx.send(WorkerCmd::RefreshDisplays);
                        }
                        sh.app_sessions = audio::list_app_sessions();
                        HkPost::TogglePopover(
                            sh.gfx.clone(),
                            sh.palette,
                            PopoverKind::QuickSettings,
                            anchor,
                            snapshot_popover_data(sh, mon_clone.handle),
                        )
                    }
                    HK_ACTION_CENTER => HkPost::TogglePopover(
                        sh.gfx.clone(),
                        sh.palette,
                        PopoverKind::ActionCenter,
                        anchor,
                        snapshot_popover_data(sh, mon_clone.handle),
                    ),
                    HK_TRAY_MANAGER => {
                        sh.background_apps = tray_procs::snapshot_background_apps(16);
                        HkPost::TogglePopover(
                            sh.gfx.clone(),
                            sh.palette,
                            PopoverKind::TrayManager,
                            anchor,
                            snapshot_popover_data(sh, mon_clone.handle),
                        )
                    }
                    HK_CALENDAR => HkPost::TogglePopover(
                        sh.gfx.clone(),
                        sh.palette,
                        PopoverKind::Calendar,
                        anchor,
                        snapshot_popover_data(sh, mon_clone.handle),
                    ),
                    HK_FOCUS_TOGGLE => {
                        if matches!(sh.timer, TimerState::Idle | TimerState::Done { .. }) {
                            let secs = sh.cfg.home_panel.focus_minutes as u64 * 60;
                            sh.timer = TimerState::Running {
                                end: Instant::now() + Duration::from_secs(secs),
                                total_secs: secs,
                                label: "Focus".into(),
                            };
                        } else {
                            sh.timer = TimerState::Idle;
                        }
                        sh.last_render_sig.clear();
                        repaint_all_overlays(sh);
                        HkPost::None
                    }
                    HK_PROFILE => {
                        sh.cfg.cycle_profile();
                        if let Some(prof) = sh.cfg.active_profile_ref() {
                            sh.cfg.dnd = prof.dnd;
                        }
                        let _ = config_io::save_config(&sh.cfg);
                        rebuild_all_overlays(sh, true);
                        HkPost::None
                    }
                    HK_TOGGLE_BAR => {
                        sh.manual_hidden = !sh.manual_hidden;
                        let hwnds: Vec<HWND> = sh.overlays.iter().map(|o| o.hwnd).collect();
                        HkPost::HideBar(hwnds, sh.manual_hidden)
                    }
                    _ => HkPost::None,
                }
            });

            match post {
                HkPost::None => {}
                HkPost::OpenStudio => studio::open_studio_window(),
                HkPost::OpenPalette => palette_ui::open_palette_window(),
                HkPost::ShowDesktop => taskbar::toggle_show_desktop(),
                HkPost::HideBar(hwnds, hidden) => {
                    for h in hwnds {
                        let _ = ShowWindow(h, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
                    }
                    if hidden {
                        popovers::close_popover();
                    }
                }
                HkPost::FocusWindow(h) => win_enum::focus_or_toggle(h),
                HkPost::TogglePopover(gfx, pal, pk, anchor, data) => {
                    popovers::toggle_popover(&gfx, pal, pk, anchor, true, data);
                }
            }
            LRESULT(0)
        }
        m if m == win_key::WM_APP_ALT_TAB => {
            let reverse = wparam.0 != 0;
            switcher::handle_alt_tab(reverse, true);
            LRESULT(0)
        }
        m if m == win_key::WM_APP_ALT_RELEASE => {
            let cancel = wparam.0 != 0;
            switcher::commit_or_cancel(cancel);
            LRESULT(0)
        }
        m if m == win_key::WM_APP_WIN_KEY => {
            hover_preview::close_preview();
            let open_info = STATE.with(|cell| {
                cell.try_borrow().ok().and_then(|b| {
                    b.as_ref().map(|sh| {
                        let mut cur = POINT::default();
                        let _ = GetCursorPos(&mut cur);
                        let ov = sh
                            .overlays
                            .iter()
                            .find(|o| {
                                cur.x >= o.monitor.physical_rect.left
                                    && cur.x < o.monitor.physical_rect.right
                                    && cur.y >= o.monitor.physical_rect.top
                                    && cur.y < o.monitor.physical_rect.bottom
                            })
                            .unwrap_or(&sh.overlays[0]);
                        let anchor = make_anchor_for_overlay(ov, None, false, sh.cfg.geometry.edge);
                        (
                            sh.gfx.clone(),
                            sh.palette,
                            anchor,
                            snapshot_popover_data(sh, ov.monitor.handle),
                        )
                    })
                })
            });
            if let Some((gfx, pal, anchor, data)) = open_info {
                popovers::toggle_popover(&gfx, pal, PopoverKind::StartSearch, anchor, true, data);
            }
            LRESULT(0)
        }
        m if m != 0 && m == WM_TASKBAR_CREATED.load(Ordering::Relaxed) => {
            let reapply = STATE.with(|c| {
                c.try_borrow().ok().and_then(|b| {
                    b.as_ref().and_then(|sh| {
                        (!sh.try_mode && sh.cfg.replace_taskbar).then(|| {
                            (
                                sh.cfg.geometry.dock_mode,
                                sh.cfg.geometry.edge,
                                sh.cfg.geometry.height,
                                sh.cfg.geometry.edge_margin,
                                sh.cfg.geometry.all_monitors,
                            )
                        })
                    })
                })
            });
            if let Some((dm, edge, h, m_dip, all_m)) = reapply {
                taskbar::hide_taskbar();
                taskbar::apply_work_area(dm, edge, h, m_dip, all_m);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let is_primary = STATE.with(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().map(|sh| sh.primary_hwnd == hwnd))
                    .unwrap_or(false)
            });
            if is_primary {
                unregister_all_hotkeys(hwnd);
                let _ = KillTimer(Some(hwnd), TIMER_TICK);
                let _ = KillTimer(Some(hwnd), TIMER_ANIM);
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_SHOT);
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_PREVIEW);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn query_hwnd_exe_path(hwnd_val: isize) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(HWND(hwnd_val as *mut _), Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}
