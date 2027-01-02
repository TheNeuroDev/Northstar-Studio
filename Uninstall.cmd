@echo off
rem Removes Northstar from this PC: double-click this file. Windows asks for administrator rights once.
rem It shows everything it will remove, asks you to type REMOVE, and keeps your files unless you type DELETE.
rem Options: desktop\tools\uninstall.ps1 (for example: Uninstall.cmd -Plan). Also on the page: Settings > Uninstall Northstar.
rem Not an administrator window: ask Windows. -For marks the second start, so this never asks twice.
rem ns: the path in a variable, so a user name with an apostrophe works.
set "ns=%~f0"
if not "%~1"=="-For" fltmc >nul 2>&1 || (
  powershell -NoProfile -Command "try { Start-Process -Verb RunAs -FilePath $env:ns -ArgumentList ('-For ' + [Security.Principal.WindowsIdentity]::GetCurrent().User.Value + ' %* ') } catch { Write-Host 'Windows gave no permission (No was clicked, or no administrator password was typed), so nothing was removed.'; exit 1 }" || goto no
  exit /b 0
)
rem One line, and not from inside this folder: the folder the install line made is removed too, and this file with it ((goto) ends it without looking for it).
cd /d "%TEMP%" & powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0desktop\tools\uninstall.ps1" %* & pause & (goto) 2>nul
:no
pause
exit /b 1
