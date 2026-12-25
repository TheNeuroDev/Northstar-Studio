# Installs the Clip engine: autoclip (github.com/artbyjazi/autoclip, MIT) into C:\Northstar\Engine\clip.
# Studio > Clip runs it through tools\clip_run.py: YouTube link in, captioned vertical clips out.
# Everything runs locally: Whisper (faster-whisper) for the transcript, your own llama-server (northstar-chat)
# to pick the moments, MediaPipe for speaker tracking, ffmpeg for the export. No API keys, no telemetry.
#
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-clip.ps1
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-clip.ps1 -Commit <sha>   # a newer autoclip
#
# Layout (all under C:\Northstar\Engine\clip, keep it out of any synced folder: it holds a venv and downloaded videos):
#   src\      autoclip source at the pinned commit      .venv\   its Python 3.11 environment
#   home\     AUTOCLIP_HOME: config.json, database, media\, work\, exports\     hf\   Whisper model cache
# Re-running is safe: it reinstalls the package and rewrites config.json, and keeps home\ and hf\.
param(
    [string]$Commit = '5d0eac36fa615b79dd2104083bf273a96f8d68bb',   # autoclip main, 2026-08-01
    [string]$Whisper = 'large-v3-turbo'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Root = Split-Path -Parent $PSScriptRoot; $Dir = "$Root\clip"
. "$Root\llm-config.ps1"   # Get-GpuVendor and the "gpu" setting (gw\gpu.ps1)
$OnGpu = (Get-GpuSupport (Get-GpuVendor (Get-GpuSetting)) 'clip') -eq 'gpu'   # Whisper uses NVIDIA cards only; else the processor
$Uv = "$Root\tools\uv\uv.exe"
if (-not (Test-Path $Uv)) { throw "uv not found at $Uv (setup-audio.ps1 installs it)" }
$env:UV_PYTHON_INSTALL_DIR = "$Root\tools\python"; $env:UV_CACHE_DIR = "$Root\tools\uv-cache"
$env:HF_HOME = "$Dir\hf"; $env:AUTOCLIP_HOME = "$Dir\home"
$ff = "$Root\tools\ffmpeg\bin"
if (-not (Test-Path "$ff\ffmpeg.exe")) { throw "ffmpeg not found in $ff (run tools\install-ffmpeg.ps1 first)" }
$env:PATH = "$ff;$env:PATH"
New-Item -ItemType Directory -Force $Dir, "$Dir\home", "$Dir\hf" | Out-Null

Write-Host "1/5 autoclip source ($($Commit.Substring(0, 7)))"
$zip = "$Dir\autoclip-$Commit.zip"
if (-not (Test-Path $zip)) { & curl.exe -fsSL -o $zip "https://codeload.github.com/artbyjazi/autoclip/zip/$Commit"; if ($LASTEXITCODE) { throw 'download failed' } }
if (Test-Path "$Dir\src") { Remove-Item -Recurse -Force "$Dir\src" }
Expand-Archive $zip "$Dir\unzip" -Force
Move-Item (Get-ChildItem "$Dir\unzip" -Directory | Select-Object -First 1).FullName "$Dir\src"
Remove-Item -Recurse -Force "$Dir\unzip"
Set-Content "$Dir\src\NORTHSTAR-COMMIT.txt" $Commit

Write-Host '2/5 Python 3.11 environment'
if (-not (Test-Path "$Dir\.venv\Scripts\python.exe")) { & $Uv venv --python 3.11 "$Dir\.venv"; if ($LASTEXITCODE) { throw 'uv venv failed' } }
$Py = "$Dir\.venv\Scripts\python.exe"

Write-Host "3/5 autoclip$(if ($OnGpu) { ' + CUDA libraries for Whisper' }) (a few GB the first time)"
& $Uv pip install --python $Py "$Dir\src$(if ($OnGpu) { '[gpu]' })"; if ($LASTEXITCODE) { throw 'pip install failed' }

Write-Host '4/5 face-tracking models and the Whisper model'
& "$Dir\.venv\Scripts\autoclip.exe" fetch-models; if ($LASTEXITCODE) { throw 'fetch-models failed' }
& $Py -I -c "from faster_whisper import download_model; print(download_model('$Whisper'))"; if ($LASTEXITCODE) { throw 'whisper download failed' }

Write-Host '5/5 settings: local llama-server (northstar-chat) picks the clips'
# The OpenAI-compatible provider pointed at llama-server: nothing leaves this PC and no key is needed.
$cfg = [ordered]@{
    active_provider = 'openai'
    providers = [ordered]@{ openai = [ordered]@{ model = 'northstar-chat'; base_url = 'http://127.0.0.1:8099/v1' } }
    whisper = [ordered]@{ model = $Whisper; compute_type = ''; language = ''; diarization = $false }
    clips = [ordered]@{ min_duration_s = 20; max_duration_s = 75; max_clips = 3 }
    ingest = [ordered]@{ cookies_from_browser = ''; prefer_youtube_captions = $false }
    export = [ordered]@{ ratio = '9:16'; caption_style = 'bold_pop'; prefer_hardware_encoder = $true }
}
[IO.File]::WriteAllText("$Dir\home\config.json", ($cfg | ConvertTo-Json -Depth 6), (New-Object Text.UTF8Encoding($false)))   # no BOM: Python's json refuses one
& "$Dir\.venv\Scripts\autoclip.exe" doctor
Write-Host 'ok clip engine installed'
