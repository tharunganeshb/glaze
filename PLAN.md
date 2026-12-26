# Windows 10 Better UI — Master Architecture & Customization Plan

**Product:** Qgenx Windows 10 Better UI (`win10-better-ui.exe`)
**Target OS:** Windows 10 22H2 (build 19045+) & Windows 11 (22000+)
**License Model:** Clean-Room Proprietary (Qgenx) + MIT/Apache-2.0 vendored rendering/motion crates (`smooth-motion`, `smooth-shapes`, `smooth-compose`)
**Toolchain:** Rust `1.99.1` (`x86_64-pc-windows-gnu` on `E:\Rust\`)

---

## 1. Clean-Room Boundary

- **Vendored under MIT / Apache-2.0 (`vendor/`):**
  - `smooth-motion` — interruptible spring physics and motion tokens
  - `smooth-shapes` — OKLab/sRGB color math, wallpaper palette extraction, rounded geometry
  - `smooth-compose` — Windows DirectComposition + Direct2D/DirectWrite glass, shadows, sprites, thumbnails
- **Written 100% clean-room (`crates/`):**
  - `crates/core` (`win10ui-core`) — config schema, customization studio tokens, workspace profiles, island layout engine, snap zones, custom island parser, unit tests
  - `crates/platform` (`win10ui-platform`) — Win10/Win11 Win32/DWM/WinRT probes, Accent Acrylic fallback, app/window enumeration, audio/media/brightness, safe taskbar watchdog, fullscreen game yield, window snapping, clipboard + Win10 offline OCR, custom JSON island poller
  - `crates/shell` (`win10ui-shell`) — native floating glass bar, expandable dynamic pill, Quick Settings, Command Palette, Alt+Tab switcher, **Visual Customization Studio**, and CLI (`--try`, `--probe`, `--restore`, `--guard`, `--quit`)

Zero GPL-3.0 code is used anywhere in this repository.

---

## 2. How We Surpass Smooth 0.4.1 — Deeper Edit & Customization Options

| Category | Smooth 0.4.1 | Windows 10 Better UI (Ours) |
|---|---|---|
| **OS Support** | Win11 26300 only | Win10 19045+ & Win11 with tiered backdrop (`Auto` / `HostBackdrop` / `Win10 Acrylic` / `Wallpaper Blur` / `Solid`) |
| **Bar Geometry & Placement** | Bottom/top, fixed height/gaps | **Full live geometry editor:** edge (`Bottom` / `Top` / `Left` / `Right`), bar height (`36–64px`), edge margin (`0–24px`), island gap (`4–24px`), corner radius (`0–28px` pill-to-sharp), icon size (`20–40px`), per-monitor override |
| **Glass & Visual Surface** | Dark/Light + wallpaper tint | **Deep surface editor:** backdrop mode, blur radius (`0–48px`), tint opacity (`0–100%`), border rim thickness & opacity, shadow strength (`0–100%`), custom accent hex override or wallpaper palette extraction, custom font family & UI scale (`85%–135%`) |
| **Motion & Feel** | Calm toggle + 3 speeds | **Full motion studio:** preset (`Snappy` / `Silky` / `Bouncy` / `Calm` / `Instant`), spring stiffness, spring damping, hover magnification (`1.0x–1.5x`), click ripple on/off, reduced-motion respect |
| **Islands & Custom Widgets** | Fixed built-in islands | **Drag/reorder + toggle every island** + **Custom JSON/Command Island SDK** (display any local JSON file, HTTP endpoint, or script output as a live bar island with custom icon/ring/label/alert threshold) |
| **Workspace Profiles** | Single static config | **Multi-profile switcher** (`Work`, `Dev`, `Focus`, `Gaming`, custom profiles) changing pinned apps, visible islands, theme, auto-hide, and DND in 1 click or via auto-rules |
| **Window Management** | Drag preview only | **Win10 Snap Zones & Keyboard Tiling** (`Win+Alt+Arrows`, halves/thirds/quarters/center, configurable outer & inner gaps) |
| **Game & Fullscreen Safety** | Untested | **Fullscreen/Game Auto-Yield:** detects fullscreen DirectX/Vulkan/presentation mode, pauses stat polling to ~0% CPU, suppresses popups/hotkeys |
| **Clipboard & Screenshots** | List + drag stash | **Offline Win10 OCR** (`Windows.Media.Ocr`) on captured screenshots, smart paste (plain text, strip URL trackers, JSON format), auto-expire sensitive items |
| **Hotkeys** | Fixed list with on/off | **Fully rebindable hotkey map** per action + instant hand-back to Windows |
| **Config & Import/Export** | Manual `config.toml` edit | **Built-in Live Visual Editor** (instant preview as you drag sliders) + **JSON/TOML theme preset import/export** + one-click reset |

---

## 3. Phased Delivery Roadmap

### Phase 1: Foundation, Win10 API Probe & Safe `--try` Floating Bar
- Vendor MIT/Apache-2.0 crates & scaffold workspace (`win10ui-core`, `win10ui-platform`, `win10ui-shell`).
- Run `win10-better-ui --probe` on Windows 10 19045 to verify DirectComposition, `Backdrop::Wallpaper`, `SetWindowCompositionAttribute` (Win10 Acrylic), DPI, monitor geometry, window enumeration, and audio/system stats.
- Ship working `--try` floating glass bar with running/pinned apps, clock/date, CPU/RAM island, wallpaper-adaptive palette, and TOML config hot-reload.

### Phase 2: Dynamic Center Pill, Quick Settings & Live Visual Editor
- Expandable center pill: media playback (SMTC) + waveform, volume OSD, running timer / Pomodoro, mic/cam privacy indicator.
- Quick Settings panel: master volume, per-app volume mixer, audio output switcher, monitor brightness, power mode, night light shortcut.
- **Visual Customization Studio** window/panel: live sliders & toggles for bar geometry, glass/blur/opacity/rim/shadow, motion stiffness/damping, island visibility/order, and preset import/export.

### Phase 3: Safe Taskbar Replacement, Watchdog, Command Palette & Snap Tiling
- Dedicated watchdog guard process (`--guard`) that snapshots `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` state and guarantees taskbar restoration on exit, crash, or Task Manager kill; `--restore` CLI failsafe.
- Actionable Command Palette (`Win` / `Win+Space`): apps, calculator, unit/currency/time conversions, web shortcuts, custom TOML commands, and window actions.
- Live `Alt+Tab` window switcher + **Win10 Snap Zones & keyboard tiling** + **Fullscreen/Game Auto-Yield**.

### Phase 4: Power Features (Beyond Smooth)
- Workspace Profiles (`Work`, `Dev`, `Focus`, `Gaming`) with instant switching and per-profile overrides.
- Clipboard history + Stash + **Offline Win10 OCR** on image/screenshot entries + smart paste transforms.
- **Custom Island SDK**: poll local JSON files or shell commands into live islands with progress rings and alert states.
- Win10 System Tray bridge + graceful notification handling.

### Phase 5: Polish, Multi-Monitor Verification & Packaging
- First-run `--try` onboarding flow, multi-monitor & mixed-DPI hardening, reduced-motion & high-contrast checks.
- Release build optimization (`lto = "fat"`, `opt-level = "s"`, `strip = true`), portable `.exe` + optional installer/uninstaller + full test suite verification.
