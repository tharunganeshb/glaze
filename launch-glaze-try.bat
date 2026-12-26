@echo off
title Glaze v2.0.0 — Safe Side-by-Side Preview
setlocal
set "EXE=%~dp0dist\glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\win10-better-ui.exe"
if not exist "%EXE%" (
    echo [ERROR] glaze.exe not found next to this script or in dist\.
    pause
    exit /b 1
)
echo Launching Glaze v2.0.0 in --try mode (floats beside your Windows taskbar without hiding it)...
start "" "%EXE%" --try
endlocal
