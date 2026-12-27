//! Glaze v6.0 3D Volumetric Liquid Glassmorphism Engine — Flagship Liquid Pink, Pink Quartz,
//! Airy Vision Frost Light & 3D Fresnel Dark Glass.
//!
//! Optical pipeline synthesized directly from `3d-glass-ui.com`, your 3D Volumetric Inner-Glow
//! reference, Liquid Glass comparison, Curved Ice Lens reference, and Pink EPS Glassmorphism:
//! 1. Crystal-clear translucent lens center (driven by `cfg.glass.clarity`) over real GPU
//!    Gaussian blur + `1.85×` backdrop saturation boost so live desktop colors visibly refract.
//! 2. Volumetric `12–18 px` feathered inner Fresnel edge bloom (`inner_fresnel_bloom`) giving
//!    every taskbar island and modal physical curved 3D glass thickness.
//! 3. Rim-hugging chromatic dispersion caustics (Hot Magenta `#FF1E96` + Electric Cyan `#38BDF8`
//!    + Warm Coral `#FF8A4C` for Liquid Pink) concentrated along curved borders & corners.
//! 4. Pinpoint overhead studio specular glare streak (`specular_streak`) + bottom bounce line.
//! 5. Tactile `128×128` frosted micro-grain (`fill_grain`) + single directional chromatic rim.

use smooth_compose::Painter;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::rect;
use win10ui_core::config::{
    parse_hex_rgb, ColorPalettePreset, Config, GlassSurfaceStyle, ThemeMode,
};

/// 12 curated accent swatches selectable in Glaze Studio -> Appearance.
pub const ACCENT_SWATCHES: &[(&str, &str)] = &[
    ("Auto", ""),
    ("Hot Pink", "#FF2E97"),
    ("Orchid", "#C084FC"),
    ("Sky", "#38BDF8"),
    ("Cobalt", "#3B82F6"),
    ("Indigo", "#818CF8"),
    ("Rose", "#FB7185"),
    ("Coral", "#FF7A59"),
    ("Gold", "#FACC15"),
    ("Emerald", "#34D399"),
    ("Teal", "#2DD4BF"),
    ("Ice", "#E2E8F0"),
];

/// Reads Windows 10/11 AppsUseLightTheme registry key for `ThemeMode::AutoSystem`.
fn system_prefers_dark() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
    };
    let mut val: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut size),
        )
        .is_ok()
    };
    !ok || val == 0
}

pub fn build_glaze_palette(cfg: &Config, wallpaper_accent: Option<Color>) -> Palette {
    let dark = match cfg.glass.palette_preset {
        ColorPalettePreset::AutoWallpaper => match cfg.glass.mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::AutoSystem => system_prefers_dark(),
        },
        preset => !preset.is_light(),
    };

    let preset_accent = match cfg.glass.palette_preset {
        ColorPalettePreset::LiquidPink => rgb(0xFF2E97),
        ColorPalettePreset::PinkQuartz => rgb(0xDB2777),
        ColorPalettePreset::VisionFrost => rgb(0x2563EB),
        ColorPalettePreset::PearlMist => rgb(0xE11D48),
        ColorPalettePreset::MintGlacier => rgb(0x0D9488),
        ColorPalettePreset::NordicIce => rgb(0x4F46E5),
        ColorPalettePreset::ObsidianVision => rgb(0x38BDF8),
        ColorPalettePreset::CobaltPlasma => rgb(0x22D3EE),
        ColorPalettePreset::AuroraViolet => rgb(0xA78BFA),
        ColorPalettePreset::TealAbyss => rgb(0x2DD4BF),
        ColorPalettePreset::SmokedGraphite => rgb(0xE2E8F0),
        ColorPalettePreset::AutoWallpaper => wallpaper_accent.unwrap_or_else(|| rgb(0xFF2E97)),
    };

    // User's explicit Studio `glass.accent_override` ALWAYS takes precedence over profile overrides!
    let accent = cfg
        .glass
        .accent_override
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            cfg.active_profile_ref()
                .and_then(|p| p.accent_override.as_deref())
                .filter(|s| !s.trim().is_empty())
        })
        .and_then(parse_hex_rgb)
        .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
        .unwrap_or(preset_accent);

    let tint_strength = cfg.glass.tint_opacity.clamp(0.15, 0.92);
    let frost = cfg.glass.white_glass_frost.clamp(0.0, 1.0);
    // Clarity 0.0 = denser frost; 1.0 = crystal-clear 3D lens glass (3d-glass-ui.com!)
    let clarity = cfg.glass.clarity.clamp(0.0, 1.0);
    let mut p = Palette::new(dark, accent, tint_strength.max(0.32));

    let style_alpha_delta = match cfg.glass.surface_style {
        GlassSurfaceStyle::FrostedCrystal => 0.0,
        GlassSurfaceStyle::PureAcrylic => -0.08,
        GlassSurfaceStyle::VelvetMatte => 0.16,
        GlassSurfaceStyle::LiquidPrism => -0.06,
    };

    let custom_tint = cfg
        .glass
        .tint_override
        .as_deref()
        .and_then(parse_hex_rgb)
        .map(|(r, g, b)| Color { r, g, b, a: 1.0 });

    if !dark {
        // Crystal-Clear Airy 3D Light Glass (Pink Quartz / Vision Frost):
        // High optical clarity so desktop colors shine softly through while volumetric white
        // Fresnel rim glow prevents any battleship-grey muddiness over dark apps!
        let clarity_drop = clarity * 0.20;
        let top_a = (0.58 + tint_strength * 0.24 - clarity_drop + style_alpha_delta).clamp(0.46, 0.84);
        let bot_a = (0.50 + tint_strength * 0.22 - clarity_drop + style_alpha_delta).clamp(0.40, 0.78);

        let (top_c, bot_c, solid_c, ink_c) = if let Some(ct) = custom_tint {
            (
                ct.mix(Color::WHITE, 0.76).alpha(top_a),
                ct.mix(Color::WHITE, 0.66).alpha(bot_a),
                ct.mix(Color::WHITE, 0.84),
                rgb(0x0F172A),
            )
        } else {
            match cfg.glass.palette_preset {
                ColorPalettePreset::PinkQuartz => (
                    Color { r: 1.0, g: 0.96, b: 0.99, a: top_a },
                    Color { r: 0.97, g: 0.92, b: 0.985, a: bot_a },
                    rgb(0xFCF1F8),
                    rgb(0x160726),
                ),
                ColorPalettePreset::PearlMist => (
                    Color { r: 1.0, g: 0.97, b: 0.97, a: top_a },
                    Color { r: 0.98, g: 0.94, b: 0.96, a: bot_a },
                    rgb(0xFDF4F6),
                    rgb(0x1B1020),
                ),
                ColorPalettePreset::MintGlacier => (
                    Color { r: 0.95, g: 1.0, b: 0.99, a: top_a },
                    Color { r: 0.89, g: 0.98, b: 0.97, a: bot_a },
                    rgb(0xEEFCF9),
                    rgb(0x091F24),
                ),
                ColorPalettePreset::NordicIce => (
                    Color { r: 0.95, g: 0.97, b: 1.0, a: top_a },
                    Color { r: 0.90, g: 0.94, b: 1.0, a: bot_a },
                    rgb(0xEFF4FF),
                    rgb(0x0D1530),
                ),
                _ => (
                    Color { r: 0.985, g: 0.994, b: 1.0, a: top_a },
                    Color { r: 0.935, g: 0.965, b: 1.0, a: bot_a },
                    rgb(0xF5F8FF),
                    rgb(0x0A1224),
                ),
            }
        };

        p.tint = (top_c, bot_c);
        p.solid = solid_c;
        p.rim = Color::WHITE.alpha((0.92 + frost * 0.08).clamp(0.82, 1.0));
        p.card = Color::WHITE.alpha(0.44);
        p.raised = Color::WHITE.alpha(0.76);
        p.well = Color { r: 0.08, g: 0.06, b: 0.16, a: 0.06 };
        p.track = Color { r: 0.08, g: 0.06, b: 0.16, a: 0.14 };
        p.line = Color { r: 0.10, g: 0.09, b: 0.22, a: 0.12 };
        p.glow = Color { r: 0.12, g: 0.08, b: 0.24, a: 0.06 };
        p.text = ink_c;
        p.dim = ink_c.alpha(0.78);
        p.faint = ink_c.alpha(0.58);
    } else {
        // 3D Crystal-Clear Dark Liquid Glass (Liquid Pink / Cobalt 3D / Obsidian Vision):
        // Translucent optical center (`0.30..0.48` at default clarity) so blurred desktop colors
        // glow through like real curved glass, while strong volumetric Fresnel rim bloom defines form!
        let clarity_drop = clarity * 0.24;
        let top_a = (0.38 + tint_strength * 0.36 - clarity_drop + style_alpha_delta).clamp(0.28, 0.78);
        let bot_a = (0.32 + tint_strength * 0.34 - clarity_drop + style_alpha_delta).clamp(0.24, 0.72);

        let (top_c, bot_c, solid_c, rim_col) = if let Some(ct) = custom_tint {
            (
                ct.mix(Color::BLACK, 0.56).alpha(top_a),
                ct.mix(Color::BLACK, 0.68).alpha(bot_a),
                ct.mix(Color::BLACK, 0.72),
                ct.mix(Color::WHITE, 0.70),
            )
        } else {
            match cfg.glass.palette_preset {
                ColorPalettePreset::LiquidPink => (
                    // Translucent deep cosmic-violet lens matching your Pink EPS reference
                    Color { r: 0.11, g: 0.032, b: 0.19, a: top_a },
                    Color { r: 0.06, g: 0.018, b: 0.13, a: bot_a },
                    rgb(0x160728),
                    rgb(0xFFA8DA),
                ),
                ColorPalettePreset::CobaltPlasma => (
                    // Volumetric deep sapphire glass matching uploaded_media_0!
                    Color { r: 0.035, g: 0.095, b: 0.32, a: top_a },
                    Color { r: 0.020, g: 0.055, b: 0.22, a: bot_a },
                    rgb(0x08153C),
                    rgb(0x7DD3FC),
                ),
                ColorPalettePreset::AuroraViolet => (
                    Color { r: 0.09, g: 0.05, b: 0.22, a: top_a },
                    Color { r: 0.045, g: 0.038, b: 0.14, a: bot_a },
                    rgb(0x110C26),
                    rgb(0xDDD6FE),
                ),
                ColorPalettePreset::TealAbyss => (
                    Color { r: 0.025, g: 0.135, b: 0.175, a: top_a },
                    Color { r: 0.015, g: 0.085, b: 0.120, a: bot_a },
                    rgb(0x071C22),
                    rgb(0x99F6E4),
                ),
                ColorPalettePreset::SmokedGraphite => (
                    Color { r: 0.11, g: 0.11, b: 0.13, a: top_a },
                    Color { r: 0.07, g: 0.072, b: 0.09, a: bot_a },
                    rgb(0x1A1A1E),
                    Color::WHITE,
                ),
                _ => (
                    Color { r: 0.06, g: 0.075, b: 0.12, a: top_a },
                    Color { r: 0.035, g: 0.045, b: 0.08, a: bot_a },
                    rgb(0x0E121B),
                    Color::WHITE,
                ),
            }
        };

        p.tint = (top_c, bot_c);
        p.solid = solid_c;
        let rim_a = (cfg.glass.rim_opacity + frost * 0.24).clamp(0.40, 0.94);
        p.rim = rim_col.alpha(rim_a);
        // Ultra-sheer inner pills so nested controls feel carved inside glass, never boxed slabs
        p.card = Color { r: 1.0, g: 0.97, b: 1.0, a: 0.09 + frost * 0.02 };
        p.raised = Color { r: 1.0, g: 0.97, b: 1.0, a: 0.18 + frost * 0.03 };
        p.well = Color { r: 0.02, g: 0.01, b: 0.06, a: 0.28 };
        p.track = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.18 };
        p.line = Color { r: 1.0, g: 0.96, b: 1.0, a: 0.14 };
        p.glow = Color::WHITE.alpha(0.10);
        p.text = Color::WHITE;
        p.dim = Color { r: 0.96, g: 0.93, b: 0.98, a: 0.88 };
        p.faint = Color { r: 0.90, g: 0.85, b: 0.95, a: 0.68 };
    }
    p
}

/// Returns the 3 harmonious rim-refracting caustic colors `(hero_rim, cool_corner, warm_corner)`
/// for each Glaze v6.0 3D Glassmorphism theme preset.
fn preset_orb_colors(preset: ColorPalettePreset, pal: Palette) -> (Color, Color, Color) {
    match preset {
        // Exact Pink EPS Liquid Glass recipe: Hot Magenta + Electric Cyan corner + Warm Sunset Coral
        ColorPalettePreset::LiquidPink => (rgb(0xFF1E96), rgb(0x38BDF8), rgb(0xFF8A4C)),
        ColorPalettePreset::PinkQuartz => (rgb(0xFF66B5), rgb(0x60A5FA), rgb(0xC084FC)),
        ColorPalettePreset::VisionFrost => (rgb(0x60A5FA), rgb(0xC4B5FD), rgb(0xF9A8D4)),
        ColorPalettePreset::PearlMist => (rgb(0xFDA4AF), rgb(0xFDE68A), rgb(0xF472B6)),
        ColorPalettePreset::MintGlacier => (rgb(0x2DD4BF), rgb(0x67E8F9), rgb(0x86EFAC)),
        ColorPalettePreset::NordicIce => (rgb(0x818CF8), rgb(0x38BDF8), rgb(0xC4B5FD)),
        ColorPalettePreset::ObsidianVision => (rgb(0x818CF8), rgb(0x38BDF8), rgb(0xA855F7)),
        // Exact uploaded_media_0 Cobalt 3D Glass: Electric Cyan + Neon Sky + Violet
        ColorPalettePreset::CobaltPlasma => (rgb(0x38BDF8), rgb(0x22D3EE), rgb(0x818CF8)),
        ColorPalettePreset::AuroraViolet => (rgb(0xA855F7), rgb(0x38BDF8), rgb(0xF472B6)),
        ColorPalettePreset::TealAbyss => (rgb(0x14B8A6), rgb(0x38BDF8), rgb(0x2DD4BF)),
        ColorPalettePreset::SmokedGraphite => (rgb(0xE2E8F0), rgb(0x94A3B8), rgb(0xCBD5E1)),
        ColorPalettePreset::AutoWallpaper => {
            let (h, s, l) = pal.accent.hsl();
            let c2 = Color::from_hsl((h + 45.0) % 360.0, s.clamp(0.55, 0.9), l.clamp(0.52, 0.68));
            let c3 = Color::from_hsl((h + 315.0) % 360.0, s.clamp(0.55, 0.9), l.clamp(0.55, 0.70));
            (pal.accent, c2, c3)
        }
    }
}

/// Paints Glaze v6.0's 6-Layer **3D Volumetric Liquid Glassmorphism** surface:
/// 1. Rim-hugging chromatic caustic refraction orbs (leaves center clear & glassy!)
/// 2. Optional user custom 2-stop diagonal wash
/// 3. Volumetric 12–18 px feathered inner Fresnel bloom (`inner_fresnel_bloom`)
/// 4. Subtle curved glass lens reflection sheen (`fill_linear_diag`)
/// 5. Tactile 128×128 frosted micro-grain (`fill_grain`)
/// 6. Pinpoint studio specular glare streak (`specular_streak`) + directional chromatic bevel rim
pub fn paint_crystal_chrome_cfg(
    p: &mut Painter,
    w: f32,
    h: f32,
    radius: f32,
    pal: Palette,
    cfg: &Config,
) {
    let area = rect(0.0, 0.0, w, h);
    let frost = cfg.glass.white_glass_frost.clamp(0.0, 1.0);
    let orb_glow = cfg.glass.orb_glow.clamp(0.0, 1.0);
    let clarity = cfg.glass.clarity.clamp(0.0, 1.0);
    let (orb_hero, orb_cool, orb_warm) = preset_orb_colors(cfg.glass.palette_preset, pal);
    let is_compact_bar = h <= 76.0;
    let is_pink = matches!(
        cfg.glass.palette_preset,
        ColorPalettePreset::LiquidPink | ColorPalettePreset::PinkQuartz
    );
    let is_neutral = matches!(cfg.glass.palette_preset, ColorPalettePreset::SmokedGraphite);

    // 1. Rim-Hugging Subsurface Caustic Refraction Orbs (pushed toward perimeter & corners so the
    //    center stays crystal-clear like uploaded_media_4 & Liquid Glass col 5!)
    if orb_glow > 0.02 && !matches!(cfg.glass.surface_style, GlassSurfaceStyle::VelvetMatte) {
        let style_boost = match cfg.glass.surface_style {
            GlassSurfaceStyle::LiquidPrism => 1.24,
            GlassSurfaceStyle::FrostedCrystal => 1.04,
            GlassSurfaceStyle::PureAcrylic => 0.78,
            GlassSurfaceStyle::VelvetMatte => 0.0,
        };
        let base_a = if pal.dark {
            if is_pink {
                0.44
            } else if is_neutral {
                0.14
            } else {
                0.30
            }
        } else if is_pink {
            0.34
        } else {
            0.22
        } * orb_glow
            * style_boost;

        let rx_main = (w * 0.48).max(46.0);
        let ry_main = (h * if is_compact_bar { 1.05 } else { 0.48 }).max(38.0);

        // Hero top-right hot-magenta / theme caustic hugging the upper-right rim
        p.fill_radial(
            area,
            radius,
            (w * 0.88, h * if is_compact_bar { 0.14 } else { 0.08 }),
            rx_main,
            ry_main,
            &[
                (0.0, orb_hero.alpha(base_a.clamp(0.0, 0.56))),
                (0.48, orb_hero.alpha((base_a * 0.36).clamp(0.0, 0.24))),
                (1.0, orb_hero.alpha(0.0)),
            ],
        );

        // Top-left electric cyan corner refraction (signature cyan glass gleam of uploaded_media_4!)
        p.fill_radial(
            area,
            radius,
            (w * 0.06, h * 0.06),
            (w * 0.36).max(36.0),
            (h * if is_compact_bar { 0.90 } else { 0.36 }).max(30.0),
            &[
                (0.0, orb_cool.alpha((base_a * 0.82).clamp(0.0, 0.44))),
                (0.50, orb_cool.alpha((base_a * 0.24).clamp(0.0, 0.16))),
                (1.0, orb_cool.alpha(0.0)),
            ],
        );

        // Bottom-right warm sunset coral / magenta refraction rim
        p.fill_radial(
            area,
            radius,
            (w * 0.92, h * 0.95),
            (w * 0.40).max(40.0),
            (h * if is_compact_bar { 0.95 } else { 0.40 }).max(34.0),
            &[
                (0.0, orb_warm.alpha((base_a * 0.80).clamp(0.0, 0.42))),
                (0.52, orb_hero.alpha((base_a * 0.26).clamp(0.0, 0.16))),
                (1.0, orb_warm.alpha(0.0)),
            ],
        );

        if !is_compact_bar && is_pink {
            // Lower-left orchid corner glow for large modals (exact uploaded_media_4 corner framing)
            p.fill_radial(
                area,
                radius,
                (w * 0.08, h * 0.94),
                (w * 0.32).max(44.0),
                (h * 0.30).max(44.0),
                &[
                    (0.0, rgb(0xA855F7).alpha((base_a * 0.72).clamp(0.0, 0.34))),
                    (1.0, rgb(0xA855F7).alpha(0.0)),
                ],
            );
        }
    }

    // 2. Optional user-configured custom 2-stop color wash
    if cfg.glass.gradient_enabled
        && (!cfg.glass.gradient_start.trim().is_empty() || !cfg.glass.gradient_end.trim().is_empty())
    {
        let c0 = parse_hex_rgb(&cfg.glass.gradient_start)
            .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
            .unwrap_or(orb_hero);
        let c1 = parse_hex_rgb(&cfg.glass.gradient_end)
            .map(|(r, g, b)| Color { r, g, b, a: 1.0 })
            .unwrap_or(orb_cool);
        let str_a = if pal.dark {
            cfg.glass.gradient_strength.clamp(0.04, 0.32)
        } else {
            (cfg.glass.gradient_strength * 0.50).clamp(0.03, 0.18)
        };
        p.fill_linear_diag(
            area,
            radius,
            &[(0.0, c0.alpha(str_a)), (1.0, c1.alpha(str_a * 0.75))],
            (0.0, 0.0),
            (w, h),
        );
    }

    // 3. VOLUMETRIC 3D INNER FRESNEL BLOOM (12–18 px feathered inward light halo — THE signature
    //    3D glass depth cue from uploaded_media_0, uploaded_media_2, and 3d-glass-ui.com!)
    if !matches!(cfg.glass.surface_style, GlassSurfaceStyle::VelvetMatte) {
        let fresnel_depth = if is_compact_bar { 10.5 } else { 16.5 };
        let f_boost = 0.72 + clarity * 0.40;
        let (f_top, f_mid, f_bot) = if pal.dark {
            let hi = (0.20 + frost * 0.14) * f_boost;
            let bot_c = if is_pink {
                orb_hero.mix(Color::WHITE, 0.25)
            } else {
                orb_cool.mix(Color::WHITE, 0.35)
            };
            (
                Color::WHITE.alpha(hi.clamp(0.10, 0.38)),
                orb_cool.mix(Color::WHITE, 0.45).alpha((hi * 0.55).clamp(0.05, 0.22)),
                bot_c.alpha((hi * 0.92).clamp(0.10, 0.36)),
            )
        } else {
            // Pure luminous curved ice-glass inner bloom (matches uploaded_media_2 & Liquid Glass!)
            let hi = (0.48 + frost * 0.22) * f_boost;
            let bot_c = if is_pink {
                orb_hero.mix(Color::WHITE, 0.55)
            } else {
                Color::WHITE
            };
            (
                Color::WHITE.alpha(hi.clamp(0.30, 0.74)),
                orb_cool.mix(Color::WHITE, 0.75).alpha((hi * 0.42).clamp(0.14, 0.36)),
                bot_c.alpha((hi * 0.86).clamp(0.26, 0.68)),
            )
        };
        p.inner_fresnel_bloom(area, radius, fresnel_depth, f_top, f_mid, f_bot);
    }

    // 4. Delicate Curved Glass Surface Reflection Sheen (top-left studio highlight)
    let top_sheen = match cfg.glass.surface_style {
        GlassSurfaceStyle::VelvetMatte => if pal.dark { 0.04 } else { 0.16 },
        GlassSurfaceStyle::PureAcrylic => if pal.dark { 0.12 } else { 0.28 },
        GlassSurfaceStyle::LiquidPrism => if pal.dark { 0.20 + frost * 0.10 } else { 0.46 + frost * 0.16 },
        GlassSurfaceStyle::FrostedCrystal => if pal.dark { 0.15 + frost * 0.08 } else { 0.38 + frost * 0.14 },
    };
    p.fill_linear_diag(
        area,
        radius,
        &[
            (0.0, Color::WHITE.alpha(top_sheen.clamp(0.0, 0.66))),
            (0.24, Color::WHITE.alpha((top_sheen * 0.18).clamp(0.0, 0.16))),
            (0.76, Color::WHITE.alpha(0.0)),
            (
                1.0,
                orb_hero.alpha(if pal.dark { 0.07 + frost * 0.04 } else { 0.05 }),
            ),
        ],
        (0.0, 0.0),
        (w * 0.32, h),
    );

    // 5. Tactile Frosted Micro-Grain Texture (keeps clear glass looking like real optical crystal)
    let grain_a = match cfg.glass.surface_style {
        GlassSurfaceStyle::VelvetMatte => 0.018,
        GlassSurfaceStyle::PureAcrylic => 0.020,
        GlassSurfaceStyle::FrostedCrystal => 0.024 + (1.0 - clarity) * 0.014,
        GlassSurfaceStyle::LiquidPrism => 0.020 + (1.0 - clarity) * 0.010,
    };
    p.fill_grain(area, radius, grain_a);

    // 6. Pinpoint Studio Specular Glare Streak (`3d-glass-ui.com` ::before/::after) + Single Chromatic Rim
    let streak_top = Color::WHITE.alpha(if pal.dark {
        (0.55 + frost * 0.32).clamp(0.35, 0.90)
    } else {
        (0.82 + frost * 0.16).clamp(0.65, 0.98)
    });
    let streak_bot = if pal.dark {
        orb_hero.mix(Color::WHITE, 0.50).alpha((0.40 + frost * 0.28).clamp(0.25, 0.72))
    } else {
        Color::WHITE.alpha((0.68 + frost * 0.20).clamp(0.50, 0.90))
    };
    p.specular_streak(area, radius, streak_top, streak_bot);

    let rim_w = cfg.glass.rim_thickness.clamp(0.85, 2.25);
    let rim_hi = if pal.dark {
        (0.56 + frost * 0.34).clamp(0.42, 0.94)
    } else {
        (0.88 + frost * 0.12).clamp(0.78, 1.0)
    };
    let rim_mid = if pal.dark { rim_hi * 0.32 } else { rim_hi * 0.48 };
    let rim_lo = if pal.dark { rim_hi * 0.68 } else { rim_hi * 0.72 };
    p.stroke_gradient(
        area,
        radius,
        rim_w,
        &[
            (0.0, Color::WHITE.alpha(rim_hi)),
            (0.26, orb_cool.mix(Color::WHITE, 0.50).alpha(rim_hi * 0.76)),
            (0.54, pal.rim.alpha(rim_mid)),
            (0.82, orb_hero.mix(Color::WHITE, 0.35).alpha(rim_lo)),
            (1.0, orb_warm.mix(Color::WHITE, 0.40).alpha(rim_lo * 0.92)),
        ],
        (0.0, 0.0),
        (w, h),
    );
}

/// Convenience wrapper for surfaces without full `Config` access.
#[allow(dead_code)]
pub fn paint_crystal_chrome(p: &mut Painter, w: f32, h: f32, radius: f32, pal: Palette, frost: f32) {
    let mut cfg = Config::default();
    cfg.glass.white_glass_frost = frost;
    cfg.glass.palette_preset = if pal.dark {
        ColorPalettePreset::LiquidPink
    } else {
        ColorPalettePreset::PinkQuartz
    };
    paint_crystal_chrome_cfg(p, w, h, radius, pal, &cfg);
}
