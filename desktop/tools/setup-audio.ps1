# One-time setup of the audio engines on the desktop. Re-runnable. Log: C:\Northstar\Engine\logs\audio-setup.log
#   uv (Python manager)  -> C:\Northstar\Engine\tools\uv\uv.exe
#   ACE-Step 1.5 (music) -> C:\Northstar\Engine\audio\ace-step   (its own .venv, REST API on 127.0.0.1:8001; its model: setup's Your Studio)
#   Chatterbox           -> C:\Northstar\Engine\audio\voice\.venv (served by C:\Northstar\Engine\audio\voice_server.py on 127.0.0.1:8002;
#                           its model: setup's Your Studio)
#   Talk's speech server -> C:\Northstar\Engine\audio\speech\.venv (CPU only: sherpa-onnx, no torch; served by
#                           C:\Northstar\Engine\audio\speech_server.py on 127.0.0.1:8003) with its two models:
#     speech-to-text       -> C:\Northstar\Engine\audio\stt\parakeet (Parakeet TDT 0.6B v3 INT8, about 490 MB download)
#     Kokoro voice         -> C:\Northstar\Engine\audio\tts\kokoro   (Kokoro-82M v1.0, about 335 MB download; Talk's CPU voice and
#                             its fallback when Chatterbox is not loaded or is busy)
$Root = Split-Path -Parent $PSScriptRoot   # the Northstar folder (this script lives in its tools folder)
. "$Root\llm-config.ps1"   # Get-GpuVendor and the "gpu" setting (gw\gpu.ps1)
$Vendor = Get-GpuVendor (Get-GpuSetting)
$Music = (Get-GpuSupport $Vendor 'music') -ne 'no'
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
$Log = "$Root\logs\audio-setup.log"
$UvDir = "$Root\tools\uv"
$Uv = "$UvDir\uv.exe"
$Ace = "$Root\audio\ace-step"
$VoiceVenv = "$Root\audio\voice\.venv"
$env:UV_PYTHON_INSTALL_DIR = "$Root\tools\python"   # keep everything in the Northstar folder
$env:UV_CACHE_DIR = "$Root\tools\uv-cache"
$env:UV_LINK_MODE = 'copy'

function Log($m) { Add-Content -Path $Log -Value "$(Get-Date -Format 'HH:mm:ss') $m" }
function Run($exe, [string[]]$a, $cwd) {
    Log "> $exe $($a -join ' ')"
    $p = Start-Process -FilePath $exe -ArgumentList $a -WorkingDirectory $cwd -NoNewWindow -Wait -PassThru `
        -RedirectStandardOutput "$Log.out" -RedirectStandardError "$Log.err"
    Get-Content "$Log.out", "$Log.err" -ErrorAction SilentlyContinue | Select-Object -Last 15 | ForEach-Object { Log "  $_" }
    if ($p.ExitCode) { Log "  exit $($p.ExitCode)" }
    return $p.ExitCode
}
New-Item -ItemType Directory -Force -Path (Split-Path $Log), $UvDir, "$Root\audio\voice", "$Root\audio\voices" | Out-Null
Log '=== audio setup started ==='

# 1. uv
if (-not (Test-Path $Uv)) {
    Log 'downloading uv'
    $zip = "$env:TEMP\uv.zip"
    & curl.exe -L --fail -s -S -o $zip 'https://github.com/astral-sh/uv/releases/latest/download/uv-x86_64-pc-windows-msvc.zip'
    Expand-Archive -Force $zip $UvDir
    Remove-Item $zip -Force
}
Log ("uv: " + (& $Uv --version))

# 2. ACE-Step 1.5 (left out on a graphics card it can't run on yet)
if (-not $Music) { Log "music: skipped, it needs an NVIDIA graphics card for now ($Vendor)" }
else {
if (-not (Test-Path "$Ace\pyproject.toml")) {
    Log 'downloading ACE-Step 1.5 source'
    $zip = "$env:TEMP\acestep.zip"
    & curl.exe -L --fail -s -S -o $zip 'https://codeload.github.com/ace-step/ACE-Step-1.5/zip/refs/heads/main'
    Expand-Archive -Force $zip "$Root\audio\_ace_tmp"
    Move-Item (Get-ChildItem "$Root\audio\_ace_tmp" -Directory | Select-Object -First 1).FullName $Ace
    Remove-Item "$Root\audio\_ace_tmp", $zip -Recurse -Force -ErrorAction SilentlyContinue
}
# Which ACE-Step model it loads is your pick in setup's Your Studio step (gw\picker-audio.ps1 writes ACESTEP_CONFIG_PATH
# and ACESTEP_LM_MODEL_PATH here, and config\music.json). No model is chosen for you: a new .env gets only the engine's
# settings, an existing one is kept, and a pick saved in config\music.json is written back (after a reinstall).
if (-not (Test-Path "$Ace\.env")) { "ACESTEP_LM_BACKEND=pt`r`nACESTEP_DOWNLOAD_SOURCE=huggingface`r`n" | Set-Content -Encoding ascii -NoNewline "$Ace\.env" }
$pick = $null; try { $pick = [IO.File]::ReadAllText("$Root\config\music.json") | ConvertFrom-Json } catch {}
if ($pick -and "$($pick.dit)" -match '^[\w.-]{1,80}$' -and "$($pick.lm)" -match '^[\w.-]{0,80}$') {
    $want = [ordered]@{ ACESTEP_CONFIG_PATH = "$($pick.dit)"; ACESTEP_LM_MODEL_PATH = "$($pick.lm)"; ACESTEP_INIT_LLM = $(if ("$($pick.lm)") { 'true' } else { 'false' }) }
    $keep = @(Get-Content "$Ace\.env" | Where-Object { $_ -notmatch '^\s*(ACESTEP_CONFIG_PATH|ACESTEP_LM_MODEL_PATH|ACESTEP_INIT_LLM)\s*=' })
    @($keep) + @(foreach ($k in $want.Keys) { "$k=$($want[$k])" }) | Set-Content -Encoding ascii "$Ace\.env"
    Log "music model: $($pick.dit) $($pick.lm) (config\music.json)"
}
Run $Uv @('sync') $Ace | Out-Null
}

# 3. Chatterbox (Python 3.11, torch 2.6 + CUDA 12.4; the processor-only torch where it can't use the GPU). setuptools<81: resemble-perth (watermarker)
#    imports pkg_resources; without it the model fails to load with "NoneType is not callable".
if (-not (Test-Path "$VoiceVenv\Scripts\python.exe")) { Run $Uv @('venv', $VoiceVenv, '--python', '3.11') "$Root\audio\voice" | Out-Null }
$py = "$VoiceVenv\Scripts\python.exe"
Run $Uv @('pip', 'install', '--python', $py, 'torch==2.6.0', 'torchaudio==2.6.0', '--index-url', "https://download.pytorch.org/whl/$(if ((Get-GpuSupport $Vendor 'voice') -eq 'gpu') { 'cu124' } else { 'cpu' })") "$Root\audio\voice" | Out-Null
Run $Uv @('pip', 'install', '--python', $py, 'chatterbox-tts', 'soundfile', '"setuptools<81"') "$Root\audio\voice" | Out-Null

# 4. No voice model is fetched here: you pick one (Chatterbox Turbo, the original or Multilingual) in setup's Your Studio
#    step, which downloads it into audio\voice\models and writes config\voice.json (gw\picker-audio.ps1).

# 5. Talk's speech server: its own small venv (no torch, nothing on the GPU), so it runs whatever the GPU is doing.
$SpeechVenv = "$Root\audio\speech\.venv"
New-Item -ItemType Directory -Force -Path "$Root\audio\speech" | Out-Null
if (-not (Test-Path "$SpeechVenv\Scripts\python.exe")) { Run $Uv @('venv', $SpeechVenv, '--python', '3.11') "$Root\audio\speech" | Out-Null }
Run $Uv @('pip', 'install', '--python', "$SpeechVenv\Scripts\python.exe", 'sherpa-onnx', 'numpy', 'soundfile') "$Root\audio\speech" | Out-Null

# Download a sherpa-onnx model archive and unpack its one folder to $dest (resumes a broken download on a re-run).
function Get-Model($what, $url, $dest, $check) {
    if (Test-Path "$dest\$check") { Log "$what model: ok"; return }
    Log "downloading the $what model"
    $tmp = "$Root\audio\_model_tmp"; $arc = "$env:TEMP\$(Split-Path $url -Leaf)"
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $tmp, (Split-Path $dest) | Out-Null
    & curl.exe -L --fail -s -S -C - --retry 5 -o $arc $url
    if ($LASTEXITCODE) { Log "  download failed (exit $LASTEXITCODE): run this script again to resume" }
    else {
        & "$env:SystemRoot\System32\tar.exe" -xjf $arc -C $tmp
        $src = Get-ChildItem $tmp -Directory | Select-Object -First 1
        if ($LASTEXITCODE -or -not $src -or -not (Test-Path "$($src.FullName)\$check")) { Log '  could not unpack the model' }
        else {
            Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
            Move-Item $src.FullName $dest
            Remove-Item $arc -Force -ErrorAction SilentlyContinue
        }
    }
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    Log ("$what model: " + $(if (Test-Path "$dest\$check") { 'ok' } else { 'MISSING' }))
}
# Speech-to-text: NVIDIA Parakeet TDT 0.6B v3, INT8 (CC-BY-4.0: huggingface.co/nvidia/parakeet-tdt-0.6b-v3).
Get-Model 'speech-to-text' 'https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2' "$Root\audio\stt\parakeet" 'encoder.int8.onnx'
# Kokoro-82M v1.0 (Apache-2.0: huggingface.co/hexgrad/Kokoro-82M). The full-precision build on purpose: the int8 one
# measured about 4 times slower on a CPU without fast int8 instructions.
Get-Model 'Kokoro voice' 'https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2' "$Root\audio\tts\kokoro" 'model.onnx'
Log '=== audio setup finished ==='
