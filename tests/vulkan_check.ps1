# Does Northstar's AMD (Vulkan) side work on this computer? By hand, on a real Windows computer: a real AMD card, or an
# NVIDIA one standing in for it (Vulkan runs on both). It changes nothing in Northstar: the engines' Vulkan builds are
# downloaded into a folder of their own under %TEMP%, run on ports of their own, and stopped at the end.
#   powershell -ExecutionPolicy Bypass -File tests\vulkan_check.ps1                 only lists the graphics cards (reads, nothing else)
#   ... -Run                                                                         gets the builds, one chat answer and one picture
#   ... -Run -Device 1                                                               on that Vulkan device only (the list shows the numbers),
#                                                                                    for example the small AMD graphics in a laptop's processor
#   ... -Gguf <file>                                                                 another model than Chat's (a small one for a small card)
#   ... -Root D:\Northstar\Engine                                                    where Northstar is (default C:\Northstar\Engine)
# With -Run, free the GPU first (the power button on the page): two engines at once may not fit.
param([switch]$Run, [int]$Device = -1, [string]$Gguf = '', [string]$Root = 'C:\Northstar\Engine', [string]$Work = "$env:TEMP\northstar-vulkan-check")
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
$root0 = $Root; $work0 = $Work
. (Join-Path $PSScriptRoot '..\scripts\install.ps1')   # functions only: Get-Engines, Get-Json, Get-Asset, gw\gpu.ps1
$Root = $root0; $Work = $work0; $fails = 0
function Say($ok, $what) { "  $(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:fails++ } }

'== Graphics cards (from the driver''s registry entries)'
$cards = Get-GpuCards
if (-not $cards.Count) { '  none found' }
foreach ($c in $cards) { "  $($c.vendor)  $($c.name)  $($c.vram_gb) GB of its own" }
Get-CimInstance Win32_VideoController | ForEach-Object { "  driver $($_.DriverVersion)  $($_.Name)" }
"  nvidia-smi: $(if (Find-NvidiaSmi) { 'yes' } else { 'no' })   Northstar would use: $(Get-GpuVendor)"
"  processor: $((@(Get-CimInstance Win32_Processor)[0].Name).Trim())"
if (-not $Run) { ''; 'Nothing was downloaded or started. Add -Run for the real test.'; exit 0 }

$busy = @(Get-Process llama-server, sd-server -ErrorAction SilentlyContinue)
if ($busy) { ''; "Stopped: $((($busy | ForEach-Object { $_.ProcessName }) | Select-Object -Unique) -join ' and ') is running. Free the GPU with the power button on the Northstar page, then run this again."; exit 2 }
if ($Device -ge 0) { $env:GGML_VK_VISIBLE_DEVICES = "$Device" }   # this window and what it starts only
New-Item -ItemType Directory -Force -Path $Work | Out-Null
foreach ($e in (Get-Engines 'amd')) {
    ''; "== $($e.name)"
    $dir = "$Work\$($e.dir)"; $e['here'] = $dir
    if (-not (Test-Path -LiteralPath "$dir\$($e.exe)")) {
        $rel = Get-Json "https://api.github.com/repos/$($e.repo)/releases/latest"; $a = Select-ReleaseAsset $rel.assets $e.main
        if (-not $a) { Say $false "release $($rel.tag_name) has no $($e.label) build"; continue }
        "  $($rel.tag_name): $($a.name), $(Get-Asset $a "$Work\$($e.dir).zip")"
        Expand-Archive -LiteralPath "$Work\$($e.dir).zip" -DestinationPath "$Work\x-$($e.dir)" -Force
        $exe = Get-ChildItem -LiteralPath "$Work\x-$($e.dir)" -Recurse -Filter $e.exe | Select-Object -First 1
        if (-not $exe) { Say $false "the zip has no $($e.exe)"; continue }
        Move-Item -LiteralPath $exe.DirectoryName -Destination $dir
    }
    $list = (Native { & "$dir\$($e.exe)" --list-devices 2>&1 }) -join "`n"
    $list -split "`n" | Where-Object { $_ -match '(?i)vulkan\d|cpu\s' } | ForEach-Object { "  $("$_".Trim())" }
    try { Assert-EngineDevice $e $list; Say $true "$($e.exe) sees a Vulkan device"; $e['ok'] = $true } catch { Say $false $_.Exception.Message }
    if ($e.exe -eq 'llama-server.exe') { $llama = $e } else { $sd = $e }
}

''; '== One chat answer, with the settings Northstar would use'
if ($llama.ok) {
    $cfg = $null
    if (Test-Path -LiteralPath "$Root\config\chat-model.json") { $cfg = [IO.File]::ReadAllText("$Root\config\chat-model.json") | ConvertFrom-Json }
    $own = [bool]$Gguf; if (-not $own -and $cfg) { $Gguf = [string]$cfg.gguf }
    if (-not $Gguf -or -not (Test-Path -LiteralPath $Gguf)) { Say $false "no model file to test with ($Gguf): give one with -Gguf" }
    else {
        . (Join-Path $PSScriptRoot '..\desktop\llm-config.ps1')
        $c = @{ gguf = $Gguf; ctx = 8192; cpu_moe = -1; kv_type = 'q8_0'; mmproj = ''; extra_args = $(if ($cfg -and -not $own) { [string]$cfg.extra_args }) }
        $p = Start-Process -FilePath "$($llama.here)\llama-server.exe" -ArgumentList (Get-LlmArgs $c 'check' 18099) -RedirectStandardError "$Work\llama.log" -RedirectStandardOutput "$Work\llama.out" -WindowStyle Hidden -PassThru
        try {
            $up = $false; $t = Get-Date
            for ($i = 0; $i -lt 300 -and -not $up -and -not $p.HasExited; $i++) { Start-Sleep -Seconds 1; try { $up = (Invoke-RestMethod 'http://127.0.0.1:18099/health' -TimeoutSec 2).status -eq 'ok' } catch {} }
            Say $up "the model loaded in $([int]((Get-Date) - $t).TotalSeconds) s: $(Split-Path -Leaf $Gguf)"
            if ($up) {
                $r = Invoke-RestMethod 'http://127.0.0.1:18099/v1/chat/completions' -Method Post -ContentType 'application/json' -TimeoutSec 300 -Body '{"messages":[{"role":"user","content":"Write two sentences about the North Star."}],"max_tokens":200,"chat_template_kwargs":{"enable_thinking":false}}'
                $text = [string]$r.choices[0].message.content; Say ($text.Trim().Length -gt 20) "it answered: $($text.Trim())"
                "  speed: $([Math]::Round([double]$r.timings.predicted_per_second, 1)) tokens a second written, $([Math]::Round([double]$r.timings.prompt_per_second, 1)) read"
            }
        } finally { if (-not $p.HasExited) { $p.Kill() } }
        Get-Content "$Work\llama.log", "$Work\llama.out" -ErrorAction SilentlyContinue | Where-Object { $_ -match '(?i)offloaded|using device|error|failed' } | Select-Object -First 8 | ForEach-Object { "  log: $_" }
    }
}

''; '== One picture, with the image model Northstar loads first'
if ($sd.ok) {
    $pre = $null; try { $pre = ([IO.File]::ReadAllText("$Root\config\models.json") | ConvertFrom-Json).preload } catch {}
    $a = ''
    foreach ($x in @(@('diffusion_model', '--diffusion-model'), @('vae', '--vae'), @('llm', '--llm'))) { if ($pre -and $pre.($x[0])) { $a += "$($x[1]) `"$Root\image-models\$(([string]$pre.($x[0])) -replace '/', '\')`" " } }
    if (-not $a) { '  skipped: no preloaded image model in config\models.json' }
    elseif (-not (Test-Path -LiteralPath "$($sd.here)\sd-cli.exe")) { Say $false 'the build has no sd-cli.exe' }
    else {
        $png = "$Work\picture.png"; Remove-Item -LiteralPath $png -ErrorAction SilentlyContinue; $t = Get-Date
        $p = Start-Process -FilePath "$($sd.here)\sd-cli.exe" -ArgumentList ($a + "--cfg-scale 1.0 --steps 8 -W 512 -H 512 --offload-to-cpu --flash-attn off,diffusion=on -p `"a red apple on a wooden table`" -o `"$png`"") -RedirectStandardError "$Work\sd.log" -RedirectStandardOutput "$Work\sd.out" -WindowStyle Hidden -PassThru
        if (-not $p.WaitForExit(900000)) { $p.Kill() }
        Say (Test-Path -LiteralPath $png) "a picture in $([int]((Get-Date) - $t).TotalSeconds) s: $png (open it: is it an apple?)"
        Get-Content "$Work\sd.log", "$Work\sd.out" -ErrorAction SilentlyContinue | Where-Object { $_ -match '(?i)vulkan|\berror\b|failed' } | Select-Object -First 8 | ForEach-Object { "  log: $_" }
    }
}
''; "$(if ($fails) { "$fails failed" } else { 'all ok' }). The builds and logs are in $Work; delete that folder when you are done."
exit [int][bool]$fails
