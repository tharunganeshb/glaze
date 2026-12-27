# Glaze — Native Rust Desktop Shell for Windows 10 & 11

<p align="center">
  <strong>Glaze v6.0 — Native Rust 3D Volumetric Liquid Glassmorphism Desktop Shell for Windows 10 (19045+) &amp; Windows 11: 6-layer GPU 3D Liquid Glass (crystal-clear optical center + volumetric inner Fresnel bloom + studio specular glare + subsurface caustic orbs), Live 60 FPS Dock Hover Window Previews (<code>DwmRegisterThumbnail</code>), smooth 220 ms spring startup handoff, zero-crash 30 s+ soak stability, Glassmorphism Alt+Tab live-thumbnail Switcher, Multi-Drive Storage modal, native Rust Start Menu with deduplicated scrollable All Apps, WASAPI live audio-reactive wave bars, natural-language event scheduling, Screenshot hover preview &amp; full OLE Drag-and-Drop, Per-Monitor Brightness, Per-App Volume Mixer, Scrollable Clipboard &amp; AI Limits (T3 Code, Codex &amp; Claude Desktop App), and Non-Topmost 10-Tab Studio.</strong>
</p>

<p align="center">
  <img src="docs/images/00_hero_liquid_pink.png" alt="Glaze v6.0 Flagship 3D Volumetric Liquid Pink Floating Taskbar" width="100%">
</p>

<p align="center">
  <img src="docs/images/22_hover_preview.png" alt="Glaze v6.0 Live 60 FPS Dock Hover Window Preview (DwmRegisterThumbnail + Minimized Fallback)" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_desktop.png" alt="Glaze v6.0 Liquid Pink Studio &amp; Floating 3D Glass Bar" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_cobalt_plasma.png" alt="Glaze v6.0 Cobalt 3D Volumetric Glassmorphism" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_pink_quartz.png" alt="Glaze v6.0 Pink Quartz Light Liquid Glassmorphism" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_white_glass.png" alt="Glaze v6.0 Vision Frost Light Glassmorphism" width="100%">
</p>

> **Inspiration & License (GNU GPL-3.0):** Glaze is free software licensed under **GNU GPL-3.0-only** ([LICENSE](LICENSE)). It is deeply inspired by [fursonek/smooth](https://github.com/fursonek/smooth) and builds on its permissive **MIT / Apache-2.0** rendering & physics crates (`smooth-motion`, `smooth-shapes`, `smooth-compose` — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Glaze's shell, Windows 10 platform layer, native Rust Start Menu, Action Center, Calendar & Agenda, Background Processes & Tray Manager, Two-Pane Clipboard, 4 Glass Surface Styles, 2-Stop Color Gradients, Click-Through Mode, and Live Studio are written natively in Rust with zero Electron, zero WebView2, and zero `explorer.exe` injection.

---

## What's New in v6.0.0

- **6-Layer 3D Volumetric Liquid Glassmorphism Engine (with Live `3D Glass Clarity` Slider):**
  - Re-engineered the DirectComposition + Direct2D optical stack (`vendor/compose/src/{glass.rs, painter.rs}`, `theme_palettes.rs`) to deliver authentic 3D Liquid Glass: `1.85×` live backdrop saturation boost, crystal-clear blurred optical center (`clarity = 0.72`, `tint_opacity = 0.42`), **6-ring volumetric inner Fresnel rim bloom (`inner_fresnel_bloom`)**, rim-hugging hot-pink/cyan/coral subsurface caustics, and pinpoint top/bottom studio specular glare streaks (`specular_streak`) with crisp text contrast over both dark and pure-white apps.
- **Live 60 FPS Dock Hover Window Previews (`hover_preview.rs`):**
  - Hovering any dock app icon smoothly opens a non-activating 3D Liquid Glass `DwmRegisterThumbnail` preview card anchored above that icon: up to 3 live windows side-by-side per app, clean minimized icon fallback card, quick `×` close button, click-to-activate, smooth horizontal glide reusing a single HWND across adjacent icons, and a 340 ms pointer-bridge grace timer.
- **Zero-Crash Stability & Smooth 220 ms Startup Handoff:**
  - Permanently fixed the 10–15 s auto-stop crash by eliminating the `WM_APP + 42` collision (`WM_APP_WORKER_READY` moved to `WM_APP + 100`), converting every `wnd_proc` `RefCell` borrow across all shell windows to non-panicking `try_borrow`/`try_borrow_mut`, and removing `taskbar::restore_taskbar` from `panic::set_hook`.
  - Replaced blocking `SPIF_SENDCHANGE` with non-blocking `SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, SPI_SETWORKAREA, 0)`, painted Glaze *before* hiding `Shell_TrayWnd`, and added a silky 220 ms DirectComposition spring slide-up + fade-in transition.
- **Smooth-Parity+ Productivity & Polish Upgrades:**
  - **WASAPI Live Audio-Reactive Wave Bars** (`IAudioMeterInformation::GetPeakValue`) + click song title in Home Panel to focus the active audio player.
  - **Natural-Language Event Scheduling** (`"Dentist tomorrow 3pm"`, `$3.50` price guard) in Home Panel & Command Palette (`event ...` / `cal ...`) with live personal-event countdown in the center Pill.
  - **Comma-Formatted Calculator** (`5,000 + 250 = 5250`), **Accent-Insensitive Search** (`cafe` → `Café`) across Start, Command Palette, Clipboard, and Alt+Tab, **Clipboard `Clear` Unpinned** button + Space-key guard, **Claude Desktop App Local AI Limits** reader, **Alt+Tab Centered Last Row**, **Deduplicated Start Menu Shortcuts**, modern **Snipping Tool `"Draw on it"`**, **`"Run as Administrator"`** in App Context Menu, and **`dist/SHA256SUMS.txt`**.

---

## Gallery (Every Native Rust Modal & Studio View)

### Live Dock Hover Previews, Alt+Tab Switcher, Storage & Screenshot Drag

| Live Dock Hover Preview (`DwmRegisterThumbnail` + Minimized) | Live-Thumbnail Alt+Tab Switcher (`Alt+Tab`) |
|---|---|
| ![Glaze Live Dock Hover Preview](docs/images/22_hover_preview.png) | ![Glaze Alt+Tab Switcher](docs/images/18_alt_tab_switcher.png) |

| Multi-Drive Storage & Disks Modal | Screenshot Hover Preview & OLE Drag-and-Drop |
|---|---|
| ![Storage & Disks Modal](docs/images/17_disks_storage.png) | ![Screenshot Preview & Drag](docs/images/21_screenshot_preview.png) |

| Dedicated Power Menu (Hibernate + Shift WinRE) | Spotlight Command Palette (`5,000 + 250`) |
|---|---|
| ![Power Menu](docs/images/16_power_menu.png) | ![Command Palette](docs/images/09_command_palette.png) |

### Native Rust Start Menu (Scrollable All Apps) & Flyouts

| Start Menu & Scrollable All Apps (`Win` key) | Live Ticking Clock, Month Calendar & Agenda (`Ctrl+Alt+D`) |
|---|---|
| ![Glaze Start Menu](docs/images/08_start_search.png) | ![Calendar Flyout](docs/images/12_calendar.png) |

| Scrollable Clipboard History (`Ctrl+Shift+V`) | Glaze Studio — Shortcuts & Privacy |
|---|---|
| ![Clipboard History](docs/images/15_clipboard.png) | ![Studio Privacy](docs/images/20_studio_privacy.png) |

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

## Keyboard Shortcuts & Mouse Verbs (Custom Non-Conflicting Defaults)

| Shortcut / Action | Behavior |
|---|---|
| `Win` (lone tap) | Toggle **Glaze Native Rust Start Menu** + Scrollable All Apps (all `Win+*` chords pass through) |
| `Alt + Tab` | Open **Glaze Glassmorphism Live-Thumbnail Window Switcher** (filter, `1–9` jump, `Del` close) |
| `Alt + Space` | Open **Spotlight Command Palette** (math, units, timers, web search) |
| `Ctrl + Alt + Q` | Open **Quick Settings** (per-monitor brightness, inline Per-App Volume Mixer, Eyedropper) |
| `Ctrl + Shift + V` | Open **Scrollable Two-Pane Clipboard History** |
| `Ctrl + Alt + T` | Open **Background Processes & System Tray Manager** |
| `Ctrl + Alt + N` | Open **Right-Side Action Center & Notifications Drawer** |
| `Ctrl + Alt + D` | Open **Date, Live Ticking Clock & Month Calendar Flyout** |
| `Ctrl + Alt + F` | Quick-toggle **Focus Timer** in center pill |
| `Ctrl + Alt + H` | **Hide / Reappear** the floating Glaze bar on every monitor |
| `Ctrl + Alt + X` | Toggle **Click-Through Mode** (hold `Ctrl` to interact while active) |
| `Ctrl + Alt + M` | **Show Desktop** (or click the far-right corner strip on the bar) |
| `Ctrl + Alt + ,` / `Win + Alt + E` | Open **Glaze Studio v6.0** (non-topmost 10-tab glass settings window) |
| `Ctrl + Alt + 1…9` | Focus or toggle app #1–#9 on the floating bar |
| `Ctrl + Alt + P` | Cycle Workspace Profile (`Work` / `Dev` / `Focus` / `Gaming`) |
| **Hover app icon** | Open **Live 60 FPS 3D Glass Window Preview** (up to 3 windows, click to focus, `×` to close) |
| **Right-click app icon** | Open safe **App Context Menu** (`Switch`, `New Window`, `Run as Administrator`, `Open File Location`, `Close`) |
| **Middle-click app icon** | **Close Window** (default) or **Launch New Window** |
| **Shift + Click app icon** | Launch a new instance of that application |
| **Mouse wheel over bar** | Adjust **Volume**, **Per-Monitor Brightness**, **Switch Windows**, or **Cycle Profile** |

---

## What It Costs (Real Benchmarks)

Measured live on the development workstation (**Intel Xeon E5-1650 @ 3.20 GHz (6C/12T), NVIDIA GeForce GT 740, 63.2 GB RAM, Windows 10 Pro 22H2 Build 19045, two 1920×1080 monitors**, release LTO build):

| Metric | Measured Value |
|---|---|
| **Executable size (`glaze.exe`)** | **1.65 MB** (`1,734,656 bytes`, zero runtime dependencies; SHA-256 in `dist/SHA256SUMS.txt`) |
| **Smooth taskbar handoff & glide-in** | **453–894 ms** (`Shell_TrayWnd` hidden + 220 ms DirectComposition spring slide-in, down from ~3 s) |
| **30-second live dual-monitor soak** | **ExitCode=0, CrashLog=False, EventErrors=0**, taskbar & work-area restored (`TrayVis=True`, `WorkBottom=1040`) |
| **Private memory (two 1080p monitors)** | **57–88 MB** (`64–90 MB` working set with 6-layer 3D Fresnel glass + DWM hover preview active) |
| **Idle CPU (18 s dual-monitor soak)** | **0.88% total CPU** (with GPU Gaussian blur + 3D inner Fresnel bloom + live Disks/RAM/CPU/Clock/Media) |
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
