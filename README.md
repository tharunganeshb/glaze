# Glaze — Native Rust Desktop Shell for Windows 10 & 11

<p align="center">
  <strong>A complete, lightweight native Rust shell for Windows 10 (19045+) &amp; Windows 11: floating frosted-crystal taskbar replacement, native Rust Start Menu, dedicated Power Menu, Live Clock &amp; Month Calendar with Agenda, Right-Side Action Center, Background Processes &amp; Tray Manager, Two-Pane Clipboard History, Dual-Monitor DDC/CI Brightness, Spotlight Command Palette, Win10 Snap Tiling, and Live Customization Studio.</strong>
</p>

<p align="center">
  <img src="docs/images/00_hero_white_glass.png" alt="Glaze v3.0 Luminous White Glassmorphism & Studio" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_desktop.png" alt="Glaze v3.0 Obsidian Dark Glass & Bar Controls" width="100%">
</p>

> **Inspiration & License (GNU GPL-3.0):** Glaze is free software licensed under **GNU GPL-3.0-only** ([LICENSE](LICENSE)). It is deeply inspired by [fursonek/smooth](https://github.com/fursonek/smooth) and builds on its permissive **MIT / Apache-2.0** rendering & physics crates (`smooth-motion`, `smooth-shapes`, `smooth-compose` — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Glaze's shell, Windows 10 platform layer, native Rust Start Menu, Action Center, Calendar & Agenda, Background Processes & Tray Manager, Two-Pane Clipboard, 4 Glass Surface Styles, 2-Stop Color Gradients, Click-Through Mode, and Live Studio are written natively in Rust with zero Electron, zero WebView2, and zero `explorer.exe` injection.

---

## What's New in v3.0.0

- **Complete Native Rust Windows 10/11 Flyouts:**
  - **Native Rust Start Menu (`Win` key):** Borderless floating 24-app icon grid, live type-to-filter across 64+ installed apps with lazy Win32 `HICON` loading, and a quiet `Settings / Lock / Power` footer opening a **dedicated Power Menu modal** (`Lock`, `Sleep`, `Sign Out`, `Restart`, `Shut Down` with 2-click safety confirm).
  - **Date, Live Ticking Clock & Full Month Calendar (`Win+Alt+D` or Clock click):** Large ticking `HH:MM:SS` readout, full navigable `< Now >` 6-week calendar grid, and Today's Agenda list (restoring the Windows 10 agenda feature removed in Windows 11).
  - **Right-Side Action Center & Notifications (`Win+Alt+N` or Bell icon):** Right-docked frosted drawer with persistent session notifications, DND/Quiet mode, Clear All, and 4×2 Quick Actions (**Location**, **Night light**, **Network**, **Airplane**, **All settings**, **Project**, **VPN**, **Screen snip**).
  - **Background Processes & System Tray Manager (`Win+Alt+B` or `^` icon):** Real-time list of active background apps with native Win32 icons, instance counts, RAM usage, **Open Folder**, and safe 2-click **End Task** + full **Task Manager** & **Startup Apps** buttons.
  - **Two-Pane Frosted Clipboard History (`Win+Alt+V`):** Filter pills (`All | Links | Text | Colors`), live wrapped preview + hex color swatches, `Copy`, `Pin / Unpin`, `Clean URL`, and `Delete`.
- **Deep Visual Customization (Studio `Win+Alt+E`):**
  - **4 Glass Surface Styles:** `Frosted Crystal`, `Pure Acrylic`, `Velvet Matte`, and `Liquid Prism`.
  - **8 Curated Color Palettes:** `Crystal White`, `Nordic Ice`, `Obsidian Glass`, `Aurora Slate`, `Rose Quartz`, `Emerald Mist`, `Amber Dusk`, and `Auto Wallpaper`.
  - **Custom 2-Stop Color Gradients:** One-click `Ocean`, `Sunset`, `Mint`, and `Prism` dual-hue glass washes (or any hex pair in `config.toml`).
  - **GPU Bar Transparency (`15%–100%`)**, **Click-Through Mode (`Win+Alt+T`, hold `Ctrl` to interact)**, **Hide / Show Shortcut (`Win+Alt+H`)**, **5 Hover Animation Styles**, **5 Spring Physics Presets**, **4 Scroll-Over-Bar Actions**, and **Middle-Click App Verb (`Close App` / `New Window`)**.
- **Working Timer & Pomodoro Engine:** Real `Running / Paused / Done` state machine with live **Pause / Resume / +5 min / Stop** controls in Home Panel, completion alert in Action Center, and automatic 15s clear.
- **Zero-Crash Stability & Low Idle CPU:** Eliminated all re-entrant `RefCell` borrows on click/hotkey/close, added `catch_unwind` FFI guards + `%LOCALAPPDATA%\Win10BetterUI\crash.txt` logging, dirty-flag 1Hz painting, on-demand DDC/CI hardware queries, and bounded 64-entry icon caching.

---

## Gallery (Every Native Rust Modal & Studio View)

### Native Rust Start Menu & Dedicated Power Menu

| Borderless Floating Start Menu (`Win` key) | Dedicated Power Menu (2-Click Safety Confirm) |
|---|---|
| ![Glaze Start Menu](docs/images/08_start_search.png) | ![Power Menu](docs/images/16_power_menu.png) |

### Rewritten Windows 10 Right-Side Flyouts

| Live Ticking Clock, Month Calendar & Agenda (`Win+Alt+D`) | Right-Side Action Center & Quick Actions (`Win+Alt+N`) |
|---|---|
| ![Calendar Flyout](docs/images/12_calendar.png) | ![Action Center](docs/images/13_action_center.png) |

| Background Processes & Tray Manager (`Win+Alt+B`) | Two-Pane Frosted Clipboard History (`Win+Alt+V`) |
|---|---|
| ![Background Processes & Tray](docs/images/14_tray_manager.png) | ![Clipboard History](docs/images/15_clipboard.png) |

### Glaze Studio — Glass Styles, 8 Palettes, 2-Stop Gradients & Controls

| Appearance (4 Glass Styles, 8 Palettes & Gradients) | Bar & Monitors (Click-Through, Transparency & Middle-Click) |
|---|---|
| ![Studio Appearance](docs/images/01_studio_appearance.png) | ![Studio Bar & Monitors](docs/images/02_studio_bar.png) |

| General (Win-Key Start Menu & `Win+Alt+H` Toggle) | Safety & About (Boot Telemetry, Restore & Quit) |
|---|---|
| ![Studio General](docs/images/11_studio_general.png) | ![Studio Safety](docs/images/10_studio_safety.png) |

### Core Popovers & Spotlight Command Palette

| Quick Settings (Dual-Monitor DDC/CI Brightness & Eyedropper) | Home Panel (Media, Working Timer Controls & Stash) |
|---|---|
| ![Quick Settings](docs/images/04_quick_settings.png) | ![Home Panel](docs/images/03_home_panel.png) |

| Memory (Ring + Full `Task Manager` Button) | Processor (Live Sparkline + Top 6 Processes) |
|---|---|
| ![Memory](docs/images/06_memory.png) | ![Processor](docs/images/07_processor.png) |

| AI Plan Limits (Local Codex, Antigravity & OpenCode) | Spotlight Command Palette (`Win+Alt+Space`) |
|---|---|
| ![AI Limits](docs/images/05_ai_limits.png) | ![Command Palette](docs/images/09_command_palette.png) |

---

## Keyboard Shortcuts & Mouse Verbs

| Shortcut / Action | Behavior |
|---|---|
| `Win` (lone tap) | Toggle **Glaze Native Rust Start Menu** (all `Win+E/D/L/R/Shift+S` chords work normally) |
| `Win + 1…9` | Focus or toggle app #1–#9 on the floating bar |
| `Win + Alt + H` | **Hide / Reappear** the floating Glaze bar on every monitor |
| `Win + Alt + T` | Toggle **Click-Through Mode** (hold **`Ctrl`** anytime to click the bar) |
| `Win + Alt + E` | Open **Glaze Studio** (or right-click any empty area of the bar) |
| `Win + Alt + Space` | Open **Spotlight Command Palette** (math, units, timers, 10 web search engines) |
| `Win + Alt + A` | Open **Quick Settings** (Display 1 & Display 2 brightness, volume, Eyedropper) |
| `Win + Alt + N` | Open **Right-Side Action Center & Notifications Drawer** |
| `Win + Alt + D` | Open **Date, Live Ticking Clock & Month Calendar Flyout** |
| `Win + Alt + B` | Open **Background Processes & System Tray Manager** |
| `Win + Alt + V` | Open **Two-Pane Frosted Clipboard History** |
| `Win + Alt + P` | Cycle Workspace Profile (`Work` / `Dev` / `Focus` / `Gaming`) |
| `Win + Alt + Arrows / C` | **Win10 Snap Tiling** (Left / Right / Top / Bottom / Center Focus) |
| **Middle-click app icon** | **Close Window** (default) or **Launch New Window** (configurable in Studio) |
| **Shift + Click app icon** | Launch a new instance of that application |
| **Mouse wheel over bar** | Adjust **Volume**, **Per-Monitor Brightness**, **Switch Windows**, or **Cycle Profile** |

---

## What It Costs (Real Benchmarks)

Measured live on the development workstation (**Intel Xeon E5-1650 @ 3.20 GHz (6C/12T), NVIDIA GeForce GT 740, 63.2 GB RAM, Windows 10 Pro 22H2 Build 19045, two 1920×1080 monitors**, release LTO build):

| Metric | Measured Value |
|---|---|
| **Executable size (`glaze.exe`)** | **1.30 MB** (`1,358,848 bytes`, zero runtime dependencies) |
| **Time to first visible bar** | **246–297 ms** |
| **Private memory (two 1080p monitors)** | **33.0–36.4 MB** (`49.5–51.5 MB` working set) |
| **Idle CPU (12s dual-monitor soak)** | **0.22% total CPU** (`2.6%` of 1 core out of 12 threads, with Disks/RAM/CPU/Clock/Media active) |
| **Watchdog guard process (`--guard`)** | **< 1.5 MB** (sleeps in `WaitForSingleObject`, 0% CPU) |
| **Explorer injection / system file edits** | **None** — runs cleanly beside `explorer.exe` and restores taskbars on exit/crash |

---

## Known Limits

- **Elevated (Administrator) windows:** Because Glaze intentionally runs at standard user integrity (never requiring UAC elevation), Windows UIPI prevents non-elevated shells from focusing, closing, or intercepting `Win` keys while an Administrator window is in the foreground.
- **Virtual desktops & `Win+Tab`:** Handled natively by Windows Explorer.
- **Hardware DDC/CI brightness:** Works on external monitors with DDC/CI enabled (e.g. Display 2 ACER S271HL); some HDMI/adapter chains or laptops without DDC/CI expose fallback software labels.
- **Night Light, VPN, Casting & Airplane Mode:** Windows has no stable public Win32 API for these toggles on Windows 10, so those Quick Action tiles open the exact Windows Settings page.
- **Exclusive fullscreen & touch/ARM64:** Fullscreen game auto-yield supports Direct3D fullscreen and borderless `WS_POPUP` games per monitor; touchscreens and ARM64 have not been tested yet.

---

## Quick Start & Launchers

Download `glaze.exe` and the `.bat` launchers from the [latest release](https://github.com/tharunganeshb/glaze/releases/latest):

- **`launch-glaze.bat`** — launches `glaze.exe` directly (replaces Windows taskbar + `Win`-key Start Menu with automatic watchdog guard).
- **`launch-glaze-try.bat`** — launches `glaze.exe --try` (safe side-by-side preview without hiding your taskbar or taking `Win`).
- **`launch-glaze-studio.bat`** — launches `glaze.exe --try --studio` (preview mode with Glaze Studio open).
- **`restore-taskbar.bat`** — immediately runs `glaze.exe --restore` to restore primary & secondary taskbars anytime.

```powershell
# Build from source (Rust 1.90+ on Windows)
cargo test -p win10ui-core -p smooth-motion -p smooth-shapes
cargo build --release --bin win10-better-ui
```

Configuration lives in `%LOCALAPPDATA%\Win10BetterUI\config.toml` and hot-reloads automatically on save. Crash logs (if any) write to `%LOCALAPPDATA%\Win10BetterUI\crash.txt`.

---

## License & Third-Party Notices

- **Glaze** is licensed under **GNU GPL-3.0-only** ([LICENSE](LICENSE)).
- `vendor/` contains `smooth-motion`, `smooth-shapes`, and `smooth-compose` from [fursonek/smooth](https://github.com/fursonek/smooth), used under **MIT / Apache-2.0** ([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).
