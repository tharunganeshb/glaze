//! Reusable GPU DirectComposition Glassmorphism Window (`GlassSurface`).
//!
//! Upgraded for Glaze v5.0:
//! - `SHADOW_PAD = 42.0` DIPs (eliminates the 6px bottom shadow clip on all floating modals)
//! - Exact rounded pixel alignment between `Glass` clip rect and `Layer` offset (zero 0.5px seam at 125%/175% DPI)
//! - Single-rim architecture (`glass.set_rim_visible(false)`) so Direct2D's directional specular bevel rim
//!   renders cleanly with zero double-rim halo
//! - Style memoization (`restyle_with_blur`) so 1-2s live ticks never rebuild DComp blur/shadow graphs needlessly
//! - Automatic `Gfx::force_recover()` retry on `D2DERR_RECREATE_TARGET` / GPU driver reset

use smooth_compose::{Backdrop, Gfx, Glass, GlassStyle, Layer, Painter, Shape};
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::Interface;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;

/// Transparent shadow margin around every floating glass card (DIPs).
/// Must cover `shadow_reach (34) + vertical drop offset (~6.12) + 2px safety = 42.0`.
pub const SHADOW_PAD: f32 = 42.0;

#[derive(Clone, PartialEq)]
struct StyleKey {
    palette: Palette,
    live_glass: bool,
    shadow_bits: u32,
    blur_bits: u32,
}

pub struct GlassSurface {
    pub gfx: Rc<Gfx>,
    pub _target: DesktopWindowTarget,
    pub _root: ContainerVisual,
    pub glass: Glass,
    pub layer: Layer,
    pub content_w: f32,
    pub content_h: f32,
    pub radius: f32,
    pub scale: f32,
    last_style: RefCell<Option<StyleKey>>,
}

impl GlassSurface {
    #[allow(dead_code)]
    pub fn attach(
        gfx: &Rc<Gfx>,
        hwnd: HWND,
        content_w: f32,
        content_h: f32,
        radius: f32,
        scale: f32,
        palette: &Palette,
        live_glass: bool,
        shadow_strength: f32,
        pop_anchor_norm: (f32, f32),
    ) -> Result<Self, String> {
        Self::attach_with_blur(
            gfx,
            hwnd,
            content_w,
            content_h,
            radius,
            scale,
            palette,
            live_glass,
            shadow_strength,
            28.0,
            pop_anchor_norm,
        )
    }

    pub fn attach_with_blur(
        gfx: &Rc<Gfx>,
        hwnd: HWND,
        content_w: f32,
        content_h: f32,
        radius: f32,
        scale: f32,
        palette: &Palette,
        live_glass: bool,
        shadow_strength: f32,
        blur_sigma: f32,
        pop_anchor_norm: (f32, f32),
    ) -> Result<Self, String> {
        let total_w = ((content_w + SHADOW_PAD * 2.0) * scale).round();
        let total_h = ((content_h + SHADOW_PAD * 2.0) * scale).round();

        let interop: ICompositorDesktopInterop =
            gfx.compositor.cast().map_err(|e| format!("DesktopInterop: {e}"))?;
        let target = unsafe {
            interop
                .CreateDesktopWindowTarget(hwnd, true)
                .map_err(|e| format!("CreateDesktopWindowTarget: {e}"))?
        };
        let root = gfx
            .compositor
            .CreateContainerVisual()
            .map_err(|e| e.to_string())?;
        target.SetRoot(&root).map_err(|e| e.to_string())?;

        let glass = Glass::new(gfx, (total_w, total_h)).map_err(|e| e.to_string())?;
        // Single-pass directional bevel rim is drawn cleanly in Direct2D (`theme_palettes.rs`)
        let _ = glass.set_rim_visible(false);
        let layer = gfx.layer().map_err(|e| e.to_string())?;
        glass
            .content
            .Children()
            .and_then(|c| c.InsertAtTop(&layer.visual))
            .map_err(|e| e.to_string())?;
        root.Children()
            .and_then(|c| c.InsertAtTop(&glass.root))
            .map_err(|e| e.to_string())?;

        let backdrop = if live_glass {
            Backdrop::Live
        } else {
            Backdrop::Solid
        };
        let style = GlassStyle::new_with_blur(gfx, backdrop, scale, shadow_strength, blur_sigma)
            .map_err(|e| e.to_string())?;
        glass.style(&style, palette).map_err(|e| e.to_string())?;

        let pad_px = (SHADOW_PAD * scale).round();
        let cw_px = (content_w * scale).round();
        let ch_px = (content_h * scale).round();
        let shape = Shape {
            rect: rect(pad_px, pad_px, cw_px, ch_px),
            radius: radius * scale,
        };
        glass.move_to(shape, None).map_err(|e| e.to_string())?;
        layer
            .visual
            .SetOffset(windows_numerics::Vector3 {
                X: pad_px,
                Y: pad_px,
                Z: 0.0,
            })
            .map_err(|e| e.to_string())?;

        let origin = (
            pad_px + cw_px * pop_anchor_norm.0,
            pad_px + ch_px * pop_anchor_norm.1,
        );
        let _ = glass.pop_in(origin, Duration::from_millis(165));

        let key = StyleKey {
            palette: *palette,
            live_glass,
            shadow_bits: shadow_strength.to_bits(),
            blur_bits: blur_sigma.to_bits(),
        };

        Ok(Self {
            gfx: gfx.clone(),
            _target: target,
            _root: root,
            glass,
            layer,
            content_w,
            content_h,
            radius,
            scale,
            last_style: RefCell::new(Some(key)),
        })
    }

    #[allow(dead_code)]
    pub fn restyle(&self, palette: &Palette, live_glass: bool, shadow_strength: f32) {
        self.restyle_with_blur(palette, live_glass, shadow_strength, 28.0);
    }

    /// Re-styles DirectComposition backdrop/shadow ONLY when style inputs actually changed.
    pub fn restyle_with_blur(
        &self,
        palette: &Palette,
        live_glass: bool,
        shadow_strength: f32,
        blur_sigma: f32,
    ) {
        let next = StyleKey {
            palette: *palette,
            live_glass,
            shadow_bits: shadow_strength.to_bits(),
            blur_bits: blur_sigma.to_bits(),
        };
        if self.last_style.borrow().as_ref() == Some(&next) {
            return;
        }
        let backdrop = if live_glass {
            Backdrop::Live
        } else {
            Backdrop::Solid
        };
        if let Ok(style) = GlassStyle::new_with_blur(
            &self.gfx,
            backdrop,
            self.scale,
            shadow_strength,
            blur_sigma,
        ) {
            if self.glass.style(&style, palette).is_ok() {
                *self.last_style.borrow_mut() = Some(next);
            }
        }
    }

    /// Resizes or rescales the glass surface cleanly (e.g. dynamic QuickSettings height or `WM_DPICHANGED`).
    pub fn resize_and_rescale(
        &mut self,
        content_w: f32,
        content_h: f32,
        scale: f32,
        palette: &Palette,
        live_glass: bool,
        shadow_strength: f32,
        blur_sigma: f32,
    ) {
        let scale_changed = (self.scale - scale).abs() > 0.001;
        self.content_w = content_w;
        self.content_h = content_h;
        self.scale = scale;

        let total_w = ((content_w + SHADOW_PAD * 2.0) * scale).round();
        let total_h = ((content_h + SHADOW_PAD * 2.0) * scale).round();
        let pad_px = (SHADOW_PAD * scale).round();
        let cw_px = (content_w * scale).round();
        let ch_px = (content_h * scale).round();

        let _ = self.glass.resize_overlay(total_w, total_h);
        let _ = self.glass.move_to(
            Shape {
                rect: rect(pad_px, pad_px, cw_px, ch_px),
                radius: self.radius * scale,
            },
            None,
        );
        let _ = self.layer.visual.SetOffset(windows_numerics::Vector3 {
            X: pad_px,
            Y: pad_px,
            Z: 0.0,
        });
        if scale_changed {
            *self.last_style.borrow_mut() = None;
            self.restyle_with_blur(palette, live_glass, shadow_strength, blur_sigma);
        }
    }

    pub fn paint(&self, draw: impl Fn(&mut Painter)) {
        if self
            .layer
            .paint(self.content_w, self.content_h, self.scale, |p| draw(p))
            .is_err()
        {
            if self.gfx.force_recover() {
                let _ = self
                    .layer
                    .paint(self.content_w, self.content_h, self.scale, |p| draw(p));
            }
        }
    }

    /// Converts window-client pixel `(x_px, y_px)` to logical content coordinates `(x_dip, y_dip)`.
    pub fn client_to_content(&self, x_px: i32, y_px: i32) -> (f32, f32) {
        (
            x_px as f32 / self.scale - SHADOW_PAD,
            y_px as f32 / self.scale - SHADOW_PAD,
        )
    }

    pub fn hit_content(&self, x_dip: f32, y_dip: f32) -> bool {
        x_dip >= 0.0 && x_dip <= self.content_w && y_dip >= 0.0 && y_dip <= self.content_h
    }
}
