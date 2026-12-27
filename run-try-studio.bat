@echo off
title Glaze v6.0.0 — Preview + Studio
setlocal
set "EXE=%~dp0dist\glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0glaze.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\win10-better-ui.exe"
if not exist "%EXE%" (
    echo [ERROR] glaze.exe not found next to this script or in dist\.
    pause
    exit /b 1
)
echo Launching Glaze v6.0.0 (--try --studio)...
start "" "%EXE%" --try --studio
endlocal
