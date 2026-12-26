//! GPU DirectComposition floating glass island bar for Windows 10 (19045+) & Windows 11.
//!
//! Clean Smooth-caliber layout on EVERY monitor:
//! Disks | Memory | Processor | Date/Clock | Dynamic Pill | Apps (+ Start) | AI Limits | Quick Settings
//! Clicking any island opens its anchored GPU frosted-glass popover right above it.

use crate::config_io;
use crate::popovers::{self, PopoverData, PopoverKind};
use crate::theme_palettes::{build_glaze_palette, paint_crystal_chrome_cfg};
use crate::{clipboard_ui, palette_ui, studio};
use smooth_compose::{Align, Backdrop, Gfx, Glass, GlassStyle, Layer, Shape, TextStyle};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use win10ui_core::config::{
    BackdropMode, BarScrollAction, Config, HoverAnimationStyle, IslandId, MiddleClickAction,
    MonitorAppFilter,
};
use win10ui_core::layout::{compute_bar_layout, BarLayout, IslandSize};
use win10ui_core::snap::SnapZone;
use win10ui_platform::{
    ai_limits::{self, AiAccount},
    apps::{self, InstalledApp},
    audio,
    brightness::{self, DisplayBrightness},
    custom_islands,
    disks::{self, DiskInfo, ProcEntry, ProcessSampler},
    fullscreen,
    icons::IconCache,
    media::{self, MediaNowPlaying},
    monitors,
    network::{self, NetworkSampler, NetworkSpeed},
    notifications::NotificationStore,
    probe,
    screenshot_stash::ScreenshotWatcher,
    snap, stats, taskbar,
    tray_procs::{self, BackgroundApp},
    wallpaper, win_key,
    windows as win_enum,
};
use windows::core::{w, Interface};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, TrackMouseEvent, UnregisterHotKey, HOT_KEY_MODIFIERS,
    MOD_ALT, MOD_WIN, TME_LEAVE, TRACKMOUSEEVENT, VK_A, VK_B, VK_C, VK_CONTROL, VK_D, VK_DOWN,
    VK_E, VK_H, VK_LEFT, VK_N, VK_P, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_T, VK_UP, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    KillTimer, PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, MSG,
    SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_RBUTTONDOWN,
    WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows_numerics::Vector3;

const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_TICK: usize = 1;
const TIMER_SMOKE: usize = 2;
const TIMER_ANIM: usize = 3;

const HK_STUDIO: i32 = 101;
const HK_PROFILE: i32 = 102;
const HK_PALETTE: i32 = 103;
const HK_SNAP_LEFT: i32 = 104;
const HK_SNAP_RIGHT: i32 = 105;
const HK_SNAP_UP: i32 = 106;
const HK_SNAP_DOWN: i32 = 107;
const HK_SNAP_CENTER: i32 = 108;
const HK_CLIPBOARD: i32 = 109;
const HK_QUICK_SETTINGS: i32 = 110;
const HK_TOGGLE_BAR: i32 = 111;
const HK_CLICK_THROUGH: i32 = 112;
const HK_ACTION_CENTER: i32 = 113;
const HK_TRAY_MANAGER: i32 = 114;
const HK_CALENDAR: i32 = 115;
const HK_WIN_APP_BASE: i32 = 120; // 120..=128 for Win+1..9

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

struct IslandSlot {
    id: IslandId,
    glass: Glass,
    layer: Layer,
    local_rect: smooth_shapes::Rect,
}

struct AppHit {
    x0: f32,
    x1: f32,
    hwnd: isize,
}

struct MonitorOverlay {
    hwnd: HWND,
    monitor: monitors::MonitorInfo,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    slots: Vec<IslandSlot>,
    start_btn_x1: f32,
    app_hits: Vec<AppHit>,
    overlay_origin_dip: (f32, f32),
    overlay_size_px: (f32, f32),
    hovered_idx: Option<usize>,
    hovered_app_idx: Option<usize>,
    pressed_idx: Option<usize>,
    hidden_for_game: bool,
    island_glow: Vec<Animated>,
    icon_scales: [Animated; 10],
    tracking_mouse: bool,
}

struct ShellState {
    _dq: DispatcherQueueController,
    gfx: Rc<Gfx>,
    try_mode: bool,
    cfg: Config,
    palette: Palette,
    wallpaper_accent: Option<Color>,
    last_cfg_mtime: Option<std::time::SystemTime>,
    started_at: Instant,
    startup_ms: u64,
    overlays: Vec<MonitorOverlay>,
    sampler: stats::StatsSampler,
    proc_sampler: ProcessSampler,
    net_sampler: NetworkSampler,
    net_speed: NetworkSpeed,
    stats: stats::SystemStats,
    disk: DiskInfo,
    top_ram: Vec<ProcEntry>,
    top_cpu: Vec<ProcEntry>,
    cpu_history: Vec<f32>,
    ai_accounts: Vec<AiAccount>,
    displays: Vec<DisplayBrightness>,
    installed_apps: Vec<InstalledApp>,
    background_apps: Vec<BackgroundApp>,
    notifications: NotificationStore,
    media: Option<MediaNowPlaying>,
    screenshots: ScreenshotWatcher,
    audio: audio::AudioState,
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
}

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
                TimerState::Running { end, total_secs, label } => TimerState::Paused {
                    remaining_secs: end.saturating_duration_since(now).as_secs().max(1),
                    total_secs: *total_secs,
                    label: label.clone(),
                },
                TimerState::Paused { remaining_secs, total_secs, label } => TimerState::Running {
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
                TimerState::Running { end, total_secs, label } => TimerState::Running {
                    end: *end + Duration::from_secs(add),
                    total_secs: *total_secs + add,
                    label: label.clone(),
                },
                TimerState::Paused { remaining_secs, total_secs, label } => TimerState::Paused {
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

pub fn shutdown_all() {
    win_key::uninstall();
    popovers::close_popover();
    palette_ui::close_palette();
    studio::close_studio();
    let hwnds: Vec<HWND> = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|sh| sh.overlays.iter().map(|o| o.hwnd).collect())
            .unwrap_or_default()
    });
    for h in hwnds {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
    taskbar::restore_taskbar(None);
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

pub fn run_bar(
    cfg: Config,
    startup_t0: Instant,
    try_mode: bool,
    open_studio: bool,
    studio_tab: studio::StudioTab,
    open_palette: bool,
    palette_query: String,
    open_popover: Option<PopoverKind>,
    no_autoclose: bool,
    smoke_ms: Option<u64>,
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
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let wallpaper_accent = wallpaper::extract_wallpaper_accent();
        let palette = build_glaze_palette(&cfg, wallpaper_accent);

        let mut sampler = stats::StatsSampler::default();
        let _ = sampler.sample();
        let mut proc_sampler = ProcessSampler::default();
        let _ = proc_sampler.sample_top();
        let mut net_sampler = NetworkSampler::default();
        let _ = net_sampler.sample();

        let sample_t0 = Instant::now();
        let disk = disks::sample_system_disk();
        let ai_accounts = if cfg.ai_limits.enabled {
            ai_limits::read_ai_limits(
                cfg.ai_limits.read_t3_code,
                cfg.ai_limits.read_codex,
                cfg.ai_limits.custom_json_path.as_deref(),
            )
        } else {
            Vec::new()
        };
        let media = media::poll_now_playing();
        let screenshots = ScreenshotWatcher::new();
        if cfg.clipboard.enabled {
            clipboard_ui::poll_clipboard_history(cfg.clipboard.max_items);
        }
        let aud = audio::get_audio_state().unwrap_or_default();
        let wins = win_enum::list_windows();
        let elapsed_ms = sample_t0.elapsed().as_millis() as u64;
        if elapsed_ms < 85 {
            std::thread::sleep(Duration::from_millis(85 - elapsed_ms));
        }
        let st = sampler.sample();
        let (top_ram, top_cpu) = proc_sampler.sample_top();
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

        let mut shell = ShellState {
            _dq: dq,
            gfx,
            try_mode,
            cfg,
            palette,
            wallpaper_accent,
            last_cfg_mtime: mtime,
            started_at: Instant::now(),
            startup_ms: 0,
            overlays,
            sampler,
            proc_sampler,
            net_sampler,
            net_speed,
            stats: st,
            disk,
            top_ram,
            top_cpu,
            cpu_history: vec![(st.cpu_percent / 100.0).clamp(0.05, 1.0); 20],
            ai_accounts,
            displays: Vec::new(),
            installed_apps: Vec::new(),
            background_apps: Vec::new(),
            notifications: NotificationStore::default(),
            media,
            screenshots,
            audio: aud,
            windows: wins,
            icons: IconCache::default(),
            custom_values: Vec::new(),
            timer: TimerState::Idle,
            win_cycle_idx: 0,
            manual_hidden: false,
            in_fullscreen_yield: false,
            anim_timer_on: false,
            last_render_sig: String::new(),
            last_slow_poll: Instant::now() - Duration::from_secs(5),
            last_very_slow_poll: Instant::now(),
        };

        rebuild_all_overlays(&mut shell, false);

        for ov in &shell.overlays {
            let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE);
        }
        // Record true time-to-first-visible-bar BEFORE heavier Start Menu icon & DDC/CI hardware scans
        shell.startup_ms = startup_t0.elapsed().as_millis() as u64;

        // Populate initial installed apps + DDC/CI monitors (if QuickSettings/Start/Tray needed)
        shell.displays = brightness::query_all_monitors_brightness();
        shell.installed_apps = apps::scan_installed_apps(64);
        if matches!(open_popover, Some(PopoverKind::TrayManager)) {
            shell.background_apps = tray_procs::snapshot_background_apps(10);
        }
        let enable_win_hook = !shell.try_mode && shell.cfg.replace_win_key && smoke_ms.is_none();
        if enable_win_hook {
            win_key::install(primary_hwnd.0 as isize, true);
        }

        let reg_win_nums = !shell.try_mode && smoke_ms.is_none();
        STATE.with(|cell| *cell.borrow_mut() = Some(shell));

        let mod_wa = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_STUDIO, mod_wa, VK_E.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_PROFILE, mod_wa, VK_P.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_PALETTE, mod_wa, VK_SPACE.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_SNAP_LEFT, mod_wa, VK_LEFT.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_SNAP_RIGHT, mod_wa, VK_RIGHT.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_SNAP_UP, mod_wa, VK_UP.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_SNAP_DOWN, mod_wa, VK_DOWN.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_SNAP_CENTER, mod_wa, VK_C.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_CLIPBOARD, mod_wa, VK_V.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_QUICK_SETTINGS, mod_wa, VK_A.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_TOGGLE_BAR, mod_wa, VK_H.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_CLICK_THROUGH, mod_wa, VK_T.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_ACTION_CENTER, mod_wa, VK_N.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_TRAY_MANAGER, mod_wa, VK_B.0 as u32);
        let _ = RegisterHotKey(Some(primary_hwnd), HK_CALENDAR, mod_wa, VK_D.0 as u32);
        if reg_win_nums {
            for idx in 0..9i32 {
                let vk = 0x31u32 + idx as u32; // '1'..'9'
                let _ = RegisterHotKey(Some(primary_hwnd), HK_WIN_APP_BASE + idx, MOD_WIN, vk);
            }
        }

        // 1 Hz timer (low idle CPU) + dirty-flag repainting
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
        if let Some(pk) = open_popover {
            let open_info = STATE.with(|cell| {
                cell.borrow().as_ref().map(|sh| {
                    let ov = &sh.overlays[0];
                    let mon = &ov.monitor;
                    let scale = mon.rect.scale;
                    let bar_top = ov
                        .slots
                        .first()
                        .map(|s| ((ov.overlay_origin_dip.1 + s.local_rect.y) * scale).round() as i32)
                        .unwrap_or(mon.physical_rect.bottom - 58);
                    let ax = if matches!(pk, PopoverKind::ActionCenter) {
                        0
                    } else {
                        (mon.physical_rect.left + mon.physical_rect.right) / 2
                    };
                    (
                        sh.gfx.clone(),
                        sh.palette,
                        ax,
                        bar_top,
                        mon.physical_rect.left,
                        mon.physical_rect.right,
                        scale,
                        snapshot_popover_data(sh),
                    )
                })
            });
            if let Some((gfx, pal, ax, ay, ml, mr, scale, data)) = open_info {
                popovers::toggle_popover(&gfx, pal, pk, ax, ay, ml, mr, scale, !no_autoclose, data);
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        win_key::uninstall();
        for hk in [
            HK_STUDIO,
            HK_PROFILE,
            HK_PALETTE,
            HK_SNAP_LEFT,
            HK_SNAP_RIGHT,
            HK_SNAP_UP,
            HK_SNAP_DOWN,
            HK_SNAP_CENTER,
            HK_CLIPBOARD,
            HK_QUICK_SETTINGS,
            HK_TOGGLE_BAR,
            HK_CLICK_THROUGH,
            HK_ACTION_CENTER,
            HK_TRAY_MANAGER,
            HK_CALENDAR,
        ] {
            let _ = UnregisterHotKey(Some(primary_hwnd), hk);
        }
        for idx in 0..9i32 {
            let _ = UnregisterHotKey(Some(primary_hwnd), HK_WIN_APP_BASE + idx);
        }
        let _ = KillTimer(Some(primary_hwnd), TIMER_TICK);
        let _ = KillTimer(Some(primary_hwnd), TIMER_ANIM);
        STATE.with(|cell| *cell.borrow_mut() = None);
    }
    Ok(())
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

fn snapshot_popover_data(sh: &ShellState) -> PopoverData {
    PopoverData {
        cfg: sh.cfg.clone(),
        disk: sh.disk,
        stats: sh.stats,
        cpu_history: sh.cpu_history.clone(),
        top_ram: sh.top_ram.clone(),
        top_cpu: sh.top_cpu.clone(),
        ai_accounts: sh.ai_accounts.clone(),
        audio: sh.audio,
        displays: sh.displays.clone(),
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
            w!("Windows 10 Better UI"),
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
            start_btn_x1: 0.0,
            app_hits: Vec::new(),
            overlay_origin_dip: (0.0, 0.0),
            overlay_size_px: (800.0, 140.0),
            hovered_idx: None,
            hovered_app_idx: None,
            pressed_idx: None,
            hidden_for_game: false,
            island_glow: Vec::new(),
            icon_scales: [Animated::new(1.0); 10],
            tracking_mouse: false,
        })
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
            IslandId::Memory => 122.0,
            IslandId::Processor => 104.0,
            IslandId::Network => 102.0,
            IslandId::Clock => if cfg.show_seconds { 142.0 } else { 118.0 },
            IslandId::Pill => 214.0,
            IslandId::Start => cfg.geometry.height,
            IslandId::Apps => (44.0 + app_slots as f32 * icon_pitch + 14.0).min(490.0),
            IslandId::Stats => 190.0,
            IslandId::AiLimits => (ai_count.clamp(1, 4) as f32 * 24.0 + 22.0).max(52.0),
            IslandId::QuickSettings => 132.0,
            IslandId::Tray => 42.0,
            IslandId::Notifications => 42.0,
            IslandId::Profile => 78.0,
            IslandId::Studio => 46.0,
            IslandId::Custom(_) => 108.0,
        };
        sizes.push(IslandSize { id: id.clone(), width: w });
    }
    for (label, val, _) in custom {
        sizes.push(IslandSize {
            id: IslandId::Custom(label.clone()),
            width: ((label.len() + val.len()) as f32 * 7.0 + 30.0).clamp(84.0, 170.0),
        });
    }
    sizes
}

fn rebuild_all_overlays(sh: &mut ShellState, animate: bool) {
    sh.palette = build_glaze_palette(&sh.cfg, sh.wallpaper_accent);
    sh.gfx.shared.set_family(&sh.cfg.glass.font_family);
    let spring = if animate { active_spring(&sh.cfg) } else { None };
    let backdrop = match sh.cfg.glass.backdrop {
        BackdropMode::Solid => Backdrop::Solid,
        _ => Backdrop::Live,
    };

    for idx in 0..sh.overlays.len() {
        let mon = sh.overlays[idx].monitor.clone();
        let mon_win_count = filter_windows_for_monitor(&sh.windows, &mon, idx, &sh.cfg).len();
        let sizes = compute_island_sizes(&sh.cfg, mon_win_count, sh.ai_accounts.len(), &sh.custom_values);
        let scale = mon.rect.scale;
        let try_offset = if sh.try_mode || !sh.cfg.replace_taskbar { 46.0 } else { 0.0 };
        let layout: BarLayout = compute_bar_layout(mon.rect, &sh.cfg.geometry, &sizes, try_offset);

        let pad_dip = 44.0f32;
        let ov_x_dip = (layout.bar_x - pad_dip).max(mon.rect.x);
        let ov_y_dip = (layout.bar_y - pad_dip).max(mon.rect.y);
        let ov_r_dip = (layout.bar_x + layout.bar_width + pad_dip).min(mon.rect.x + mon.rect.width);
        let ov_b_dip = (layout.bar_y + layout.bar_height + pad_dip).min(mon.rect.y + mon.rect.height);
        let ov_w_dip = (ov_r_dip - ov_x_dip).max(160.0);
        let ov_h_dip = (ov_b_dip - ov_y_dip).max(96.0);

        let px_x = (ov_x_dip * scale).round() as i32;
        let px_y = (ov_y_dip * scale).round() as i32;
        let px_w = (ov_w_dip * scale).round() as i32;
        let px_h = (ov_h_dip * scale).round() as i32;

        let ov = &mut sh.overlays[idx];
        ov.overlay_origin_dip = (ov_x_dip, ov_y_dip);
        ov.overlay_size_px = (px_w as f32, px_h as f32);
        let _ = ov.root.SetOpacity(sh.cfg.glass.bar_opacity.clamp(0.15, 1.0));

        unsafe {
            let _ = SetWindowPos(ov.hwnd, Some(HWND_TOPMOST), px_x, px_y, px_w, px_h, SWP_NOACTIVATE);
        }

        let Ok(style) = GlassStyle::new(&sh.gfx, backdrop.clone(), scale, sh.cfg.glass.shadow_strength) else {
            continue;
        };

        let ids_match = ov.slots.len() == layout.islands.len()
            && ov.slots.iter().zip(layout.islands.iter()).all(|(s, i)| s.id == i.id);

        if !ids_match {
            if let Ok(kids) = ov.root.Children() {
                let _ = kids.RemoveAll();
            }
            ov.slots.clear();
            for isl in &layout.islands {
                if let (Ok(glass), Ok(layer)) = (Glass::new(&sh.gfx, ov.overlay_size_px), sh.gfx.layer()) {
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

        for (slot, isl) in ov.slots.iter_mut().zip(layout.islands.iter()) {
            let lx_dip = isl.x - ov_x_dip;
            let ly_dip = isl.y - ov_y_dip;
            slot.local_rect = rect(lx_dip, ly_dip, isl.width, isl.height);

            let _ = slot.glass.resize_overlay(ov.overlay_size_px.0, ov.overlay_size_px.1);
            let _ = slot.glass.style(&style, &sh.palette);

            let shape = Shape {
                rect: rect(lx_dip * scale, ly_dip * scale, isl.width * scale, isl.height * scale),
                radius: sh.cfg.geometry.corner_radius * scale,
            };
            let _ = slot.glass.move_to(shape, spring);
            let _ = slot.layer.visual.SetOffset(Vector3 {
                X: (lx_dip * scale).round(),
                Y: (ly_dip * scale).round(),
                Z: 0.0,
            });
        }
    }

    repaint_all_overlays(sh);
}

fn repaint_all_overlays(sh: &mut ShellState) {
    let clock_str = format_clock(sh.cfg.clock_24h, sh.cfg.show_seconds);
    let pal = sh.palette;
    let icon_size = sh.cfg.geometry.icon_size;
    let ui_scale = sh.cfg.glass.ui_scale;
    let hover_style = sh.cfg.motion.hover_style;

    // Pre-fetch window icons so each monitor can filter cleanly without borrowing `sh.icons` inside the loop
    let all_wins: Vec<(win_enum::AppWindow, Option<Rc<smooth_compose::Bitmap>>)> = sh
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
        let shown_wins: Vec<&(win_enum::AppWindow, Option<Rc<smooth_compose::Bitmap>>)> = all_wins
            .iter()
            .filter(|(w, _)| {
                let matches_pin = pinned.is_some_and(|list| {
                    let pn = w.process_name.to_ascii_lowercase();
                    list.iter().any(|p| pn.contains(&p.to_ascii_lowercase()))
                });
                match sh.cfg.geometry.monitor_app_filter {
                    MonitorAppFilter::AllMonitors => true,
                    MonitorAppFilter::ThisMonitorOnly => w.monitor_handle == ov.monitor.handle || matches_pin,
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
        let glows: Vec<f32> = ov.island_glow.iter().map(|a| a.value(now).clamp(0.0, 1.0)).collect();
        let scales: [f32; 10] = std::array::from_fn(|i| ov.icon_scales[i].value(now).clamp(1.0, 1.42));

        ov.app_hits.clear();

        for (slot_idx, slot) in ov.slots.iter().enumerate() {
            let w = slot.local_rect.w;
            let h = slot.local_rect.h;
            let is_hov = hov_island == Some(slot_idx);
            let glow_t = glows.get(slot_idx).copied().unwrap_or(0.0);
            let id = slot.id.clone();

            if matches!(id, IslandId::Apps) {
                ov.start_btn_x1 = slot.local_rect.x + 42.0;
                if !shown_wins.is_empty() {
                    let avail = (w - 50.0).max(32.0);
                    let pitch = (avail / shown_wins.len() as f32).min(icon_size + 10.0);
                    let start_x = slot.local_rect.x + 46.0;
                    for (i, (win, _)) in shown_wins.iter().enumerate() {
                        let x0 = start_x + i as f32 * pitch;
                        ov.app_hits.push(AppHit {
                            x0,
                            x1: x0 + pitch,
                            hwnd: win.hwnd,
                        });
                    }
                }
            }

            let _ = slot.layer.paint(w, h, scale, |p| {
                // Glaze v3.0 surface chrome (Frosted Crystal / Pure Acrylic / Velvet Matte / Liquid Prism + optional Gradient)
                paint_crystal_chrome_cfg(p, w, h, sh.cfg.geometry.corner_radius, pal, &sh.cfg);

                if glow_t > 0.01 {
                    let (fill_a, stroke_a) = match hover_style {
                        HoverAnimationStyle::Glow => (0.18, 0.72),
                        HoverAnimationStyle::Minimal => (0.06, 0.22),
                        _ => (0.11, 0.42),
                    };
                    p.fill(
                        rect(0.0, 0.0, w, h),
                        sh.cfg.geometry.corner_radius,
                        pal.accent.alpha(fill_a * glow_t),
                    );
                    p.stroke(
                        rect(0.0, 0.0, w, h),
                        sh.cfg.geometry.corner_radius,
                        1.1,
                        pal.accent.alpha(stroke_a * glow_t),
                    );
                }

                match &id {
                    IslandId::Disks => {
                        let cy = h * 0.5;
                        let col = if sh.disk.used_fraction > 0.90 { pal.warn } else { pal.accent };
                        p.ring(18.0, cy, 8.0, 2.2, sh.disk.used_fraction, col, pal.track);
                        p.text(
                            &format!("{:.1} GB", sh.disk.free_gb),
                            rect(31.0, 0.0, 50.0, h),
                            TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );
                        p.text(
                            "free",
                            rect(80.0, 0.0, 28.0, h),
                            TextStyle { size: 10.5 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                        );
                    }
                    IslandId::Memory => {
                        let cy = h * 0.5;
                        let frac = (sh.stats.ram_percent as f32 / 100.0).clamp(0.0, 1.0);
                        let col = if sh.stats.ram_percent >= 85 { pal.warn } else { pal.accent };
                        p.ring(18.0, cy, 8.0, 2.2, frac, col, pal.track);
                        p.text(
                            &format!("{}%", sh.stats.ram_percent),
                            rect(32.0, 0.0, 34.0, h),
                            TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );
                        p.text(
                            &format!("{:.1} GB", sh.stats.ram_used_gb),
                            rect(66.0, 0.0, 52.0, h),
                            TextStyle { size: 11.0 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                        );
                    }
                    IslandId::Processor => {
                        p.text(
                            &format!("{:2.0}%", sh.stats.cpu_percent),
                            rect(12.0, 0.0, 34.0, h),
                            TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );
                        p.chart(rect(46.0, 11.0, w - 58.0, h - 22.0), &sh.cpu_history, 1.8, pal.accent, true);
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
                            p.icon(ICON_CAMERA, rect(12.0, 0.0, 24.0, h), 14.0, pal.accent);
                            p.text(
                                &sc.name,
                                rect(38.0, 4.0, w - 48.0, h * 0.5),
                                TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                            p.text(
                                "Click to open stash",
                                rect(38.0, h * 0.48, w - 48.0, h * 0.45),
                                TextStyle { size: 10.0 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                            );
                        } else if !matches!(sh.timer, TimerState::Idle) {
                            let (txt, col) = match &sh.timer {
                                TimerState::Running { end, label, .. } => {
                                    let rem = end.saturating_duration_since(Instant::now()).as_secs();
                                    (format!("{label}  {:02}:{:02}", rem / 60, rem % 60), pal.accent)
                                }
                                TimerState::Paused { remaining_secs, label, .. } => {
                                    (format!("{label} (Paused) {:02}:{:02}", remaining_secs / 60, remaining_secs % 60), pal.dim)
                                }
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
                            p.icon(if m.is_playing { ICON_MUSIC } else { ICON_PLAY_PAUSE }, rect(12.0, 0.0, 24.0, h), 14.0, pal.accent);
                            let short_t: String = m.title.chars().take(22).collect();
                            let short_a: String = if m.artist.is_empty() { "Playing".into() } else { m.artist.chars().take(22).collect() };
                            p.text(
                                &short_t,
                                rect(38.0, 4.0, w - 48.0, h * 0.50),
                                TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                            p.text(
                                &short_a,
                                rect(38.0, h * 0.48, w - 48.0, h * 0.45),
                                TextStyle { size: 10.0 * ui_scale, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                            );
                        } else {
                            p.circle(18.0, h * 0.5, 3.8, pal.accent);
                            p.text(
                                &format!("Glaze  •  {}", sh.cfg.active_profile),
                                rect(29.0, 0.0, w - 38.0, h),
                                TextStyle { size: 12.0 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                            );
                        }
                    }
                    IslandId::Start => {
                        p.icon(ICON_SEARCH, rect(0.0, 0.0, w, h), 15.0 * ui_scale, pal.accent);
                    }
                    IslandId::Apps => {
                        // Built-in Start Grid button on the left of the Apps Dock (matches Smooth!)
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
                                    HoverAnimationStyle::Lift | HoverAnimationStyle::Glow | HoverAnimationStyle::Minimal => icon_size.min(h - 6.0),
                                    _ => (icon_size * wave).min(h - 6.0),
                                };
                                let y_lift = match hover_style {
                                    HoverAnimationStyle::Bounce => (wave - 1.0) * 20.0,
                                    HoverAnimationStyle::Lift => (wave - 1.0) * 28.0,
                                    HoverAnimationStyle::Glow | HoverAnimationStyle::Minimal => 0.0,
                                    HoverAnimationStyle::Wave => (wave - 1.0) * 14.0,
                                };

                                if win.is_foreground || item_hov {
                                    let bg = if win.is_foreground { pal.accent.alpha(0.22) } else { pal.card };
                                    p.fill(rect(cx - pitch * 0.44, 5.0, pitch * 0.88, h - 10.0), 10.0, bg);
                                }

                                let icon_rc = rect(
                                    cx - draw_sz * 0.5,
                                    cy - draw_sz * 0.5 - 1.5 - y_lift,
                                    draw_sz,
                                    draw_sz,
                                );
                                if let Some(b) = bmp {
                                    p.image_fit(b, icon_rc, if win.is_minimized { 0.60 } else { 1.0 });
                                } else {
                                    p.icon(ICON_APP_FALLBACK, icon_rc, 18.0, pal.text);
                                }

                                let bar_w = if win.is_foreground { 14.0 } else { 4.0 };
                                let bar_col = if win.is_foreground { pal.accent } else { pal.faint };
                                p.fill(rect(cx - bar_w * 0.5, h - 5.5, bar_w, 2.5), 1.5, bar_col);
                            }
                        }
                    }
                    IslandId::AiLimits => {
                        let cy = h * 0.5;
                        if sh.ai_accounts.is_empty() {
                            p.ring(w * 0.5, cy, 8.0, 2.2, 1.0, pal.accent, pal.track);
                        } else {
                            let n = sh.ai_accounts.len().min(4);
                            let start_x = 22.0;
                            for (i, acc) in sh.ai_accounts.iter().take(n).enumerate() {
                                let left = acc.min_left_pct() / 100.0;
                                let col = if left <= 0.25 { pal.warn } else { pal.accent };
                                p.ring(start_x + i as f32 * 24.0, cy, 7.5, 2.2, left, col, pal.track);
                            }
                        }
                    }
                    IslandId::QuickSettings => {
                        // 3-zone right-side control island: [^ Tray] | [Vol % Quick] | [Bell Action Center]
                        p.icon(ICON_CHEVRON_UP, rect(4.0, 0.0, 24.0, h), 11.5, pal.dim);
                        p.fill(rect(30.0, 13.0, 1.0, h - 26.0), 0.5, pal.line);

                        let glyph = if sh.audio.muted { ICON_MUTE } else { ICON_VOLUME };
                        let col = if sh.audio.muted { pal.warn } else { pal.text };
                        p.icon(glyph, rect(35.0, 0.0, 22.0, h), 13.5, col);
                        p.text(
                            &format!("{}%", sh.audio.volume_percent),
                            rect(58.0, 0.0, 38.0, h),
                            TextStyle { size: 11.2 * ui_scale, weight: 600, align: Align::Left, color: pal.text, wrap: false },
                        );

                        p.fill(rect(98.0, 13.0, 1.0, h - 26.0), 0.5, pal.line);
                        let bell_col = if sh.cfg.dnd { pal.dim } else if !sh.notifications.items.is_empty() { pal.accent } else { pal.text };
                        p.icon(ICON_BELL, rect(102.0, 0.0, 24.0, h), 13.0, bell_col);
                        if !sh.notifications.items.is_empty() && !sh.cfg.dnd {
                            p.circle(121.0, 13.0, 3.0, pal.accent);
                        }
                    }
                    IslandId::Tray => {
                        p.icon(ICON_CHEVRON_UP, rect(0.0, 0.0, w, h), 13.0, pal.text);
                    }
                    IslandId::Notifications => {
                        p.icon(ICON_BELL, rect(0.0, 0.0, w, h), 13.5, if !sh.notifications.items.is_empty() { pal.accent } else { pal.text });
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
                                TextStyle { size: 11.5 * ui_scale, weight: 600, align: Align::Center, color: if *alert { pal.warn } else { pal.text }, wrap: false },
                            );
                        }
                    }
                }
            });
        }
    }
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

fn hit_test_island(ov: &MonitorOverlay, x_dip: f32, y_dip: f32) -> Option<usize> {
    ov.slots.iter().position(|s| {
        x_dip >= s.local_rect.x
            && x_dip <= s.local_rect.right()
            && y_dip >= s.local_rect.y
            && y_dip <= s.local_rect.bottom()
    })
}

fn compute_render_sig(sh: &ShellState) -> String {
    let clk = format_clock(sh.cfg.clock_24h, sh.cfg.show_seconds);
    let fg = sh.windows.iter().find(|w| w.is_foreground).map(|w| w.hwnd).unwrap_or(0);
    let t_sig = match &sh.timer {
        TimerState::Idle => 0u64,
        TimerState::Running { end, .. } => 10_000 + end.saturating_duration_since(Instant::now()).as_secs(),
        TimerState::Paused { remaining_secs, .. } => 20_000 + *remaining_secs,
        TimerState::Done { .. } => 99_999,
    };
    format!(
        "{clk}|{:.0}|{}|{:.0}|{}|{}|{}|{}|{}|{}|{}",
        sh.stats.cpu_percent,
        sh.stats.ram_percent,
        sh.net_speed.down_kbps,
        sh.audio.volume_percent,
        sh.audio.muted as u8,
        sh.windows.len(),
        fg,
        t_sig,
        sh.notifications.items.len(),
        sh.cfg.dnd as u8,
    )
}

fn handle_tick(sh: &mut ShellState) -> Option<(PopoverData, Palette)> {
    // Advance real TimerState (auto-transition to Done + push notification + auto-clear after 15s!)
    let now = Instant::now();
    match &sh.timer {
        TimerState::Running { end, label, .. } if *end <= now => {
            let lbl = label.clone();
            sh.timer = TimerState::Done { label: lbl.clone(), finished_at: now };
            if !sh.cfg.dnd {
                sh.notifications.push("Glaze Timer", format!("{lbl} finished"), "Click Home Panel to restart or dismiss.");
            }
            sh.last_render_sig.clear();
        }
        TimerState::Done { finished_at, .. } if finished_at.elapsed() >= Duration::from_secs(15) => {
            sh.timer = TimerState::Idle;
            sh.last_render_sig.clear();
        }
        _ => {}
    }

    if let Ok(meta) = std::fs::metadata(config_io::config_path()) {
        if let Ok(mtime) = meta.modified() {
            if sh.last_cfg_mtime != Some(mtime) {
                sh.last_cfg_mtime = Some(mtime);
                sh.cfg = config_io::load_or_create_config();
                win_key::set_enabled(!sh.try_mode && sh.cfg.replace_win_key);
                sh.last_render_sig.clear();
                rebuild_all_overlays(sh, true);
                return popovers::is_popover_open().then(|| (snapshot_popover_data(sh), sh.palette));
            }
        }
    }

    if sh.manual_hidden {
        return None;
    }

    if sh.cfg.game_mode.auto_yield_fullscreen {
        let fs = fullscreen::detect_fullscreen();
        sh.in_fullscreen_yield = !matches!(fs.state, fullscreen::FullscreenState::Normal);
        for ov in &mut sh.overlays {
            let yield_here = !sh.try_mode && fs.should_yield_on(ov.monitor.handle);
            if yield_here && !ov.hidden_for_game {
                ov.hidden_for_game = true;
                unsafe { let _ = ShowWindow(ov.hwnd, SW_HIDE); }
            } else if !yield_here && ov.hidden_for_game {
                ov.hidden_for_game = false;
                unsafe { let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE); }
            }
        }
    } else {
        sh.in_fullscreen_yield = false;
        for ov in &mut sh.overlays {
            if ov.hidden_for_game {
                ov.hidden_for_game = false;
                unsafe { let _ = ShowWindow(ov.hwnd, SW_SHOWNOACTIVATE); }
            }
        }
    }

    let mut refresh_pop = None;
    if sh.last_slow_poll.elapsed() >= Duration::from_secs(2) {
        sh.last_slow_poll = Instant::now();
        if !(sh.in_fullscreen_yield && sh.cfg.game_mode.pause_stats_in_game) {
            if sh.cfg.clipboard.enabled {
                clipboard_ui::poll_clipboard_history(sh.cfg.clipboard.max_items);
            }
            sh.screenshots.poll();
            sh.stats = sh.sampler.sample();
            sh.net_speed = sh.net_sampler.sample();
            if sh.cpu_history.len() >= 20 {
                sh.cpu_history.remove(0);
            }
            sh.cpu_history.push((sh.stats.cpu_percent / 100.0).clamp(0.05, 1.0));
            if let Some(a) = audio::get_audio_state() {
                sh.audio = a;
            }
            sh.media = media::poll_now_playing();

            let prev_count = sh.windows.len().min(10);
            sh.windows = win_enum::list_windows();
            sh.custom_values.clear();
            for def in &sh.cfg.custom_islands {
                if let Some(reading) = custom_islands::poll_custom_island(def) {
                    sh.custom_values.push((
                        reading.label.unwrap_or_else(|| def.label.clone()),
                        reading.value,
                        reading.alert,
                    ));
                }
            }

            // Refresh heavier metrics (top processes, disk, AI limits) every 8s — DDC/CI brightness is now on-demand only!
            if sh.last_very_slow_poll.elapsed() >= Duration::from_secs(8) {
                sh.last_very_slow_poll = Instant::now();
                sh.disk = disks::sample_system_disk();
                let (ram, cpu) = sh.proc_sampler.sample_top();
                sh.top_ram = ram;
                sh.top_cpu = cpu;
                if sh.cfg.ai_limits.enabled {
                    sh.ai_accounts = ai_limits::read_ai_limits(
                        sh.cfg.ai_limits.read_t3_code,
                        sh.cfg.ai_limits.read_codex,
                        sh.cfg.ai_limits.custom_json_path.as_deref(),
                    );
                }
            }

            if popovers::is_popover_open() {
                refresh_pop = Some((snapshot_popover_data(sh), sh.palette));
            }

            if sh.windows.len().min(10) != prev_count {
                sh.last_render_sig.clear();
                rebuild_all_overlays(sh, true);
                return refresh_pop;
            }
        }
    } else if matches!(popovers::open_popover_kind(), Some(PopoverKind::Calendar | PopoverKind::HomePanel)) {
        // Keep live ticking seconds in Calendar and live Timer countdown in HomePanel updating at 1Hz!
        refresh_pop = Some((snapshot_popover_data(sh), sh.palette));
    }

    // Dirty-flag guard: skip GPU/Direct2D repaint when nothing on the bar changed!
    let sig = compute_render_sig(sh);
    if sig != sh.last_render_sig {
        sh.last_render_sig = sig;
        repaint_all_overlays(sh);
    }
    refresh_pop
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
                let borrow = cell.borrow();
                let Some(sh) = borrow.as_ref() else { return false };
                if sh.cfg.geometry.click_through && !ctrl_held {
                    return false;
                }
                let Some(ov) = sh.overlays.iter().find(|o| o.hwnd == hwnd) else { return false };
                let scale = ov.monitor.rect.scale;
                hit_test_island(ov, pt.x as f32 / scale, pt.y as f32 / scale).is_some()
            });

            return LRESULT(if is_hit { HTCLIENT as isize } else { HTTRANSPARENT as isize });
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            STATE.with(|cell| {
                if let Some(sh) = cell.borrow_mut().as_mut() {
                    let spring = active_spring(&sh.cfg);
                    let cfg_clone = sh.cfg.clone();
                    let mut changed = false;
                    if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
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
                        let hit = hit_test_island(ov, xd, yd);
                        if hit != ov.hovered_idx {
                            if let Some(old) = ov.hovered_idx {
                                if let Some(s) = ov.slots.get(old) {
                                    let _ = s.glass.lift(0.0, spring);
                                }
                            }
                            if let Some(new_i) = hit {
                                if let Some(s) = ov.slots.get(new_i) {
                                    let lift_dip = match cfg_clone.motion.hover_style {
                                        HoverAnimationStyle::Bounce => -6.5,
                                        HoverAnimationStyle::Lift => -5.5,
                                        HoverAnimationStyle::Wave => -4.0,
                                        HoverAnimationStyle::Glow | HoverAnimationStyle::Minimal => 0.0,
                                    };
                                    let lift_spring = match cfg_clone.motion.hover_style {
                                        HoverAnimationStyle::Bounce => Some(Spring::new(24.0, 0.50)),
                                        _ => spring,
                                    };
                                    if lift_dip != 0.0 {
                                        let _ = s.glass.lift(lift_dip * scale, lift_spring);
                                    }
                                }
                            }
                            ov.hovered_idx = hit;
                            retarget_island_glow(ov, &cfg_clone);
                            changed = true;
                        }
                        let app_hit = ov.app_hits.iter().position(|a| xd >= a.x0 && xd <= a.x1);
                        if app_hit != ov.hovered_app_idx {
                            ov.hovered_app_idx = app_hit;
                            retarget_dock_wave(ov, &cfg_clone);
                            changed = true;
                        }
                    }
                    if changed {
                        ensure_anim_timer(sh);
                        repaint_all_overlays(sh);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            STATE.with(|cell| {
                if let Some(sh) = cell.borrow_mut().as_mut() {
                    let spring = active_spring(&sh.cfg);
                    let cfg_clone = sh.cfg.clone();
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
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            STATE.with(|cell| {
                if let Some(sh) = cell.borrow_mut().as_mut() {
                    let spring = active_spring(&sh.cfg);
                    if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                        let scale = ov.monitor.rect.scale;
                        let hit = hit_test_island(ov, x as f32 / scale, y as f32 / scale);
                        if let Some(i) = hit {
                            if let Some(s) = ov.slots.get(i) {
                                let _ = s.glass.press(true, spring);
                            }
                            ov.pressed_idx = Some(i);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let shift_held = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;

            enum ClickPost {
                None,
                OpenStudio,
                FocusWindow(isize),
                LaunchNewInstance(isize),
                TogglePopover(Rc<Gfx>, Palette, PopoverKind, i32, i32, i32, i32, f32, PopoverData),
            }

            // CRITICAL: extract everything and DROP STATE.borrow_mut() BEFORE opening any modal/window!
            let post = STATE.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let Some(sh) = borrow.as_mut() else { return ClickPost::None };
                let spring = active_spring(&sh.cfg);
                let mut hit_data: Option<(IslandId, f32, i32, i32, i32, i32, f32, bool, Option<isize>)> = None;

                if let Some(ov) = sh.overlays.iter_mut().find(|o| o.hwnd == hwnd) {
                    if let Some(pi) = ov.pressed_idx.take() {
                        if let Some(s) = ov.slots.get(pi) {
                            let _ = s.glass.press(false, spring);
                        }
                    }
                    let scale = ov.monitor.rect.scale;
                    let xd = x as f32 / scale;
                    let yd = y as f32 / scale;
                    if let Some(i) = hit_test_island(ov, xd, yd) {
                        let s = &ov.slots[i];
                        let local_x = xd - s.local_rect.x;
                        let anchor_cx = ((ov.overlay_origin_dip.0 + s.local_rect.cx()) * scale).round() as i32;
                        let anchor_top = ((ov.overlay_origin_dip.1 + s.local_rect.y) * scale).round() as i32;
                        let hit_start_in_apps = matches!(s.id, IslandId::Apps) && xd <= ov.start_btn_x1;
                        let app_hwnd = ov.app_hits.iter().find(|a| xd >= a.x0 && xd <= a.x1).map(|a| a.hwnd);
                        hit_data = Some((
                            s.id.clone(),
                            local_x,
                            anchor_cx,
                            anchor_top,
                            ov.monitor.physical_rect.left,
                            ov.monitor.physical_rect.right,
                            scale,
                            hit_start_in_apps,
                            app_hwnd,
                        ));
                    }
                }

                let Some((id, local_x, ax, ay, ml, mr, scale, hit_start, app_hwnd)) = hit_data else {
                    return ClickPost::None;
                };

                match id {
                    IslandId::Profile => {
                        sh.cfg.cycle_profile();
                        let _ = config_io::save_config(&sh.cfg);
                        rebuild_all_overlays(sh, true);
                        ClickPost::None
                    }
                    IslandId::Studio => ClickPost::OpenStudio,
                    IslandId::Apps if !hit_start => {
                        if let Some(h) = app_hwnd {
                            if shift_held { ClickPost::LaunchNewInstance(h) } else { ClickPost::FocusWindow(h) }
                        } else {
                            ClickPost::None
                        }
                    }
                    IslandId::Custom(_) => ClickPost::None,
                    other => {
                        let pk = match other {
                            IslandId::Memory | IslandId::Disks => PopoverKind::Memory,
                            IslandId::Processor | IslandId::Stats | IslandId::Network => PopoverKind::Processor,
                            IslandId::AiLimits => PopoverKind::AiLimits,
                            IslandId::Clock => PopoverKind::Calendar,
                            IslandId::Pill => PopoverKind::HomePanel,
                            IslandId::Start | IslandId::Apps => PopoverKind::StartSearch,
                            IslandId::Tray => PopoverKind::TrayManager,
                            IslandId::Notifications => PopoverKind::ActionCenter,
                            IslandId::QuickSettings => {
                                if local_x < 31.0 {
                                    PopoverKind::TrayManager
                                } else if local_x > 97.0 {
                                    PopoverKind::ActionCenter
                                } else {
                                    PopoverKind::QuickSettings
                                }
                            }
                            _ => PopoverKind::HomePanel,
                        };
                        // Lazy on-demand refresh for hardware DDC/CI brightness & active background processes!
                        if pk == PopoverKind::QuickSettings {
                            sh.displays = brightness::query_all_monitors_brightness();
                        } else if pk == PopoverKind::TrayManager {
                            sh.background_apps = tray_procs::snapshot_background_apps(10);
                        }
                        let eff_ax = if pk == PopoverKind::ActionCenter { 0 } else { ax };
                        ClickPost::TogglePopover(
                            sh.gfx.clone(),
                            sh.palette,
                            pk,
                            eff_ax,
                            ay,
                            ml,
                            mr,
                            scale,
                            snapshot_popover_data(sh),
                        )
                    }
                }
            });

            match post {
                ClickPost::None => {}
                ClickPost::OpenStudio => studio::open_studio_window(),
                ClickPost::FocusWindow(h) => win_enum::focus_or_toggle(h),
                ClickPost::LaunchNewInstance(h) => {
                    if let Some(exe) = query_hwnd_exe_path(h) {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                }
                ClickPost::TogglePopover(gfx, pal, pk, ax, ay, ml, mr, scale, data) => {
                    popovers::toggle_popover(&gfx, pal, pk, ax, ay, ml, mr, scale, true, data);
                }
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let verb = STATE.with(|cell| {
                let borrow = cell.borrow();
                let sh = borrow.as_ref()?;
                let ov = sh.overlays.iter().find(|o| o.hwnd == hwnd)?;
                let xd = x as f32 / ov.monitor.rect.scale;
                let app_hwnd = ov.app_hits.iter().find(|a| xd >= a.x0 && xd <= a.x1)?.hwnd;
                Some((app_hwnd, sh.cfg.geometry.middle_click_action))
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
        WM_RBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let close_target = STATE.with(|cell| {
                cell.borrow().as_ref().and_then(|sh| {
                    let ov = sh.overlays.iter().find(|o| o.hwnd == hwnd)?;
                    let xd = x as f32 / ov.monitor.rect.scale;
                    ov.app_hits.iter().find(|a| xd >= a.x0 && xd <= a.x1).map(|a| a.hwnd)
                })
            });
            if let Some(app_hwnd) = close_target {
                win_enum::close_window(app_hwnd);
            } else {
                studio::open_studio_window();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            let step = if delta > 0 { 5 } else { -5 };
            let focus_hwnd = STATE.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let Some(sh) = borrow.as_mut() else { return None };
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
                        let hmon = sh.overlays.iter().find(|o| o.hwnd == hwnd).map(|o| o.monitor.handle);
                        if let Some(hm) = hmon {
                            if let Some(d) = sh.displays.iter_mut().find(|d| d.hmon == hm) {
                                let next = (d.brightness_pct as i32 + step).clamp(5, 100) as u32;
                                d.brightness_pct = next;
                                let _ = brightness::set_monitor_brightness(hm, next);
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
                        let _ = config_io::save_config(&sh.cfg);
                        rebuild_all_overlays(sh, true);
                        None
                    }
                }
            });
            if let Some(target) = focus_hwnd {
                win_enum::focus_or_toggle(target);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_SMOKE {
                popovers::close_popover();
                palette_ui::close_palette();
                studio::close_studio();
                let hwnds: Vec<HWND> = STATE.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|sh| sh.overlays.iter().map(|o| o.hwnd).collect())
                        .unwrap_or_default()
                });
                for h in hwnds {
                    let _ = DestroyWindow(h);
                }
                PostQuitMessage(0);
                return LRESULT(0);
            }
            if wparam.0 == TIMER_ANIM {
                STATE.with(|cell| {
                    if let Some(sh) = cell.borrow_mut().as_mut() {
                        let now = Instant::now();
                        repaint_all_overlays(sh);
                        let settled = sh.overlays.iter().all(|ov| {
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
                });
                return LRESULT(0);
            }
            // Drop STATE.borrow_mut() BEFORE calling popovers::refresh_open_popover!
            let refresh = STATE.with(|cell| cell.borrow_mut().as_mut().and_then(handle_tick));
            if let Some((data, pal)) = refresh {
                popovers::refresh_open_popover(data, pal);
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            enum HkPost {
                None,
                OpenStudio,
                OpenPalette,
                HideBar(Vec<HWND>, bool),
                FocusWindow(isize),
                Snap(SnapZone, i32, i32),
                TogglePopover(Rc<Gfx>, Palette, PopoverKind, i32, i32, i32, i32, f32, PopoverData),
            }

            // CRITICAL: drop STATE.borrow_mut() BEFORE opening Studio / Palette / Popovers / Snapping!
            let post = STATE.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let Some(sh) = borrow.as_mut() else { return HkPost::None };
                if sh.in_fullscreen_yield && sh.cfg.game_mode.suppress_hotkeys_in_game {
                    return HkPost::None;
                }
                let og = sh.cfg.snap.outer_gap;
                let ig = sh.cfg.snap.inner_gap;

                // Anchor to monitor currently under cursor!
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
                let ov = &sh.overlays[ov_idx];
                let mon = ov.monitor.clone();
                let scale = mon.rect.scale;
                let bar_top = ov
                    .slots
                    .first()
                    .map(|s| ((ov.overlay_origin_dip.1 + s.local_rect.y) * scale).round() as i32)
                    .unwrap_or(mon.physical_rect.bottom - 58);
                let ax = (mon.physical_rect.left + mon.physical_rect.right) / 2;

                if (HK_WIN_APP_BASE..HK_WIN_APP_BASE + 9).contains(&id) {
                    let app_idx = (id - HK_WIN_APP_BASE) as usize;
                    return sh
                        .windows
                        .get(app_idx)
                        .map(|w| HkPost::FocusWindow(w.hwnd))
                        .unwrap_or(HkPost::None);
                }

                match id {
                    HK_STUDIO => HkPost::OpenStudio,
                    HK_PALETTE => HkPost::OpenPalette,
                    HK_CLIPBOARD => HkPost::TogglePopover(sh.gfx.clone(), sh.palette, PopoverKind::Clipboard, ax, bar_top, mon.physical_rect.left, mon.physical_rect.right, scale, snapshot_popover_data(sh)),
                    HK_QUICK_SETTINGS => {
                        sh.displays = brightness::query_all_monitors_brightness();
                        HkPost::TogglePopover(sh.gfx.clone(), sh.palette, PopoverKind::QuickSettings, ax, bar_top, mon.physical_rect.left, mon.physical_rect.right, scale, snapshot_popover_data(sh))
                    }
                    HK_ACTION_CENTER => HkPost::TogglePopover(sh.gfx.clone(), sh.palette, PopoverKind::ActionCenter, 0, bar_top, mon.physical_rect.left, mon.physical_rect.right, scale, snapshot_popover_data(sh)),
                    HK_TRAY_MANAGER => {
                        sh.background_apps = tray_procs::snapshot_background_apps(10);
                        HkPost::TogglePopover(sh.gfx.clone(), sh.palette, PopoverKind::TrayManager, ax, bar_top, mon.physical_rect.left, mon.physical_rect.right, scale, snapshot_popover_data(sh))
                    }
                    HK_CALENDAR => HkPost::TogglePopover(sh.gfx.clone(), sh.palette, PopoverKind::Calendar, ax, bar_top, mon.physical_rect.left, mon.physical_rect.right, scale, snapshot_popover_data(sh)),
                    HK_PROFILE => {
                        sh.cfg.cycle_profile();
                        let _ = config_io::save_config(&sh.cfg);
                        rebuild_all_overlays(sh, true);
                        HkPost::None
                    }
                    HK_TOGGLE_BAR => {
                        sh.manual_hidden = !sh.manual_hidden;
                        let hwnds: Vec<HWND> = sh.overlays.iter().map(|o| o.hwnd).collect();
                        HkPost::HideBar(hwnds, sh.manual_hidden)
                    }
                    HK_CLICK_THROUGH => {
                        sh.cfg.geometry.click_through = !sh.cfg.geometry.click_through;
                        let _ = config_io::save_config(&sh.cfg);
                        sh.last_render_sig.clear();
                        repaint_all_overlays(sh);
                        HkPost::None
                    }
                    HK_SNAP_LEFT if sh.cfg.snap.enabled => HkPost::Snap(SnapZone::LeftHalf, og, ig),
                    HK_SNAP_RIGHT if sh.cfg.snap.enabled => HkPost::Snap(SnapZone::RightHalf, og, ig),
                    HK_SNAP_UP if sh.cfg.snap.enabled => HkPost::Snap(SnapZone::TopHalf, og, ig),
                    HK_SNAP_DOWN if sh.cfg.snap.enabled => HkPost::Snap(SnapZone::BottomHalf, og, ig),
                    HK_SNAP_CENTER if sh.cfg.snap.enabled => HkPost::Snap(SnapZone::CenterFocus, og, ig),
                    _ => HkPost::None,
                }
            });

            match post {
                HkPost::None => {}
                HkPost::OpenStudio => studio::open_studio_window(),
                HkPost::OpenPalette => palette_ui::open_palette_window(),
                HkPost::HideBar(hwnds, hidden) => {
                    for h in hwnds {
                        let _ = ShowWindow(h, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
                    }
                    if hidden {
                        popovers::close_popover();
                    }
                }
                HkPost::FocusWindow(h) => win_enum::focus_or_toggle(h),
                HkPost::Snap(z, og, ig) => { snap::snap_foreground_window(z, og, ig); }
                HkPost::TogglePopover(gfx, pal, pk, ax, ay, ml, mr, scale, data) => {
                    popovers::toggle_popover(&gfx, pal, pk, ax, ay, ml, mr, scale, true, data);
                }
            }
            LRESULT(0)
        }
        m if m == win_key::WM_APP_WIN_KEY => {
            let open_info = STATE.with(|cell| {
                cell.borrow().as_ref().map(|sh| {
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
                    let mon = &ov.monitor;
                    let scale = mon.rect.scale;
                    let bar_top = ov
                        .slots
                        .first()
                        .map(|s| ((ov.overlay_origin_dip.1 + s.local_rect.y) * scale).round() as i32)
                        .unwrap_or(mon.physical_rect.bottom - 58);
                    let ax = (mon.physical_rect.left + mon.physical_rect.right) / 2;
                    (
                        sh.gfx.clone(),
                        sh.palette,
                        ax,
                        bar_top,
                        mon.physical_rect.left,
                        mon.physical_rect.right,
                        scale,
                        snapshot_popover_data(sh),
                    )
                })
            });
            if let Some((gfx, pal, ax, ay, ml, mr, scale, data)) = open_info {
                popovers::toggle_popover(&gfx, pal, PopoverKind::StartSearch, ax, ay, ml, mr, scale, true, data);
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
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
