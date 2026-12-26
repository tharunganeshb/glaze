@echo off
title Glaze v3.0.0 — Replace Windows Taskbar & Start Menu
setlocal
set "EXE=%~dp0dist\glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\win10-better-ui.exe"
if not exist "%EXE%" (
    echo [ERROR] glaze.exe not found next to this script or in dist\.
    pause
    exit /b 1
)
echo Launching Glaze v3.0.0 (replaces Windows taskbar + Win-key Start Menu with automatic watchdog guard)...
echo Shortcuts: Win = Start | Win+Alt+N = Action Center | Win+Alt+D = Calendar | Win+Alt+B = Tray | Win+Alt+V = Clipboard | Win+Alt+H = Hide/Show | Win+Alt+T = Click-Through | Win+Alt+E = Studio
start "" "%EXE%"
endlocal
