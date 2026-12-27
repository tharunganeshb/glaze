//! Direct2D interface painter with Glaze v5.0 Liquid Glassmorphism optical primitives:
//! rounded boxes, diagonal & radial gradients (`ID2D1RadialGradientBrush` subsurface orbs),
//! directional specular bevel gradient strokes, tiled frosted micro-grain, text, icons, rings, charts.
//! All coordinates are device-independent pixels.
use crate::gfx::Gfx;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

const ICONS: &str = "Segoe Fluent Icons";
const ICONS_FALLBACK: &str = "Segoe MDL2 Assets";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub color: Color,
    /// Break into lines instead of ending with an ellipsis.
    pub wrap: bool,
}

type Key = (u32, u16, Align, bool, bool);

/// Fonts and shared optical textures; shared across every surface on one device.
pub struct Shared {
    dwrite: IDWriteFactory,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    family: RefCell<(HSTRING, HSTRING)>,
    default_family: (HSTRING, HSTRING),
    round: ID2D1StrokeStyle,
    /// Figures of equal width, so clocks and percentages do not wobble.
    tabular: IDWriteTypography,
    widths: RefCell<Widths>,
    /// Cached 128×128 monochrome frosted micro-grain texture for tactile glassmorphism.
    grain: Rc<Bitmap>,
}

/// The size of a line of text, by its text, size and weight.
type Widths = HashMap<(String, u32, u16), (f32, f32)>;

fn build_frosted_grain_bitmap() -> Rc<Bitmap> {
    const N: u32 = 128;
    let mut bgra = Vec::with_capacity((N * N * 4) as usize);
    let mut state: u32 = 0xA511_E9B3;
    for _ in 0..(N * N) {
        // Xorshift32 + triangular noise distribution (smoother optical grain than uniform white noise)
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let a = (state & 0xFF) as u16;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let b = (state & 0xFF) as u16;
        let lum = ((a + b) / 2) as u8;
        // Premultiplied BGRA with subtle sparkle alpha so it blends naturally on both Dark & Light glass
        let alpha = if lum > 140 {
            ((lum - 140) as u16 * 2).min(210) as u8
        } else if lum < 95 {
            ((95 - lum) as u16).min(110) as u8
        } else {
            24u8
        };
        let v = ((lum as u16 * alpha as u16) / 255) as u8;
        bgra.extend_from_slice(&[v, v, v, alpha]);
    }
    Bitmap::new(N, N, bgra)
}

fn check_font_family(dwrite: &IDWriteFactory, name: &str) -> bool {
    unsafe {
        let mut c = None;
        let (mut i, mut ok) = (0, BOOL(0));
        dwrite.GetSystemFontCollection(&mut c, false).is_ok()
            && c.is_some_and(|c: IDWriteFontCollection| {
                c.FindFamilyName(&HSTRING::from(name), &mut i, &mut ok)
                    .is_ok()
            })
            && ok.as_bool()
    }
}

impl Shared {
    pub(crate) fn new(factory: &ID2D1Factory1) -> Result<Self> {
        unsafe {
            let cap = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 1.0,
                ..Default::default()
            };
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let tabular = dwrite.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            })?;
            // On Windows 10 Build 19045, "Segoe UI Variable Text" is absent — detect & use native "Segoe UI".
            let default_family = if check_font_family(&dwrite, "Segoe UI Variable Text") {
                (
                    HSTRING::from("Segoe UI Variable Text"),
                    HSTRING::from("Segoe UI Variable Display"),
                )
            } else {
                (HSTRING::from("Segoe UI"), HSTRING::from("Segoe UI"))
            };
            Ok(Self {
                dwrite,
                tabular,
                widths: Default::default(),
                formats: Default::default(),
                family: RefCell::new(default_family.clone()),
                default_family,
                round: factory
                    .cast::<ID2D1Factory>()?
                    .CreateStrokeStyle(&cap, None)?,
                grain: build_frosted_grain_bitmap(),
            })
        }
    }
    /// Empty name: the system's own typeface (short-circuits if unchanged to avoid cache thrash).
    pub fn set_family(&self, name: &str) {
        let next = if name.is_empty() || !self.has_family(name) {
            self.default_family.clone()
        } else {
            (HSTRING::from(name), HSTRING::from(name))
        };
        let mut cur = self.family.borrow_mut();
        if *cur == next {
            return;
        }
        *cur = next;
        drop(cur);
        self.formats.borrow_mut().clear();
        self.widths.borrow_mut().clear();
    }
    pub fn has_family(&self, name: &str) -> bool {
        check_font_family(&self.dwrite, name)
    }
    fn format(
        &self,
        size: f32,
        weight: u16,
        align: Align,
        wrap: bool,
        icon: bool,
    ) -> Result<IDWriteTextFormat> {
        let key = ((size * 100.0) as u32, weight, align, wrap, icon);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let fam = self.family.borrow();
            let name = if icon {
                HSTRING::from(if self.has_family(ICONS) {
                    ICONS
                } else {
                    ICONS_FALLBACK
                })
            } else if size >= 18.0 {
                fam.1.clone()
            } else {
                fam.0.clone()
            };
            let f = self.dwrite.CreateTextFormat(
                &name,
                None,
                DWRITE_FONT_WEIGHT(weight as i32),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            })?;
            f.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            if !icon {
                let dots = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &dots,
                )?;
            }
            let mut map = self.formats.borrow_mut();
            if map.len() > 256 {
                map.clear();
            }
            map.insert(key, f.clone());
            Ok(f)
        }
    }
    fn layout(
        &self,
        text: &str,
        size: f32,
        weight: u16,
        wrap: Option<f32>,
    ) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(size, weight, Align::Left, wrap.is_some(), false)?;
            let l = self.dwrite.CreateTextLayout(
                &text.encode_utf16().collect::<Vec<_>>(),
                &f,
                wrap.unwrap_or(1e5),
                1e5,
            )?;
            l.SetTypography(
                &self.tabular,
                DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: u32::MAX,
                },
            )?;
            Ok(l)
        }
    }
    /// Width and height of one line, or of a wrapped paragraph.
    pub fn measure(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        let key = (text.to_string(), (size * 100.0) as u32, weight);
        if let Some(m) = self.widths.borrow().get(&key).filter(|_| wrap.is_none()) {
            return *m;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let Ok(()) = self
            .layout(text, size, weight, wrap)
            .and_then(|l| unsafe { l.GetMetrics(&mut m) })
        else {
            return (0.0, 0.0);
        };
        let out = (m.widthIncludingTrailingWhitespace, m.height);
        if wrap.is_none() {
            let mut w = self.widths.borrow_mut();
            if w.len() > 2000 {
                w.clear();
            }
            w.insert(key, out);
        }
        out
    }
    /// Which character is at `x`.
    pub fn char_at(&self, text: &str, size: f32, weight: u16, x: f32) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok(l) = self.layout(text, size, weight, None) else {
                return 0;
            };
            if l.HitTestPoint(x, 1.0, &mut trail, &mut inside, &mut m).is_err() {
                return 0;
            }
            let u16s = m.textPosition as usize + if trail.as_bool() { m.length as usize } else { 0 };
            let mut n = 0;
            text.chars()
                .take_while(|c| {
                    n += c.len_utf16();
                    n <= u16s
                })
                .count()
        }
    }
}

/// An image in main memory; uploaded once per `(Gfx.id, generation)`.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA.
    pub bgra: Vec<u8>,
    gpu: RefCell<Option<(u64, u64, ID2D1Bitmap1)>>,
}

impl Bitmap {
    pub fn new(w: u32, h: u32, bgra: Vec<u8>) -> Rc<Bitmap> {
        let expected = (w as usize)
            .checked_mul(h as usize)
            .and_then(|n| n.checked_mul(4))
            .expect("Bitmap dimensions overflow");
        assert_eq!(bgra.len(), expected);
        Rc::new(Bitmap {
            w,
            h,
            bgra,
            gpu: RefCell::new(None),
        })
    }
}

pub struct Painter<'a> {
    dc: &'a ID2D1DeviceContext,
    gfx: &'a Gfx,
    base: Matrix3x2,
    pub scale: f32,
    pub size: (f32, f32),
    /// What can be seen of the area; anything outside is not worth drawing.
    seen: Rect,
    clips: Vec<Rect>,
    /// Single reused solid brush (avoids hundreds of COM allocations per paint).
    solid: Option<ID2D1SolidColorBrush>,
}

fn c(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: v.r,
        g: v.g,
        b: v.b,
        a: v.a,
    }
}
fn r(v: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: v.x,
        top: v.y,
        right: v.right(),
        bottom: v.bottom(),
    }
}
fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(
        dc: &'a ID2D1DeviceContext,
        gfx: &'a Gfx,
        base: Matrix3x2,
        scale: f32,
        size: (f32, f32),
    ) -> Self {
        unsafe {
            dc.SetTransform(&base);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        let solid = unsafe { dc.CreateSolidColorBrush(&c(Color::WHITE), None).ok() };
        Self {
            dc,
            gfx,
            base,
            scale,
            size,
            seen: rect(0.0, 0.0, size.0, size.1),
            clips: vec![],
            solid,
        }
    }
    pub fn shared(&self) -> &'a Shared {
        &self.gfx.shared
    }
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    /// Whether any of `a` shows.
    pub fn sees(&self, a: Rect) -> bool {
        a.x < self.seen.right()
            && a.right() > self.seen.x
            && a.y < self.seen.bottom()
            && a.bottom() > self.seen.y
    }
    fn brush(&self, col: Color) -> Option<ID2D1SolidColorBrush> {
        if let Some(ref b) = self.solid {
            unsafe { b.SetColor(&c(col)) };
            return Some(b.clone());
        }
        unsafe { self.dc.CreateSolidColorBrush(&c(col), None).ok() }
    }
    fn gradient(
        &self,
        stops: &[(f32, Color)],
        a: (f32, f32),
        b: (f32, f32),
    ) -> Option<ID2D1LinearGradientBrush> {
        if stops.is_empty() {
            return None;
        }
        unsafe {
            let s: Vec<_> = stops
                .iter()
                .map(|s| D2D1_GRADIENT_STOP {
                    position: s.0,
                    color: c(s.1),
                })
                .collect();
            let col = self
                .dc
                .cast::<ID2D1RenderTarget>()
                .ok()?
                .CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .ok()?;
            self.dc
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: v2(a.0, a.1),
                        endPoint: v2(b.0, b.1),
                    },
                    None,
                    &col,
                )
                .ok()
        }
    }
    fn radial_gradient(
        &self,
        stops: &[(f32, Color)],
        center: (f32, f32),
        rx: f32,
        ry: f32,
    ) -> Option<ID2D1RadialGradientBrush> {
        if stops.is_empty() || rx <= 0.0 || ry <= 0.0 {
            return None;
        }
        unsafe {
            let s: Vec<_> = stops
                .iter()
                .map(|s| D2D1_GRADIENT_STOP {
                    position: s.0,
                    color: c(s.1),
                })
                .collect();
            let col = self
                .dc
                .cast::<ID2D1RenderTarget>()
                .ok()?
                .CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .ok()?;
            self.dc
                .CreateRadialGradientBrush(
                    &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: v2(center.0, center.1),
                        gradientOriginOffset: v2(0.0, 0.0),
                        radiusX: rx,
                        radiusY: ry,
                    },
                    None,
                    &col,
                )
                .ok()
        }
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        if col.a <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let q = radius.max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &b,
                )
            }
        }
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)], horizontal: bool) {
        if stops.is_empty() || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let q = radius.max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        let end = if horizontal {
            (a.right(), a.y)
        } else {
            (a.x, a.bottom())
        };
        if let Some(b) = self.gradient(stops, (a.x, a.y), end) {
            unsafe {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &b,
                )
            }
        }
    }
    /// Arbitrary-angle linear gradient fill clipped naturally inside rounded rectangle `a`.
    pub fn fill_linear_diag(
        &self,
        a: Rect,
        radius: f32,
        stops: &[(f32, Color)],
        start: (f32, f32),
        end: (f32, f32),
    ) {
        if stops.is_empty() || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let q = radius.max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.gradient(stops, start, end) {
            unsafe {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &b,
                )
            }
        }
    }
    /// Luminous radial gradient orb clipped smoothly to rounded rectangle `a` (Liquid Glassmorphism).
    pub fn fill_radial(
        &self,
        a: Rect,
        radius: f32,
        center: (f32, f32),
        rx: f32,
        ry: f32,
        stops: &[(f32, Color)],
    ) {
        if stops.is_empty() || a.w <= 0.0 || a.h <= 0.0 || rx <= 0.0 || ry <= 0.0 || !self.sees(a) {
            return;
        }
        let q = radius.max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.radial_gradient(stops, center, rx, ry) {
            unsafe {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &b,
                )
            }
        }
    }
    /// Tiles the cached 128×128 frosted micro-grain texture cleanly inside rounded rectangle `a`.
    pub fn fill_grain(&self, a: Rect, radius: f32, opacity: f32) {
        if opacity <= 0.001 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(&self.gfx.shared.grain) else {
            return;
        };
        let q = radius.max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_WRAP,
                extendModeY: D2D1_EXTEND_MODE_WRAP,
                interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            };
            let bp = D2D1_BRUSH_PROPERTIES {
                opacity: opacity.clamp(0.0, 0.35),
                transform: Matrix3x2::identity(),
            };
            if let Ok(br) = self.dc.CreateBitmapBrush(&img, Some(&props), Some(&bp)) {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &br,
                );
            }
        }
    }
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        if col.a <= 0.0 || width <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let a = a.inset(width / 2.0, width / 2.0);
        if a.w <= 0.0 || a.h <= 0.0 {
            return;
        }
        let q = (radius - width / 2.0).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe {
                self.dc.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &b,
                    width,
                    None,
                )
            }
        }
    }
    /// Directional multi-stop specular bevel stroke around rounded rectangle `a`.
    pub fn stroke_gradient(
        &self,
        a: Rect,
        radius: f32,
        width: f32,
        stops: &[(f32, Color)],
        start: (f32, f32),
        end: (f32, f32),
    ) {
        if stops.is_empty() || width <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let a = a.inset(width / 2.0, width / 2.0);
        if a.w <= 0.0 || a.h <= 0.0 {
            return;
        }
        let q = (radius - width / 2.0).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.gradient(stops, start, end) {
            unsafe {
                self.dc.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &b,
                    width,
                    None,
                )
            }
        }
    }
    /// 3D Volumetric feathered inner Fresnel rim bloom (gives flat cards real curved lens thickness
    /// while leaving the optical center crystal-clear, modeled on 3d-glass-ui.com & Liquid Glass).
    pub fn inner_fresnel_bloom(
        &self,
        a: Rect,
        radius: f32,
        depth: f32,
        top_col: Color,
        mid_col: Color,
        bot_col: Color,
    ) {
        if depth <= 0.5 || a.w <= 4.0 || a.h <= 4.0 || !self.sees(a) {
            return;
        }
        let max_d = depth.min(a.w * 0.32).min(a.h * 0.38);
        let rings = 6usize;
        for i in 0..rings {
            let t = i as f32 / rings as f32;
            let falloff = (1.0 - t).powi(2);
            let inset = 0.75 + t * max_d;
            let band_w = (max_d / rings as f32) * 1.45;
            let inner = a.inset(inset, inset);
            if inner.w <= 2.0 || inner.h <= 2.0 {
                break;
            }
            let q = (radius - inset).max(0.0).min(inner.w * 0.5).min(inner.h * 0.5);
            let stops = [
                (0.0, top_col.alpha((top_col.a * falloff).clamp(0.0, 0.85))),
                (0.45, mid_col.alpha((mid_col.a * falloff * 0.62).clamp(0.0, 0.65))),
                (1.0, bot_col.alpha((bot_col.a * falloff * 0.92).clamp(0.0, 0.85))),
            ];
            if let Some(b) = self.gradient(&stops, (inner.x, inner.y), (inner.x, inner.bottom())) {
                unsafe {
                    self.dc.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: r(inner),
                            radiusX: q,
                            radiusY: q,
                        },
                        &b,
                        band_w,
                        None,
                    );
                }
            }
        }
    }
    /// Pinpoint overhead studio specular light streak along top curved edge + subtle bottom bounce.
    pub fn specular_streak(&self, a: Rect, radius: f32, top_col: Color, bot_col: Color) {
        if a.w <= 16.0 || a.h <= 12.0 || !self.sees(a) {
            return;
        }
        let pad_x = (radius * 0.72).clamp(6.0, a.w * 0.25);
        let sw = (a.w - pad_x * 2.0).max(8.0);
        // Top studio specular glare streak (3d-glass-ui.com ::before)
        if top_col.a > 0.01 {
            let top_r = rect(a.x + pad_x, a.y + 0.6, sw, 1.5);
            self.fill_gradient(
                top_r,
                0.75,
                &[
                    (0.0, top_col.alpha(0.0)),
                    (0.28, top_col.alpha(top_col.a * 0.65)),
                    (0.50, top_col),
                    (0.72, top_col.alpha(top_col.a * 0.65)),
                    (1.0, top_col.alpha(0.0)),
                ],
                true,
            );
        }
        // Bottom counter-refraction bounce streak
        if bot_col.a > 0.01 {
            let bot_r = rect(a.x + pad_x, a.bottom() - 2.1, sw, 1.4);
            self.fill_gradient(
                bot_r,
                0.7,
                &[
                    (0.0, bot_col.alpha(0.0)),
                    (0.32, bot_col.alpha(bot_col.a * 0.6)),
                    (0.55, bot_col),
                    (0.78, bot_col.alpha(bot_col.a * 0.5)),
                    (1.0, bot_col.alpha(0.0)),
                ],
                true,
            );
        }
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        if col.a <= 0.0 || radius <= 0.0 {
            return;
        }
        if !self.sees(rect(x - radius, y - radius, radius * 2.0, radius * 2.0)) {
            return;
        }
        if let Some(b) = self.brush(col) {
            unsafe {
                self.dc.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: v2(x, y),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    &b,
                )
            }
        }
    }
    fn path(&self, build: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry1> {
        unsafe {
            let g = self.gfx.factory.CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            build(&s);
            s.Close().ok()?;
            Some(g)
        }
    }
    /// An arc from twelve o'clock, clockwise; `from` and `to` in 0..=1.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, x: f32, y: f32, radius: f32, width: f32, from: f32, to: f32, col: Color) {
        let len = (to - from).clamp(0.0, 1.0);
        if len <= 0.002 || radius <= 0.0 || width <= 0.0 {
            return;
        }
        if len >= 0.999 {
            if let Some(b) = self.brush(col) {
                unsafe {
                    self.dc.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: v2(x, y),
                            radiusX: radius,
                            radiusY: radius,
                        },
                        &b,
                        width,
                        None,
                    )
                }
            }
            return;
        }
        let at = |t: f32| {
            let (s, c) = (t * std::f32::consts::TAU).sin_cos();
            v2(x + radius * s, y - radius * c)
        };
        let g = self.path(|s| unsafe {
            s.BeginFigure(at(from), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: at(from + len),
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if len > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe {
                self.dc
                    .DrawGeometry(&g, &b, width, &self.gfx.shared.round)
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(
        &self,
        x: f32,
        y: f32,
        radius: f32,
        width: f32,
        value: f32,
        col: Color,
        track: Color,
    ) {
        self.arc(x, y, radius, width, 0.0, 1.0, track);
        self.arc(x, y, radius, width, 0.0, value.clamp(0.0, 1.0), col);
    }
    /// A smooth line through `values` (0..=1, left to right), optionally with a soft fill below.
    pub fn chart(&self, a: Rect, values: &[f32], width: f32, col: Color, fill: bool) {
        if values.len() < 2 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let step = a.w / (values.len() - 1) as f32;
        let p = |i: usize| {
            (
                a.x + i as f32 * step,
                a.bottom() - values[i].clamp(0.0, 1.0) * a.h,
            )
        };
        let curve = |s: &ID2D1GeometrySink| unsafe {
            for i in 1..values.len() {
                let (p0, p1) = (p(i - 1), p(i));
                let mx = (p0.0 + p1.0) / 2.0;
                s.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: v2(mx, p0.1),
                    point2: v2(mx, p1.1),
                    point3: v2(p1.0, p1.1),
                });
            }
        };
        if fill {
            let g = self.path(|s| unsafe {
                s.BeginFigure(v2(a.x, a.bottom()), D2D1_FIGURE_BEGIN_FILLED);
                s.AddLine(v2(p(0).0, p(0).1));
                curve(s);
                s.AddLine(v2(a.right(), a.bottom()));
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
            });
            if let (Some(g), Some(b)) = (
                g,
                self.gradient(
                    &[(0.0, col.alpha(col.a * 0.35)), (1.0, col.alpha(0.0))],
                    (a.x, a.y),
                    (a.x, a.bottom()),
                ),
            ) {
                unsafe { self.dc.FillGeometry(&g, &b, None) }
            }
        }
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(p(0).0, p(0).1), D2D1_FIGURE_BEGIN_HOLLOW);
            curve(s);
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe {
                self.dc
                    .DrawGeometry(&g, &b, width, &self.gfx.shared.round)
            }
        }
    }
    /// One line, vertically centred in `a`, ending with an ellipsis when it does not fit.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if s.is_empty() || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(t.color) else {
            return;
        };
        unsafe {
            let sh = &self.gfx.shared;
            let Ok(f) = sh.format(t.size, t.weight, t.align, t.wrap, false) else {
                return;
            };
            let utf: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = sh.dwrite.CreateTextLayout(&utf, &f, a.w, a.h) else {
                return;
            };
            let _ = l.SetTypography(
                &sh.tabular,
                DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: utf.len() as u32,
                },
            );
            self.dc.DrawTextLayout(
                v2(a.x, a.y),
                &l,
                &b,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.gfx.shared.measure(s, size, weight, None).0
    }
    /// How high the text gets when it is broken into lines of this width.
    pub fn height(&self, s: &str, size: f32, weight: u16, w: f32) -> f32 {
        self.gfx.shared.measure(s, size, weight, Some(w)).1
    }
    /// A glyph from the system icon font, centred in `a`.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        if size <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(col) else {
            return;
        };
        unsafe {
            let Ok(f) = self.gfx.shared.format(size, 400, Align::Center, false, true) else {
                return;
            };
            let mut buf = [0u16; 2];
            let grow = a.inset(-size, -size);
            self.dc.DrawText(
                glyph.encode_utf16(&mut buf),
                &f,
                &r(grow),
                &b,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    fn upload(&self, b: &Bitmap) -> Option<ID2D1Bitmap1> {
        if b.w == 0 || b.h == 0 {
            return None;
        }
        let dev_id = self.gfx.id;
        let gen = self.gfx.generation();
        if let Some((id, g, x)) = b.gpu.borrow().as_ref() {
            if *id == dev_id && *g == gen {
                return Some(x.clone());
            }
        }
        let made = unsafe {
            self.dc.CreateBitmap(
                D2D_SIZE_U {
                    width: b.w,
                    height: b.h,
                },
                Some(b.bgra.as_ptr() as _),
                b.w * 4,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )
        }
        .ok()?;
        *b.gpu.borrow_mut() = Some((dev_id, gen, made.clone()));
        Some(made)
    }
    /// The image covering `a` (cropped, never stretched), with rounded corners.
    pub fn image(&self, b: &Bitmap, a: Rect, radius: f32, opacity: f32) {
        if b.w == 0 || b.h == 0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else {
            return;
        };
        let q = radius.max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        let k = (a.w / b.w as f32).max(a.h / b.h as f32);
        let (w, h) = (b.w as f32 * k, b.h as f32 * k);
        let m = Matrix3x2 {
            M11: k,
            M12: 0.0,
            M21: 0.0,
            M22: k,
            M31: a.cx() - w / 2.0,
            M32: a.cy() - h / 2.0,
        };
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
            };
            let bp = D2D1_BRUSH_PROPERTIES {
                opacity,
                transform: m,
            };
            if let Ok(br) = self.dc.CreateBitmapBrush(&img, Some(&props), Some(&bp)) {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r(a),
                        radiusX: q,
                        radiusY: q,
                    },
                    &br,
                );
            }
        }
    }
    /// The whole image inside `a`, keeping its shape.
    pub fn image_fit(&self, b: &Bitmap, a: Rect, opacity: f32) {
        if b.w == 0 || b.h == 0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else {
            return;
        };
        let k = (a.w / b.w as f32).min(a.h / b.h as f32);
        let to = r(a.center(b.w as f32 * k, b.h as f32 * k));
        unsafe {
            self.dc.DrawBitmap(
                &img,
                Some(&to),
                opacity,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            )
        }
    }
    /// Draw inside `r` as if it were a painter of its own.
    pub fn inner(&mut self, r: Rect, draw: impl FnOnce(&mut Painter)) {
        let base = Matrix3x2 {
            M31: self.base.M31 + r.x * self.scale,
            M32: self.base.M32 + r.y * self.scale,
            ..self.base
        };
        let mut p = Painter::new(self.dc, self.gfx, base, self.scale, (r.w, r.h));
        p.seen = self.seen.offset(-r.x, -r.y);
        draw(&mut p);
        drop(p);
        unsafe { self.dc.SetTransform(&self.base) }
    }
    pub fn clip(&mut self, a: Rect) {
        unsafe {
            self.dc
                .PushAxisAlignedClip(&r(a), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        }
        self.clips.push(self.seen);
        let s = self.seen;
        let (x, y) = (s.x.max(a.x), s.y.max(a.y));
        self.seen = rect(
            x,
            y,
            (s.right().min(a.right()) - x).max(0.0),
            (s.bottom().min(a.bottom()) - y).max(0.0),
        );
    }
    pub fn unclip(&mut self) {
        if let Some(s) = self.clips.pop() {
            self.seen = s;
            unsafe { self.dc.PopAxisAlignedClip() }
        }
    }
    /// Black pixels of a rounded, blurred box: the shadow texture.
    pub(crate) fn raw(&self, w: u32, h: u32, bgra: &[u8]) {
        if w == 0 || h == 0 {
            return;
        }
        let b = Bitmap {
            w,
            h,
            bgra: bgra.to_vec(),
            gpu: RefCell::new(None),
        };
        if let Some(img) = self.upload(&b) {
            unsafe {
                self.dc.DrawBitmap(
                    &img,
                    Some(&r(rect(
                        0.0,
                        0.0,
                        w as f32 / self.scale,
                        h as f32 / self.scale,
                    ))),
                    1.0,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    None,
                    None,
                )
            }
        }
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        while !self.clips.is_empty() {
            self.unclip();
        }
    }
}
