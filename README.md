# Glaze — Frosted Crystal Shell for Windows 10 & 11

<p align="center">
  <strong>A native Rust floating frosted-crystal taskbar replacement, Luminous White &amp; Obsidian Dark Glassmorphism, GPU popovers, 24-app Start Modal with native icons, dual-monitor DDC/CI brightness, Spotlight Command Palette, Win10 Snap Tiling, live AI Plan Limits, and Live Studio for Windows 10 (19045+) &amp; Windows 11.</strong>
</p>

<p align="center">
  <img src="docs/images/00_hero_white_glass.png" alt="Glaze v2.0 Luminous White Glassmorphism on Windows 10" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_desktop.png" alt="Glaze v2.0 Obsidian Dark Glass on Windows 10" width="100%">
</p>

> **Inspiration & License (GNU GPL-3.0):** Glaze is licensed under **GNU GPL-3.0-only** ([LICENSE](LICENSE)). It is deeply inspired by [fursonek/smooth](https://github.com/fursonek/smooth) and builds on its permissive **MIT / Apache-2.0** rendering & physics crates (`smooth-motion`, `smooth-shapes`, `smooth-compose` — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Glaze's Frosted Crystal Prism chrome, Windows 10 platform layer, Luminous White Glassmorphism, 6 curated palettes, expanded 24-app Start modal, dual-display DDC/CI brightness, Spotlight palette, Snap Tiling, and Live Studio are built natively in Rust specifically for **Windows 10 (22H2 / build 19045+)** as well as **Windows 11**.

---

## Highlights in v2.0.0

- **Luminous White Glassmorphism + Dark Glass + 6 Curated Palettes:** Instant one-click switching between **Crystal White**, **Obsidian Glass**, **Aurora Slate**, **Rose Quartz**, **Emerald Mist**, **Amber Dusk**, and **Auto Wallpaper** — each painted with Glaze's signature Frosted Crystal Prism sheen, luminous white rim, and centered accent prism hair-line.
- **Direct Taskbar Replacement + Guaranteed Safe Restoration:** Double-clicking `glaze.exe` cleanly replaces the Windows 10 taskbar across all monitors with a lightweight `--guard <pid>` watchdog. Clicking **Settings → Safety & About → Quit Glaze** (or killing/exiting the process) immediately restores both primary and secondary Windows taskbars. Use `glaze.exe --try` anytime to preview side-by-side without touching your taskbar.
- **Expanded Start & Apps Modal (`736×562`, 24 Real Installed Apps):** Automatically scans Start Menu, Desktop shortcuts, and Windows essentials with **exact native Win32 `HICON` icons** and **full wrapped names** (zero truncated labels).
- **Per-Monitor DDC/CI Hardware Brightness:** Quick Settings automatically detects every connected monitor (e.g. `Display 1 (Main)` + `Display 2: ACER S271HL`) with independent drag sliders via `dxva2.dll`.
- **Per-Monitor Window Filtering & Pinned Apps:** Show all windows everywhere (`All Screens`), isolate each monitor's dock to windows on that display (`Per Monitor`), or pin apps per monitor (`monitor_pinned` in `config.toml`).
- **5 Hover Animation Styles & 4 Scroll-Over-Bar Actions:** Choose between **Wave**, **Bounce**, **Glow**, **Lift**, and **Minimal** hover styles paired with 5 Rust spring physics presets (`Snappy`, `Silky`, `Bouncy`, `Calm`, `Instant`), plus configure scrolling your mouse wheel over any bar to control **Volume**, **Per-Monitor Brightness**, **Window Switching**, or **Workspace Profiles**.
- **Boot Time & Active Uptime Telemetry + Live Network Island + Eyedropper:** Real time-to-first-frame startup readout (`Boot XXX ms • Active Xm Ys`) in Home Panel and Safety & About, optional live **Network throughput island** (`GetIfTable2`), instant `#RRGGBB` pixel **Eyedropper Color Picker**, and **10 web search shortcuts** (`g`, `yt`, `gh`, `wiki`, `ddg`, `bing`, `npm`, `crates`, `maps`, `ai`).

---

## Gallery (White Glass, Dark Glass & Every Modal)

### Glaze Studio — Live Visual & Monitor Customization (`Win+Alt+E` or right-click bar)

| Appearance (White Glass, 7 Palettes & 5 Hover Styles) | Bar & Monitors (Per-Monitor Filter & Scroll Actions) |
|---|---|
| ![Glaze Studio Appearance](docs/images/01_studio_appearance.png) | ![Glaze Studio Bar & Monitors](docs/images/02_studio_bar.png) |

### Expanded Start & Apps Modal (24 Real Apps, Exact Icons, Full Names)

<p align="center">
  <img src="docs/images/08_start_search.png" alt="Expanded 24-app Start modal with exact native icons and full names" width="760">
</p>

### Anchored Frosted-Crystal Popovers

| Quick Settings (Dual-Monitor Brightness, Volume & Color Picker) | Home Panel (Startup ms, Uptime, Media, Focus & Stash) |
|---|---|
| ![Quick Settings](docs/images/04_quick_settings.png) | ![Home Panel](docs/images/03_home_panel.png) |

| AI Plan Limits (Local Codex, Antigravity & OpenCode) | Safety & About (Boot Telemetry, Restore & Quit) |
|---|---|
| ![AI Limits](docs/images/05_ai_limits.png) | ![Safety and About](docs/images/10_studio_safety.png) |

| Memory (Ring + Top 6 Processes) | Processor (Live Sparkline + Top 6 Processes) |
|---|---|
| ![Memory Popover](docs/images/06_memory.png) | ![Processor Popover](docs/images/07_processor.png) |

### Spotlight Command Palette (`Win+Alt+Space`)
Type directly into frosted glass for live math (`(12+8)*3`), unit conversions (`100 km to mi`, `72 f to c`), focus timers (`timer 25 focus`), window snapping (`snap left`), profile switches (`profile dev`), or 10 web search engines (`g`, `yt`, `gh`, `wiki`, `ddg`, `bing`, `npm`, `crates`, `maps`, `ai`).

<p align="center">
  <img src="docs/images/09_command_palette.png" alt="Glaze Spotlight Command Palette" width="640">
</p>

---

## Quick Start

Download `glaze.exe` and the `.bat` launchers from the [latest release](https://github.com/tharunganeshb/glaze/releases/latest):

```powershell
# Replace the Windows 10 taskbar directly (default — includes automatic watchdog guard)
glaze.exe

# Safe preview beside your Windows 10 taskbar without hiding it
glaze.exe --try

# Preview Luminous White Glassmorphism or Dark Obsidian Glass directly
glaze.exe --try --theme white --studio
glaze.exe --try --theme dark --studio

# Unconditionally restore primary & secondary Windows taskbars at any time
glaze.exe --restore

# Inspect Windows 10/11 APIs (DirectComposition, Acrylic, Audio, Monitors, OCR)
glaze.exe --probe
```

### Included `.bat` Launchers
- **`launch-glaze.bat`** — launches `glaze.exe` directly (replaces Windows taskbar with watchdog guard).
- **`launch-glaze-try.bat`** — launches `glaze.exe --try` (safe side-by-side preview above your taskbar).
- **`run-try-studio.bat`** — launches `glaze.exe --try --studio` (preview mode with Glaze Studio open).
- **`restore-taskbar.bat`** — immediately runs `glaze.exe --restore` if you ever want your old taskbar back manually.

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

Configuration lives in `%LOCALAPPDATA%\Win10BetterUI\config.toml` and hot-reloads live on save.

---

## License & Third-Party Notices

- **Glaze** is free software licensed under the **GNU General Public License v3.0 (`GPL-3.0-only`)** — see [LICENSE](LICENSE).
- `vendor/` contains `smooth-motion`, `smooth-shapes`, and `smooth-compose` from [fursonek/smooth](https://github.com/fursonek/smooth), used under **MIT / Apache-2.0** (see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).
