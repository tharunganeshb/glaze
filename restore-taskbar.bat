@echo off
cd /d "%~dp0"
if exist "target\release\win10-better-ui.exe" (
    "target\release\win10-better-ui.exe" --restore
) else (
    "target\fast\win10-better-ui.exe" --restore
)
pause
