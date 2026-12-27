//! Live 60 FPS DWM Window Preview Card on Dock Icon Hover (Glaze v6.0).
//!
//! Hovering an app icon on the Glaze bar opens a sleek, non-activating 3D Liquid Glass
//! preview card anchored above that icon showing:
//! - Hardware-accelerated `DwmRegisterThumbnail` live window preview (up to 3 windows side-by-side)
//! - Clean frosted icon card fallback for minimized windows
//! - Hover highlight + quick `×` Close button + click-to-activate (`win_enum::activate_window`)
//! - Smooth horizontal glide when moving across adjacent dock icons (reuses the same HWND!)
//! - 340 ms pointer-bridge grace timer so moving from the bar icon up to the card never flickers

use crate::glass_window::{GlassSurface, SHADOW_PAD};
use crate::popovers::PopoverAnchor;
use crate::theme_palettes::paint_crystal_chrome_cfg;
use smooth_compose::{Align, Bitmap, Gfx, TextStyle};
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::rc::Rc;
use win10ui_core::config::{BackdropMode, BarEdge, Config};
use win10ui_platform::{icons, windows as win_enum};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY,
    DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, KillTimer,
    LoadCursorW, RegisterClassW, SetTimer, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_SHOWNOACTIVATE, WM_DESTROY, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WM_TIMER, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_BRIDGE_CLOSE: usize = 301;
const IC_CLOSE: char = '\u{E8BB}';
const IC_APP: char = '\u{E737}';

#[derive(Clone)]
pub struct PreviewWindowItem {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub is_minimized: bool,
    pub icon: Option<Rc<Bitmap>>,
}

struct PreviewCard {
    item: PreviewWindowItem,
    card_rect: Rect,
    thumb_rect: Rect,
    close_rect: Rect,
    thumb_handle: isize,
}

struct HoverPreviewState {
    hwnd: HWND,
    surface: GlassSurface,
    palette: Palette,
    cfg: Config,
    anchor: PopoverAnchor,
    cards: Vec<PreviewCard>,
    hovered_card: Option<usize>,
    hovered_close: Option<usize>,
    tracking_mouse: bool,
}

impl HoverPreviewState {
    fn unregister_all_thumbs(&mut self) {
        for c in &mut self.cards {
            if c.thumb_handle != 0 {
                unsafe {
                    let _ = DwmUnregisterThumbnail(c.thumb_handle);
                }
                c.thumb_handle = 0;
            }
        }
    }
}

impl Drop for HoverPreviewState {
    fn drop(&mut self) {
        self.unregister_all_thumbs();
    }
}

thread_local! {
    static PREVIEW: RefCell<Option<HoverPreviewState>> = const { RefCell::new(None) };
}

pub fn is_open() -> bool {
    PREVIEW.with(|c| c.try_borrow().ok().is_some_and(|b| b.is_some()))
}

pub fn close_preview() {
    let hwnd = PREVIEW.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|s| s.hwnd)));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

pub fn schedule_bridge_close() {
    let hwnd = PREVIEW.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|s| s.hwnd)));
    if let Some(h) = hwnd {
        unsafe {
            let _ = SetTimer(Some(h), TIMER_BRIDGE_CLOSE, 340, None);
        }
    }
}

fn preview_dims(count: usize) -> (f32, f32) {
    let n = count.clamp(1, 3) as f32;
    let card_w = 224.0;
    let gap = 10.0;
    let pad = 12.0;
    let cw = pad * 2.0 + n * card_w + (n - 1.0) * gap;
    let ch = 176.0;
    (cw, ch)
}

fn compute_preview_pos(anchor: PopoverAnchor, cw: f32, ch: f32) -> (i32, i32, i32, i32) {
    let sc = anchor.scale;
    let pad_px = (SHADOW_PAD * sc).round() as i32;
    let cw_px = (cw * sc).round() as i32;
    let ch_px = (ch * sc).round() as i32;
    let tw = ((cw + SHADOW_PAD * 2.0) * sc).round() as i32;
    let th = ((ch + SHADOW_PAD * 2.0) * sc).round() as i32;

    let min_x = anchor.mon_left + 10;
    let max_x = (anchor.mon_right - cw_px - 10).max(min_x);
    let cx = (anchor.cx - cw_px / 2).clamp(min_x, max_x);

    let gap_px = (10.0 * sc).round() as i32;
    let min_y = anchor.mon_top + 10;
    let max_y = (anchor.mon_bottom - ch_px - 10).max(min_y);
    let cy = match anchor.edge {
        BarEdge::Top => (anchor.bar_bottom + gap_px).clamp(min_y, max_y),
        BarEdge::Left | BarEdge::Right => ((anchor.mon_top + anchor.mon_bottom - ch_px) / 2).clamp(min_y, max_y),
        BarEdge::Bottom => (anchor.bar_top - ch_px - gap_px).clamp(min_y, max_y),
    };
    (cx - pad_px, cy - pad_px, tw, th)
}

fn build_cards_and_thumbs(
    hwnd: HWND,
    scale: f32,
    items: &[PreviewWindowItem],
) -> Vec<PreviewCard> {
    let card_w = 224.0;
    let gap = 10.0;
    let pad = 12.0;
    let pad_px = (SHADOW_PAD * scale).round();
    let mut cards = Vec::new();

    for (i, item) in items.iter().take(3).enumerate() {
        let x = pad + i as f32 * (card_w + gap);
        let y = pad;
        let card_rect = rect(x, y, card_w, 152.0);
        let thumb_rect = rect(x + 8.0, y + 32.0, card_w - 16.0, 112.0);
        let close_rect = rect(x + card_w - 28.0, y + 4.0, 22.0, 22.0);

        let mut thumb_handle = 0isize;
        if !item.is_minimized && item.hwnd != 0 {
            unsafe {
                let src = HWND(item.hwnd as *mut _);
                if let Ok(th) = DwmRegisterThumbnail(hwnd, src) {
                    let src_sz = DwmQueryThumbnailSourceSize(th).ok();
                    let (sw, sh) = src_sz
                        .filter(|s| s.cx > 0 && s.cy > 0)
                        .map(|s| (s.cx as f32, s.cy as f32))
                        .unwrap_or((16.0, 9.0));
                    let ar = sw / sh;
                    let box_ar = thumb_rect.w / thumb_rect.h;
                    let (dw, dh) = if ar > box_ar {
                        (thumb_rect.w, thumb_rect.w / ar)
                    } else {
                        (thumb_rect.h * ar, thumb_rect.h)
                    };
                    let dx = thumb_rect.x + (thumb_rect.w - dw) * 0.5;
                    let dy = thumb_rect.y + (thumb_rect.h - dh) * 0.5;
                    let dst = RECT {
                        left: (pad_px + dx * scale).round() as i32,
                        top: (pad_px + dy * scale).round() as i32,
                        right: (pad_px + (dx + dw) * scale).round() as i32,
                        bottom: (pad_px + (dy + dh) * scale).round() as i32,
                    };
                    let props = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_RECTDESTINATION
                            | DWM_TNP_VISIBLE
                            | DWM_TNP_OPACITY
                            | DWM_TNP_SOURCECLIENTAREAONLY,
                        rcDestination: dst,
                        opacity: 255,
                        fVisible: true.into(),
                        fSourceClientAreaOnly: false.into(),
                        ..Default::default()
                    };
                    if DwmUpdateThumbnailProperties(th, &props).is_ok() {
                        thumb_handle = th;
                    } else {
                        let _ = DwmUnregisterThumbnail(th);
                    }
                }
            }
        }

        cards.push(PreviewCard {
            item: item.clone(),
            card_rect,
            thumb_rect,
            close_rect,
            thumb_handle,
        });
    }
    cards
}

/// Shows or smoothly glides the live DWM hover preview card to `anchor` for `items`.
pub fn show_or_update(
    gfx: &Rc<Gfx>,
    palette: Palette,
    cfg: Config,
    anchor: PopoverAnchor,
    items: Vec<PreviewWindowItem>,
) {
    if items.is_empty() {
        close_preview();
        return;
    }

    let (cw, ch) = preview_dims(items.len());
    let (wx, wy, tw, th) = compute_preview_pos(anchor, cw, ch);

    // Smoothly reuse & glide existing preview HWND when moving between adjacent dock icons!
    let existing = PREVIEW.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return None;
        };
        let st = borrow.as_mut()?;
        st.unregister_all_thumbs();
        st.palette = palette;
        st.cfg = cfg.clone();
        st.anchor = anchor;
        st.hovered_card = None;
        st.hovered_close = None;
        let live = !matches!(st.cfg.glass.backdrop, BackdropMode::Solid);
        let shadow_s = if st.cfg.glass.shadow_enabled {
            st.cfg.glass.shadow_strength
        } else {
            0.0
        };
        let _ = st.surface.resize_and_rescale(
            cw,
            ch,
            anchor.scale,
            &st.palette,
            live,
            shadow_s,
            st.cfg.glass.blur_radius,
        );
        st.cards = build_cards_and_thumbs(st.hwnd, anchor.scale, &items);
        paint_preview(st);
        Some(st.hwnd)
    });

    if let Some(h) = existing {
        unsafe {
            let _ = KillTimer(Some(h), TIMER_BRIDGE_CLOSE);
            let _ = SetWindowPos(
                h,
                Some(HWND_TOPMOST),
                wx,
                wy,
                tw,
                th,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        return;
    }

    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return;
        };
        let cls = w!("GlazeV6HoverPreview");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(preview_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            cls,
            w!("Glaze Hover Preview"),
            WS_POPUP,
            wx,
            wy,
            tw,
            th,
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
        let pop_origin = match anchor.edge {
            BarEdge::Top => (0.5, 0.0),
            _ => (0.5, 1.0),
        };
        let Ok(surface) = GlassSurface::attach_with_blur(
            gfx,
            hwnd,
            cw,
            ch,
            18.0,
            anchor.scale,
            &palette,
            live_glass,
            shadow_s,
            cfg.glass.blur_radius,
            pop_origin,
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };

        let cards = build_cards_and_thumbs(hwnd, anchor.scale, &items);
        let st = HoverPreviewState {
            hwnd,
            surface,
            palette,
            cfg,
            anchor,
            cards,
            hovered_card: None,
            hovered_close: None,
            tracking_mouse: false,
        };
        paint_preview(&st);
        PREVIEW.with(|c| {
            if let Ok(mut b) = c.try_borrow_mut() {
                *b = Some(st);
            }
        });
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

fn paint_preview(st: &HoverPreviewState) {
    let pal = st.palette;
    let w = st.surface.content_w;
    let h = st.surface.content_h;
    st.surface.paint(|p| {
        paint_crystal_chrome_cfg(p, w, h, 18.0, pal, &st.cfg);

        for (i, c) in st.cards.iter().enumerate() {
            let hov = st.hovered_card == Some(i);
            let close_hov = st.hovered_close == Some(i);
            let bg = if hov {
                pal.accent.alpha(0.20)
            } else {
                pal.card
            };
            p.fill(c.card_rect, 13.0, bg);
            if hov {
                p.stroke(c.card_rect, 13.0, 1.15, pal.accent.alpha(0.82));
            }

            // App icon + crisp truncated title header
            let icon_r = rect(c.card_rect.x + 8.0, c.card_rect.y + 6.0, 18.0, 18.0);
            if let Some(ref bmp) = c.item.icon {
                p.image_fit(bmp, icon_r, 1.0);
            } else {
                p.icon(IC_APP, icon_r, 13.0, pal.accent);
            }
            let raw_t = if c.item.title.is_empty() {
                c.item.process_name.as_str()
            } else {
                c.item.title.as_str()
            };
            let title: String = raw_t.chars().take(24).collect();
            p.text(
                &title,
                rect(c.card_rect.x + 30.0, c.card_rect.y + 5.0, c.card_rect.w - 60.0, 20.0),
                TextStyle {
                    size: 11.2,
                    weight: 600,
                    align: Align::Left,
                    color: pal.text,
                    wrap: false,
                },
            );

            // Quick close button
            let close_bg = if close_hov {
                pal.bad.alpha(0.75)
            } else if hov {
                pal.raised
            } else {
                pal.card
            };
            p.fill(c.close_rect, 6.0, close_bg);
            p.icon(
                IC_CLOSE,
                c.close_rect,
                9.5,
                if close_hov {
                    smooth_shapes::color::Color::WHITE
                } else {
                    pal.dim
                },
            );

            // Preview well (DWM live thumbnail renders directly over this rect when not minimized!)
            p.fill(c.thumb_rect, 9.0, pal.well);
            if c.thumb_handle == 0 {
                // Minimized or unavailable thumbnail fallback card
                let big_ic = rect(
                    c.thumb_rect.cx() - 20.0,
                    c.thumb_rect.y + 22.0,
                    40.0,
                    40.0,
                );
                if let Some(ref bmp) = c.item.icon {
                    p.image_fit(bmp, big_ic, 0.92);
                } else {
                    p.icon(IC_APP, big_ic, 28.0, pal.accent);
                }
                p.text(
                    if c.item.is_minimized {
                        "Minimized — click to restore"
                    } else {
                        "Click to focus window"
                    },
                    rect(c.thumb_rect.x + 6.0, c.thumb_rect.bottom() - 28.0, c.thumb_rect.w - 12.0, 20.0),
                    TextStyle {
                        size: 10.2,
                        weight: 600,
                        align: Align::Center,
                        color: pal.dim,
                        wrap: false,
                    },
                );
            }
        }
    });
}

fn rect_hit(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom()
}

unsafe extern "system" fn preview_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        preview_proc_inner(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or_else(|_| DefWindowProcW(hwnd, msg, wparam, lparam))
}

unsafe fn preview_proc_inner(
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
            let inside = PREVIEW.with(|c| {
                c.try_borrow().ok().and_then(|b| {
                    b.as_ref().map(|st| {
                        let (x, y) = st.surface.client_to_content(pt.x, pt.y);
                        st.surface.hit_content(x, y)
                    })
                })
                .unwrap_or(false)
            });
            LRESULT(if inside {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            })
        }
        WM_MOUSEMOVE => {
            let _ = KillTimer(Some(hwnd), TIMER_BRIDGE_CLOSE);
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            PREVIEW.with(|c| {
                if let Ok(mut b) = c.try_borrow_mut() {
                    if let Some(st) = b.as_mut() {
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
                        let hc = st.cards.iter().position(|cd| rect_hit(cd.card_rect, x, y));
                        let hcl = st.cards.iter().position(|cd| rect_hit(cd.close_rect, x, y));
                        if hc != st.hovered_card || hcl != st.hovered_close {
                            st.hovered_card = hc;
                            st.hovered_close = hcl;
                            paint_preview(st);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            PREVIEW.with(|c| {
                if let Ok(mut b) = c.try_borrow_mut() {
                    if let Some(st) = b.as_mut() {
                        st.tracking_mouse = false;
                        if st.hovered_card.take().is_some() || st.hovered_close.take().is_some() {
                            paint_preview(st);
                        }
                    }
                }
            });
            let _ = SetTimer(Some(hwnd), TIMER_BRIDGE_CLOSE, 340, None);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_BRIDGE_CLOSE => {
            let _ = KillTimer(Some(hwnd), TIMER_BRIDGE_CLOSE);
            let close_now = PREVIEW.with(|c| {
                let Ok(b) = c.try_borrow() else {
                    return false;
                };
                let Some(st) = b.as_ref() else {
                    return false;
                };
                let mut cur = POINT::default();
                if GetCursorPos(&mut cur).is_err() {
                    return true;
                }
                let mut wr = RECT::default();
                let over_card = GetWindowRect(hwnd, &mut wr).is_ok()
                    && cur.x >= wr.left
                    && cur.x <= wr.right
                    && cur.y >= wr.top
                    && cur.y <= wr.bottom;
                let over_bar = cur.y >= st.anchor.bar_top - 12 && cur.y <= st.anchor.bar_bottom + 12;
                !over_card && !over_bar
            });
            if close_now {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            enum Post {
                None,
                Activate(isize),
                Close(isize),
            }
            let act = PREVIEW.with(|c| {
                let Ok(b) = c.try_borrow() else {
                    return Post::None;
                };
                let Some(st) = b.as_ref() else {
                    return Post::None;
                };
                let (x, y) = st.surface.client_to_content(px, py);
                for cd in &st.cards {
                    if rect_hit(cd.close_rect, x, y) {
                        return Post::Close(cd.item.hwnd);
                    }
                    if rect_hit(cd.card_rect, x, y) {
                        return Post::Activate(cd.item.hwnd);
                    }
                }
                Post::None
            });
            match act {
                Post::None => {}
                Post::Activate(h) => {
                    let _ = DestroyWindow(hwnd);
                    win_enum::activate_window(h);
                }
                Post::Close(h) => {
                    let _ = DestroyWindow(hwnd);
                    win_enum::close_window(h);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TIMER_BRIDGE_CLOSE);
            PREVIEW.with(|c| {
                if let Ok(mut b) = c.try_borrow_mut() {
                    *b = None;
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Helper to load an app icon cleanly if not already cached.
#[allow(dead_code)]
pub fn fallback_icon(path: &str) -> Option<Rc<Bitmap>> {
    if path.is_empty() {
        None
    } else {
        icons::extract_file_icon(path)
    }
}
