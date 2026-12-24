@echo off
rem Installs Northstar on this PC: double-click this file. Windows asks for administrator rights once.
rem What it installs, in order, and its options: scripts\install.ps1 (for example: Install.cmd -Skip clip,code, or -Plan).
rem Run it again any time: parts already installed are kept, parts that failed are tried again.
fltmc >nul 2>&1 || (
  powershell -NoProfile -Command "Start-Process -Verb RunAs -FilePath '%~f0' -ArgumentList '%* '" || pause
  exit /b
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1" -Pause %*
