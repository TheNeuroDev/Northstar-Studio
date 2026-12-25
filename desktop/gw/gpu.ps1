# The graphics card: the one place that decides what this computer's GPU is, which engine builds run on it, and which
# features it can run. Nothing else in Northstar may look for a GPU maker by itself. Dot-sourced by llm-config.ps1 (so by
# gateway.ps1 and mode.ps1), scripts\install.ps1 and the setup scripts that download something per GPU.
#
#   nvidia   CUDA builds, as always.
#   amd      Vulkan builds, which need only the card's normal driver. EXPERIMENTAL: no AMD card has run it yet.
#   none     neither was found.
#
# config\northstar.json "gpu": "auto" (default) finds the card by itself; "nvidia" or "amd" decides it for you. "amd" on a
# computer with an NVIDIA card is how AMD support is tested without an AMD card: everything that asks NVIDIA's tools is
# off, and the Vulkan builds run on whatever card there is. They live in folders of their own beside the CUDA ones, so
# going back to "auto" (and a gateway restart) is all it takes. scripts\install.ps1 -Gpu amd sets it and gets the builds.
# A new platform is a new entry in the two tables below plus a way to find it in Get-GpuVendor.

# Release files per GPU: patterns for the name of the build and of its runtime ('' = needs none) on GitHub, and the
# folder it goes in. device = what the engine's --list-devices must print ('' = not checked).
$GpuBuilds = @{
    nvidia = @{ label = 'CUDA 12'; suffix = ''; device = ''
        llama = @{ main = '^llama-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-llama-bin-win-cuda-?12[\d.]*-x64\.zip$' }
        sd = @{ main = '^sd-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-sd-bin-win-cu(da-?)?12[\d.]*-x64\.zip$' } }
    amd = @{ label = 'Vulkan'; suffix = '-vulkan'; device = '(?m)^\s*Vulkan\d+'
        llama = @{ main = '^llama-.*-bin-win-vulkan-x64\.zip$'; runtime = '' }
        sd = @{ main = '^sd-.*-bin-win-vulkan-x64\.zip$'; runtime = '' } }
}
# What runs where: 'gpu', 'cpu' (works, slower) or 'no'. Not listed = 'gpu'. The page and the installer say so.
#   voice  Chatterbox needs PyTorch, whose AMD build is for Linux, so on AMD it runs on the processor
#   clip   Whisper (CTranslate2) uses the GPU through CUDA only; cutting the clips itself uses no GPU
#   music  ACE-Step's AMD build (ROCm 7.2, Python 3.12, Windows 11) is a separate setup that Northstar does not do yet
$GpuFeatures = @{
    amd = @{ voice = 'cpu'; clip = 'cpu'; music = 'no' }
}

function Find-NvidiaSmi { return @("$env:SystemRoot\System32\nvidia-smi.exe", "$env:ProgramFiles\NVIDIA Corporation\NVSMI\nvidia-smi.exe") | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1 }

# The display adapters Windows has a driver for: {vendor, name, vram_gb}, from the driver's own registry entry. Its
# 64-bit memory size is right for every card; Win32_VideoController's stops at 4 GB. No admin rights needed.
function Get-GpuCards([string]$base = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}') {
    $list = New-Object System.Collections.ArrayList
    foreach ($k in @(Get-ChildItem -LiteralPath $base -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' })) {
        $p = Get-ItemProperty -LiteralPath $k.PSPath -ErrorAction SilentlyContinue
        if (-not $p -or [string]$p.MatchingDeviceId -notmatch '(?i)ven_([0-9a-f]{4})') { continue }   # no PCI card: a virtual display
        $vendor = switch ($Matches[1].ToLowerInvariant()) { '10de' { 'nvidia' } '1002' { 'amd' } '8086' { 'intel' } default { 'other' } }
        $n = $p.'HardwareInformation.qwMemorySize'
        if ($n -is [byte[]] -and $n.Length -ge 8) { $n = [BitConverter]::ToInt64($n, 0) }
        $gb = 0.0; try { $gb = [Math]::Round([double]$n / 1GB, 1) } catch {}
        [void]$list.Add(@{ vendor = $vendor; name = [string]$p.DriverDesc; vram_gb = $gb })
    }
    return , $list.ToArray()
}
# 'nvidia', 'amd' or 'none'. $want: northstar.json's "gpu"; anything but nvidia or amd means find it.
# A computer with both runs on the NVIDIA card. nvidia-smi can stay behind after its card was swapped for an AMD one,
# so it counts for nothing when Windows lists an AMD card and no NVIDIA one.
function Get-GpuVendor([string]$want = '') {
    if ($want -in 'nvidia', 'amd') { return $want.ToLowerInvariant() }
    if (-not $script:GpuAuto) {
        $have = @((Get-GpuCards) | ForEach-Object { $_.vendor })
        $script:GpuAuto = if ((Find-NvidiaSmi) -and ($have -contains 'nvidia' -or $have -notcontains 'amd')) { 'nvidia' } elseif ($have -contains 'amd') { 'amd' } else { 'none' }
    }
    return $script:GpuAuto
}
# The card Northstar uses: {vendor, name, vram_gb, smi}. With smi set (NVIDIA) name and memory are left to nvidia-smi,
# which can take a second, so callers ask it off the main loop; without it they are what Windows knows.
function Get-GpuCard([string]$want = '') {
    $v = Get-GpuVendor $want
    $r = @{ vendor = $v; name = ''; vram_gb = 0.0; smi = '' }
    if ($v -eq 'nvidia') { $r.smi = [string](Find-NvidiaSmi); return $r }
    if ($v -eq 'none') { return $r }
    # The AMD card with the most memory of its own (not the small one inside the processor). None: "amd" set by hand on
    # another computer, so show the card that really does the work.
    $all = Get-GpuCards; $c = @($all | Where-Object { $_.vendor -eq $v } | Sort-Object { $_.vram_gb } -Descending)[0]
    if (-not $c) { $c = @($all | Sort-Object { $_.vram_gb } -Descending)[0] }
    if ($c) { $r.name = $c.name; $r.vram_gb = $c.vram_gb }
    return $r
}
# The build table's entry for a vendor; 'none' gets NVIDIA's, so a computer without a card reads as it always did.
function Get-GpuBuild([string]$vendor) { if ($GpuBuilds.ContainsKey($vendor)) { return $GpuBuilds[$vendor] }; return $GpuBuilds['nvidia'] }
# The folder of an engine ('llama.cpp' or 'sd') for this GPU.
function Get-GpuEngineDir([string]$root, [string]$engine, [string]$vendor) { return "$root\$engine$((Get-GpuBuild $vendor).suffix)" }
# 'gpu', 'cpu' or 'no'
function Get-GpuSupport([string]$vendor, [string]$feature) {
    if ($GpuFeatures.ContainsKey($vendor) -and $GpuFeatures[$vendor].ContainsKey($feature)) { return $GpuFeatures[$vendor][$feature] }
    return 'gpu'
}
# What the page shows about it: {vendor, cpu: [features that run on the processor], no: [features that can't run]}
function Get-GpuLimits([string]$vendor) {
    $f = if ($GpuFeatures.ContainsKey($vendor)) { $GpuFeatures[$vendor] } else { @{} }
    return [ordered]@{ vendor = $vendor; cpu = [string[]]@($f.Keys | Where-Object { $f[$_] -eq 'cpu' } | Sort-Object); no = [string[]]@($f.Keys | Where-Object { $f[$_] -eq 'no' } | Sort-Object) }
}
