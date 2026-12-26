@echo off
cd /d "%~dp0"
if exist "dist\glaze.exe" (
    start "" "dist\glaze.exe" --try --studio
) else if exist "target\release\win10-better-ui.exe" (
    start "" "target\release\win10-better-ui.exe" --try --studio
) else (
    start "" "target\fast\win10-better-ui.exe" --try --studio
)
