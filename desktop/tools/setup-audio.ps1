# One-time setup of the audio engines on the desktop. Re-runnable: it goes on where it stopped. Log: C:\Northstar\Engine\logs\audio-setup.log
#   -Only music | voice   one of the two (voice brings Talk's speech server along); without it both
#   uv (Python manager)  -> C:\Northstar\Engine\tools\uv\uv.exe
#   ACE-Step 1.5 (music) -> C:\Northstar\Engine\audio\ace-step   (its own .venv, REST API on 127.0.0.1:8001; its model: setup's Your Studio)
#   Chatterbox           -> C:\Northstar\Engine\audio\voice\.venv (served by C:\Northstar\Engine\audio\voice_server.py on 127.0.0.1:8002;
#                           its model: setup's Your Studio)
#   Talk's speech server -> C:\Northstar\Engine\audio\speech\.venv (CPU only: sherpa-onnx, no torch; served by
#                           C:\Northstar\Engine\audio\speech_server.py on 127.0.0.1:8003) with its two models:
#     speech-to-text       -> C:\Northstar\Engine\audio\stt\parakeet (Parakeet TDT 0.6B v3 INT8, about 490 MB download)
#     Kokoro voice         -> C:\Northstar\Engine\audio\tts\kokoro   (Kokoro-82M v1.0, about 335 MB download; Talk's CPU voice and
#                             its fallback when Chatterbox is not loaded or is busy)
param([ValidateSet('music', 'voice')][string[]]$Only = @('music', 'voice'))
$Root = Split-Path -Parent $PSScriptRoot   # the Northstar folder (this script lives in its tools folder)
. "$PSScriptRoot\install-state.ps1"   # Get-File, Invoke-SetupOk: they tell the page how far it is
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Log = "$Root\logs\audio-setup.log"
$Uv = "$Root\tools\uv\uv.exe"
$Ace = "$Root\audio\ace-step"
$VoiceVenv = "$Root\audio\voice\.venv"
$env:UV_PYTHON_INSTALL_DIR = "$Root\tools\python"   # keep everything in the Northstar folder
$env:UV_CACHE_DIR = "$Root\tools\uv-cache"
$env:UV_LINK_MODE = 'copy'

function Log($m) { Add-Content -Path $Log -Value "$(Get-Date -Format 'HH:mm:ss') $m" }
function Run([string[]]$a, $cwd, $text) { Invoke-SetupOk $Uv ($a -join ' ') $cwd $text $Log }
New-Item -ItemType Directory -Force -Path (Split-Path $Log), "$Root\audio\voice", "$Root\audio\voices" | Out-Null
Log '=== audio setup started ==='

# 1. uv
& "$PSScriptRoot\setup-uv.ps1"
Log ("uv: " + (& $Uv --version))

# 2. ACE-Step 1.5
if ('music' -in $Only) {
if (-not (Test-Path "$Ace\pyproject.toml")) {
    Log 'downloading ACE-Step 1.5 source'
    $zip = "$InstallDir\download\acestep.zip"; Remove-Item "$Root\audio\_ace_tmp" -Recurse -Force -ErrorAction SilentlyContinue
    Get-File 'https://codeload.github.com/ace-step/ACE-Step-1.5/zip/refs/heads/main' $zip 'ACE-Step'
    Expand-Archive -Force $zip "$Root\audio\_ace_tmp"
    # Models that stayed when Music was removed (gw\setup.ps1) are in that folder already: the program comes beside them.
    New-Item -ItemType Directory -Force $Ace | Out-Null
    Get-ChildItem -LiteralPath (Get-ChildItem "$Root\audio\_ace_tmp" -Directory | Select-Object -First 1).FullName -Force | Where-Object { -not (Test-Path -LiteralPath "$Ace\$($_.Name)") } | Sort-Object { $_.Name -eq 'pyproject.toml' } | Move-Item -Destination $Ace
    Remove-Item "$Root\audio\_ace_tmp", $zip -Recurse -Force -ErrorAction SilentlyContinue
}
# Which ACE-Step model it loads is your pick in setup's Your Studio step (gw\picker-audio.ps1 writes ACESTEP_CONFIG_PATH
# and ACESTEP_LM_MODEL_PATH here, and config\music.json). No model is chosen for you: a new .env gets only the engine's
# settings, an existing one is kept, and a pick saved in config\music.json is written back (after a reinstall).
if (-not (Test-Path "$Ace\.env")) { "ACESTEP_LM_BACKEND=pt`r`nACESTEP_DOWNLOAD_SOURCE=huggingface`r`n" | Set-Content -Encoding ascii -NoNewline "$Ace\.env" }
$pick = $null; try { $pick = [IO.File]::ReadAllText("$Root\config\music.json") | ConvertFrom-Json } catch {}
if ($pick -and "$($pick.dit)" -match '^[\w.-]{1,80}$' -and "$($pick.lm)" -match '^[\w.-]{0,80}$') {
    $want = [ordered]@{ ACESTEP_CONFIG_PATH = "$($pick.dit)"; ACESTEP_LM_MODEL_PATH = "$($pick.lm)"; ACESTEP_INIT_LLM = $(if ("$($pick.lm)") { 'true' } else { 'false' }) }
    # A small graphics card: ACE-Step's parts take turns on it (written with the pick; docs/en/API.md there).
    if ($pick.offload -eq $true) { $want['ACESTEP_OFFLOAD_TO_CPU'] = 'true'; $want['ACESTEP_OFFLOAD_DIT_TO_CPU'] = 'true' }
    $keep = @(Get-Content "$Ace\.env" | Where-Object { -not ($_ -match '^\s*([A-Z0-9_]+)\s*=' -and $want.Contains($Matches[1])) })
    @($keep) + @(foreach ($k in $want.Keys) { "$k=$($want[$k])" }) | Set-Content -Encoding ascii "$Ace\.env"
    Log "music model: $($pick.dit) $($pick.lm) (config\music.json)"
}
Run @('sync') $Ace 'ACE-Step''s programs'
}

# 3. Chatterbox (Python 3.11, torch 2.6 + CUDA 12.4). setuptools<81: resemble-perth (watermarker)
#    imports pkg_resources; without it the model fails to load with "NoneType is not callable".
if ('voice' -notin $Only) { Log '=== audio setup finished ==='; return }
if (-not (Test-Path "$VoiceVenv\Scripts\python.exe")) { Run @('venv', "`"$VoiceVenv`"", '--python', '3.11') "$Root\audio\voice" 'Python' }
$py = "$VoiceVenv\Scripts\python.exe"
Run @('pip', 'install', '--python', "`"$py`"", 'torch==2.6.0', 'torchaudio==2.6.0', '--index-url', 'https://download.pytorch.org/whl/cu124') "$Root\audio\voice" 'what the voice runs on'
Run @('pip', 'install', '--python', "`"$py`"", 'chatterbox-tts', 'soundfile', '"setuptools<81"') "$Root\audio\voice" 'Chatterbox'

# 4. No voice model is fetched here: you pick one (Chatterbox Turbo, the original or Multilingual) in setup's Your Studio
#    step, which downloads it into audio\voice\models and writes config\voice.json (gw\picker-audio.ps1).

# 5. Talk's speech server: its own small venv (no torch, nothing on the GPU), so it runs whatever the GPU is doing.
$SpeechVenv = "$Root\audio\speech\.venv"
New-Item -ItemType Directory -Force -Path "$Root\audio\speech" | Out-Null
if (-not (Test-Path "$SpeechVenv\Scripts\python.exe")) { Run @('venv', "`"$SpeechVenv`"", '--python', '3.11') "$Root\audio\speech" 'Python' }
Run @('pip', 'install', '--python', "`"$SpeechVenv\Scripts\python.exe`"", 'sherpa-onnx', 'numpy', 'soundfile') "$Root\audio\speech" 'Talk''s speech server'

# Download a sherpa-onnx model archive and unpack its one folder to $dest (resumes a broken download on a re-run).
function Get-Model($what, $url, $dest, $check) {
    if (Test-Path "$dest\$check") { Log "$what model: ok"; return }
    Log "downloading the $what model"
    $tmp = "$Root\audio\_model_tmp"; $arc = "$InstallDir\download\$(Split-Path $url -Leaf)"
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $tmp, (Split-Path $dest) | Out-Null
    Get-File $url $arc "the $what model"
    Say-Install "unpacking the $what model"
    & "$env:SystemRoot\System32\tar.exe" -xjf $arc -C $tmp
    $src = Get-ChildItem $tmp -Directory | Select-Object -First 1
    if ($LASTEXITCODE -or -not $src -or -not (Test-Path "$($src.FullName)\$check")) { Remove-Item $arc -Force; throw "The $what model could not be unpacked. Try again: it is downloaded anew." }
    Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
    Move-Item $src.FullName $dest
    Remove-Item $arc -Force -ErrorAction SilentlyContinue
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    Log "$what model: ok"
}
# Speech-to-text: NVIDIA Parakeet TDT 0.6B v3, INT8 (CC-BY-4.0: huggingface.co/nvidia/parakeet-tdt-0.6b-v3).
Get-Model 'speech-to-text' 'https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2' "$Root\audio\stt\parakeet" 'encoder.int8.onnx'
# Kokoro-82M v1.0 (Apache-2.0: huggingface.co/hexgrad/Kokoro-82M). The full-precision build on purpose: the int8 one
# measured about 4 times slower on a CPU without fast int8 instructions.
Get-Model 'Kokoro voice' 'https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2' "$Root\audio\tts\kokoro" 'model.onnx'
Log '=== audio setup finished ==='
