@echo off
rem Removes Northstar from this PC: double-click this file. Windows asks for administrator rights once.
rem It shows everything it will remove, asks you to type REMOVE, and keeps your files unless you type DELETE.
rem Options: desktop\tools\uninstall.ps1 (for example: Uninstall.cmd -Plan). Also on the page: Manage > Uninstall Northstar.
fltmc >nul 2>&1 || (
  powershell -NoProfile -Command "Start-Process -Verb RunAs -FilePath '%~f0' -ArgumentList '%* '" || pause
  exit /b
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0desktop\tools\uninstall.ps1" %*
pause
