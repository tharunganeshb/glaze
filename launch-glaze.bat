@echo off
cd /d "%~dp0"
if exist "dist\glaze.exe" (
    start "" "dist\glaze.exe" --try
) else if exist "target\release\win10-better-ui.exe" (
    start "" "target\release\win10-better-ui.exe" --try
) else (
    start "" "target\fast\win10-better-ui.exe" --try
)
