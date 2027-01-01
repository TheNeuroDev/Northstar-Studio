# uv, the Python manager that voice, music, Clip, 3D CAD and private search are installed with: tools\uv\uv.exe. Kept when it is there.
. "$PSScriptRoot\install-state.ps1"
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
if (Test-Path -LiteralPath "$PSScriptRoot\uv\uv.exe") { return }
$zip = "$InstallDir\download\uv.zip"
Get-File 'https://github.com/astral-sh/uv/releases/latest/download/uv-x86_64-pc-windows-msvc.zip' $zip 'uv, which installs it'
try { Expand-Archive -Force -LiteralPath $zip -DestinationPath "$PSScriptRoot\uv" } finally { Remove-Item -LiteralPath $zip -Force }
