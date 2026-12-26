//! GPU Frosted-Glass Spotlight Command Palette (`GlassSurface` + live keyboard input).
//!
//! Zero Win32 gray dialogs or white edit boxes — type directly into frosted glass
//! for live math (`(12+8)*3`), unit conversions (`100 km to mi`), timers (`timer 25 focus`),
//! window snapping (`snap left`), profile switches (`profile dev`), web shortcuts (`yt`/`gh`/`g`),
//! or instant app launches.

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::paint_crystal_chrome;
use crate::{bar, config_io, studio};
use smooth_compose::{Align, TextStyle};
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::cell::RefCell;
use win10ui_core::config::BackdropMode;
use win10ui_core::palette::{parse_command, CommandAction};
use win10ui_platform::{clipboard, monitors, snap, taskbar};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetForegroundWindow,
    SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CHAR, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_NCHITTEST, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const PAL_W: f32 = 540.0;
const PAL_H: f32 = 224.0;
const IC_SEARCH: char = '\u{E721}';
const IC_SPARKLE: char = '\u{E734}';
const IC_RETURN: char = '\u{E751}';

struct PalState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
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

pub fn open_palette_with_options(auto_close: bool, initial_query: String) {
    let is_open = PAL.with(|c| c.borrow().is_some());
    if is_open {
        close_palette();
        return;
    }

    let Some((gfx, palette, cfg)) = bar::shared_gfx_and_palette() else {
        return;
    };
    let Some(mon) = monitors::primary_monitor() else {
        return;
    };
    let scale = mon.rect.scale;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((PAL_W + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((PAL_H + SHADOW_PAD * 2.0) * scale).round() as i32;

    let cx = (mon.physical_rect.left + mon.physical_rect.right) / 2;
    let cy = mon.physical_rect.top + (mon.physical_rect.height() as f32 * 0.28) as i32;
    let win_x = cx - (PAL_W * scale * 0.5).round() as i32 - pad_px;
    let win_y = cy - pad_px;

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let cls = w!("Win10BetterUIGlassPalette");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pal_proc),
            hInstance: hinst.into(),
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
        let Ok(surface) = GlassSurface::attach(
            &gfx,
            hwnd,
            PAL_W,
            PAL_H,
            18.0,
            scale,
            &palette,
            live_glass,
            cfg.glass.shadow_strength,
            (0.5, 0.2),
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };

        let st = PalState {
            hwnd,
            surface,
            palette,
            auto_close,
            query: initial_query,
            feedback: None,
        };
        paint_palette(&st);
        PAL.with(|c| *c.borrow_mut() = Some(st));

        let flags = if auto_close { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), win_x, win_y, total_w, total_h, flags);
        let _ = ShowWindow(hwnd, if auto_close { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if auto_close {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

fn describe_preview(query: &str) -> (String, String) {
    let cfg = config_io::load_or_create_config();
    if query.trim().is_empty() {
        return (
            "Spotlight Command Palette".into(),
            "Try: (12+8)*3  •  100 km to mi  •  timer 25 focus  •  snap left  •  studio".into(),
        );
    }
    match parse_command(query, &cfg.custom_commands) {
        CommandAction::MathResult { expr, formatted, .. } => {
            (format!("= {formatted}"), format!("Press Enter to copy result of {expr}"))
        }
        CommandAction::UnitConvert { from, formatted, .. } => {
            (format!("= {formatted}"), format!("Press Enter to copy {from} conversion"))
        }
        CommandAction::StartTimer { minutes, label } => {
            (format!("Start {minutes} min timer: {label}"), "Displays live countdown in the center glass pill".into())
        }
        CommandAction::SnapWindow(zone) => {
            (format!("Snap Window -> {zone:?}"), "Snaps active window with DWM border compensation".into())
        }
        CommandAction::SwitchProfile(name) => {
            (format!("Switch Profile -> {name}"), "Applies pinned apps, accent & island overrides".into())
        }
        CommandAction::OpenStudio => ("Open Glaze Studio".into(), "Live visual customization panel".into()),
        CommandAction::RestoreTaskbar => ("Restore Windows 10 Taskbar".into(), "Unconditionally shows Shell_TrayWnd".into()),
        CommandAction::WebSearch { engine, url } => (format!("Search {engine}"), url),
        CommandAction::CustomCommand { trigger, target } => (format!("Run '{trigger}'"), target),
        CommandAction::SearchApps(q) => (format!("Launch '{q}'"), "Press Enter to open app or command".into()),
    }
}

fn paint_palette(st: &PalState) {
    let pal = st.palette;
    let w = PAL_W;
    let h = PAL_H;
    let (preview_title, preview_sub) = describe_preview(&st.query);

    st.surface.paint(|p| {
        paint_crystal_chrome(p, w, h, 18.0, pal, 0.65);

        // Search input well
        let well = rect(18.0, 18.0, w - 36.0, 48.0);
        p.fill(well, 13.0, pal.well);
        p.stroke(well, 13.0, 1.2, pal.accent.alpha(0.65));
        p.icon(IC_SEARCH, rect(28.0, 18.0, 26.0, 48.0), 16.0, pal.accent);

        if st.query.is_empty() {
            p.text(
                "Type a command, math, unit conversion, or app name...",
                rect(60.0, 18.0, w - 92.0, 48.0),
                TextStyle { size: 14.0, weight: 500, align: Align::Left, color: pal.faint, wrap: false },
            );
        } else {
            p.text(
                &format!("{}|", st.query),
                rect(60.0, 18.0, w - 92.0, 48.0),
                TextStyle { size: 15.0, weight: 600, align: Align::Left, color: pal.text, wrap: false },
            );
        }

        // Live preview card
        let card = rect(18.0, 80.0, w - 36.0, 74.0);
        p.fill(card, 13.0, pal.accent.alpha(0.16));
        p.stroke(card, 13.0, 1.0, pal.accent.alpha(0.50));
        p.icon(IC_SPARKLE, rect(28.0, 80.0, 32.0, 74.0), 18.0, pal.accent);
        p.text(&preview_title, rect(66.0, 92.0, w - 126.0, 26.0), TextStyle { size: 15.0, weight: 700, align: Align::Left, color: pal.text, wrap: false });
        p.text(&preview_sub, rect(66.0, 118.0, w - 126.0, 24.0), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: pal.dim, wrap: false });
        p.icon(IC_RETURN, rect(w - 56.0, 80.0, 28.0, 74.0), 14.0, pal.accent);

        // Quick hint chips row
        let chips = ["(12+8)*3", "100 km to mi", "wiki rust", "yt lo-fi", "snap left"];
        let cw = (w - 36.0 - 24.0) / 5.0;
        for (i, ch) in chips.iter().enumerate() {
            let r = rect(18.0 + i as f32 * (cw + 6.0), h - 54.0, cw, 28.0);
            p.fill(r, 8.0, pal.card);
            p.stroke(r, 8.0, 1.0, pal.line);
            p.text(ch, r, TextStyle { size: 10.5, weight: 600, align: Align::Center, color: pal.dim, wrap: false });
        }

        if let Some(ref fb) = st.feedback {
            p.text(fb, rect(18.0, h - 22.0, w - 36.0, 18.0), TextStyle { size: 10.5, weight: 600, align: Align::Center, color: pal.accent, wrap: false });
        }
    });
}

enum PalPost {
    Stay,
    CloseOnly,
    CloseAndStudio,
    CloseAndSnap(win10ui_core::snap::SnapZone, i32, i32),
}

fn run_query(st: &mut PalState) -> PalPost {
    let mut cfg = config_io::load_or_create_config();
    let action = parse_command(&st.query, &cfg.custom_commands);
    match action {
        CommandAction::MathResult { formatted, .. } | CommandAction::UnitConvert { formatted, .. } => {
            let _ = clipboard::set_clipboard_text(&formatted);
            st.feedback = Some(format!("Copied '{formatted}' to clipboard"));
        }
        CommandAction::StartTimer { minutes, label } => {
            bar::trigger_timer_from_palette(minutes, label);
            return PalPost::CloseOnly;
        }
        CommandAction::SnapWindow(zone) => {
            return PalPost::CloseAndSnap(zone, cfg.snap.outer_gap, cfg.snap.inner_gap);
        }
        CommandAction::SwitchProfile(name) => {
            cfg.active_profile = name;
            let _ = config_io::save_config(&cfg);
            return PalPost::CloseOnly;
        }
        CommandAction::OpenStudio => {
            return PalPost::CloseAndStudio;
        }
        CommandAction::RestoreTaskbar => {
            taskbar::restore_taskbar(None);
            st.feedback = Some("Windows 10 taskbar restored".into());
        }
        CommandAction::WebSearch { url, .. } => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
            return PalPost::CloseOnly;
        }
        CommandAction::CustomCommand { target, .. } => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &target]).spawn();
            return PalPost::CloseOnly;
        }
        CommandAction::SearchApps(q) if !q.is_empty() => {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &q]).spawn();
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
    match msg {
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let inside = PAL.with(|c| {
                c.borrow().as_ref().is_some_and(|st| {
                    let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                    st.surface.hit_content(x, y)
                })
            });
            LRESULT(if inside { HTCLIENT as isize } else { HTTRANSPARENT as isize })
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                let close = PAL.with(|c| c.borrow().as_ref().is_some_and(|s| s.auto_close));
                if close {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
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
                    PalPost::CloseOnly => { let _ = DestroyWindow(hwnd); }
                    PalPost::CloseAndStudio => {
                        let _ = DestroyWindow(hwnd);
                        studio::open_studio_window();
                    }
                    PalPost::CloseAndSnap(zone, og, ig) => {
                        let _ = DestroyWindow(hwnd);
                        snap::snap_foreground_window(zone, og, ig);
                    }
                }
                return LRESULT(0);
            }
            if vk == VK_BACK.0 {
                PAL.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        st.query.pop();
                        st.feedback = None;
                        paint_palette(st);
                    }
                });
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32);
            if let Some(c) = ch {
                if !c.is_control() {
                    PAL.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            if st.query.len() < 80 {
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
                    let chips = ["(12+8)*3", "100 km to mi", "wiki rust", "yt lo-fi", "snap left"];
                    let cw = (PAL_W - 36.0 - 24.0) / 5.0;
                    if y >= PAL_H - 54.0 && y <= PAL_H - 26.0 {
                        for (i, ch) in chips.iter().enumerate() {
                            let cx0 = 18.0 + i as f32 * (cw + 6.0);
                            if x >= cx0 && x <= cx0 + cw {
                                st.query = (*ch).into();
                                st.feedback = None;
                                paint_palette(st);
                                return;
                            }
                        }
                    }
                    if y >= 80.0 && y <= 154.0 {
                        post = run_query(st);
                        if matches!(post, PalPost::Stay) {
                            paint_palette(st);
                        }
                    }
                }
            });
            match post {
                PalPost::Stay => {}
                PalPost::CloseOnly => { let _ = DestroyWindow(hwnd); }
                PalPost::CloseAndStudio => {
                    let _ = DestroyWindow(hwnd);
                    studio::open_studio_window();
                }
                PalPost::CloseAndSnap(zone, og, ig) => {
                    let _ = DestroyWindow(hwnd);
                    snap::snap_foreground_window(zone, og, ig);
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
