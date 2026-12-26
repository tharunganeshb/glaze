# Windows 10 Better UI — v0.4.0 Redesign & Arke Integration Plan

**Goal:** Close every real visual and functional gap revealed by all 26 Smooth 0.5.0 screenshots (`Screenshot (2618)`–`(2643)`), strip away unused clutter, link the exact tools you actually use daily (T3 Code, Antigravity, Codex, OpenCode, Brave, WhatsApp, Explorer/Arke), and integrate the newly released Rust file explorer (**Arke**).

---

## 1. Files to Touch (Next Build — Pending Approval)

- `crates/core/src/config.rs` — Add `Disks` and `AiLimits` islands, per-island popover settings, Home Panel toggles (`Music`, `Timer/Focus`, `Stash`, `To-Do`, `Calendar`), `Start & Search` pinned apps list, `T3 Code / Antigravity / Codex / OpenCode` limit source config, and `file_manager_path` (pointing to Arke or Windows Explorer).
- `crates/platform/src/disks.rs` *(new)* — Free/total disk space per drive (`GetDiskFreeSpaceExW`) + top memory/CPU process snapshots (`CreateToolhelp32Snapshot` + `GetProcessMemoryInfo` + `GetProcessTimes`) with real process icons.
- `crates/platform/src/ai_limits.rs` *(new)* — Read local T3 Code, Antigravity, Codex, OpenCode, and custom JSON usage files (Session %, Weekly %, reset countdown, burn-rate pace warning).
- `crates/platform/src/media.rs` *(new)* — Real Windows 10 SMTC (`GlobalSystemMediaTransportControlsSessionManager`) track title, artist, album art thumbnail, playback status, and seek position.
- `crates/platform/src/screenshot_stash.rs` *(new)* — Watch `Pictures\Screenshots` + clipboard image capture so new screenshots fly into the center pill with live thumbnail, dimensions, drag-out, copy, and OCR.
- `crates/platform/src/apps.rs` *(new)* — Start Menu `.lnk` + installed app indexer with real icons for the Start & Search glass panel.
- `crates/shell/src/bar.rs` — Match Smooth's clean floating glass layout: separate Disks, Memory, Processor, Date+Weather, Dynamic Center Pill (media + album art + screenshot fly-in), Apps Dock (pinned + running + Start trigger), AI Limits rings, and Quick Settings trigger; add click-to-open glass popovers anchored above each island.
- `crates/shell/src/popovers.rs` *(new)* — GPU frosted-glass popovers rendered with `smooth-compose::Glass` (replacing the remaining Win32 `quick_settings.rs`, `palette_ui.rs`, `clipboard_ui.rs` dialogs):
  1. **Memory Popover** — Ring (`49% in use`, `31.2 / 63.2 GB`) + Top 6 RAM processes with real icons.
  2. **Processor Popover** — Live CPU % + sparkline + Top 6 CPU processes with real icons.
  3. **AI Limits Popover** — T3 Code / Antigravity / Codex / OpenCode progress bars, reset timers, and pace warnings.
  4. **Home Panel** — Greeting (`Good morning, Tharun`), SMTC media player + seek bar, quick timers (`5m` / `15m` / `Focus 25`), tabbed `Stash / To-Do / Notifications`, and mini week calendar with natural-language quick add.
  5. **Start & Search Glass Panel** — Instant search (`apps, files, web, math, units, snap`), 6-column Pinned grid (including **Arke**), All Apps list, and power/settings footer.
  6. **Quick Settings Glass Popover** — 2×2 cards (Network, Bluetooth, Sound, Power), Brightness + Volume sliders, 4×2 quick tiles (Quiet, Focus, Dark, Screenshot, Colour Picker, Night Light, Cast, Accessibility), and tray/power footer.
- `crates/shell/src/studio.rs` — Expand sidebar tabs to match and surpass Smooth's 11 tabs (`General`, `Appearance`, `Bar & Layout`, `Home Panel`, `Start & Search`, `Notifications & Agents`, `Shortcuts`, `AI Limits`, `Profiles`, `Windowing`, `Safety & About`), with live drag-sliders and per-island popovers.

## 2. Database

- None. All settings, to-dos, pinned apps, and stash index remain local files under `%LOCALAPPDATA%\Win10BetterUI\`.

## 3. Before → After Summary

| Area | Current (`v0.3.0`) | Planned (`v0.4.0`) |
|---|---|---|
| Bar islands | 1 combined Stats island, text Profile/Edit buttons, static pill | Dedicated **Disks**, **Memory**, **Processor**, **Date**, **Media/Screenshot Pill**, **Apps + Start**, **AI Limits rings**, **Quick Settings** — zero cluttered text buttons |
| Popovers | Gray Win32 dialogs for Quick Settings, Palette, Clipboard | **100% GPU `smooth-compose::Glass` popovers** anchored right above each island (Memory, CPU, AI Limits, Home Panel, Start & Search, Quick Settings) |
| Daily workflow links | Generic Explorer + manual commands | Live **T3 Code / Antigravity / Codex / OpenCode** AI limits, **Arke** Rust file explorer pinned & wired as default file manager, real SMTC media + Screenshot fly-in |
| Edit & customization | 6-tab Studio (button steps) | Full 11-tab Studio with smooth sliders, drag-reorder islands, per-account AI limit visibility (`On the bar` / `In the panel` / `Hidden`), and 1-click presets |

## 4. Risks

- **Win10 SMTC & Notifications:** `GlobalSystemMediaTransportControls` works on Windows 10 19045; `UserNotificationListener` requires MSIX identity on Win10 so notifications will use our local T3 Code agent watcher + Windows toast fallback.
- **License isolation:** `Koimsurai/Arke` is **AGPL-3.0-only** — we launch/integrate `arke.exe` as an external companion app, NEVER copy AGPL source code into our proprietary Qgenx crates. (`gelenmedya/rustyfiles` is **MIT**, so its architecture/patterns are safe to study or reference if we ever build our own file module.)
- **Taskbar safety:** Keep `--try` as the default mode and `--replace` opt-in with `--guard` watchdog.

## 5. Bugs / Gaps Found During Audit

- Quick Settings, Command Palette, and Clipboard still use legacy gray Win32 dialogs instead of GPU glass popovers.
- `bar.rs` shows text buttons (`Work`, `Edit`) that clutter the dock instead of clean icon-only islands like Smooth.
- Missing Disks island, Memory/CPU top-process popovers, AI Limits island/popover, SMTC media metadata/album art, Screenshot fly-in pill, Home Panel (To-Do + Calendar + Stash), and Start & Search grid.
