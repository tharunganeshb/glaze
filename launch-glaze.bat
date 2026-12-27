@echo off
title Glaze v6.0.0 — 3D Volumetric Liquid Glassmorphism Shell
setlocal
set "EXE=%~dp0dist\glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\win10-better-ui.exe"
if not exist "%EXE%" (
    echo [ERROR] glaze.exe not found next to this script or in dist\.
    pause
    exit /b 1
)
echo Launching Glaze v6.0.0 (3D Liquid Pink Glassmorphism taskbar + Live Dock Hover Previews + Smooth 220ms Handoff + Alt+Tab + Start Menu + watchdog guard)...
echo Shortcuts: Win = Start ^| Alt+Tab = Switcher ^| Alt+Space = Palette ^| Ctrl+Alt+Q = Quick ^| Ctrl+Shift+V = Clipboard ^| Ctrl+Alt+T = Tray ^| Ctrl+Alt+N = Alerts ^| Ctrl+Alt+D = Calendar ^| Ctrl+Alt+X = Click-Through ^| Ctrl+Alt+H = Hide/Show ^| Ctrl+Alt+, = Studio
start "" "%EXE%"
endlocal
