#![windows_subsystem = "windows"]
//! Entry point for `glaze.exe` (Glaze v5.0 — Liquid Glassmorphism Shell for Windows 10 & 11, GPL-3.0).
//!
//! Glaze v5.0 startup & safety guarantees:
//! 1. Calls `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` on LINE 1 before ANY CLI branch,
//!    `--probe`, `--guard`, `--restore`, or monitor query (fixes HiDPI work-area virtualization).
//! 2. Refuses to hide Windows taskbar if `--guard` fails to spawn.
//! 3. Signals `Local\GlazeWin10CleanExitEvent` on clean shutdown before restoring taskbar ONCE,
//!    eliminating the 3× clean-exit race that disabled Windows Auto-Hide.
//! 4. Appends timestamped crash logs, uninstalls `WH_KEYBOARD_LL`, and restores taskbar & gamma ramps on panic.

mod bar;
mod clipboard_ui;
mod config_io;
mod glass_window;
mod hover_preview;
mod palette_ui;
mod popovers;
mod studio;
mod switcher;
mod theme_palettes;

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use win10ui_core::config::{ColorPalettePreset, ThemeMode};
use win10ui_platform::{probe, taskbar, win_key};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

static IN_REPLACE_MODE: AtomicBool = AtomicBool::new(false);

fn attach_parent_console_if_cli() {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    // CRITICAL: Must run BEFORE any User32/GDI/monitor/work-area call (including --guard/--restore/--probe)!
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    std::panic::set_hook(Box::new(|info| {
        // Log every panic with timestamp, but do NOT prematurely restore the taskbar from
        // `set_hook` (caught FFI unwinds would otherwise yank the old taskbar back mid-session!).
        // Fatal process exits are unconditionally restored by the `--guard` watchdog process.
        let dir = config_io::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let log_path = dir.join("crash.txt");
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            let _ = writeln!(f, "[{ts}] Glaze v6.0.0 panic:\n{info}\n");
        }
    }));

    let startup_t0 = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        attach_parent_console_if_cli();
        print_help();
        return;
    }

    if args.iter().any(|a| a == "--restore") {
        attach_parent_console_if_cli();
        taskbar::restore_taskbar(None);
        println!("Windows taskbar, monitor work areas, and display gamma ramps restored.");
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--guard") {
        if let Some(pid_str) = args.get(pos + 1) {
            if let Ok(pid) = pid_str.parse::<u32>() {
                taskbar::run_guard_wait(pid);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--probe") {
        attach_parent_console_if_cli();
        let report = probe::run_probe();
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
        );
        return;
    }

    let mut cfg = config_io::load_or_create_config();

    if let Some(pos) = args.iter().position(|a| a == "--export-preset") {
        attach_parent_console_if_cli();
        match args.get(pos + 1) {
            Some(path) => match config_io::export_preset_file(&cfg, &cfg.active_profile, path) {
                Ok(()) => println!("Exported preset to {path}"),
                Err(e) => eprintln!("Export failed: {e}"),
            },
            None => eprintln!("Usage: glaze --export-preset <file.json>"),
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--import-preset") {
        attach_parent_console_if_cli();
        match args.get(pos + 1) {
            Some(path) => match config_io::import_preset_file(&mut cfg, path) {
                Ok(name) => println!("Imported preset '{name}' and saved config."),
                Err(e) => eprintln!("Import failed: {e}"),
            },
            None => eprintln!("Usage: glaze --import-preset <file.json>"),
        }
        return;
    }

    let force_try = args.iter().any(|a| a == "--try");
    let force_replace = args.iter().any(|a| a == "--replace");
    let test_replace = args.iter().any(|a| a == "--test-replace");
    let open_studio = args.iter().any(|a| a == "--studio");
    let open_switcher = args.iter().any(|a| a == "--switcher");
    let studio_tab = args
        .iter()
        .position(|a| a == "--studio-tab")
        .and_then(|p| args.get(p + 1))
        .map(|s| s.as_str())
        .map(|s| match s {
            "general" => studio::StudioTab::General,
            "bar" => studio::StudioTab::Bar,
            "islands" => studio::StudioTab::Islands,
            "home" => studio::StudioTab::HomePanel,
            "notifications" | "alerts" => studio::StudioTab::Notifications,
            "shortcuts" | "keys" => studio::StudioTab::Shortcuts,
            "ai" => studio::StudioTab::AiLimits,
            "privacy" => studio::StudioTab::Privacy,
            "about" | "safety" => studio::StudioTab::About,
            _ => studio::StudioTab::Appearance,
        })
        .unwrap_or(studio::StudioTab::Appearance);
    let open_palette = args.iter().any(|a| a == "--palette");
    let palette_query = args
        .iter()
        .position(|a| a == "--palette-query")
        .and_then(|p| args.get(p + 1))
        .cloned()
        .unwrap_or_default();
    let no_autoclose = args.iter().any(|a| a == "--no-autoclose");
    let open_popover = args
        .iter()
        .position(|a| a == "--popover")
        .and_then(|p| args.get(p + 1))
        .map(|s| s.as_str())
        .and_then(|s| match s {
            "disks" | "storage" => Some(popovers::PopoverKind::Disks),
            "memory" => Some(popovers::PopoverKind::Memory),
            "cpu" => Some(popovers::PopoverKind::Processor),
            "ai" => Some(popovers::PopoverKind::AiLimits),
            "home" => Some(popovers::PopoverKind::HomePanel),
            "shot" | "screenshot" => Some(popovers::PopoverKind::ScreenshotPreview),
            "start" => Some(popovers::PopoverKind::StartSearch),
            "power" => Some(popovers::PopoverKind::PowerMenu),
            "quick" => Some(popovers::PopoverKind::QuickSettings),
            "calendar" => Some(popovers::PopoverKind::Calendar),
            "action" => Some(popovers::PopoverKind::ActionCenter),
            "tray" => Some(popovers::PopoverKind::TrayManager),
            "clipboard" => Some(popovers::PopoverKind::Clipboard),
            _ => None,
        });
    let smoke_ms = args
        .iter()
        .position(|a| a == "--smoke-ms")
        .and_then(|p| args.get(p + 1))
        .and_then(|s| s.parse::<u64>().ok());

    let replace_mode = if force_try {
        false
    } else if force_replace || test_replace {
        true
    } else {
        cfg.replace_taskbar && smoke_ms.is_none()
    };

    // Always enforce single-instance whenever replacing taskbar (or normal non-smoke launches)
    let _single_instance = if replace_mode || smoke_ms.is_none() {
        match taskbar::acquire_single_instance() {
            Some(g) => Some(g),
            None => return,
        }
    } else {
        None
    };

    if let Some(pos) = args.iter().position(|a| a == "--profile") {
        if let Some(name) = args.get(pos + 1) {
            if let Some(exact) = cfg
                .profiles
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(name))
                .map(|p| p.name.clone())
            {
                cfg.active_profile = exact;
                let _ = config_io::save_config(&cfg);
            }
        }
    }

    let mut theme_cli_override = false;
    if let Some(pos) = args.iter().position(|a| a == "--theme") {
        if let Some(mode) = args.get(pos + 1).map(|s| s.to_ascii_lowercase()) {
            theme_cli_override = true;
            match mode.as_str() {
                "pink" | "liquid-pink" | "magenta" | "prism" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::LiquidPink;
                    cfg.glass.accent_override = None;
                }
                "pink-quartz" | "quartz" | "rose" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::PinkQuartz;
                    cfg.glass.accent_override = None;
                }
                "white" | "light" | "frost" | "vision-frost" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::VisionFrost;
                    cfg.glass.accent_override = None;
                }
                "pearl" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::PearlMist;
                    cfg.glass.accent_override = None;
                }
                "mint" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::MintGlacier;
                    cfg.glass.accent_override = None;
                }
                "nordic" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::NordicIce;
                    cfg.glass.accent_override = None;
                }
                "dark" | "obsidian" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::ObsidianVision;
                    cfg.glass.accent_override = None;
                }
                "cobalt" | "plasma" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::CobaltPlasma;
                    cfg.glass.accent_override = None;
                }
                "aurora" | "violet" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::AuroraViolet;
                    cfg.glass.accent_override = None;
                }
                "teal" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::TealAbyss;
                    cfg.glass.accent_override = None;
                }
                "graphite" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::SmokedGraphite;
                    cfg.glass.accent_override = None;
                }
                "wallpaper" | "auto" => {
                    cfg.glass.palette_preset = ColorPalettePreset::AutoWallpaper;
                    cfg.glass.accent_override = None;
                }
                _ => theme_cli_override = false,
            }
        }
    }

    let mut effective_replace = replace_mode;
    let clean_exit_ev = if effective_replace {
        taskbar::create_clean_exit_event()
    } else {
        None
    };

    let tb_snap = if effective_replace {
        let snap = taskbar::snapshot_taskbar();
        match taskbar::spawn_guard() {
            Ok(_guard_child) => {
                IN_REPLACE_MODE.store(true, Ordering::SeqCst);
                Some(snap)
            }
            Err(_) => {
                // Safety first: NEVER hide Windows taskbar without a live watchdog guard!
                effective_replace = false;
                None
            }
        }
    } else {
        None
    };

    let try_mode = !effective_replace;
    let handoff_geom = effective_replace.then(|| {
        (
            cfg.geometry.dock_mode,
            cfg.geometry.edge,
            cfg.geometry.height,
            cfg.geometry.edge_margin,
            cfg.geometry.all_monitors,
        )
    });

    let res = bar::run_bar(
        cfg,
        startup_t0,
        try_mode,
        theme_cli_override,
        open_studio,
        studio_tab,
        open_palette,
        palette_query,
        open_popover,
        open_switcher,
        no_autoclose,
        smoke_ms,
        move || {
            // Executed the exact instant Glaze's DirectComposition bar is painted & ready to glide in!
            if let Some((dm, edge, h, m_dip, all_m)) = handoff_geom {
                taskbar::hide_taskbar();
                taskbar::apply_work_area(dm, edge, h, m_dip, all_m);
            }
        },
    );

    win_key::uninstall();

    // Signal clean exit FIRST so `--guard` does NOT double-restore after `main()` finishes!
    if let Some(ref ev) = clean_exit_ev {
        ev.signal();
    }
    if let Some(snap) = tb_snap {
        IN_REPLACE_MODE.store(false, Ordering::SeqCst);
        taskbar::restore_taskbar(Some(snap.was_autohide));
    }

    if let Err(e) = res {
        attach_parent_console_if_cli();
        eprintln!("glaze error: {e}");
        std::process::exit(1);
    }
}

fn print_help() {
    println!(
        "Glaze v6.0.0 — 3D Volumetric Liquid Pink & Vision Glassmorphism Shell, Live Dock Previews, Alt+Tab, Start & Studio for Windows 10 & 11 (GPL-3.0)\n\
         \n\
         USAGE:\n\
           glaze                                          Replace Windows taskbar with Docked Work-Area & watchdog guard\n\
           glaze --try                                    Run floating glass bar beside Windows taskbar (safe preview)\n\
           glaze --try --studio                           Open Glaze Studio v5.0 customization window\n\
           glaze --theme <pink|pink-quartz|frost|...>     Preview Liquid Pink, Pink Quartz, Vision Frost, Obsidian, Cobalt, etc.\n\
           glaze --switcher                               Preview the Glassmorphism Alt+Tab Window Switcher\n\
           glaze --popover <disks|home|start|...>         Preview any glass modal\n\
           glaze --restore                                Unconditionally restore Windows taskbar, work areas & display gamma\n\
           glaze --probe                                  Check Windows 10 APIs (DirectComposition, Acrylic, Audio, OCR)\n\
           glaze --smoke-ms <ms>                          Run bar for <ms> ms and exit cleanly (automated QA)"
    );
}
