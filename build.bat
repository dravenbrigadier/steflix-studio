@echo off
cd /d "%~dp0"
echo Compilazione Steflix Studio in corso...
echo START > build.log
cargo build --release >> build.log 2>&1
echo EXIT=%ERRORLEVEL% >> build.log
if exist target\release\obsidianrip.exe copy /Y target\release\obsidianrip.exe ObsidianRip.exe >nul
if not exist tools mkdir tools
type build.log | findstr /C:"error" /C:"Finished" /C:"EXIT="
timeout /t 8
