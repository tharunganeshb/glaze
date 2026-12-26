#![windows_subsystem = "windows"]
//! Entry point for `glaze.exe` (Windows 10 Better UI, GPL-3.0).
//!
//! Double-clicking `glaze.exe` replaces the Windows 10 taskbar cleanly with a
//! watchdog `--guard <pid>` process that unconditionally restores both primary
//! and secondary taskbars on Quit, crash, or kill.
//! Pass `--try` to run side-by-side above the Windows taskbar without hiding it.
//! Pass `--restore` anytime to restore the Windows taskbar immediately.

mod bar;
mod clipboard_ui;
mod config_io;
mod glass_window;
mod palette_ui;
mod popovers;
mod studio;
mod theme_palettes;

use std::time::Instant;
use win10ui_core::config::{ColorPalettePreset, ThemeMode};
use win10ui_core::snap::SnapZone;
use win10ui_platform::{probe, snap, taskbar};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

fn attach_parent_console_if_cli() {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    // Install crash log hook so any unexpected panic is written cleanly to %LOCALAPPDATA%\Win10BetterUI\crash.txt
    std::panic::set_hook(Box::new(|info| {
        let log_path = config_io::config_dir().join("crash.txt");
        let _ = std::fs::create_dir_all(config_io::config_dir());
        let _ = std::fs::write(log_path, format!("Glaze v3.0.0 panic:\n{info}\n"));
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
        println!("Windows taskbar restored.");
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

    if let Some(pos) = args.iter().position(|a| a == "--test-snap") {
        attach_parent_console_if_cli();
        let dir = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("left");
        let zone = match dir {
            "right" => SnapZone::RightHalf,
            "top" => SnapZone::TopHalf,
            "bottom" => SnapZone::BottomHalf,
            "center" => SnapZone::CenterFocus,
            "max" => SnapZone::Maximize,
            _ => SnapZone::LeftHalf,
        };
        let cfg = config_io::load_or_create_config();
        let ok = snap::snap_foreground_window(zone, cfg.snap.outer_gap, cfg.snap.inner_gap);
        println!("Snap {zone:?}: {}", if ok { "OK" } else { "FAILED" });
        return;
    }

    let mut cfg = config_io::load_or_create_config();

    if let Some(pos) = args.iter().position(|a| a == "--export-preset") {
        attach_parent_console_if_cli();
        if let Some(path) = args.get(pos + 1) {
            match config_io::export_preset_file(&cfg, &cfg.active_profile, path) {
                Ok(()) => println!("Exported preset to {path}"),
                Err(e) => eprintln!("Export failed: {e}"),
            }
            return;
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--import-preset") {
        attach_parent_console_if_cli();
        if let Some(path) = args.get(pos + 1) {
            match config_io::import_preset_file(&mut cfg, path) {
                Ok(name) => println!("Imported preset '{name}' and saved config."),
                Err(e) => eprintln!("Import failed: {e}"),
            }
            return;
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--profile") {
        if let Some(name) = args.get(pos + 1) {
            cfg.active_profile = name.clone();
            let _ = config_io::save_config(&cfg);
        }
    }

    // Optional temporary theme override (e.g. `--theme white` or `--theme dark`) for preview/screenshots
    if let Some(pos) = args.iter().position(|a| a == "--theme") {
        if let Some(mode) = args.get(pos + 1).map(|s| s.to_ascii_lowercase()) {
            match mode.as_str() {
                "white" | "light" | "crystal" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::CrystalWhite;
                    cfg.glass.accent_override = None;
                }
                "nordic" => {
                    cfg.glass.mode = ThemeMode::Light;
                    cfg.glass.palette_preset = ColorPalettePreset::NordicIce;
                    cfg.glass.accent_override = None;
                }
                "dark" | "obsidian" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::ObsidianGlass;
                    cfg.glass.accent_override = None;
                }
                "aurora" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::AuroraSlate;
                    cfg.glass.accent_override = None;
                }
                "rose" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::RoseQuartz;
                    cfg.glass.accent_override = None;
                }
                "emerald" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::EmeraldMist;
                    cfg.glass.accent_override = None;
                }
                "amber" => {
                    cfg.glass.mode = ThemeMode::Dark;
                    cfg.glass.palette_preset = ColorPalettePreset::AmberDusk;
                    cfg.glass.accent_override = None;
                }
                _ => {}
            }
        }
    }

    // Glaze v2.0 replaces the Windows 10 taskbar by default on double-click (with watchdog guard).
    // `--try` runs side-by-side without touching the Windows taskbar.
    // `--smoke-ms` skips hiding the taskbar unless `--test-replace` is explicitly passed for QA.
    let force_try = args.iter().any(|a| a == "--try");
    let force_replace = args.iter().any(|a| a == "--replace");
    let test_replace = args.iter().any(|a| a == "--test-replace");
    let open_studio = args.iter().any(|a| a == "--studio");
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
            "ai" => studio::StudioTab::AiLimits,
            "profiles" => studio::StudioTab::Profiles,
            "safety" => studio::StudioTab::Safety,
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
            "memory" => Some(popovers::PopoverKind::Memory),
            "cpu" => Some(popovers::PopoverKind::Processor),
            "ai" => Some(popovers::PopoverKind::AiLimits),
            "home" => Some(popovers::PopoverKind::HomePanel),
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

    // Prevent two interactive Glaze shells from racing taskbar guards when double-clicked twice
    let _single_instance = if smoke_ms.is_none() {
        match taskbar::acquire_single_instance() {
            Some(g) => Some(g),
            None => return,
        }
    } else {
        None
    };

    let replace_mode = if force_try {
        false
    } else if force_replace || test_replace {
        true
    } else {
        cfg.replace_taskbar && smoke_ms.is_none()
    };
    let try_mode = !replace_mode;

    let tb_snap = if replace_mode {
        let snap = taskbar::snapshot_taskbar();
        let _guard = taskbar::spawn_guard();
        taskbar::hide_taskbar();
        Some(snap)
    } else {
        None
    };

    let res = bar::run_bar(
        cfg,
        startup_t0,
        try_mode,
        open_studio,
        studio_tab,
        open_palette,
        palette_query,
        open_popover,
        no_autoclose,
        smoke_ms,
    );

    if let Some(snap) = tb_snap {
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
        "Glaze v3.0.0 — Native Frosted Crystal Shell, Start Menu, Calendar, Action Center & Tray for Windows 10 & 11 (GPL-3.0)\n\
         \n\
         USAGE:\n\
           glaze                                  Replace Windows taskbar with Glaze (automatic watchdog guard)\n\
           glaze --try                            Run floating glass bar beside Windows taskbar (safe preview)\n\
           glaze --try --studio                   Open Glaze Studio live customization panel in preview mode\n\
           glaze --theme <white|dark|aurora|...>  Preview a palette (white, dark, aurora, rose, emerald, amber)\n\
           glaze --restore                        Unconditionally restore the Windows taskbar on all monitors\n\
           glaze --probe                          Check Windows 10 APIs (DirectComposition, Acrylic, Audio, OCR)\n\
           glaze --profile <name>                 Start with a Workspace Profile (Work, Dev, Focus, Gaming)\n\
           glaze --export-preset <file>           Export current visual theme preset as JSON\n\
           glaze --import-preset <file>           Import visual theme preset from JSON\n\
           glaze --test-snap <zone>               Test Win10 snap tiling (left|right|top|bottom|center|max)\n\
           glaze --smoke-ms <ms>                  Run bar for <ms> milliseconds and exit cleanly (automated QA)"
    );
}
