# Puts another version of one of Northstar's Python parts in. Manage > Updates starts this (engine-room\src\manage\updates.rs), which has
# moved the old one aside before "install" and puts it back when this ends with an error or the new one doesn't work.
#   -Do fetch     while the part still works: brings everything the set-up will need into uv's own store, so that the set-up takes little time.
#                 Nothing of the part changes. It may fail for a reason of its own: then nothing was changed either.
#   -Do install   the usual set-up script, in the place that is free now, held to this version
#   -Key voice | speech | music | clip | cad      -Version <number>, or for clip and a music without numbers the whole commit
# Log: <Engine>\logs\update-part.log
param([Parameter(Mandatory = $true)][ValidateSet('fetch', 'install')][string]$Do, [Parameter(Mandatory = $true)][ValidateSet('voice', 'speech', 'music', 'clip', 'cad')][string]$Key, [Parameter(Mandatory = $true)][ValidatePattern('^[A-Za-z0-9._+-]{1,64}$')][string]$Version)
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
$Root = Split-Path -Parent $PSScriptRoot; $Uv = "$Root\tools\uv\uv.exe"; $Manage = "$Root\manage"; $Tmp = "$Manage\get-$Key"
"$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $Do $Key $Version"
if (-not (Test-Path -LiteralPath $Uv)) { throw "uv is not there: $Uv" }
$env:UV_PYTHON_INSTALL_DIR = "$Root\tools\python"; $env:UV_CACHE_DIR = "$Root\tools\uv-cache"
New-Item -ItemType Directory -Force $Manage | Out-Null

# A program's own error lines are only text here; its exit code says how it went.
function Run([string]$exe, [string[]]$a) {
    "> $exe $($a -join ' ')"
    $ErrorActionPreference = 'Continue'; & $exe @a 2>&1 | ForEach-Object { "  $_" }; $c = $LASTEXITCODE; $ErrorActionPreference = 'Stop'
    if ($c) { throw "$(Split-Path -Leaf $exe) ended with code $c" }
}
# The packages of a part, into a folder that is thrown away: what stays is uv's store. Linked, not copied, so it takes no room twice.
function Get-Packages([string]$python, [string[]]$what, [string]$index = '') {
    $a = @('pip', 'install', '--python', $python, '--target', $Tmp, '--link-mode', 'hardlink'); if ($index) { $a += '--index-url', $index }
    Run $Uv ($a + $what)
}
# The set-up script takes no version for these. uv holds every "pip install" to the versions in this file (UV_CONSTRAINT), whoever starts it.
function Set-Version([string]$package) {
    if ($Manage -match '\s') { throw "Northstar's folder has a space in its name, and uv can't be told the version then." }
    [IO.File]::WriteAllText("$Manage\version-$Key.txt", "$package==$Version`n"); $env:UV_CONSTRAINT = "$Manage\version-$Key.txt"
}
function Set-Up([string]$file, [hashtable]$with = @{}) {
    $f = "$PSScriptRoot\$file"; $can = (Get-Command $f).Parameters
    $use = @{}; foreach ($k in $with.Keys) { if ($can -and $can.ContainsKey($k)) { $use[$k] = $with[$k] } }
    "> $file $(@($use.Keys | ForEach-Object { "-$_ $($use[$_])" }) -join ' ')"
    & $f @use
}
$Voice = "$Root\audio\voice\.venv\Scripts\python.exe"; $Speech = "$Root\audio\speech\.venv\Scripts\python.exe"
try {
    if ($Do -eq 'fetch') {
        if (Test-Path -LiteralPath $Tmp) { Remove-Item -LiteralPath $Tmp -Recurse -Force }
        switch ($Key) {
            # The same packages as in the set-up scripts. One that is missing here only makes the set-up longer.
            'voice' { Set-Version 'chatterbox-tts'; Get-Packages $Voice @('torch==2.6.0', 'torchaudio==2.6.0') 'https://download.pytorch.org/whl/cu124'; Get-Packages $Voice @('chatterbox-tts', 'soundfile', 'setuptools<81') }
            'speech' { Set-Version 'sherpa-onnx'; Get-Packages $Speech @('sherpa-onnx', 'numpy', 'soundfile') }
            'cad' { Get-Packages "$Root\cad\.venv\Scripts\python.exe" @("cadquery==$Version") }
            'clip' {
                New-Item -ItemType Directory -Force "$Tmp-src" | Out-Null; $zip = "$Root\clip\autoclip-$Version.zip"
                if (-not (Test-Path -LiteralPath $zip)) { Run 'curl.exe' @('-L', '--fail', '-s', '-S', '-o', "$zip.part", "https://codeload.github.com/artbyjazi/autoclip/zip/$Version"); Move-Item -LiteralPath "$zip.part" $zip }
                Expand-Archive -LiteralPath $zip "$Tmp-src" -Force; $src = (Get-ChildItem -LiteralPath "$Tmp-src" -Directory | Select-Object -First 1).FullName
                Get-Packages "$Root\clip\.venv\Scripts\python.exe" @("$src[gpu]")
            }
            'music' {   # its source lies ready beside the old one
                $new = Get-ChildItem -LiteralPath "$Root\audio" -Directory -Filter 'ace-step.new-*' | Select-Object -First 1; if (-not $new) { throw 'the new source is not there' }
                $env:UV_LINK_MODE = 'hardlink'; Run $Uv @('sync', '--project', $new.FullName)
                Remove-Item -LiteralPath "$($new.FullName)\.venv" -Recurse -Force   # an environment does not survive a move: "install" makes it in its real place
            }
        }
    } else {
        switch ($Key) {
            'voice' { Set-Version 'chatterbox-tts'; Set-Up 'setup-audio.ps1' @{ Only = 'voice' } }
            'speech' { Set-Version 'sherpa-onnx'; Set-Up 'setup-audio.ps1' @{ Only = 'voice' } }
            'music' { Set-Up 'setup-audio.ps1' @{ Only = 'music' } }   # it finds the new source in its place, and only makes its environment
            'clip' { Set-Up 'setup-clip.ps1' @{ Commit = $Version } }
            'cad' { Set-Up 'setup-cad.ps1' @{ Version = $Version } }
        }
    }
    'ok'; $code = 0
} catch { "error: $($_.Exception.Message)"; $code = 1 }
foreach ($d in $Tmp, "$Tmp-src") { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue } }
exit $code
