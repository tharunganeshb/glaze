//! Reusable GPU DirectComposition Glassmorphism Window (`GlassSurface`).
//!
//! Gives EVERY modal, popover, Command Palette, and Studio Settings window
//! true `smooth-compose::Glass` rendering:
//! - Live blurred translucent backdrop (`Backdrop::Live` + saturation boost)
//! - Subtle top-to-bottom vertical frosted gradient tint
//! - Specular 1px top-lit glass rim
//! - Nine-grid soft + contact outer drop shadow floating cleanly on transparent padding
//! - Hardware-composited spring `pop_in` animation (fade + zoom from anchor)

use smooth_compose::{Backdrop, Gfx, Glass, GlassStyle, Layer, Painter, Shape};
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::rc::Rc;
use std::time::Duration;
use windows::core::Interface;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;

/// Transparent shadow margin around every floating glass card (DIPs) so the
/// nine-grid drop shadow never clips to a harsh rectangular window edge.
pub const SHADOW_PAD: f32 = 34.0;

pub struct GlassSurface {
    pub gfx: Rc<Gfx>,
    pub _target: DesktopWindowTarget,
    pub _root: ContainerVisual,
    pub glass: Glass,
    pub layer: Layer,
    pub content_w: f32,
    pub content_h: f32,
    pub scale: f32,
}

impl GlassSurface {
    /// Attaches a DirectComposition `Glass` surface to an existing `WS_EX_NOREDIRECTIONBITMAP` popup HWND.
    /// The HWND size should be `((content_w + SHADOW_PAD * 2) * scale, (content_h + SHADOW_PAD * 2) * scale)`.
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
        let total_w = (content_w + SHADOW_PAD * 2.0) * scale;
        let total_h = (content_h + SHADOW_PAD * 2.0) * scale;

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
        let layer = gfx.layer().map_err(|e| e.to_string())?;
        glass
            .content
            .Children()
            .and_then(|c| c.InsertAtTop(&layer.visual))
            .map_err(|e| e.to_string())?;
        root.Children()
            .and_then(|c| c.InsertAtTop(&glass.root))
            .map_err(|e| e.to_string())?;

        let backdrop = if live_glass { Backdrop::Live } else { Backdrop::Solid };
        let style = GlassStyle::new(gfx, backdrop, scale, shadow_strength.max(0.55))
            .map_err(|e| e.to_string())?;
        glass.style(&style, palette).map_err(|e| e.to_string())?;

        let pad_px = SHADOW_PAD * scale;
        let shape = Shape {
            rect: rect(pad_px, pad_px, content_w * scale, content_h * scale),
            radius: radius * scale,
        };
        glass.move_to(shape, None).map_err(|e| e.to_string())?;
        layer
            .visual
            .SetOffset(windows_numerics::Vector3 {
                X: pad_px.round(),
                Y: pad_px.round(),
                Z: 0.0,
            })
            .map_err(|e| e.to_string())?;

        let origin = (
            pad_px + content_w * scale * pop_anchor_norm.0,
            pad_px + content_h * scale * pop_anchor_norm.1,
        );
        let _ = glass.pop_in(origin, Duration::from_millis(165));

        Ok(Self {
            gfx: gfx.clone(),
            _target: target,
            _root: root,
            glass,
            layer,
            content_w,
            content_h,
            scale,
        })
    }

    pub fn restyle(&self, palette: &Palette, live_glass: bool, shadow_strength: f32) {
        let backdrop = if live_glass { Backdrop::Live } else { Backdrop::Solid };
        if let Ok(style) = GlassStyle::new(&self.gfx, backdrop, self.scale, shadow_strength.max(0.55)) {
            let _ = self.glass.style(&style, palette);
        }
    }

    pub fn paint(&self, draw: impl FnOnce(&mut Painter)) {
        let _ = self.layer.paint(self.content_w, self.content_h, self.scale, draw);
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
