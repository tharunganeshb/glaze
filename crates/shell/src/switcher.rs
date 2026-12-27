//! Glaze v5.0 Liquid Glassmorphism Alt+Tab Window Switcher (`switcher.rs`).
//!
//! All v4.0 bugs fixed:
//! - Handles BOTH `WM_KEYDOWN`/`WM_SYSKEYDOWN` and `WM_CHAR`/`WM_SYSCHAR` (zero error beeps while holding Alt!)
//! - Enters sticky filter mode when typing so releasing Alt never cancels an active filter search
//! - Calls `win_enum::activate_window()` on commit (NEVER `focus_or_toggle` which minimized the active window!)
//! - Uses `win_enum::force_foreground_self()` so hook-triggered Alt+Tab ALWAYS takes keyboard focus
//! - Reorders active foreground window to index 0 (fixes wrong MRU whenever a topmost window exists)
//! - Stores ALL open windows before filtering (no hidden windows 13–16) & computes `initial_sel` post-grid
//! - Hit-tests close `×` ONLY when `×` is visibly drawn (clicking `1–9` badge never closes the app!)
//! - Supports `Shift+Tab` reverse, proper `VK_UP` guard, Numpad `1–9`, `'0'` search, cursor monitor,
//!   persistent icon cache, `Drop` thumbnail cleanup, and Liquid Pink / Vision Glass decluttered UI.

use crate::bar;
use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::theme_palettes::paint_crystal_chrome_cfg;
use smooth_compose::{Align, Bitmap, TextStyle};
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::cell::RefCell;
use std::rc::Rc;
use win10ui_core::config::{BackdropMode, Config};
use win10ui_platform::{icons, monitors, win_key, windows as win_enum};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY,
    DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_DELETE, VK_DOWN,
    VK_ESCAPE, VK_LEFT, VK_NUMPAD1, VK_NUMPAD9, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, LoadCursorW, RegisterClassW,
    SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST,
    IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOW, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CHAR,
    WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCHITTEST, WM_SYSCHAR, WM_SYSKEYDOWN,
    WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const IC_SEARCH: char = '\u{E721}';
const IC_CLOSE: char = '\u{E8BB}';
const IC_APP: char = '\u{E737}';

struct SwitcherItem {
    win: win_enum::AppWindow,
    icon: Option<Rc<Bitmap>>,
    tile_rect: smooth_shapes::Rect,
    thumb_rect: smooth_shapes::Rect,
    close_rect: smooth_shapes::Rect,
}

struct SwitcherState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
    cfg: Config,
    scale: f32,
    auto_close: bool,
    sticky_filter: bool,
    all_windows: Vec<(win_enum::AppWindow, Option<Rc<Bitmap>>)>,
    items: Vec<SwitcherItem>,
    thumbs: Vec<isize>,
    selected: usize,
    hovered_tile: Option<usize>,
    hovered_close: Option<usize>,
    filter: String,
    cols: usize,
    initial_cursor: (i32, i32),
    mouse_unlocked: bool,
    tracking_mouse: bool,
}

impl Drop for SwitcherState {
    fn drop(&mut self) {
        for h in self.thumbs.drain(..) {
            unsafe {
                let _ = DwmUnregisterThumbnail(h);
            }
        }
    }
}

thread_local! {
    static SWITCHER: RefCell<Option<SwitcherState>> = const { RefCell::new(None) };
    static SHARED_ICONS: RefCell<icons::IconCache> = RefCell::new(icons::IconCache::default());
}

pub fn is_open() -> bool {
    SWITCHER.with(|c| c.borrow().is_some())
}

pub fn close_switcher() {
    let hwnd = SWITCHER.with(|c| c.borrow().as_ref().map(|s| s.hwnd));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
    win_key::clear_alt_tab_active();
}

/// Opens the Glassmorphism Alt+Tab switcher or steps forward/backward if already open.
pub fn handle_alt_tab(reverse: bool, activate: bool) {
    if is_open() {
        SWITCHER.with(|c| {
            if let Some(st) = c.borrow_mut().as_mut() {
                if !st.items.is_empty() {
                    st.hovered_tile = None;
                    st.hovered_close = None;
                    if reverse {
                        st.selected = if st.selected == 0 {
                            st.items.len() - 1
                        } else {
                            st.selected - 1
                        };
                    } else {
                        st.selected = (st.selected + 1) % st.items.len();
                    }
                    paint_switcher(st);
                }
            }
        });
        return;
    }
    open_switcher(reverse, activate);
}

/// Commits the selected window (on Alt release or Enter) or cancels cleanly.
pub fn commit_or_cancel(cancel: bool) {
    // If user typed a filter query, releasing Alt should NOT prematurely dismiss the search!
    if !cancel {
        let sticky = SWITCHER.with(|c| c.borrow().as_ref().is_some_and(|s| s.sticky_filter));
        if sticky {
            return;
        }
    }
    commit_force(cancel);
}

fn commit_force(cancel: bool) {
    let target_hwnd = if cancel {
        None
    } else {
        SWITCHER.with(|c| {
            c.borrow()
                .as_ref()
                .and_then(|st| st.items.get(st.selected).map(|it| it.win.hwnd))
        })
    };
    close_switcher();
    if let Some(h) = target_hwnd {
        win_enum::activate_window(h);
    }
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

pub fn open_switcher(reverse: bool, activate: bool) {
    // Always close any prior instance first so HWNDs/HTHUMBNAILs never leak
    if is_open() {
        close_switcher();
    }

    let Some((gfx, palette, cfg)) = bar::shared_gfx_and_palette() else {
        return;
    };
    let Some(mon) = monitor_under_cursor() else {
        return;
    };

    let mut raw_wins = win_enum::list_windows();
    // Ensure the true foreground window sits at index 0 even when WS_EX_TOPMOST apps exist
    if let Some(fg_idx) = raw_wins.iter().position(|w| w.is_foreground) {
        if fg_idx > 0 {
            let fg_win = raw_wins.remove(fg_idx);
            raw_wins.insert(0, fg_win);
        }
    }

    let all_windows: Vec<(win_enum::AppWindow, Option<Rc<Bitmap>>)> = SHARED_ICONS.with(|cell| {
        let mut cache = cell.borrow_mut();
        raw_wins
            .into_iter()
            .map(|w| {
                let bmp = cache.get_for_window(w.hwnd, &w.process_name);
                (w, bmp)
            })
            .collect()
    });

    let visible_count = all_windows.len().clamp(1, 12);
    let cols = match visible_count {
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 2,
        5..=6 => 3,
        _ => 4,
    };
    let rows = ((visible_count + cols - 1) / cols).clamp(1, 3);
    let tile_w = 248.0f32;
    let tile_h = 178.0f32;
    let gap = 14.0f32;
    let pad = 22.0f32;
    let head_h = 46.0f32;
    let foot_h = 26.0f32;
    let content_w = (pad * 2.0 + cols as f32 * tile_w + (cols - 1) as f32 * gap)
        .min(mon.rect.width * 0.86)
        .max(380.0);
    let content_h = (pad * 2.0 + head_h + rows as f32 * tile_h + (rows - 1) as f32 * gap + foot_h)
        .min(mon.rect.height * 0.78)
        .max(220.0);

    let scale = mon.rect.scale;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let total_w = ((content_w + SHADOW_PAD * 2.0) * scale).round() as i32;
    let total_h = ((content_h + SHADOW_PAD * 2.0) * scale).round() as i32;
    let win_x =
        mon.physical_rect.left + (mon.physical_rect.width() - (content_w * scale) as i32) / 2
            - pad_px;
    let win_y =
        mon.physical_rect.top + (mon.physical_rect.height() - (content_h * scale) as i32) / 2
            - pad_px;

    let mut cur_pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cur_pt);
    }

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return;
        };
        let cls = w!("Win10BetterUISwitcher");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(switcher_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            cls,
            w!("Glaze Window Switcher"),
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
            content_w,
            content_h,
            24.0,
            scale,
            &palette,
            live_glass,
            shadow_s,
            cfg.glass.blur_radius,
            (0.5, 0.5),
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };

        let mut st = SwitcherState {
            hwnd,
            surface,
            palette,
            cfg,
            scale,
            auto_close: activate,
            sticky_filter: false,
            all_windows,
            items: Vec::new(),
            thumbs: Vec::new(),
            selected: 0,
            hovered_tile: None,
            hovered_close: None,
            filter: String::new(),
            cols,
            initial_cursor: (cur_pt.x, cur_pt.y),
            mouse_unlocked: false,
            tracking_mouse: false,
        };
        rebuild_items_and_thumbs(&mut st);
        // Set initial selection against actual visible items (after grid cap!)
        st.selected = if st.items.len() > 1 {
            if reverse {
                st.items.len() - 1
            } else {
                1
            }
        } else {
            0
        };
        paint_switcher(&st);
        SWITCHER.with(|c| *c.borrow_mut() = Some(st));

        let flags = if activate {
            SWP_SHOWWINDOW
        } else {
            SWP_SHOWWINDOW | SWP_NOACTIVATE
        };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), win_x, win_y, total_w, total_h, flags);
        let _ = ShowWindow(hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if activate {
            win_enum::force_foreground_self(hwnd);
        }
    }
}

fn clear_thumbs(st: &mut SwitcherState) {
    for h in st.thumbs.drain(..) {
        unsafe {
            let _ = DwmUnregisterThumbnail(h);
        }
    }
}

fn rebuild_items_and_thumbs(st: &mut SwitcherState) {
    clear_thumbs(st);
    st.items.clear();
    st.hovered_tile = None;
    st.hovered_close = None;

    let q = win10ui_core::fold_ascii_lower(st.filter.trim());
    let matched: Vec<&(win_enum::AppWindow, Option<Rc<Bitmap>>)> = st
        .all_windows
        .iter()
        .filter(|(w, _)| {
            q.is_empty()
                || win10ui_core::fold_ascii_lower(&w.title).contains(&q)
                || win10ui_core::fold_ascii_lower(&w.process_name).contains(&q)
        })
        .take(st.cols * 3)
        .collect();

    if matched.is_empty() {
        st.selected = 0;
        return;
    }
    if st.selected >= matched.len() {
        st.selected = matched.len() - 1;
    }

    let w = st.surface.content_w;
    let h = st.surface.content_h;
    let pad = 22.0;
    let gap = 14.0;
    let top_y = pad + 46.0;
    let avail_w = w - pad * 2.0;
    let avail_h = (h - top_y - pad - 26.0).max(80.0);
    let cols = st.cols.max(1);
    let rows = ((matched.len() + cols - 1) / cols).max(1);
    let tile_w = (avail_w - (cols - 1) as f32 * gap) / cols as f32;
    let tile_h = ((avail_h - (rows - 1) as f32 * gap) / rows as f32).min(184.0);

    let total_matched = matched.len();
    for (idx, (win, icon)) in matched.into_iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        // Center incomplete last row cleanly (Smooth parity!)
        let row_items = (total_matched - row * cols).min(cols);
        let row_w = row_items as f32 * tile_w + (row_items.saturating_sub(1)) as f32 * gap;
        let row_x0 = pad + ((avail_w - row_w) * 0.5).max(0.0);
        let tx = row_x0 + col as f32 * (tile_w + gap);
        let ty = top_y + row as f32 * (tile_h + gap);
        let tile_rect = rect(tx, ty, tile_w, tile_h);
        let thumb_h = (tile_h - 42.0).max(0.0);
        let thumb_rect = rect(tx + 9.0, ty + 33.0, (tile_w - 18.0).max(0.0), thumb_h);
        let close_rect = rect(tx + tile_w - 28.0, ty + 6.0, 22.0, 22.0);

        if !win.is_minimized && thumb_rect.w >= 24.0 && thumb_rect.h >= 24.0 {
            unsafe {
                let src = HWND(win.hwnd as *mut _);
                if let Ok(th) = DwmRegisterThumbnail(st.hwnd, src) {
                    let mut valid = false;
                    let mut dst_x = ((SHADOW_PAD + thumb_rect.x) * st.scale).round() as i32;
                    let mut dst_y = ((SHADOW_PAD + thumb_rect.y) * st.scale).round() as i32;
                    let mut dst_w = (thumb_rect.w * st.scale).round() as i32;
                    let mut dst_h = (thumb_rect.h * st.scale).round() as i32;
                    if let Ok(sz) = DwmQueryThumbnailSourceSize(th) {
                        if sz.cx > 0 && sz.cy > 0 && dst_w > 0 && dst_h > 0 {
                            let sx = dst_w as f32 / sz.cx as f32;
                            let sy = dst_h as f32 / sz.cy as f32;
                            let k = sx.min(sy).min(1.0);
                            let rw = ((sz.cx as f32 * k).round() as i32).max(1);
                            let rh = ((sz.cy as f32 * k).round() as i32).max(1);
                            dst_x += (dst_w - rw) / 2;
                            dst_y += (dst_h - rh) / 2;
                            dst_w = rw;
                            dst_h = rh;
                            valid = true;
                        }
                    }
                    if valid {
                        let props = DWM_THUMBNAIL_PROPERTIES {
                            dwFlags: DWM_TNP_RECTDESTINATION
                                | DWM_TNP_VISIBLE
                                | DWM_TNP_OPACITY
                                | DWM_TNP_SOURCECLIENTAREAONLY,
                            rcDestination: RECT {
                                left: dst_x,
                                top: dst_y,
                                right: dst_x + dst_w,
                                bottom: dst_y + dst_h,
                            },
                            opacity: 255,
                            fVisible: true.into(),
                            fSourceClientAreaOnly: false.into(),
                            ..Default::default()
                        };
                        if DwmUpdateThumbnailProperties(th, &props).is_ok() {
                            st.thumbs.push(th);
                        } else {
                            let _ = DwmUnregisterThumbnail(th);
                        }
                    } else {
                        let _ = DwmUnregisterThumbnail(th);
                    }
                }
            }
        }

        st.items.push(SwitcherItem {
            win: win.clone(),
            icon: icon.clone(),
            tile_rect,
            thumb_rect,
            close_rect,
        });
    }
}

fn paint_switcher(st: &SwitcherState) {
    let pal = st.palette;
    let w = st.surface.content_w;
    let h = st.surface.content_h;

    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, w, h, 24.0, pal, &st.cfg);

        // Top search / title pill (clean borderless frosted glass)
        let bar_r = rect(22.0, 16.0, w - 44.0, 34.0);
        p.fill(bar_r, 12.0, pal.well);
        p.stroke(
            bar_r,
            12.0,
            1.0,
            if st.filter.is_empty() {
                pal.line
            } else {
                pal.accent.alpha(0.70)
            },
        );
        p.icon(IC_SEARCH, rect(30.0, 16.0, 22.0, 34.0), 13.5, pal.accent);
        if st.filter.is_empty() {
            p.text(
                &format!(
                    "Open Windows ({})  •  Type to filter or press 1–9",
                    st.all_windows.len()
                ),
                rect(56.0, 16.0, w - 88.0, 34.0),
                TextStyle {
                    size: 12.2,
                    weight: 600,
                    align: Align::Left,
                    color: pal.dim,
                    wrap: false,
                },
            );
        } else {
            p.text(
                &format!("{}|", st.filter),
                rect(56.0, 16.0, w - 88.0, 34.0),
                TextStyle {
                    size: 13.0,
                    weight: 600,
                    align: Align::Left,
                    color: pal.text,
                    wrap: false,
                },
            );
        }

        if st.items.is_empty() {
            p.text(
                "No matching windows",
                rect(22.0, h * 0.45, w - 44.0, 28.0),
                TextStyle {
                    size: 14.0,
                    weight: 600,
                    align: Align::Center,
                    color: pal.dim,
                    wrap: false,
                },
            );
        }

        for (i, item) in st.items.iter().enumerate() {
            let sel = i == st.selected;
            let hov = st.hovered_tile == Some(i);
            let r = item.tile_rect;

            let bg = if sel {
                pal.accent.alpha(if pal.dark { 0.24 } else { 0.16 })
            } else if hov {
                pal.raised
            } else {
                pal.card
            };
            p.fill(r, 16.0, bg);
            if sel {
                p.stroke(r, 16.0, 1.8, pal.accent.alpha(0.92));
            } else if hov {
                p.stroke(r, 16.0, 1.0, pal.line);
            }

            let icon_rc = rect(r.x + 10.0, r.y + 7.0, 18.0, 18.0);
            if let Some(ref bmp) = item.icon {
                p.image_fit(bmp, icon_rc, 1.0);
            } else {
                p.icon(IC_APP, icon_rc, 13.0, pal.accent);
            }

            let title_short: String = item.win.title.chars().take(24).collect();
            p.text(
                &title_short,
                rect(r.x + 33.0, r.y + 6.0, r.w - 84.0, 20.0),
                TextStyle {
                    size: 11.8,
                    weight: if sel { 700 } else { 500 },
                    align: Align::Left,
                    color: pal.text,
                    wrap: false,
                },
            );

            // Show 1..9 badges ONLY when not actively filtering and not hovered/selected
            if i < 9 && st.filter.is_empty() && !(hov || sel) {
                p.fill(
                    rect(r.x + r.w - 26.0, r.y + 7.0, 18.0, 18.0),
                    6.0,
                    pal.well,
                );
                p.text(
                    &(i + 1).to_string(),
                    rect(r.x + r.w - 26.0, r.y + 7.0, 18.0, 18.0),
                    TextStyle {
                        size: 10.5,
                        weight: 700,
                        align: Align::Center,
                        color: pal.dim,
                        wrap: false,
                    },
                );
            }

            // Close button × on hovered/selected tile
            if hov || sel {
                let cr = item.close_rect;
                let chov = st.hovered_close == Some(i);
                p.fill(
                    cr,
                    6.0,
                    if chov {
                        pal.bad.alpha(0.88)
                    } else {
                        pal.well
                    },
                );
                p.icon(
                    IC_CLOSE,
                    cr,
                    9.5,
                    if chov {
                        smooth_shapes::color::Color::WHITE
                    } else {
                        pal.dim
                    },
                );
            }

            // Clean frameless thumbnail bed
            if item.thumb_rect.h >= 20.0 {
                p.fill(item.thumb_rect, 10.0, pal.well);
                if item.win.is_minimized {
                    let cx = item.thumb_rect.x + (item.thumb_rect.w - 40.0) * 0.5;
                    let cy = item.thumb_rect.y + (item.thumb_rect.h - 40.0) * 0.5 - 8.0;
                    if let Some(ref bmp) = item.icon {
                        p.image_fit(bmp, rect(cx, cy, 40.0, 40.0), 0.90);
                    } else {
                        p.icon(IC_APP, rect(cx, cy, 40.0, 40.0), 28.0, pal.dim);
                    }
                    p.text(
                        "Minimized",
                        rect(item.thumb_rect.x, cy + 44.0, item.thumb_rect.w, 16.0),
                        TextStyle {
                            size: 10.5,
                            weight: 600,
                            align: Align::Center,
                            color: pal.faint,
                            wrap: false,
                        },
                    );
                }
            }
        }

        // Bottom shortcut hint legend
        p.text(
            "Tab / Arrows Navigate   •   1–9 Jump   •   Del Close   •   Type Filter   •   Enter Switch   •   Esc Cancel",
            rect(22.0, h - 26.0, w - 44.0, 18.0),
            TextStyle {
                size: 10.5,
                weight: 500,
                align: Align::Center,
                color: pal.dim,
                wrap: false,
            },
        );
    });
}

unsafe extern "system" fn switcher_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        switcher_proc_inner(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wparam, lparam))
}

unsafe fn switcher_proc_inner(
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
            let inside = SWITCHER.with(|c| {
                c.borrow().as_ref().is_some_and(|st| {
                    let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                    st.surface.hit_content(x, y)
                })
            });
            LRESULT(if inside {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            })
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                let close = SWITCHER.with(|c| c.borrow().as_ref().is_some_and(|s| s.auto_close));
                if close {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        // Handle BOTH WM_KEYDOWN and WM_SYSKEYDOWN (critical while Alt is held!)
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u16;
            let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
            if vk == VK_ESCAPE.0 {
                commit_force(true);
            } else if vk == VK_RETURN.0 {
                commit_force(false);
            } else if vk == VK_DELETE.0 {
                let target_close = SWITCHER.with(|c| {
                    c.borrow()
                        .as_ref()
                        .and_then(|st| st.items.get(st.selected).map(|it| it.win.hwnd))
                });
                if let Some(h) = target_close {
                    win_enum::close_window(h);
                    SWITCHER.with(|c| {
                        if let Some(st) = c.borrow_mut().as_mut() {
                            st.all_windows.retain(|(w, _)| w.hwnd != h);
                            rebuild_items_and_thumbs(st);
                            paint_switcher(st);
                        }
                    });
                }
            } else if vk == VK_BACK.0 {
                SWITCHER.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if !st.filter.is_empty() {
                            st.filter.pop();
                            st.sticky_filter = !st.filter.is_empty();
                            rebuild_items_and_thumbs(st);
                            paint_switcher(st);
                        }
                    }
                });
            } else if vk == VK_TAB.0 {
                handle_alt_tab(shift, true);
            } else if vk == VK_RIGHT.0 {
                handle_alt_tab(false, true);
            } else if vk == VK_LEFT.0 {
                handle_alt_tab(true, true);
            } else if vk == VK_DOWN.0 {
                SWITCHER.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if !st.items.is_empty() {
                            st.hovered_tile = None;
                            st.hovered_close = None;
                            st.selected = (st.selected + st.cols).min(st.items.len() - 1);
                            paint_switcher(st);
                        }
                    }
                });
            } else if vk == VK_UP.0 {
                SWITCHER.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        st.hovered_tile = None;
                        st.hovered_close = None;
                        if st.selected >= st.cols {
                            st.selected -= st.cols;
                            paint_switcher(st);
                        }
                    }
                });
            } else if (0x31..=0x39).contains(&vk)
                || (vk >= VK_NUMPAD1.0 && vk <= VK_NUMPAD9.0)
            {
                let idx = if (0x31..=0x39).contains(&vk) {
                    (vk - 0x31) as usize
                } else {
                    (vk - VK_NUMPAD1.0) as usize
                };
                let has = SWITCHER.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        if st.filter.is_empty() && idx < st.items.len() {
                            st.selected = idx;
                            return true;
                        }
                    }
                    false
                });
                if has {
                    commit_force(false);
                }
            }
            LRESULT(0)
        }
        // Handle BOTH WM_CHAR and WM_SYSCHAR (critical while Alt is held; LRESULT(0) stops Windows beep!)
        WM_CHAR | WM_SYSCHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                let skip_jump_digit = matches!(ch, '1'..='9')
                    && SWITCHER.with(|c| {
                        c.borrow()
                            .as_ref()
                            .is_some_and(|s| s.filter.is_empty())
                    });
                if !ch.is_control() && !skip_jump_digit {
                    SWITCHER.with(|c| {
                        if let Some(st) = c.borrow_mut().as_mut() {
                            if st.filter.chars().count() < 32 {
                                st.filter.push(ch);
                                st.sticky_filter = true;
                                rebuild_items_and_thumbs(st);
                                paint_switcher(st);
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
            let mut cur_pt = POINT::default();
            let _ = GetCursorPos(&mut cur_pt);

            SWITCHER.with(|c| {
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
                        if !st.mouse_unlocked {
                            let dx = (cur_pt.x - st.initial_cursor.0).abs();
                            let dy = (cur_pt.y - st.initial_cursor.1).abs();
                            if dx < 4 && dy < 4 {
                                return;
                            }
                            st.mouse_unlocked = true;
                        }
                        let (x, y) = st.surface.client_to_content(px, py);
                        let hov = st.items.iter().position(|it| {
                            x >= it.tile_rect.x
                                && x <= it.tile_rect.x + it.tile_rect.w
                                && y >= it.tile_rect.y
                                && y <= it.tile_rect.y + it.tile_rect.h
                        });
                        let chov = st.items.iter().enumerate().position(|(i, it)| {
                            (hov == Some(i) || st.selected == i)
                                && x >= it.close_rect.x
                                && x <= it.close_rect.x + it.close_rect.w
                                && y >= it.close_rect.y
                                && y <= it.close_rect.y + it.close_rect.h
                        });
                        if hov != st.hovered_tile || chov != st.hovered_close {
                            st.hovered_tile = hov;
                            st.hovered_close = chov;
                            if let Some(hi) = hov {
                                st.selected = hi;
                            }
                            paint_switcher(st);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            SWITCHER.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.tracking_mouse = false;
                        st.hovered_tile = None;
                        st.hovered_close = None;
                        paint_switcher(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut close_win: Option<isize> = None;
            let mut pick_idx: Option<usize> = None;

            SWITCHER.with(|c| {
                if let Ok(guard) = c.try_borrow() {
                    if let Some(st) = guard.as_ref() {
                        let (x, y) = st.surface.client_to_content(px, py);
                        for (i, it) in st.items.iter().enumerate() {
                            let close_visible = st.hovered_tile == Some(i) || st.selected == i;
                            if close_visible
                                && x >= it.close_rect.x
                                && x <= it.close_rect.x + it.close_rect.w
                                && y >= it.close_rect.y
                                && y <= it.close_rect.y + it.close_rect.h
                            {
                                close_win = Some(it.win.hwnd);
                                return;
                            }
                            if x >= it.tile_rect.x
                                && x <= it.tile_rect.x + it.tile_rect.w
                                && y >= it.tile_rect.y
                                && y <= it.tile_rect.y + it.tile_rect.h
                            {
                                pick_idx = Some(i);
                                return;
                            }
                        }
                    }
                }
            });

            if let Some(h) = close_win {
                win_enum::close_window(h);
                SWITCHER.with(|c| {
                    if let Ok(mut guard) = c.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            st.all_windows.retain(|(w, _)| w.hwnd != h);
                            rebuild_items_and_thumbs(st);
                            paint_switcher(st);
                        }
                    }
                });
            } else if let Some(idx) = pick_idx {
                SWITCHER.with(|c| {
                    if let Ok(mut guard) = c.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            st.selected = idx;
                        }
                    }
                });
                commit_force(false);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            SWITCHER.with(|c| {
                if let Ok(mut guard) = c.try_borrow_mut() {
                    if let Some(mut st) = guard.take() {
                        clear_thumbs(&mut st);
                    }
                }
            });
            win_key::clear_alt_tab_active();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
