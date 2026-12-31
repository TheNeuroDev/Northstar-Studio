@echo off
rem Installs Northstar on this PC: double-click this file. Windows asks for administrator rights once.
rem What it installs, in order, and its options: scripts\install.ps1 (for example: Install.cmd -Skip clip,code, or -Plan).
rem It opens Northstar's page after a few seconds and ends; the rest is installed while you use the page.
rem Run it again any time: parts already installed are kept, parts that failed are tried again.
rem Not an administrator window: start-install.ps1 asks Windows first.
set "run=install"
fltmc >nul 2>&1 || set "run=start-install"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\%run%.ps1" %*
if not errorlevel 1 exit /b 0
pause
exit /b 1
