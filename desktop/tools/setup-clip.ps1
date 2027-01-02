# Installs the Clip engine: autoclip (github.com/artbyjazi/autoclip, MIT) into C:\Northstar\Engine\clip.
# Studio > Clip runs it through tools\clip_run.py: an uploaded video in, captioned vertical clips out.
# Everything runs locally: Whisper (faster-whisper) for the transcript, your own llama-server (northstar-chat)
# to pick the moments, MediaPipe for speaker tracking, ffmpeg for the export. No API keys, no telemetry.
#
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-clip.ps1
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-clip.ps1 -Commit <sha>   # a newer autoclip
#
# Layout (all under C:\Northstar\Engine\clip, keep it out of any synced folder: it holds a venv and uploaded videos):
#   src\      autoclip source at the pinned commit      .venv\   its Python 3.11 environment
#   home\     AUTOCLIP_HOME: config.json, database, media\, work\, exports\     hf\   Whisper model cache
# Re-running is safe: it reinstalls the package and rewrites config.json, and keeps home\ and hf\.
param(
    [string]$Commit = '5d0eac36fa615b79dd2104083bf273a96f8d68bb',   # autoclip main, 2026-08-01
    [string]$Whisper = 'large-v3-turbo'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Root = Split-Path -Parent $PSScriptRoot; $Dir = "$Root\clip"; $Log = "$Root\logs\clip-setup.log"
. "$PSScriptRoot\install-state.ps1"   # Get-File, Invoke-SetupOk: they tell the page how far it is
$Uv = "$Root\tools\uv\uv.exe"
if (-not (Test-Path $Uv)) { throw "uv not found at $Uv (setup-audio.ps1 installs it)" }
Use-OwnPython "$Dir\.venv"
$env:HF_HOME = "$Dir\hf"; $env:AUTOCLIP_HOME = "$Dir\home"
$ff = "$Root\tools\ffmpeg\bin"
if (-not (Test-Path "$ff\ffmpeg.exe")) { throw "ffmpeg not found in $ff (run tools\install-ffmpeg.ps1 first)" }
$env:PATH = "$ff;$env:PATH"
New-Item -ItemType Directory -Force $Dir, "$Dir\home", "$Dir\hf" | Out-Null

Write-Host "1/5 autoclip source ($($Commit.Substring(0, 7)))"
$zip = "$Dir\autoclip-$Commit.zip"
if (-not (Test-Path $zip)) { Get-File "https://codeload.github.com/artbyjazi/autoclip/zip/$Commit" "$zip.part" 'autoclip'; Move-Item "$zip.part" $zip }
if (Test-Path "$Dir\src") { Remove-Item -Recurse -Force "$Dir\src" }
Expand-Archive $zip "$Dir\unzip" -Force
Move-Item (Get-ChildItem "$Dir\unzip" -Directory | Select-Object -First 1).FullName "$Dir\src"
Remove-Item -Recurse -Force "$Dir\unzip"
Set-Content "$Dir\src\NORTHSTAR-COMMIT.txt" $Commit

Write-Host '2/5 Python 3.11 environment'
if (-not (Test-Path "$Dir\.venv\Scripts\python.exe")) { Invoke-SetupOk $Uv "venv --python 3.11 `"$Dir\.venv`"" $Dir 'Python' $Log }
$Py = "$Dir\.venv\Scripts\python.exe"
# autoclip's own command, without its .exe: uv makes that file here, so no computer but this one has it, and Windows' Smart App
# Control blocks it ("we can't confirm who published autoclip.exe"). python.exe is signed.
# Through clip_sound.py: PyAV, which faster-whisper would load, is left out (below).
$Sound = "-I `"$Root\tools\clip_sound.py`""; $Auto = "$Sound autoclip"

Write-Host '3/5 autoclip + CUDA libraries for Whisper (a few GB the first time)'
# Left out: PyAV (28 files without a signature, and Smart App Control blocked one of them, so nothing of Whisper loaded; clip_sound.py reads the
# sound with ffmpeg instead) and yt-dlp, autoclip's video downloader (Clip takes uploads only). An older installation still has them.
[IO.File]::WriteAllText("$Dir\leave-out.txt", "av; python_version < '3'`nyt-dlp; python_version < '3'`n")
Invoke-SetupOk $Uv "pip install --python `"$Py`" $(Get-OldEnough) --override `"$Dir\leave-out.txt`" `"$Dir\src[gpu]`"" $Dir 'what autoclip runs on' $Log
$null = Invoke-Setup $Uv "pip uninstall --python `"$Py`" av yt-dlp" $Dir 'autoclip' $Log

Write-Host '4/5 face-tracking models and the Whisper model'
Invoke-SetupOk $Py "$Auto fetch-models" $Dir 'the face-tracking models' $Log
Invoke-SetupOk $Py "$Sound whisper $Whisper" $Dir 'Whisper, the model that hears the words' $Log "$Dir\hf"

Write-Host '5/5 settings: local llama-server (northstar-chat) picks the clips'
# The OpenAI-compatible provider pointed at llama-server: nothing leaves this PC and no key is needed.
$cfg = [ordered]@{
    active_provider = 'openai'
    providers = [ordered]@{ openai = [ordered]@{ model = 'northstar-chat'; base_url = 'http://127.0.0.1:8099/v1' } }
    whisper = [ordered]@{ model = $Whisper; compute_type = ''; language = ''; diarization = $false }
    clips = [ordered]@{ min_duration_s = 20; max_duration_s = 75; max_clips = 3 }
    export = [ordered]@{ ratio = '9:16'; caption_style = 'bold_pop'; prefer_hardware_encoder = $true }
}
[IO.File]::WriteAllText("$Dir\home\config.json", ($cfg | ConvertTo-Json -Depth 6), (New-Object Text.UTF8Encoding($false)))   # no BOM: Python's json refuses one
$null = Invoke-Setup $Py "$Auto doctor" $Dir 'checking autoclip' $Log
Write-Host 'ok clip engine installed'
