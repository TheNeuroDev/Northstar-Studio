# The graphics card (desktop\gw\gpu.ps1): which one is used, which engine builds and folders go with it, what can't run,
# and that forcing AMD on an NVIDIA computer switches everything over and back. No GPU, no network: made-up cards.
#   powershell -File tests\gpu_test.ps1   (PowerShell 7 works too)
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$desk = Join-Path (Join-Path $PSScriptRoot '..') 'desktop'
. (Join-Path (Join-Path $desk 'gw') 'gpu.ps1')
$onWindows = $env:OS -eq 'Windows_NT'

# 1. The real registry reader: never fails, whatever this computer has (GitHub's Windows runners have no GPU).
$real = Get-GpuCards
Check 'reading the cards never fails' ($real -is [array])
foreach ($c in $real) { "       found: $($c.vendor), $($c.name), $($c.vram_gb) GB" }
if ($onWindows) {   # the same reader on made-up driver entries in this user's own registry
    $k = "HKCU:\Software\northstar-gpu-test-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    try {
        New-Item -Path $k | Out-Null
        $add = { param($n, $id, $name, $bytes, $bin) $p = "$k\$n"; New-Item -Path $p | Out-Null
            New-ItemProperty -Path $p -Name MatchingDeviceId -Value $id | Out-Null; New-ItemProperty -Path $p -Name DriverDesc -Value $name | Out-Null
            if ($bin) { New-ItemProperty -Path $p -Name 'HardwareInformation.qwMemorySize' -PropertyType Binary -Value ([BitConverter]::GetBytes([long]$bytes)) | Out-Null }
            elseif ($bytes) { New-ItemProperty -Path $p -Name 'HardwareInformation.qwMemorySize' -PropertyType QWord -Value ([long]$bytes) | Out-Null } }
        & $add '0000' 'PCI\VEN_1002&DEV_7480' 'AMD Radeon Test 16GB' 16GB $false
        & $add '0001' 'pci\ven_1002&dev_15bf' 'AMD Radeon Graphics' 512MB $true
        & $add '0002' 'root\basicdisplay' 'A virtual display' 0 $false
        New-Item -Path "$k\Properties" | Out-Null
        $r = Get-GpuCards $k
        Check 'real registry values: two AMD cards, no virtual display' ($r.Count -eq 2 -and @($r | Where-Object { $_.vendor -eq 'amd' }).Count -eq 2)
        Check 'memory above 4 GB is right, stored as a number or as bytes' ((@($r.vram_gb) -join ' ') -eq (@(16.0, 0.5) -join ' '))
    } finally { Remove-Item -Path $k -Recurse -Force -ErrorAction SilentlyContinue }
}

# 2. Which card is used.
$script:cards = @(); $script:smi = $null
function Get-GpuCards { return , $script:cards }
function Find-NvidiaSmi { return $script:smi }
function Fresh($cards, $smi, $want = '') { $script:cards = @($cards); $script:smi = $smi; $script:GpuAuto = $null; return (Get-GpuVendor $want) }
$nv = @{ vendor = 'nvidia'; name = 'NVIDIA Test'; vram_gb = 12.0 }; $rx = @{ vendor = 'amd'; name = 'AMD Radeon RX Test'; vram_gb = 16.0 }
$igp = @{ vendor = 'amd'; name = 'AMD Radeon Graphics'; vram_gb = 0.5 }; $intel = @{ vendor = 'intel'; name = 'Intel Test'; vram_gb = 0.1 }
Check 'NVIDIA alone' ((Fresh $nv 'nvidia-smi.exe') -eq 'nvidia')
Check 'NVIDIA beside an AMD processor''s graphics: NVIDIA' ((Fresh @($igp, $nv) 'nvidia-smi.exe') -eq 'nvidia')
Check 'nvidia-smi there and the card list unreadable: NVIDIA, as before' ((Fresh @() 'nvidia-smi.exe') -eq 'nvidia')
Check 'AMD alone' ((Fresh $rx $null) -eq 'amd')
Check 'an AMD card with an old NVIDIA driver left behind: AMD' ((Fresh $rx 'nvidia-smi.exe') -eq 'amd')
Check 'an NVIDIA card with no driver tool, nothing else: none' ((Fresh $nv $null) -eq 'none')
Check 'Intel only: none' ((Fresh $intel $null) -eq 'none')
Check 'set by hand: the setting wins' ((Fresh $nv 'nvidia-smi.exe' 'amd') -eq 'amd' -and (Fresh $rx $null 'NVIDIA') -eq 'nvidia')
Check 'auto, or a word it does not know: found by itself' ((Fresh $rx $null 'auto') -eq 'amd' -and (Get-GpuVendor 'x"; calc') -eq 'amd')

# 3. The card's name and memory.
[void](Fresh @($igp, $rx) $null); $c = Get-GpuCard
Check 'two AMD cards: the one with the most memory, and no NVIDIA tool' ($c.name -eq $rx.name -and $c.vram_gb -eq 16 -and -not $c.smi)
[void](Fresh $nv 'nvidia-smi.exe'); $c = Get-GpuCard
Check 'NVIDIA: name and memory are left to nvidia-smi' ($c.vendor -eq 'nvidia' -and $c.smi -eq 'nvidia-smi.exe')
$c = Get-GpuCard 'amd'
Check 'AMD forced on an NVIDIA computer: NVIDIA''s tool is off and the real card shows' ($c.vendor -eq 'amd' -and -not $c.smi -and $c.name -eq $nv.name -and $c.vram_gb -eq 12)

# 4. Builds and folders. Names as llama.cpp b12939 and stable-diffusion.cpp's build script give them.
$names = 'llama-b12939-bin-win-cpu-x64.zip', 'llama-b12939-bin-win-cuda-12.4-x64.zip', 'cudart-llama-bin-win-cuda-12.4-x64.zip', 'llama-b12939-bin-win-vulkan-x64.zip', 'llama-b12939-bin-win-vulkan-arm64.zip',
    'llama-b12939-bin-ubuntu-vulkan-x64.tar.gz', 'llama-b12939-bin-win-rocm-10.0-x64.zip', 'sd-master-0a45f1e-bin-win-vulkan-x64.zip', 'sd-master-0a45f1e-bin-win-cuda12-x64.zip', 'sd-master-0a45f1e-bin-win-rocm-7.14.0-x64.zip', 'sd-master-0a45f1e-bin-Linux-Ubuntu-24.04-x86_64-vulkan.zip'
$m = { param($p) @($names | Where-Object { $_ -match $p }) -join ',' }
$amd = Get-GpuBuild 'amd'
Check 'AMD: the Windows x64 Vulkan builds, and only those' ((& $m $amd.llama.main) -eq 'llama-b12939-bin-win-vulkan-x64.zip' -and (& $m $amd.sd.main) -eq 'sd-master-0a45f1e-bin-win-vulkan-x64.zip' -and -not $amd.llama.runtime -and -not $amd.sd.runtime)
Check 'NVIDIA: folders as they always were' ((Get-GpuEngineDir 'C:\E' 'llama.cpp' 'nvidia') -eq 'C:\E\llama.cpp' -and (Get-GpuEngineDir 'C:\E' 'sd' 'nvidia') -eq 'C:\E\sd' -and (Get-GpuEngineDir 'C:\E' 'sd' 'none') -eq 'C:\E\sd')
Check 'AMD: folders of their own, so both can be installed' ((Get-GpuEngineDir 'C:\E' 'llama.cpp' 'amd') -eq 'C:\E\llama.cpp-vulkan' -and (Get-GpuEngineDir 'C:\E' 'sd' 'amd') -eq 'C:\E\sd-vulkan')

# 5. What can't run.
Check 'NVIDIA: everything runs on the card' (-not (Get-GpuLimits 'nvidia').no.Count -and -not (Get-GpuLimits 'nvidia').cpu.Count -and (Get-GpuSupport 'nvidia' 'music') -eq 'gpu')
$l = Get-GpuLimits 'amd'
Check 'AMD: no music, voice and Clip on the processor, the rest on the card' (($l.no -join ',') -eq 'music' -and ($l.cpu -join ',') -eq 'clip,voice' -and (Get-GpuSupport 'amd' 'llm') -eq 'gpu' -and (Get-GpuSupport 'amd' 'image') -eq 'gpu')

# 6. The installer's engine list and its check that a Vulkan build sees a card.
. (Join-Path (Join-Path (Join-Path $PSScriptRoot '..') 'scripts') 'install.ps1')   # functions only
$e = @(Get-Engines 'amd'); $n = @(Get-Engines 'nvidia')
Check 'the installer gets both engines for AMD, beside the CUDA ones' (($e.dir -join ',') -eq 'llama.cpp-vulkan,sd-vulkan' -and ($n.dir -join ',') -eq 'llama.cpp,sd')
$ok = { param($eng, $text) try { Assert-EngineDevice $eng $text; $true } catch { $false } }
Check 'a build that lists a Vulkan device passes' ((& $ok $e[0] "Available devices:`n  Vulkan0: AMD Radeon RX Test (16368 MiB, 15000 MiB free)") -and (& $ok $e[1] "Vulkan0`tAMD Radeon RX Test`nCPU`tSome CPU"))
Check 'one that sees only the processor is refused, with what to do' (-not (& $ok $e[0] "Available devices:`n  (none)") -and -not (& $ok $e[1] "CPU`tSome CPU with Vulkan in its name"))
Check 'CUDA builds are not checked this way (nothing new for NVIDIA)' (& $ok $n[0] '')

# 7. Power: a card that can't report its draw is an estimate while Northstar works; NVIDIA is as before.
$ast = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path (Join-Path $desk 'gw') 'energy.ps1')), [ref]$null, [ref]$null)
. ([scriptblock]::Create($ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Wall-Watts' }, $true).Extent.Text))
$Rate = @{ gpu_fallback_w = 30; gpu_busy_w = 200; cpu_idle_w = 20; cpu_max_w = 90; rest_w = 30; psu_eff = 0.9 }
$EnergySync = @{ smi = '' }
Check 'AMD: working and waiting are different guesses' ((Wall-Watts @{ gpu = $null; cpu = 0 } $true).gpu -eq 200 -and (Wall-Watts @{ gpu = $null; cpu = 0 } $false).gpu -eq 30)
$EnergySync = @{ smi = 'nvidia-smi.exe' }
Check 'NVIDIA: measured, and the old estimate when a reading is missing' ((Wall-Watts @{ gpu = 150.5; cpu = 0 } $true).gpu -eq 150.5 -and (Wall-Watts @{ gpu = $null; cpu = 0 } $true).gpu -eq 30)

# 8. The whole chain through llm-config.ps1: the "gpu" setting picks the llama-server, without touching anything else.
if ($onWindows) {
    . "$desk\llm-config.ps1"
    function Get-GpuCards { return , $script:cards }; function Find-NvidiaSmi { return $script:smi }
    $tmp = Join-Path $env:TEMP "ns-gpu-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $NorthstarRoot = $tmp; $LlmCfgDir = "$tmp\config"
    try {
        New-Item -ItemType Directory -Force $LlmCfgDir | Out-Null
        $put = { param($f, $t) [IO.File]::WriteAllText("$LlmCfgDir\$f", $t) }
        [void](Fresh $nv 'nvidia-smi.exe')
        Check 'NVIDIA, no setting: the usual llama-server' ((Get-LlmCfg 'chat').server -eq "$tmp\llama.cpp\llama-server.exe")
        $sig = Get-LlmSig (Get-LlmCfg 'chat')
        & $put 'northstar.json' '{"gpu":"amd"}'
        Check '"gpu": "amd": the Vulkan one, and Chat reloads' ((Get-LlmCfg 'chat').server -eq "$tmp\llama.cpp-vulkan\llama-server.exe" -and (Get-LlmSig (Get-LlmCfg 'chat')) -ne $sig)
        & $put 'chat-model.json' (@{ gguf = 'm.gguf'; server = "$tmp\llama.cpp\llama-server.exe" } | ConvertTo-Json)
        Check 'a config copied from the example follows the card too' ((Get-LlmCfg 'chat').server -eq "$tmp\llama.cpp-vulkan\llama-server.exe")
        & $put 'chat-model.json' (@{ gguf = 'm.gguf'; server = 'D:\mine\llama-server.exe' } | ConvertTo-Json)
        Check 'a llama-server of your own is kept' ((Get-LlmCfg 'chat').server -eq 'D:\mine\llama-server.exe')
        & $put 'northstar.json' '{"gpu":"auto"}'; Remove-Item "$LlmCfgDir\chat-model.json"
        Check 'back to auto: the usual one again' ((Get-LlmSig (Get-LlmCfg 'chat')) -eq $sig)
    } finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
} else { '  skip the llm-config.ps1 chain and the registry (not Windows)' }

if ($fails) { "gpu_test: $fails failed"; exit 1 }
'gpu_test: all passed'
exit 0
