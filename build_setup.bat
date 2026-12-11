@echo off
setlocal
cd /d "%~dp0"
echo START %date% %time% > setup.log
set "ISDIR=%LOCALAPPDATA%\Programs\Inno Setup 7"
set "ISCC=%ISDIR%\ISCC.exe"
if exist "%ISCC%" goto compila
if exist "%ProgramFiles%\Inno Setup 7\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 7\ISCC.exe"
if exist "%ISCC%" goto compila
if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if exist "%ISCC%" goto compila
set "ISCC=%ISDIR%\ISCC.exe"
echo Scarico Inno Setup 7... >> setup.log
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol='Tls12,Tls13'; Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe' -OutFile (Join-Path $env:TEMP 'innosetup.exe')" >> setup.log 2>&1
if not exist "%TEMP%\innosetup.exe" (
  echo ERRORE: download di Inno Setup non riuscito >> setup.log
  goto fine
)
echo Installo Inno Setup 7... >> setup.log
"%TEMP%\innosetup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CURRENTUSER /DIR="%ISDIR%" >> setup.log 2>&1
if not exist "%ISCC%" (
  echo ERRORE: Inno Setup non installato >> setup.log
  goto fine
)
:compila
echo Uso: %ISCC% >> setup.log
echo Compilo il programma... >> setup.log
cargo build --release >> setup.log 2>&1
if errorlevel 1 goto fine
echo Creo l'installer... >> setup.log
"%ISCC%" "installer\SteflixStudio.iss" >> setup.log 2>&1
:fine
echo EXIT=%errorlevel% %date% %time% >> setup.log
