# Glaze — Floating Glass Shell for Windows 10 & 11

<p align="center">
  <strong>A native Rust floating glass island bar, GPU frosted-glass popovers, Spotlight Command Palette, Win10 Snap Tiling, live AI Plan Limits, and Live Customization Studio for Windows 10 (19045+) &amp; Windows 11.</strong>
</p>

<p align="center">
  <img src="docs/images/00_hero_desktop.png" alt="Glaze floating glass bar and Studio on Windows 10" width="100%">
</p>

> **Inspiration & Credit:** Glaze is deeply inspired by [fursonek/smooth](https://github.com/fursonek/smooth) and builds on its permissive **MIT / Apache-2.0** rendering & physics crates (`smooth-motion`, `smooth-shapes`, `smooth-compose` — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Glaze's shell, platform layer, Windows 10 support, GPU glass popovers, Spotlight palette, Snap Tiling, and Live Customization Studio are written clean-room in Rust specifically to bring this experience to **Windows 10 (22H2 / build 19045+)** as well as **Windows 11**.

---

## Highlights

- **True GPU DirectComposition Glassmorphism:** Every bar island, every popover, the Spotlight Command Palette, and Glaze Studio run on DirectComposition (`Backdrop::Live` frosted glass + wallpaper-adaptive palette + specular top-lit rims + nine-grid soft drop shadows).
- **60fps Rust Spring Hover Engine:** Interruptible `smooth-motion` springs drive island hover lift (`-4px`), luminous accent glow, press recoil, and a smooth dock wave magnification (`1.18×–1.35×`) with demand-only rendering (`<0.4%` idle CPU when settled).
- **Native Multi-Monitor Support:** Dedicated hardware-composited overlay on every connected monitor with per-monitor DPI scaling.
- **Safe by Default (`--try`):** Running `glaze.exe` floats cleanly beside your existing Windows 10 taskbar without modifying anything. Taskbar replacement (`--replace`) is strictly opt-in and paired with an automatic `--guard` watchdog + `--restore` failsafe.
- **Zero Electron / Zero WebView / Zero Accounts:** One lightweight native Rust `.exe`, no background telemetry, 100% local.

---

## Gallery (All Modals & Studio)

### Glaze Studio — Live Visual Customization (`Win+Alt+E` or right-click bar)
Drag sliders for Glass Tint Opacity, Bar Height, Corner Radius, Island Gap, and Hover Wave Scale — every change applies live across all monitors.

| Appearance & Glass | Bar & Layout |
|---|---|
| ![Glaze Studio Appearance](docs/images/01_studio_appearance.png) | ![Glaze Studio Bar & Layout](docs/images/02_studio_bar.png) |

### Anchored Glass Popovers
Click any island on the bar to open its anchored frosted-glass card:

| Home Panel (Media, Focus, Stash & Calendar) | Quick Settings (Cards, Drag Volume Slider & Tiles) |
|---|---|
| ![Home Panel](docs/images/03_home_panel.png) | ![Quick Settings](docs/images/04_quick_settings.png) |

| AI Plan Limits (Local Codex, Antigravity & OpenCode) | Start & Quick Workflow (Pinned Apps + Snap + Smart Paste) |
|---|---|
| ![AI Limits](docs/images/05_ai_limits.png) | ![Start & Search](docs/images/08_start_search.png) |

| Memory (Ring + Top 6 Processes) | Processor (Live Sparkline + Top 6 Processes) |
|---|---|
| ![Memory Popover](docs/images/06_memory.png) | ![Processor Popover](docs/images/07_processor.png) |

### Spotlight Command Palette (`Win+Alt+Space`)
Type directly into frosted glass for live math (`(12+8)*3`), unit conversions (`100 km to mi`, `72 f to c`), focus timers (`timer 25 focus`), window snapping (`snap left`), profile switches (`profile dev`), or web shortcuts (`yt`, `gh`, `g`).

<p align="center">
  <img src="docs/images/09_command_palette.png" alt="Glaze Spotlight Command Palette" width="640">
</p>

---

## Quick Start

Download `glaze.exe` from the [latest release](https://github.com/tharunganeshb/glaze/releases/latest) (or run `launch-glaze.bat`):

```powershell
# Safe preview beside your Windows 10 taskbar (default — changes nothing)
glaze.exe

# Open with the Live Visual Customization Studio visible
glaze.exe --studio

# Replace the Windows taskbar (includes automatic watchdog guard)
glaze.exe --replace

# Unconditionally restore the Windows taskbar at any time
glaze.exe --restore

# Inspect Windows 10/11 APIs (DirectComposition, Acrylic, Audio, Monitors, OCR)
glaze.exe --probe
```

### Global Hotkeys

| Shortcut | Action |
|---|---|
| `Win + Alt + E` | Open **Glaze Studio** (or right-click anywhere on the bar) |
| `Win + Alt + Space` | Open **Spotlight Command Palette** |
| `Win + Alt + A` | Open **Quick Settings** |
| `Win + Alt + V` | Open **Home Panel / Stash & Clipboard** |
| `Win + Alt + P` | Cycle Workspace Profile (`Work` / `Dev` / `Focus` / `Gaming`) |
| `Win + Alt + Arrows / C` | **Win10 Snap Tiling** (Left / Right / Top / Bottom / Center Focus) |

---

## Building From Source

Requires Rust `1.90+` on Windows (`x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`):

```powershell
cargo test -p win10ui-core -p smooth-motion -p smooth-shapes
cargo build --release --bin win10-better-ui
```

Configuration lives in `%LOCALAPPDATA%\Win10BetterUI\config.toml` and hot-reloads automatically on save.

---

## Architecture & Third-Party Notices

- `crates/core` (`win10ui-core`) — OS-free config, workspace profiles, island layout engine, snap geometry, command parser, and smart-paste transforms.
- `crates/platform` (`win10ui-platform`) — Windows 10/11 Win32/DWM/WinRT bindings (monitors/DPI, HICON extraction, WIC wallpaper accent, Core Audio, SMTC media, Disk/Process telemetry, local AI limit readers, fullscreen game auto-yield, taskbar watchdog).
- `crates/shell` (`win10ui-shell`) — DirectComposition floating bar, 60fps spring hover engine, 7 GPU glass popovers, and Glaze Studio.
- `vendor/` — `smooth-motion`, `smooth-shapes`, and `smooth-compose` from [fursonek/smooth](https://github.com/fursonek/smooth), used under **MIT / Apache-2.0** (see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).
