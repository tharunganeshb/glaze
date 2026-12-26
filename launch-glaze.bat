@echo off
title Glaze v2.0.0 — Replace Windows Taskbar
setlocal
set "EXE=%~dp0dist\glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\win10-better-ui.exe"
if not exist "%EXE%" (
    echo [ERROR] glaze.exe not found next to this script or in dist\.
    pause
    exit /b 1
)
echo Launching Glaze v2.0.0 (replacing Windows taskbar with automatic watchdog guard)...
echo Tip: Right-click the bar or press Win+Alt+E -> Safety ^& About -> Quit Glaze to restore your taskbar anytime.
start "" "%EXE%"
endlocal
