//! True GPU DirectComposition Glassmorphism Popovers (`GlassSurface` + `smooth-compose::Painter`).
//!
//! Every popover floats on real `Backdrop::Live` frosted glass with nine-grid soft shadows,
//! top-lit specular glass rims, spring `pop_in`, crisp `Segoe MDL2 Assets` icons, smooth
//! Bezier sparklines, anti-aliased rings, and hover-animated cards:
//! - Memory (ring + Top 6 RAM processes + proportion bars)
//! - Processor (live Bezier area sparkline + Top 6 CPU processes)
//! - AI Limits (Codex / Antigravity / OpenCode / custom glowing meters + reset countdowns)
//! - Home Panel (greeting, SMTC media card w/ real icons, 5m/15m/Focus 25, Stash/To-Do/Clipboard, week calendar)
//! - Start & Search (frosted search pill + 4x3 pinned workflow tiles incl. Arke portable + footer)
//! - Quick Settings (2x2 glass cards, click+drag Volume slider, 4x2 icon tiles, Studio/Restore footer)

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::{bar, config_io, palette_ui, studio};
use smooth_compose::{Align, Gfx, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use win10ui_core::config::{BackdropMode, Config, ThemeMode};
use win10ui_core::snap::SnapZone;
use win10ui_core::transform::{smart_paste, SmartPasteMode};
use win10ui_platform::{
    ai_limits::AiAccount,
    audio, clipboard,
    disks::{DiskInfo, ProcEntry},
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
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

// Segoe MDL2 Assets glyphs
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
const IC_FOLDER: char = '\u{ED25}';
const IC_GLOBE: char = '\u{E774}';
const IC_TERM: char = '\u{E756}';
const IC_EDIT: char = '\u{E70F}';
const IC_SNAP_L: char = '\u{E76B}';
const IC_SNAP_R: char = '\u{E76C}';
const IC_SNAP_C: char = '\u{E740}';
const IC_LINK: char = '\u{E71B}';
const IC_CODE: char = '\u{E943}';
const IC_USER: char = '\u{E77B}';
const IC_SPARKLE: char = '\u{E734}';
const IC_CLOSE: char = '\u{E8BB}';
const IC_TASKMGR: char = '\u{E9D9}';
const IC_CLIP: char = '\u{E77F}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverKind {
    Memory,
    Processor,
    AiLimits,
    HomePanel,
    StartSearch,
    QuickSettings,
}

#[derive(Clone, Debug)]
pub struct PopoverData {
    pub cfg: Config,
    pub disk: DiskInfo,
    pub stats: SystemStats,
    pub cpu_history: Vec<f32>,
    pub top_ram: Vec<ProcEntry>,
    pub top_cpu: Vec<ProcEntry>,
    pub ai_accounts: Vec<AiAccount>,
    pub audio: audio::AudioState,
    pub media: Option<MediaNowPlaying>,
    pub screenshots: Vec<RecentScreenshot>,
    pub clipboard_items: Vec<String>,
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
    ToggleTheme,
    CycleProfile,
    Snap(SnapZone),
    SmartClip(SmartPasteMode),
    OpenUri(String),
    LaunchApp(String),
    TriggerScreenshot,
    RestoreTaskbar,
}

struct HitBtn {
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
}

struct PopState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
    kind: PopoverKind,
    auto_close: bool,
    home_tab: usize,
    data: PopoverData,
    hits: Vec<HitBtn>,
    hovered: Option<usize>,
    dragging_vol: bool,
    tracking_mouse: bool,
    vol_bar_rect: Option<(f32, f32, f32, f32)>,
    toast: Option<String>,
}

thread_local! {
    static POP: RefCell<Option<PopState>> = const { RefCell::new(None) };
}

fn popover_dims(kind: PopoverKind) -> (f32, f32) {
    match kind {
        PopoverKind::Memory => (316.0, 336.0),
        PopoverKind::Processor => (316.0, 336.0),
        PopoverKind::AiLimits => (348.0, 418.0),
        PopoverKind::HomePanel => (362.0, 488.0),
        PopoverKind::StartSearch => (444.0, 412.0),
        PopoverKind::QuickSettings => (356.0, 384.0),
    }
}

pub fn refresh_open_popover(data: PopoverData, palette: Palette) {
    POP.with(|c| {
        if let Some(st) = c.borrow_mut().as_mut() {
            if !st.dragging_vol {
                st.data = data;
                st.palette = palette;
                rebuild_hits(st);
                paint_popover(st);
            }
        }
    });
}

pub fn close_popover() {
    POP.with(|c| {
        if let Some(st) = c.borrow().as_ref() {
            unsafe {
                let _ = DestroyWindow(st.hwnd);
            }
        }
    });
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
    close_popover();
    if already_same {
        return;
    }

    let (cw, ch) = popover_dims(kind);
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
        let cls = w!("Win10BetterUIGpuGlassPopover");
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
            data,
            hits: Vec::new(),
            hovered: None,
            dragging_vol: false,
            tracking_mouse: false,
            vol_bar_rect: None,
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

fn arke_portable_path() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let root = exe.parent()?.parent()?.parent()?;
    let cand: PathBuf = root.join("reference").join("Arke-portable").join("arke.exe");
    cand.exists().then(|| cand.to_string_lossy().to_string())
}

fn rebuild_hits(st: &mut PopState) {
    st.hits.clear();
    st.vol_bar_rect = None;
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    match st.kind {
        PopoverKind::Memory | PopoverKind::Processor => {
            st.hits.push(HitBtn {
                x: w - 114.0,
                y: h - 38.0,
                w: 98.0,
                h: 26.0,
                icon: Some(IC_TASKMGR),
                label: "Task Mgr".into(),
                sub: String::new(),
                active: false,
                radius: 8.0,
                action: PopAction::LaunchApp("taskmgr.exe".into()),
            });
        }
        PopoverKind::AiLimits => {
            st.hits.push(HitBtn {
                x: w - 42.0,
                y: 14.0,
                w: 28.0,
                h: 28.0,
                icon: Some(IC_GEAR),
                label: String::new(),
                sub: String::new(),
                active: false,
                radius: 8.0,
                action: PopAction::OpenStudio,
            });
        }
        PopoverKind::HomePanel => {
            st.hits.push(HitBtn {
                x: w - 42.0,
                y: 16.0,
                w: 28.0,
                h: 28.0,
                icon: Some(IC_GEAR),
                label: String::new(),
                sub: String::new(),
                active: false,
                radius: 8.0,
                action: PopAction::OpenStudio,
            });

            // Media transport buttons inside glass media card
            let playing = st.data.media.as_ref().is_some_and(|m| m.is_playing);
            st.hits.push(HitBtn { x: 28.0, y: 120.0, w: 40.0, h: 28.0, icon: Some(IC_PREV), label: String::new(), sub: String::new(), active: false, radius: 14.0, action: PopAction::MediaPrev });
            st.hits.push(HitBtn { x: 74.0, y: 120.0, w: 46.0, h: 28.0, icon: Some(if playing { IC_PAUSE } else { IC_PLAY }), label: String::new(), sub: String::new(), active: true, radius: 14.0, action: PopAction::MediaPlayPause });
            st.hits.push(HitBtn { x: 126.0, y: 120.0, w: 40.0, h: 28.0, icon: Some(IC_NEXT), label: String::new(), sub: String::new(), active: false, radius: 14.0, action: PopAction::MediaNext });

            // Focus & Quick Timer pills
            let fm = st.data.cfg.home_panel.focus_minutes;
            st.hits.push(HitBtn { x: 18.0, y: 168.0, w: 96.0, h: 30.0, icon: Some(IC_TIMER), label: "5 min".into(), sub: String::new(), active: false, radius: 10.0, action: PopAction::StartTimer(5, "Timer".into()) });
            st.hits.push(HitBtn { x: 120.0, y: 168.0, w: 96.0, h: 30.0, icon: Some(IC_TIMER), label: "15 min".into(), sub: String::new(), active: false, radius: 10.0, action: PopAction::StartTimer(15, "Timer".into()) });
            st.hits.push(HitBtn { x: 222.0, y: 168.0, w: 122.0, h: 30.0, icon: Some(IC_SPARKLE), label: format!("Focus {fm}"), sub: String::new(), active: true, radius: 10.0, action: PopAction::StartTimer(fm, "Focus".into()) });

            // Segmented Tabs: Stash / To do / Clipboard
            let tw = (w - 36.0) / 3.0;
            for (i, lbl) in ["Stash", "To do", "Clipboard"].iter().enumerate() {
                st.hits.push(HitBtn {
                    x: 18.0 + i as f32 * tw,
                    y: 210.0,
                    w: tw - 4.0,
                    h: 28.0,
                    icon: None,
                    label: (*lbl).into(),
                    sub: String::new(),
                    active: st.home_tab == i,
                    radius: 8.0,
                    action: PopAction::SetHomeTab(i),
                });
            }

            if st.home_tab == 0 {
                for (i, sc) in st.data.screenshots.iter().take(4).enumerate() {
                    st.hits.push(HitBtn {
                        x: 18.0,
                        y: 248.0 + i as f32 * 36.0,
                        w: w - 36.0,
                        h: 30.0,
                        icon: Some(IC_CAM),
                        label: sc.name.clone(),
                        sub: "Copy path".into(),
                        active: false,
                        radius: 9.0,
                        action: PopAction::CopyText(sc.path.to_string_lossy().to_string()),
                    });
                }
            } else if st.home_tab == 2 {
                for (i, item) in st.data.clipboard_items.iter().take(4).enumerate() {
                    let preview: String = item.replace('\n', " ").chars().take(34).collect();
                    st.hits.push(HitBtn {
                        x: 18.0,
                        y: 248.0 + i as f32 * 36.0,
                        w: w - 36.0,
                        h: 30.0,
                        icon: Some(IC_CLIP),
                        label: preview,
                        sub: "Copy".into(),
                        active: false,
                        radius: 9.0,
                        action: PopAction::CopyText(item.clone()),
                    });
                }
            }
        }
        PopoverKind::StartSearch => {
            // Frosted search trigger pill -> opens live Spotlight Command Palette
            st.hits.push(HitBtn {
                x: 18.0,
                y: 18.0,
                w: w - 36.0,
                h: 38.0,
                icon: Some(IC_SEARCH),
                label: "Search apps, math, units, snap or web...  (Win+Alt+Space)".into(),
                sub: String::new(),
                active: false,
                radius: 12.0,
                action: PopAction::OpenPalette,
            });

            let file_mgr = st
                .data
                .cfg
                .file_manager_path
                .clone()
                .or_else(arke_portable_path)
                .unwrap_or_else(|| "explorer.exe".into());

            let pinned: Vec<(char, &str, &str, PopAction)> = vec![
                (IC_GLOBE, "Brave", "Browser", PopAction::LaunchApp("brave.exe".into())),
                (IC_FOLDER, "Arke", "Rust Files", PopAction::LaunchApp(file_mgr)),
                (IC_TERM, "Terminal", "PowerShell", PopAction::LaunchApp("wt.exe".into())),
                (IC_EDIT, "Notepad", "Editor", PopAction::LaunchApp("notepad.exe".into())),
                (IC_FOLDER, "Explorer", "Windows", PopAction::LaunchApp("explorer.exe".into())),
                (IC_GEAR, "Settings", "Windows", PopAction::OpenUri("ms-settings:".into())),
                (IC_SNAP_L, "Snap Left", "Win+Alt+←", PopAction::Snap(SnapZone::LeftHalf)),
                (IC_SNAP_C, "Snap Focus", "Win+Alt+C", PopAction::Snap(SnapZone::CenterFocus)),
                (IC_SNAP_R, "Snap Right", "Win+Alt+→", PopAction::Snap(SnapZone::RightHalf)),
                (IC_LINK, "Clean URL", "Smart Paste", PopAction::SmartClip(SmartPasteMode::StripUrlTrackers)),
                (IC_CODE, "Pretty JSON", "Smart Paste", PopAction::SmartClip(SmartPasteMode::PrettyJson)),
                (IC_SPARKLE, "Studio", "Customize", PopAction::OpenStudio),
            ];
            let cols = 3;
            let cw = (w - 48.0) / cols as f32;
            for (i, (ic, lbl, sub, act)) in pinned.into_iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                st.hits.push(HitBtn {
                    x: 18.0 + col as f32 * (cw + 6.0),
                    y: 92.0 + row as f32 * 64.0,
                    w: cw,
                    h: 56.0,
                    icon: Some(ic),
                    label: lbl.into(),
                    sub: sub.into(),
                    active: false,
                    radius: 12.0,
                    action: act,
                });
            }

            st.hits.push(HitBtn { x: w - 160.0, y: h - 44.0, w: 96.0, h: 30.0, icon: Some(IC_GEAR), label: "Studio".into(), sub: String::new(), active: true, radius: 9.0, action: PopAction::OpenStudio });
            st.hits.push(HitBtn { x: w - 56.0, y: h - 44.0, w: 38.0, h: 30.0, icon: Some(IC_CLOSE), label: String::new(), sub: String::new(), active: false, radius: 9.0, action: PopAction::Close });
        }
        PopoverKind::QuickSettings => {
            let cw = (w - 44.0) / 2.0;
            st.hits.push(HitBtn { x: 18.0, y: 18.0, w: cw, h: 56.0, icon: Some(IC_WIFI), label: "Network".into(), sub: "Wi-Fi / Ethernet".into(), active: true, radius: 13.0, action: PopAction::OpenUri("ms-settings:network".into()) });
            st.hits.push(HitBtn { x: 26.0 + cw, y: 18.0, w: cw, h: 56.0, icon: Some(IC_BT), label: "Bluetooth".into(), sub: "Devices".into(), active: false, radius: 13.0, action: PopAction::OpenUri("ms-settings:bluetooth".into()) });
            st.hits.push(HitBtn { x: 18.0, y: 82.0, w: cw, h: 56.0, icon: Some(if st.data.audio.muted { IC_MUTE } else { IC_VOL }), label: if st.data.audio.muted { "Muted" } else { "Sound" }.into(), sub: format!("Output {}%", st.data.audio.volume_percent), active: !st.data.audio.muted, radius: 13.0, action: PopAction::ToggleMute });
            st.hits.push(HitBtn { x: 26.0 + cw, y: 82.0, w: cw, h: 56.0, icon: Some(IC_POWER), label: "Power".into(), sub: st.data.cfg.active_profile.clone(), active: false, radius: 13.0, action: PopAction::OpenUri("ms-settings:powersleep".into()) });

            st.vol_bar_rect = Some((18.0, 152.0, w - 36.0, 32.0));

            let is_dark = !matches!(st.data.cfg.glass.mode, ThemeMode::Light);
            let tiles: Vec<(char, &str, bool, PopAction)> = vec![
                (IC_TIMER, "Focus", false, PopAction::StartTimer(25, "Focus".into())),
                (if is_dark { IC_MOON } else { IC_SUN }, if is_dark { "Dark" } else { "Light" }, is_dark, PopAction::ToggleTheme),
                (IC_CAM, "Shot", false, PopAction::TriggerScreenshot),
                (IC_SUN, "Night", false, PopAction::OpenUri("ms-settings:nightlight".into())),
                (IC_SNAP_L, "Snap L", false, PopAction::Snap(SnapZone::LeftHalf)),
                (IC_SNAP_R, "Snap R", false, PopAction::Snap(SnapZone::RightHalf)),
                (IC_LINK, "Clean", false, PopAction::SmartClip(SmartPasteMode::StripUrlTrackers)),
                (IC_SPARKLE, "Profile", true, PopAction::CycleProfile),
            ];
            let tw = (w - 54.0) / 4.0;
            for (i, (ic, lbl, act_st, act)) in tiles.into_iter().enumerate() {
                let col = i % 4;
                let row = i / 4;
                st.hits.push(HitBtn {
                    x: 18.0 + col as f32 * (tw + 6.0),
                    y: 200.0 + row as f32 * 64.0,
                    w: tw,
                    h: 56.0,
                    icon: Some(ic),
                    label: lbl.into(),
                    sub: String::new(),
                    active: act_st,
                    radius: 12.0,
                    action: act,
                });
            }

            st.hits.push(HitBtn { x: 18.0, y: h - 46.0, w: 102.0, h: 30.0, icon: Some(IC_GEAR), label: "Studio".into(), sub: String::new(), active: true, radius: 9.0, action: PopAction::OpenStudio });
            st.hits.push(HitBtn { x: 126.0, y: h - 46.0, w: 114.0, h: 30.0, icon: None, label: "Restore Bar".into(), sub: String::new(), active: false, radius: 9.0, action: PopAction::RestoreTaskbar });
            st.hits.push(HitBtn { x: 246.0, y: h - 46.0, w: 92.0, h: 30.0, icon: Some(IC_VOL), label: "Mixer".into(), sub: String::new(), active: false, radius: 9.0, action: PopAction::OpenUri("ms-settings:sound".into()) });
        }
    }
}

fn paint_popover(st: &PopState) {
    let pal = st.palette;
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    st.surface.paint(|p| {
        // Specular top glass sheen + subtle bottom rim glow for true glassmorphism depth
        p.fill_gradient(
            rect(0.0, 0.0, w, 64.0),
            18.0,
            &[(0.0, Color::WHITE.alpha(if pal.dark { 0.10 } else { 0.42 })), (1.0, Color::WHITE.alpha(0.0))],
            false,
        );
        p.stroke(rect(0.5, 0.5, w - 1.0, h - 1.0), 17.5, 1.0, Color::WHITE.alpha(if pal.dark { 0.16 } else { 0.55 }));

        match st.kind {
            PopoverKind::Memory => paint_memory(p, st, pal, w),
            PopoverKind::Processor => paint_processor(p, st, pal, w),
            PopoverKind::AiLimits => paint_ai_limits(p, st, pal, w),
            PopoverKind::HomePanel => paint_home(p, st, pal, w, h),
            PopoverKind::StartSearch => paint_start(p, st, pal, w, h),
            PopoverKind::QuickSettings => paint_quick(p, st, pal, w),
        }

        // Draw all interactive frosted buttons/tiles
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
                pal.rim.alpha(0.45)
            } else {
                pal.line
            };
            p.stroke(r, b.radius, 1.0, border);

            let fg = if b.active { pal.text } else { pal.text };
            if b.label.is_empty() {
                if let Some(ic) = b.icon {
                    p.icon(ic, r, 14.0, if b.active { pal.accent } else { fg });
                }
            } else if !b.sub.is_empty() && b.h >= 46.0 {
                // Card with icon + title + subtitle
                let tx = if let Some(ic) = b.icon {
                    p.icon(ic, rect(b.x + 8.0, b.y, 26.0, b.h), 15.0, if b.active { pal.accent } else { pal.text });
                    b.x + 38.0
                } else {
                    b.x + 12.0
                };
                p.text(
                    &b.label,
                    rect(tx, b.y + 7.0, b.x + b.w - tx - 8.0, 20.0),
                    TextStyle { size: 12.5, weight: 600, align: Align::Left, color: fg, wrap: false },
                );
                p.text(
                    &b.sub,
                    rect(tx, b.y + 27.0, b.x + b.w - tx - 8.0, 18.0),
                    TextStyle { size: 10.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false },
                );
            } else if !b.sub.is_empty() {
                // Single-line list row with left icon + label + right badge
                let tx = if let Some(ic) = b.icon {
                    p.icon(ic, rect(b.x + 8.0, b.y, 22.0, b.h), 12.5, pal.accent);
                    b.x + 32.0
                } else {
                    b.x + 10.0
                };
                p.text(
                    &b.label,
                    rect(tx, b.y, b.w - (tx - b.x) - 66.0, b.h),
                    TextStyle { size: 11.5, weight: 500, align: Align::Left, color: fg, wrap: false },
                );
                p.text(
                    &b.sub,
                    rect(b.x + b.w - 64.0, b.y, 56.0, b.h),
                    TextStyle { size: 10.5, weight: 600, align: Align::Right, color: pal.accent, wrap: false },
                );
            } else if b.h >= 48.0 && b.icon.is_some() {
                // Quick Tile (icon centered above label)
                if let Some(ic) = b.icon {
                    p.icon(ic, rect(b.x, b.y + 6.0, b.w, 24.0), 15.0, if b.active { pal.accent } else { fg });
                }
                p.text(
                    &b.label,
                    rect(b.x + 4.0, b.y + 30.0, b.w - 8.0, 20.0),
                    TextStyle { size: 10.5, weight: 600, align: Align::Center, color: if b.active { pal.text } else { pal.dim }, wrap: false },
                );
            } else if let Some(ic) = b.icon {
                // Compact pill with left icon + label
                p.icon(ic, rect(b.x + 8.0, b.y, 20.0, b.h), 12.5, if b.active { pal.accent } else { pal.dim });
                p.text(
                    &b.label,
                    rect(b.x + 30.0, b.y, b.w - 36.0, b.h),
                    TextStyle { size: 11.5, weight: 600, align: Align::Left, color: fg, wrap: false },
                );
            } else {
                p.text(
                    &b.label,
                    r,
                    TextStyle { size: 11.5, weight: 600, align: Align::Center, color: fg, wrap: false },
                );
            }
        }

        if let Some(ref msg) = st.toast {
            p.fill(rect(18.0, h - 30.0, w - 36.0, 20.0), 6.0, pal.accent.alpha(0.25));
            p.text(msg, rect(22.0, h - 30.0, w - 44.0, 20.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: pal.text, wrap: false });
        }
    });
}

fn paint_memory(p: &mut Painter, st: &PopState, pal: Palette, w: f32) {
    p.text("Memory", rect(18.0, 14.0, 120.0, 24.0), TextStyle { size: 14.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(
        &format!("{:.1} GB / {:.1} GB", st.data.stats.ram_used_gb, st.data.stats.ram_total_gb),
        rect(120.0, 14.0, w - 138.0, 24.0),
        TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.dim, wrap: false },
    );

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
        p.fill(rect(18.0, y + 1.0, bar_w, 21.0), 6.0, pal.accent.alpha(0.11));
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
        p.fill(rect(18.0, y + 1.0, bar_w, 21.0), 6.0, pal.accent.alpha(0.11));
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
            p.text(
                &format!("{}  {:.0}%", win.reset_text, win.left_pct),
                rect(110.0, wy, w - 140.0, 18.0),
                TextStyle { size: 11.5, weight: 600, align: Align::Right, color: pal.text, wrap: false },
            );
            let bx = 30.0;
            let bw = w - 60.0;
            p.fill(rect(bx, wy + 21.0, bw, 6.0), 3.0, pal.track);
            let fw = (bw * (win.left_pct / 100.0)).max(5.0);
            let bar_col = if win.left_pct <= 25.0 { pal.warn } else { pal.accent };
            p.fill_gradient(
                rect(bx, wy + 21.0, fw, 6.0),
                3.0,
                &[(0.0, bar_col.alpha(0.75)), (1.0, bar_col)],
                true,
            );
        }
        y += card_h + 10.0;
    }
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
    p.text(&format!("Disk C: {:.1} GB free • {}", st.data.disk.free_gb, st.data.cfg.active_profile), rect(18.0, 40.0, w - 36.0, 18.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    // Frosted Media Player card
    let mcard = rect(18.0, 66.0, w - 36.0, 90.0);
    p.fill(mcard, 13.0, pal.card);
    p.stroke(mcard, 13.0, 1.0, pal.line);
    let (mt, ma) = match &st.data.media {
        Some(m) => (m.title.as_str(), if m.artist.is_empty() { "Now Playing" } else { m.artist.as_str() }),
        None => ("Media Player", "Press Play to control active audio"),
    };
    p.text(mt, rect(28.0, 74.0, w - 56.0, 22.0), TextStyle { size: 13.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
    p.text(ma, rect(28.0, 95.0, w - 56.0, 18.0), TextStyle { size: 11.0, weight: 500, align: Align::Left, color: pal.dim, wrap: false });

    // To-do rows when tab == 1
    if st.home_tab == 1 {
        for (i, td) in st.data.cfg.todos.iter().take(4).enumerate() {
            let r = rect(18.0, 248.0 + i as f32 * 36.0, w - 36.0, 30.0);
            p.fill(r, 9.0, pal.card);
            p.circle(32.0, r.cy(), 3.5, pal.accent);
            p.text(td, rect(44.0, r.y, r.w - 34.0, r.h), TextStyle { size: 12.0, weight: 500, align: Align::Left, color: pal.text, wrap: false });
        }
    }

    // Mini Week Calendar card at bottom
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
    p.text("Pinned & Quick Workflow", rect(20.0, 66.0, w - 40.0, 20.0), TextStyle { size: 11.5, weight: 600, align: Align::Left, color: pal.dim, wrap: false });

    // Bottom user divider & avatar
    p.fill(rect(18.0, h - 54.0, w - 36.0, 1.0), 0.5, pal.line);
    p.circle(32.0, h - 29.0, 13.0, pal.accent.alpha(0.26));
    p.icon(IC_USER, rect(19.0, h - 42.0, 26.0, 26.0), 13.0, pal.accent);
    let user_lbl = match st.data.cfg.user_name.as_str() {
        "" | "HP" | "User" | "Admin" | "Administrator" => "Glaze Workspace",
        name => name,
    };
    p.text(user_lbl, rect(52.0, h - 42.0, 180.0, 26.0), TextStyle { size: 12.5, weight: 600, align: Align::Left, color: pal.text, wrap: false });
}

fn paint_quick(p: &mut Painter, st: &PopState, pal: Palette, _w: f32) {
    if let Some((vx, vy, vw, vh)) = st.vol_bar_rect {
        let track = rect(vx, vy, vw, vh);
        p.fill(track, vh * 0.5, pal.track);
        p.stroke(track, vh * 0.5, 1.0, pal.line);
        let fill_w = (vw * (st.data.audio.volume_percent as f32 / 100.0)).max(vh);
        p.fill_gradient(
            rect(vx, vy, fill_w, vh),
            vh * 0.5,
            &[(0.0, pal.accent.alpha(0.75)), (1.0, pal.accent)],
            true,
        );
        p.circle(vx + fill_w - vh * 0.48, vy + vh * 0.5, vh * 0.32, Color::WHITE);
        p.icon(if st.data.audio.muted { IC_MUTE } else { IC_VOL }, rect(vx + 10.0, vy, 22.0, vh), 14.0, pal.on_accent);
        p.text(
            &format!("{}%", st.data.audio.volume_percent),
            rect(vx + vw - 52.0, vy, 40.0, vh),
            TextStyle { size: 12.0, weight: 700, align: Align::Right, color: pal.text, wrap: false },
        );
    }
}

fn execute_action(st: &mut PopState, act: PopAction) {
    match act {
        PopAction::Close => unsafe { let _ = DestroyWindow(st.hwnd); },
        PopAction::OpenStudio => {
            unsafe { let _ = DestroyWindow(st.hwnd); }
            studio::open_studio_window();
        }
        PopAction::OpenPalette => {
            unsafe { let _ = DestroyWindow(st.hwnd); }
            palette_ui::open_palette_window();
        }
        PopAction::MediaPrev => audio::media_prev(),
        PopAction::MediaPlayPause => audio::media_play_pause(),
        PopAction::MediaNext => audio::media_next(),
        PopAction::StartTimer(mins, lbl) => {
            bar::trigger_timer_from_palette(mins, lbl);
            unsafe { let _ = DestroyWindow(st.hwnd); }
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
        PopAction::ToggleTheme => {
            let mut cfg = config_io::load_or_create_config();
            cfg.glass.mode = match cfg.glass.mode {
                ThemeMode::Dark | ThemeMode::AutoSystem => ThemeMode::Light,
                ThemeMode::Light => ThemeMode::Dark,
            };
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
            let og = st.data.cfg.snap.outer_gap;
            let ig = st.data.cfg.snap.inner_gap;
            unsafe { let _ = DestroyWindow(st.hwnd); }
            snap::snap_foreground_window(zone, og, ig);
        }
        PopAction::SmartClip(mode) => {
            if let Some(txt) = clipboard::get_clipboard_text() {
                let cleaned = smart_paste(&txt, mode);
                let _ = clipboard::set_clipboard_text(&cleaned);
                st.toast = Some(format!("Transformed clipboard ({mode:?})"));
            }
        }
        PopAction::OpenUri(uri) => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
            unsafe { let _ = DestroyWindow(st.hwnd); }
        }
        PopAction::LaunchApp(app) => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &app]).spawn();
            unsafe { let _ = DestroyWindow(st.hwnd); }
        }
        PopAction::TriggerScreenshot => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", "ms-screenclip:"]).spawn();
            unsafe { let _ = DestroyWindow(st.hwnd); }
        }
        PopAction::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            st.toast = Some("Windows 10 taskbar restored".into());
        }
    }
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
                let should_close = POP.with(|c| c.borrow().as_ref().is_some_and(|s| s.auto_close));
                if should_close {
                    let _ = DestroyWindow(hwnd);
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
                    if st.dragging_vol {
                        if let Some((vx, _, vw, _)) = st.vol_bar_rect {
                            let pct = (((x - vx) / vw) * 100.0).round().clamp(0.0, 100.0) as u32;
                            execute_action(st, PopAction::SetVolume(pct));
                            paint_popover(st);
                            return;
                        }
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
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    let (x, y) = st.surface.client_to_content(px, py);
                    if let Some((vx, vy, vw, vh)) = st.vol_bar_rect {
                        if x >= vx && x <= vx + vw && y >= vy && y <= vy + vh {
                            st.dragging_vol = true;
                            SetCapture(hwnd);
                            let pct = (((x - vx) / vw) * 100.0).round().clamp(0.0, 100.0) as u32;
                            execute_action(st, PopAction::SetVolume(pct));
                            paint_popover(st);
                            return;
                        }
                    }
                    let act = st.hits.iter().find(|b| x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h).map(|b| b.action.clone());
                    if let Some(a) = act {
                        execute_action(st, a);
                        paint_popover(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            POP.with(|c| {
                if let Some(st) = c.borrow_mut().as_mut() {
                    if st.dragging_vol {
                        st.dragging_vol = false;
                        let _ = ReleaseCapture();
                    }
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            POP.with(|c| *c.borrow_mut() = None);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
