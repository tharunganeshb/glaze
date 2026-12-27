//! GPU Liquid Glassmorphism Spotlight Command Palette (Glaze v5.0).
//!
//! - Zero Snap commands (removed cleanly)
//! - Zero `cmd /C start` (launches URLs & matched installed apps directly via Win32 `ShellExecuteW`)
//! - Caches `Config` in state (zero disk I/O per keystroke)
//! - Opens on the monitor under the cursor, sets `IDC_ARROW`, supports `Ctrl+V` & `Ctrl+Backspace`
//! - Uses `paint_crystal_chrome_cfg` for full Liquid Pink / Light / Dark glassmorphism harmony

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::paint_crystal_chrome_cfg;
use crate::{bar, config_io, studio};
use smooth_compose::{Align, TextStyle};
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::cell::RefCell;
use win10ui_core::config::{BackdropMode, CalendarEvent, Config};
use win10ui_core::nlp::{fold_ascii_lower, parse_natural_event};
use win10ui_core::palette::{parse_command, CommandAction};
use win10ui_platform::{clipboard, monitors, open_shell_target, taskbar, windows as win_enum};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, LoadCursorW, RegisterClassW,
    SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST,
    IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CHAR,
    WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const PAL_W: f32 = 556.0;
const PAL_H: f32 = 228.0;
const IC_SEARCH: char = '\u{E721}';
const IC_SPARKLE: char = '\u{E734}';
const IC_RETURN: char = '\u{E751}';

struct PalState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
    cfg: Config,
    auto_close: bool,
    query: String,
    feedback: Option<String>,
}

thread_local! {
    static PAL: RefCell<Option<PalState>> = const { RefCell::new(None) };
}

pub fn close_palette() {
    let hwnd = PAL.with(|c| c.borrow().as_ref().map(|st| st.hwnd));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

pub fn open_palette_window() {
    open_palette_with_options(true, String::new());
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

pub fn open_palette_with_options(auto_close: bool, initial_query: String) {
    let is_open = PAL.with(|c| c.borrow().is_some());
    if is_open {
        close_palette();
        return;
    }

    let Some((gfx, palette, cfg)) = bar::shared_gfx_and_palette() else {
        return;
    };
    let Some(mon) = monitor_under_cursor() else {
        return;
    };
    let scale = mon.rect.scale;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((PAL_W + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((PAL_H + SHADOW_PAD * 2.0) * scale).round() as i32;

    let cx = (mon.physical_rect.left + mon.physical_rect.right) / 2;
    let cy = mon.physical_rect.top + (mon.physical_rect.height() as f32 * 0.26) as i32;
    let win_x = cx - (PAL_W * scale * 0.5).round() as i32 - pad_px;
    let win_y = cy - pad_px;

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return;
        };
        let cls = w!("Win10BetterUIGlassPalette");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pal_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            cls,
            w!("Glaze Command Palette"),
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

        let live_glass = !matches!(cfg.glass.backdrop, BackdropMode::Solid);
        let shadow_s = if cfg.glass.shadow_enabled {
            cfg.glass.shadow_strength
        } else {
            0.0
        };
        let Ok(surface) = GlassSurface::attach_with_blur(
            &gfx,
            hwnd,
            PAL_W,
            PAL_H,
            22.0,
            scale,
            &palette,
            live_glass,
            shadow_s,
            cfg.glass.blur_radius,
            (0.5, 0.2),
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };

        let st = PalState {
            hwnd,
            surface,
            palette,
            cfg,
            auto_close,
            query: initial_query,
            feedback: None,
        };
        paint_palette(&st);
        PAL.with(|c| *c.borrow_mut() = Some(st));

        let flags = if auto_close {
            SWP_SHOWWINDOW
        } else {
            SWP_SHOWWINDOW | SWP_NOACTIVATE
        };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), win_x, win_y, total_w, total_h, flags);
        let _ = ShowWindow(hwnd, if auto_close { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if auto_close {
            win_enum::force_foreground_self(hwnd);
        }
    }
}

fn match_installed_app(q: &str) -> Option<(String, String)> {
    let ql = fold_ascii_lower(q.trim());
    if ql.is_empty() {
        return None;
    }
    let apps = bar::installed_apps_snapshot();
    apps.iter()
        .find(|a| fold_ascii_lower(&a.name).starts_with(&ql))
        .or_else(|| apps.iter().find(|a| fold_ascii_lower(&a.name).contains(&ql)))
        .map(|a| (a.name.clone(), a.path.clone()))
}

fn describe_preview(st: &PalState) -> (String, String) {
    let query = &st.query;
    if query.trim().is_empty() {
        return (
            "Spotlight Command Palette".into(),
            "Try: (12+8)*3  •  100 km to mi  •  timer 25 focus  •  yt lo-fi  •  studio".into(),
        );
    }
    match parse_command(query, &st.cfg.custom_commands) {
        CommandAction::MathResult { expr, formatted, .. } => (
            format!("= {formatted}"),
            format!("Press Enter to copy result of {expr}"),
        ),
        CommandAction::UnitConvert {
            from, formatted, ..
        } => (
            format!("= {formatted}"),
            format!("Press Enter to copy {from} conversion"),
        ),
        CommandAction::StartTimer { minutes, label } => (
            format!("Start {minutes} min timer: {label}"),
            "Displays live countdown in the center glass pill".into(),
        ),
        CommandAction::ScheduleEvent { raw } => {
            let now = unsafe { GetLocalTime() };
            if let Some(ev) = parse_natural_event(&raw, now.wYear as i32, now.wMonth as u32, now.wDay as u32) {
                (
                    format!("Schedule: {} ({})", ev.title, ev.time_label),
                    format!("Adds event for {:04}-{:02}-{:02} & counts down in the Pill", ev.year, ev.month, ev.day),
                )
            } else {
                (
                    format!("Schedule event: {raw}"),
                    "Try: event Dentist tomorrow 3pm  •  cal Standup 10:30".into(),
                )
            }
        }
        CommandAction::SwitchProfile(name) => {
            if let Some(p) = st
                .cfg
                .profiles
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(&name))
            {
                (
                    format!("Switch Profile → {}", p.name),
                    "Applies workspace islands, DND & accent overrides".into(),
                )
            } else {
                (
                    format!("Unknown profile '{name}'"),
                    "Available: Work, Dev, Focus, Gaming".into(),
                )
            }
        }
        CommandAction::OpenStudio => (
            "Open Glaze Studio".into(),
            "Live Glassmorphism customization studio".into(),
        ),
        CommandAction::RestoreTaskbar => (
            "Restore Windows 10 Taskbar".into(),
            "Unconditionally shows Shell_TrayWnd and work areas".into(),
        ),
        CommandAction::WebSearch { engine, url } => (format!("Search {engine}"), url),
        CommandAction::CustomCommand { trigger, target } => (format!("Run '{trigger}'"), target),
        CommandAction::SearchApps(q) => {
            if let Some((name, path)) = match_installed_app(&q) {
                (format!("Open {name}"), path)
            } else {
                (
                    format!("Launch '{q}'"),
                    "Press Enter to open command or URL".into(),
                )
            }
        }
    }
}

fn paint_palette(st: &PalState) {
    let pal = st.palette;
    let w = PAL_W;
    let h = PAL_H;
    let (preview_title, preview_sub) = describe_preview(st);

    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, w, h, 22.0, pal, &st.cfg);

        // Search input well (clean translucent glass, zero heavy box clutter)
        let well = rect(20.0, 20.0, w - 40.0, 48.0);
        p.fill(well, 14.0, pal.well);
        p.stroke(well, 14.0, 1.1, pal.accent.alpha(0.68));
        p.icon(IC_SEARCH, rect(30.0, 20.0, 26.0, 48.0), 16.0, pal.accent);

        if st.query.is_empty() {
            p.text(
                "Type a command, math, unit conversion, or app name...",
                rect(62.0, 20.0, w - 96.0, 48.0),
                TextStyle {
                    size: 14.0,
                    weight: 500,
                    align: Align::Left,
                    color: pal.faint,
                    wrap: false,
                },
            );
        } else {
            // Keep trailing characters visible when typing long queries
            let shown = if st.query.chars().count() > 46 {
                let tail: String = st
                    .query
                    .chars()
                    .rev()
                    .take(44)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                format!("…{tail}|")
            } else {
                format!("{}|", st.query)
            };
            p.text(
                &shown,
                rect(62.0, 20.0, w - 96.0, 48.0),
                TextStyle {
                    size: 15.0,
                    weight: 600,
                    align: Align::Left,
                    color: pal.text,
                    wrap: false,
                },
            );
        }

        // Live preview hero card (borderless luminous accent glass)
        let card = rect(20.0, 82.0, w - 40.0, 74.0);
        p.fill(card, 15.0, pal.accent.alpha(if pal.dark { 0.18 } else { 0.12 }));
        p.stroke(card, 15.0, 1.0, pal.accent.alpha(0.45));
        p.icon(IC_SPARKLE, rect(30.0, 82.0, 32.0, 74.0), 18.0, pal.accent);
        p.text(
            &preview_title,
            rect(68.0, 94.0, w - 130.0, 26.0),
            TextStyle {
                size: 15.0,
                weight: 700,
                align: Align::Left,
                color: pal.text,
                wrap: false,
            },
        );
        p.text(
            &preview_sub,
            rect(68.0, 120.0, w - 130.0, 24.0),
            TextStyle {
                size: 11.5,
                weight: 500,
                align: Align::Left,
                color: pal.dim,
                wrap: false,
            },
        );
        p.icon(IC_RETURN, rect(w - 58.0, 82.0, 28.0, 74.0), 14.0, pal.accent);

        // Quick hint chips row
        let chips = ["(12+8)*3", "100 km to mi", "timer 25", "yt lo-fi", "studio"];
        let cw = (w - 40.0 - 24.0) / 5.0;
        for (i, ch) in chips.iter().enumerate() {
            let r = rect(20.0 + i as f32 * (cw + 6.0), h - 54.0, cw, 28.0);
            p.fill(r, 9.0, pal.card);
            p.text(
                ch,
                r,
                TextStyle {
                    size: 10.5,
                    weight: 600,
                    align: Align::Center,
                    color: pal.dim,
                    wrap: false,
                },
            );
        }

        if let Some(ref fb) = st.feedback {
            p.text(
                fb,
                rect(20.0, h - 22.0, w - 40.0, 18.0),
                TextStyle {
                    size: 10.5,
                    weight: 600,
                    align: Align::Center,
                    color: pal.accent,
                    wrap: false,
                },
            );
        }
    });
}

enum PalPost {
    Stay,
    CloseOnly,
    CloseAndStudio,
}

fn run_query(st: &mut PalState) -> PalPost {
    let action = parse_command(&st.query, &st.cfg.custom_commands);
    match action {
        CommandAction::MathResult { formatted, .. }
        | CommandAction::UnitConvert { formatted, .. } => {
            let _ = clipboard::set_clipboard_text(&formatted);
            st.feedback = Some(format!("Copied '{formatted}' to clipboard"));
        }
        CommandAction::StartTimer { minutes, label } => {
            bar::trigger_timer_from_palette(minutes, label);
            return PalPost::CloseOnly;
        }
        CommandAction::SwitchProfile(name) => {
            let valid_name = st
                .cfg
                .profiles
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(&name))
                .map(|p| p.name.clone());
            if let Some(exact) = valid_name {
                st.cfg = config_io::update_config_preserving_external(|c| {
                    c.active_profile = exact;
                });
                return PalPost::CloseOnly;
            } else {
                st.feedback = Some(format!("Profile '{name}' not found"));
            }
        }
        CommandAction::OpenStudio => {
            return PalPost::CloseAndStudio;
        }
        CommandAction::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            st.feedback = Some("Windows 10 taskbar restored".into());
        }
        CommandAction::ScheduleEvent { raw } => {
            let now = unsafe { GetLocalTime() };
            if let Some(ev) = parse_natural_event(&raw, now.wYear as i32, now.wMonth as u32, now.wDay as u32) {
                st.cfg = config_io::update_config_preserving_external(|c| {
                    let next_id = c
                        .calendar_events
                        .iter()
                        .map(|e| e.id)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    c.calendar_events.push(CalendarEvent {
                        id: next_id,
                        year: ev.year,
                        month: ev.month,
                        day: ev.day,
                        time: ev.time_label.clone(),
                        title: ev.title.clone(),
                    });
                });
                st.feedback = Some(format!("Scheduled: {} at {}", ev.title, ev.time_label));
                return PalPost::CloseOnly;
            } else {
                st.feedback = Some("Include a time, e.g. 'event Dentist tomorrow 3pm'".into());
            }
        }
        CommandAction::WebSearch { url, .. } => {
            open_shell_target(&url);
            return PalPost::CloseOnly;
        }
        CommandAction::CustomCommand { target, .. } => {
            open_shell_target(&target);
            return PalPost::CloseOnly;
        }
        CommandAction::SearchApps(q) if !q.is_empty() => {
            if let Some((_, path)) = match_installed_app(&q) {
                open_shell_target(&path);
            } else {
                open_shell_target(&q);
            }
            return PalPost::CloseOnly;
        }
        _ => {}
    }
    PalPost::Stay
}

unsafe extern "system" fn pal_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pal_proc_inner(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wparam, lparam))
}

unsafe fn pal_proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let inside = PAL.with(|c| {
                c.try_borrow().ok().and_then(|g| {
                    g.as_ref().map(|st| {
                        let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                        st.surface.hit_content(x, y)
                    })
                }).unwrap_or(false)
            });
            LRESULT(if inside {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            })
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                let close = PAL.with(|c| {
                    c.try_borrow()
                        .ok()
                        .and_then(|g| g.as_ref().map(|s| s.auto_close))
                        .unwrap_or(false)
                });
                if close {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            if vk == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if ctrl && vk == b'V' as u16 {
                if let Some(clip) = clipboard::get_clipboard_text() {
                    let line = clip.lines().next().unwrap_or("").trim();
                    if !line.is_empty() {
                        PAL.with(|c| {
                            if let Some(st) = c.borrow_mut().as_mut() {
                                for ch in line.chars() {
                                    if st.query.chars().count() < 120 {
                                        st.query.push(ch);
                                    }
                                }
                                st.feedback = None;
                                paint_palette(st);
                            }
                        });
                    }
                }
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 {
                let mut post = PalPost::Stay;
                PAL.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        post = run_query(st);
                        if matches!(post, PalPost::Stay) {
                            paint_palette(st);
                        }
                    }
                });
                match post {
                    PalPost::Stay => {}
                    PalPost::CloseOnly => {
                        let _ = DestroyWindow(hwnd);
                    }
                    PalPost::CloseAndStudio => {
                        let _ = DestroyWindow(hwnd);
                        studio::open_studio_window();
                    }
                }
                return LRESULT(0);
            }
            if vk == VK_BACK.0 {
                PAL.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if ctrl {
                            while st.query.ends_with(' ') {
                                st.query.pop();
                            }
                            while st.query.chars().last().is_some_and(|ch| ch != ' ') {
                                st.query.pop();
                            }
                        } else {
                            st.query.pop();
                        }
                        st.feedback = None;
                        paint_palette(st);
                    }
                });
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wparam.0 as u32) {
                if !c.is_control() {
                    PAL.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            if st.query.chars().count() < 120 {
                                st.query.push(c);
                                st.feedback = None;
                                paint_palette(st);
                            }
                        }
                    });
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut post = PalPost::Stay;
            PAL.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let (x, y) = st.surface.client_to_content(px, py);
                    let chips = ["(12+8)*3", "100 km to mi", "timer 25", "yt lo-fi", "studio"];
                    let cw = (PAL_W - 40.0 - 24.0) / 5.0;
                    if y >= PAL_H - 54.0 && y <= PAL_H - 26.0 {
                        for (i, ch) in chips.iter().enumerate() {
                            let cx0 = 20.0 + i as f32 * (cw + 6.0);
                            if x >= cx0 && x <= cx0 + cw {
                                st.query = (*ch).into();
                                st.feedback = None;
                                paint_palette(st);
                                return;
                            }
                        }
                    }
                    if y >= 82.0 && y <= 156.0 {
                        post = run_query(st);
                        if matches!(post, PalPost::Stay) {
                            paint_palette(st);
                        }
                    }
                }
            });
            match post {
                PalPost::Stay => {}
                PalPost::CloseOnly => {
                    let _ = DestroyWindow(hwnd);
                }
                PalPost::CloseAndStudio => {
                    let _ = DestroyWindow(hwnd);
                    studio::open_studio_window();
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PAL.with(|c| *c.borrow_mut() = None);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
