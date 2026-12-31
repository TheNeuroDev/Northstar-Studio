# Installs the 3D Models engine for Studio > 3D Models: CadQuery (github.com/CadQuery/cadquery, Apache-2.0) in its own Python
# environment in C:\Northstar\Engine\cad. It builds 3D CAD parts on the CPU with the OpenCascade kernel (the one FreeCAD uses), so
# it needs no GPU memory. The scripts it builds are written by your own Chat model (llama-server, northstar-chat):
# nothing leaves this PC and nothing else is downloaded at run time.
#
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-cad.ps1
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-cad.ps1 -Version 2.9.0   # another CadQuery
#
# Layout: C:\Northstar\Engine\cad\.venv (Python 3.11 + CadQuery, about 1-2 GB), C:\Northstar\Engine\cad\jobs (one work folder per running job).
# Keep it out of any synced folder. Re-running is safe: it reinstalls the package and keeps nothing else.
# Uninstall: delete C:\Northstar\Engine\cad (Studio keeps the parts you made; they are in your Studio folder).
param([string]$Version = '2.8.0')   # tested with tools\cad_worker.py on 2026-12-23
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Root = Split-Path -Parent $PSScriptRoot; $Dir = "$Root\cad"; $Log = "$Root\logs\cad-setup.log"
. "$PSScriptRoot\install-state.ps1"   # Invoke-SetupOk: it tells the page how far it is
$Uv = "$Root\tools\uv\uv.exe"
if (-not (Test-Path $Uv)) { throw "uv not found at $Uv (setup-audio.ps1 installs it)" }
if ($Version -notmatch '^\d+\.\d+(\.\d+)?$') { throw "-Version takes a CadQuery version number, like 2.8.0" }
$env:UV_PYTHON_INSTALL_DIR = "$Root\tools\python"; $env:UV_CACHE_DIR = "$Root\tools\uv-cache"
New-Item -ItemType Directory -Force $Dir, "$Dir\jobs" | Out-Null

Write-Host '1/3 Python 3.11 environment'
if (-not (Test-Path "$Dir\.venv\Scripts\python.exe")) { Invoke-SetupOk $Uv "venv --python 3.11 `"$Dir\.venv`"" $Dir 'Python' $Log }
$Py = "$Dir\.venv\Scripts\python.exe"

Write-Host "2/3 CadQuery $Version (a few hundred MB to download the first time)"
Invoke-SetupOk $Uv "pip install --python `"$Py`" cadquery==$Version" $Dir 'CadQuery' $Log

Write-Host '3/3 test: build a sample part and export STEP, STL and 3MF'
Invoke-SetupOk $Py "-I `"$Root\tools\cad_worker.py`" --selftest `"$Dir\jobs\selftest`"" $Dir 'building a sample part' $Log
Remove-Item -Recurse -Force "$Dir\jobs\selftest" -ErrorAction SilentlyContinue
Write-Host 'Done. Studio > 3D Models is ready (it uses the Chat model to write each part).'
