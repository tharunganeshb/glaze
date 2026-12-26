#![windows_subsystem = "windows"]
//! Entry point for `win10-better-ui.exe`.
//!
//! No black console window ever opens when launched directly.
//! When invoked from a terminal with CLI flags (`--probe`, `--help`, `--restore`),
//! attaches cleanly to the parent console.
//! Defaults to safe `--try` mode (runs beside the Windows 10 taskbar without hiding it);
//! pass `--replace` explicitly to hide the taskbar with the automatic watchdog guard.

mod bar;
mod clipboard_ui;
mod config_io;
mod glass_window;
mod palette_ui;
mod popovers;
mod studio;

use win10ui_core::snap::SnapZone;
use win10ui_platform::{probe, snap, taskbar};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

fn attach_parent_console_if_cli() {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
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

    // Safe by default: never hide the Windows taskbar unless `--replace` is explicitly passed.
    let replace_mode = args.iter().any(|a| a == "--replace");
    let try_mode = !replace_mode;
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
            "quick" => Some(popovers::PopoverKind::QuickSettings),
            _ => None,
        });
    let smoke_ms = args
        .iter()
        .position(|a| a == "--smoke-ms")
        .and_then(|p| args.get(p + 1))
        .and_then(|s| s.parse::<u64>().ok());

    if replace_mode && smoke_ms.is_none() {
        let _guard = taskbar::spawn_guard();
        taskbar::hide_taskbar();
    }

    let res = bar::run_bar(
        cfg,
        try_mode,
        open_studio,
        studio_tab,
        open_palette,
        palette_query,
        open_popover,
        no_autoclose,
        smoke_ms,
    );

    if replace_mode && smoke_ms.is_none() {
        taskbar::restore_taskbar(None);
    }

    if let Err(e) = res {
        attach_parent_console_if_cli();
        eprintln!("win10-better-ui error: {e}");
        std::process::exit(1);
    }
}

fn print_help() {
    println!(
        "Windows 10 Better UI (Qgenx)\n\
         \n\
         USAGE:\n\
           win10-better-ui                        Run floating glass bar beside Windows taskbar (safe default)\n\
           win10-better-ui --try --studio         Run with Dark Glass Customization Studio open\n\
           win10-better-ui --replace              Replace Windows taskbar (with automatic watchdog guard)\n\
           win10-better-ui --restore              Unconditionally restore the Windows taskbar\n\
           win10-better-ui --probe                Check Windows 10 APIs (DirectComposition, Acrylic, Audio, OCR)\n\
           win10-better-ui --profile <name>       Start with a Workspace Profile (Work, Dev, Focus, Gaming)\n\
           win10-better-ui --export-preset <file> Export current visual theme preset as JSON\n\
           win10-better-ui --import-preset <file> Import visual theme preset from JSON\n\
           win10-better-ui --test-snap <zone>     Test Win10 snap tiling (left|right|top|bottom|center|max)\n\
           win10-better-ui --smoke-ms <ms>        Run bar for <ms> milliseconds and exit cleanly (automated QA)"
    );
}
