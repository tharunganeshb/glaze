//! Glaze v3.0 Frosted Crystal, Pure Acrylic, Velvet Matte & Liquid Prism theme & gradient engine.
//!
//! Features 8 curated color palettes (Crystal White, Obsidian Glass, Aurora Slate, Rose Quartz,
//! Emerald Mist, Amber Dusk, Nordic Ice, Auto Wallpaper), 4 distinct glass surface styles,
//! optional custom 2-stop color gradient washes, and blue-tinted neutral inks.

use smooth_compose::Painter;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::rect;
use win10ui_core::config::{
    parse_hex_rgb, ColorPalettePreset, Config, GlassSurfaceStyle, ThemeMode,
};

pub fn build_glaze_palette(cfg: &Config, wallpaper_accent: Option<Color>) -> Palette {
    let dark = match cfg.glass.palette_preset {
        ColorPalettePreset::CrystalWhite | ColorPalettePreset::NordicIce => false,
        _ => !matches!(cfg.glass.mode, ThemeMode::Light),
    };

    let preset_accent = match cfg.glass.palette_preset {
        ColorPalettePreset::CrystalWhite => rgb(0x0284C7),
        ColorPalettePreset::NordicIce => rgb(0x4F46E5),
        ColorPalettePreset::ObsidianGlass => rgb(0x38BDF8),
        ColorPalettePreset::AuroraSlate => rgb(0x818CF8),
        ColorPalettePreset::RoseQuartz => rgb(0xF472B6),
        ColorPalettePreset::EmeraldMist => rgb(0x34D399),
        ColorPalettePreset::AmberDusk => rgb(0xF59E0B),
        ColorPalettePreset::AutoWallpaper => wallpaper_accent.unwrap_or_else(|| rgb(0x38BDF8)),
    };

    let accent = cfg
        .active_profile_ref()
        .and_then(|p| p.accent_override.as_deref())
        .or(cfg.glass.accent_override.as_deref())
        .and_then(parse_hex_rgb)
        .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
        .unwrap_or(preset_accent);

    let mut p = Palette::new(dark, accent, cfg.glass.tint_opacity);
    let frost = cfg.glass.white_glass_frost.clamp(0.0, 1.0);

    let style_alpha_delta = match cfg.glass.surface_style {
        GlassSurfaceStyle::FrostedCrystal => 0.0,
        GlassSurfaceStyle::PureAcrylic => -0.10,
        GlassSurfaceStyle::VelvetMatte => 0.14,
        GlassSurfaceStyle::LiquidPrism => -0.04,
    };

    if !dark {
        let top_a = (0.48 + frost * 0.18 + style_alpha_delta).clamp(0.36, 0.84);
        let bot_a = (0.40 + frost * 0.16 + style_alpha_delta).clamp(0.30, 0.78);
        let is_nordic = matches!(cfg.glass.palette_preset, ColorPalettePreset::NordicIce);
        p.tint = if is_nordic {
            (
                Color { r: 0.93, g: 0.96, b: 1.0, a: top_a },
                Color { r: 0.86, g: 0.91, b: 0.99, a: bot_a },
            )
        } else {
            (
                Color { r: 0.98, g: 0.99, b: 1.0, a: top_a },
                Color { r: 0.92, g: 0.95, b: 0.99, a: bot_a },
            )
        };
        p.solid = Color { r: 0.95, g: 0.97, b: 0.995, a: 1.0 };
        p.rim = Color::WHITE.alpha(0.92);
        p.card = Color::WHITE.alpha(0.48);
        p.raised = Color::WHITE.alpha(0.72);
        p.well = Color { r: 0.07, g: 0.11, b: 0.21, a: 0.07 };
        p.track = Color { r: 0.07, g: 0.11, b: 0.21, a: 0.13 };
        p.line = Color::WHITE.alpha(0.50);
        // Slightly blue-tinted slate ink (never pure flat gray)
        p.text = rgb(0x0B1324);
        p.dim = Color { r: 0.11, g: 0.16, b: 0.28, a: 0.76 };
        p.faint = Color { r: 0.16, g: 0.22, b: 0.36, a: 0.56 };
    } else {
        let rim_a = (cfg.glass.rim_opacity + frost * 0.16).clamp(0.12, 0.52);
        p.rim = Color::WHITE.alpha(rim_a);
        p.card = Color { r: 0.92, g: 0.95, b: 1.0, a: 0.07 + frost * 0.02 };
        p.raised = Color { r: 0.92, g: 0.96, b: 1.0, a: 0.14 + frost * 0.04 };
        p.well = Color { r: 0.04, g: 0.07, b: 0.14, a: 0.32 };
    }
    p
}

/// Paints Glaze v3.0 surface chrome (Frosted Crystal / Pure Acrylic / Velvet Matte / Liquid Prism)
/// plus optional custom 2-stop color gradient wash.
pub fn paint_crystal_chrome_cfg(
    p: &mut Painter,
    w: f32,
    h: f32,
    radius: f32,
    pal: Palette,
    cfg: &Config,
) {
    let frost = cfg.glass.white_glass_frost.clamp(0.0, 1.0);

    // Optional user-configured 2-stop gradient wash
    if cfg.glass.gradient_enabled {
        let c0 = parse_hex_rgb(&cfg.glass.gradient_start)
            .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
            .unwrap_or(pal.accent);
        let c1 = parse_hex_rgb(&cfg.glass.gradient_end)
            .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
            .unwrap_or_else(|| rgb(0x818CF8));
        let str_a = cfg.glass.gradient_strength.clamp(0.05, 0.45);
        p.fill_gradient(
            rect(0.0, 0.0, w, h),
            radius,
            &[(0.0, c0.alpha(str_a)), (1.0, c1.alpha(str_a * 0.85))],
            true,
        );
    }

    match cfg.glass.surface_style {
        GlassSurfaceStyle::VelvetMatte => {
            // Subtle quiet edge ring only — no specular highlight
            let edge_a = if pal.dark { 0.12 } else { 0.65 };
            p.stroke(
                rect(0.5, 0.5, w - 1.0, h - 1.0),
                (radius - 0.5).max(1.0),
                1.0,
                Color::WHITE.alpha(edge_a),
            );
        }
        GlassSurfaceStyle::PureAcrylic => {
            let sheen_top = if pal.dark { 0.06 } else { 0.30 };
            p.fill_gradient(
                rect(0.0, 0.0, w, (h * 0.24).clamp(18.0, 56.0)),
                radius,
                &[(0.0, Color::WHITE.alpha(sheen_top)), (1.0, Color::WHITE.alpha(0.0))],
                false,
            );
            let edge_a = if pal.dark { 0.14 } else { 0.72 };
            p.stroke(
                rect(0.5, 0.5, w - 1.0, h - 1.0),
                (radius - 0.5).max(1.0),
                1.0,
                Color::WHITE.alpha(edge_a),
            );
        }
        GlassSurfaceStyle::LiquidPrism => {
            let sheen_top = if pal.dark { 0.14 + frost * 0.12 } else { 0.62 + frost * 0.22 };
            p.fill_gradient(
                rect(0.0, 0.0, w, (h * 0.36).clamp(26.0, 92.0)),
                radius,
                &[(0.0, Color::WHITE.alpha(sheen_top.clamp(0.0, 0.90))), (1.0, Color::WHITE.alpha(0.0))],
                false,
            );
            // Chromatic prism dual-edge accent along top & bottom
            let bar_w = (w * 0.36).clamp(36.0, 160.0);
            p.fill_gradient(
                rect((w - bar_w) * 0.5, 1.0, bar_w, 2.2),
                1.1,
                &[
                    (0.0, pal.accent.alpha(0.0)),
                    (0.35, pal.accent.alpha(0.90)),
                    (0.65, rgb(0xF472B6).alpha(0.75)),
                    (1.0, pal.accent.alpha(0.0)),
                ],
                true,
            );
            let edge_a = if pal.dark { 0.24 + frost * 0.16 } else { 0.88 };
            p.stroke(
                rect(0.5, 0.5, w - 1.0, h - 1.0),
                (radius - 0.5).max(1.0),
                1.0,
                Color::WHITE.alpha(edge_a.clamp(0.0, 0.95)),
            );
        }
        GlassSurfaceStyle::FrostedCrystal => {
            paint_crystal_chrome(p, w, h, radius, pal, frost);
        }
    }
}

/// Paints Glaze's signature Frosted Crystal Prism sheen + bright top edge highlight + crisp border.
pub fn paint_crystal_chrome(p: &mut Painter, w: f32, h: f32, radius: f32, pal: Palette, frost: f32) {
    let sheen_top = if pal.dark {
        0.10 + frost * 0.10
    } else {
        0.52 + frost * 0.26
    };
    p.fill_gradient(
        rect(0.0, 0.0, w, (h * 0.32).clamp(24.0, 84.0)),
        radius,
        &[(0.0, Color::WHITE.alpha(sheen_top.clamp(0.0, 0.85))), (1.0, Color::WHITE.alpha(0.0))],
        false,
    );
    let edge_a = if pal.dark { 0.18 + frost * 0.14 } else { 0.82 };
    p.stroke(
        rect(0.5, 0.5, w - 1.0, h - 1.0),
        (radius - 0.5).max(1.0),
        1.0,
        Color::WHITE.alpha(edge_a.clamp(0.0, 0.95)),
    );
    let bar_w = (w * 0.22).clamp(28.0, 110.0);
    p.fill_gradient(
        rect((w - bar_w) * 0.5, 1.0, bar_w, 2.0),
        1.0,
        &[
            (0.0, pal.accent.alpha(0.0)),
            (0.5, pal.accent.alpha(if pal.dark { 0.85 } else { 0.70 })),
            (1.0, pal.accent.alpha(0.0)),
        ],
        true,
    );
}
