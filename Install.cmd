@echo off
rem Installs Northstar on this PC: double-click this file. Windows asks for administrator rights once.
rem What it installs, in order, and its options: scripts\install.ps1 (for example: Install.cmd -Skip clip,code, or -Plan).
rem Run it again any time: parts already installed are kept, parts that failed are tried again.
rem Not an administrator window: ask Windows, and say who asked (-For), because another account's password may be typed in.
rem ns: the path in a variable, so a user name with an apostrophe works.
set "ns=%~f0"
if not "%~1"=="-For" fltmc >nul 2>&1 || (
  powershell -NoProfile -Command "try { Start-Process -Verb RunAs -FilePath $env:ns -ArgumentList ('-For ' + [Security.Principal.WindowsIdentity]::GetCurrent().User.Value + ' %* ') } catch { Write-Host 'Windows gave no permission (No was clicked, or no administrator password was typed), so nothing was installed.'; exit 1 }" || goto no
  exit /b 0
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1" -Pause %*
exit /b %errorlevel%
:no
pause
exit /b 1
