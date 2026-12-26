# Glaze — Frosted Crystal Shell & Rust Start Menu for Windows 10 & 11

<p align="center">
  <strong>A native Rust floating frosted-crystal taskbar replacement, native Rust Start Menu (`Win` key), Luminous White &amp; Obsidian Dark Glassmorphism, adjustable GPU Bar Transparency, Click-Through Mode, dual-monitor DDC/CI brightness, Spotlight Command Palette, Win10 Snap Tiling, live AI Plan Limits, and Live Studio for Windows 10 (19045+) &amp; Windows 11.</strong>
</p>

<p align="center">
  <img src="docs/images/00_hero_white_glass.png" alt="Glaze Luminous White Glassmorphism on Windows 10" width="100%">
</p>

<p align="center">
  <img src="docs/images/00_hero_desktop.png" alt="Glaze v2.1 Obsidian Dark Glass with Click-Through and Bar Transparency" width="100%">
</p>

> **Inspiration & License (GNU GPL-3.0):** Glaze is licensed under **GNU GPL-3.0-only** ([LICENSE](LICENSE)). It is deeply inspired by [fursonek/smooth](https://github.com/fursonek/smooth) and builds on its permissive **MIT / Apache-2.0** rendering & physics crates (`smooth-motion`, `smooth-shapes`, `smooth-compose` — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Glaze's Frosted Crystal Prism chrome, Windows 10 platform layer, Luminous White Glassmorphism, native Rust Start Menu, Click-Through Mode, GPU Bar Transparency, 6 curated palettes, dual-display DDC/CI brightness, Spotlight palette, Snap Tiling, and Live Studio are built natively in Rust specifically for **Windows 10 (22H2 / build 19045+)** as well as **Windows 11**.

---

## Highlights in v2.1.0

- **Native Rust Start Menu (`Win` key replacement):** Pressing a lone `Win` key opens Glaze's own frosted-crystal Rust Start Menu (`736×562`) with live type-to-filter search across 64 installed apps, exact native Win32 `HICON` icons, full wrapped names, and **Lock / Sleep / Restart / Shut Down** power controls (2-click safety confirm on Restart/Shut Down) — while every shortcut (`Win+E`, `Win+D`, `Win+L`, `Win+R`, `Win+Shift+S`, `Win+Arrows`) stays 100% untouched.
- **Hide / Reappear Shortcut (`Win + Alt + H`):** Instantly hide or bring back the floating Glaze bar on every monitor with one hotkey or from **Studio → General**.
- **Adjustable GPU Bar Transparency (`15%–100%`):** Smooth hardware-composited DirectComposition root opacity slider in **Studio → Bar & Monitors** so you can dial the floating bar from airy ghost glass (`15%`) up to crisp solid frosted glass (`100%`).
- **Click-Through Mode (`Win + Alt + T`):** Let mouse clicks pass straight through the floating translucent bar to whatever window sits behind it; hold **`Ctrl`** anytime to interact with the bar without turning Click-Through off, or press `Win+Alt+T` to toggle.
- **Luminous White Glassmorphism + Dark Glass + 6 Curated Palettes:** Instant switching between **Crystal White**, **Obsidian Glass**, **Aurora Slate**, **Rose Quartz**, **Emerald Mist**, **Amber Dusk**, and **Auto Wallpaper** with Glaze's Frosted Crystal Prism sheen.
- **Direct Taskbar Replacement + Guaranteed Safe Restoration:** Double-clicking `glaze.exe` replaces the Windows 10 taskbar across all monitors with a single-instance mutex and `--guard <pid>` watchdog. Clicking **Studio → Safety & About → Quit Glaze** cleanly restores both `Shell_TrayWnd` and `Shell_SecondaryTrayWnd`. Use `glaze.exe --try` anytime for side-by-side preview.
- **Per-Monitor DDC/CI Hardware Brightness & Window Filtering:** Independent brightness sliders for Display 1 & Display 2 via `dxva2.dll`, plus `All Screens` / `Per Monitor` / `Main Only` dock filtering and per-monitor pinned apps.
- **5 Hover Animation Styles & 4 Scroll-Over-Bar Actions:** Choose **Wave**, **Bounce**, **Glow**, **Lift**, or **Minimal** hover styles, 5 Rust spring physics presets, and wheel actions (**Volume**, **Brightness**, **Windows**, **Profile**).

---

## Gallery (Native Rust Start Menu, White Glass, Dark Glass & Every Modal)

### Native Rust Start Menu (Press `Win` — Live Search, 64 Apps & Power Controls)

<p align="center">
  <img src="docs/images/08_start_search.png" alt="Glaze v2.1 Native Rust Start Menu with live search and Power controls" width="760">
</p>

### Glaze Studio — Live Visual, Start Menu, Transparency & Click-Through (`Win+Alt+E`)

| General (Taskbar, Win-Key Start Menu & `Win+Alt+H` Toggle) | Bar & Monitors (Click-Through & GPU Bar Transparency) |
|---|---|
| ![Glaze Studio General](docs/images/11_studio_general.png) | ![Glaze Studio Bar & Monitors](docs/images/02_studio_bar.png) |

| Appearance (White Glass, 7 Palettes & 5 Hover Styles) | Safety & About (Boot Telemetry, Restore & Quit) |
|---|---|
| ![Glaze Studio Appearance](docs/images/01_studio_appearance.png) | ![Safety and About](docs/images/10_studio_safety.png) |

### Anchored Frosted-Crystal Popovers

| Quick Settings (Dual-Monitor Brightness, Volume & Color Picker) | Home Panel (Startup ms, Uptime, Media, Focus & Stash) |
|---|---|
| ![Quick Settings](docs/images/04_quick_settings.png) | ![Home Panel](docs/images/03_home_panel.png) |

| AI Plan Limits (Local Codex, Antigravity & OpenCode) | Memory (Ring + Top 6 Processes) |
|---|---|
| ![AI Limits](docs/images/05_ai_limits.png) | ![Memory Popover](docs/images/06_memory.png) |

| Processor (Live Sparkline + Top 6 Processes) | Spotlight Command Palette (`Win+Alt+Space`) |
|---|---|
| ![Processor Popover](docs/images/07_processor.png) | ![Spotlight Command Palette](docs/images/09_command_palette.png) |

---

## Quick Start & Global Shortcuts

Download `glaze.exe` and the `.bat` launchers from the [latest release](https://github.com/tharunganeshb/glaze/releases/latest):

| Shortcut | Action |
|---|---|
| `Win` (lone tap) | Toggle **Glaze Native Rust Start Menu** (all `Win+*` combos still work normally) |
| `Win + Alt + H` | **Hide / Reappear** the floating Glaze bar on all monitors |
| `Win + Alt + T` | Toggle **Click-Through Mode** (hold `Ctrl` to click bar while enabled) |
| `Win + Alt + E` | Open **Glaze Studio** (or right-click anywhere on the bar) |
| `Win + Alt + Space` | Open **Spotlight Command Palette** (math, units, timers, 10 web search engines) |
| `Win + Alt + A` | Open **Quick Settings** (dual-monitor DDC/CI brightness, volume, Eyedropper) |
| `Win + Alt + V` | Open **Home Panel / Stash & Clipboard** |
| `Win + Alt + P` | Cycle Workspace Profile (`Work` / `Dev` / `Focus` / `Gaming`) |
| `Win + Alt + Arrows / C` | **Win10 Snap Tiling** (Left / Right / Top / Bottom / Center Focus) |

### Included `.bat` Launchers
- **`launch-glaze.bat`** — launches `glaze.exe` directly (replaces Windows taskbar + Win-key Start Menu with watchdog guard).
- **`launch-glaze-try.bat`** — launches `glaze.exe --try` (safe side-by-side preview without hiding your taskbar or taking `Win`).
- **`run-try-studio.bat`** — launches `glaze.exe --try --studio` (preview mode with Glaze Studio open).
- **`restore-taskbar.bat`** — immediately runs `glaze.exe --restore` to restore primary & secondary taskbars anytime.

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
