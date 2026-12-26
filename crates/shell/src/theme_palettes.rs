//! Glaze v2.0 Frosted Crystal Prism theme & palette engine.
//!
//! Provides Luminous White Glassmorphism (Crystal White / Light Mode),
//! Obsidian Dark Glass, 6 curated color palettes, and adaptive wallpaper tinting.

use smooth_compose::Painter;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::rect;
use win10ui_core::config::{parse_hex_rgb, ColorPalettePreset, Config, ThemeMode};

pub fn build_glaze_palette(cfg: &Config, wallpaper_accent: Option<Color>) -> Palette {
    let dark = match cfg.glass.palette_preset {
        ColorPalettePreset::CrystalWhite => false,
        _ => !matches!(cfg.glass.mode, ThemeMode::Light),
    };

    let preset_accent = match cfg.glass.palette_preset {
        ColorPalettePreset::CrystalWhite => rgb(0x0284C7),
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

    if !dark {
        // Signature Glaze Luminous White Glassmorphism:
        // Airy frosted alabaster-crystal translucency so wallpaper aurora breathes gently through,
        // paired with bright white specular sheen and high-contrast slate ink.
        let top_a = (0.48 + frost * 0.18).clamp(0.42, 0.74);
        let bot_a = (0.40 + frost * 0.16).clamp(0.36, 0.68);
        p.tint = (
            Color { r: 0.98, g: 0.99, b: 1.0, a: top_a },
            Color { r: 0.92, g: 0.95, b: 0.99, a: bot_a },
        );
        p.solid = Color { r: 0.95, g: 0.97, b: 0.995, a: 1.0 };
        p.rim = Color::WHITE.alpha(0.92);
        p.card = Color::WHITE.alpha(0.48);
        p.raised = Color::WHITE.alpha(0.72);
        p.well = Color { r: 0.08, g: 0.12, b: 0.22, a: 0.08 };
        p.track = Color { r: 0.08, g: 0.12, b: 0.22, a: 0.14 };
        p.line = Color::WHITE.alpha(0.52);
        p.text = rgb(0x0B1220);
        p.dim = Color { r: 0.10, g: 0.15, b: 0.26, a: 0.78 };
        p.faint = Color { r: 0.15, g: 0.21, b: 0.34, a: 0.56 };
    } else {
        // Luminous white crystal highlight rim even in dark glassmorphism mode
        let rim_a = (cfg.glass.rim_opacity + frost * 0.18).clamp(0.14, 0.55);
        p.rim = Color::WHITE.alpha(rim_a);
        p.card = Color::WHITE.alpha(0.075 + frost * 0.025);
        p.raised = Color::WHITE.alpha(0.15 + frost * 0.04);
    }
    p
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
    // Crisp luminous outer glass rim (white crystal edge)
    let edge_a = if pal.dark { 0.18 + frost * 0.14 } else { 0.82 };
    p.stroke(
        rect(0.5, 0.5, w - 1.0, h - 1.0),
        (radius - 0.5).max(1.0),
        1.0,
        Color::WHITE.alpha(edge_a.clamp(0.0, 0.95)),
    );
    // Subtle Glaze accent prism hair-line centered along the top edge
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
