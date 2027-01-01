# Dot-sourced by the tests that need the real gateway.ps1 running: a copy of it on a free port, with empty folders of its own.
#   . (Join-Path $PSScriptRoot 'scratch_gateway.ps1'); $g = Start-ScratchGateway 'contract'; ... ; Stop-ScratchGateway $g
# Safe next to a running Northstar: own port, own folders, a Code port where nothing answers (not the real Code), no leftover-process clean-up (Get-CimInstance is replaced), no
# power sampler. ProgramData and the user's home are scratch folders too, because a change to the models makes the gateway
# rewrite Code's settings, and those live in ProgramData, outside Northstar's own folder.
# With NORTHSTAR_TEST_DOOR set to a built northstar.exe the copy runs behind the front door, so the same test tests both.
# With NORTHSTAR_TEST_ENGINES=new on top, the front door runs the engines (none is installed there). NORTHSTAR_TEST_DOWNLOADS=new: it fetches models too.
# With NORTHSTAR_TEST_DATA=new as well, chats, memory and the gallery's list come from the front door's store.
$PortsGiven = @{}   # never the same one twice: a gateway would find itself at the address of one of its engines
function Free-Port { do { $l = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0); $l.Start(); $p = $l.LocalEndpoint.Port; $l.Stop() } while ($PortsGiven[$p]); $PortsGiven[$p] = $true; $p }
# $swap: more text to replace in gateway.ps1, @{ 'old' = 'new' }. $config: files for its config folder, @{ 'northstar.json' = '{...}' }.
function Start-ScratchGateway([string]$tag, $swap = @{}, $config = @{}, [int]$port = (Free-Port)) {
    $u8 = New-Object Text.UTF8Encoding $false; $tmp = Join-Path $env:TEMP "ns-$tag-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $root = "$tmp\Engine"
    New-Item -ItemType Directory -Force $tmp, "$tmp\ProgramData", "$tmp\Home" | Out-Null
    Copy-Item -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop') -Destination $root -Recurse
    Get-ChildItem -LiteralPath "$root\config" -Filter '*.json' | Remove-Item
    [IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$tmp\Code"; studio = "$tmp\Studio"; chats = "$tmp\Chats" } | ConvertTo-Json), $u8)
    if ($env:NORTHSTAR_TEST_DOOR) { Copy-Item -LiteralPath $env:NORTHSTAR_TEST_DOOR "$root\northstar.exe"; if (-not $config['engine-room.json']) { $config = $config.Clone(); $config['engine-room.json'] = if ($env:NORTHSTAR_TEST_DOWNLOADS -eq 'new') { '{ "door": "new", "data": "new", "engines": "new", "downloads": "new" }' } elseif ($env:NORTHSTAR_TEST_ENGINES -eq 'new') { '{ "door": "new", "data": "new", "engines": "new" }' } elseif ($env:NORTHSTAR_TEST_DATA -eq 'new') { '{ "door": "new", "data": "new" }' } else { '{ "door": "new" }' } } }
    foreach ($k in $config.Keys) { [IO.File]::WriteAllText("$root\config\$k", $config[$k], $u8) }
    $src = [IO.File]::ReadAllText("$root\gateway.ps1"); $first = "`$ErrorActionPreference = 'Stop'"
    $all = [ordered]@{ '$Port   = 1240' = "`$Port   = $port"; '"http://+:$Port/"' = '"http://127.0.0.1:$Port/"'; '$Code   = ''http://127.0.0.1:4096''' = "`$Code   = 'http://127.0.0.1:$(Free-Port)'" }; foreach ($k in $swap.Keys) { $all[$k] = $swap[$k] }
    foreach ($k in $all.Keys) { if (-not $src.Contains($k)) { throw "gateway.ps1 no longer has: $k" }; $src = $src.Replace($k, $all[$k]) }
    [IO.File]::WriteAllText("$root\gateway.ps1", $src.Insert($src.IndexOf($first), "function Get-CimInstance { }`r`n"), $u8)
    $en = [IO.File]::ReadAllText("$root\gw\energy.ps1"); $go = '$EnergyHandle = $EnergyPs.BeginInvoke()'
    if (-not $en.Contains($go)) { throw "energy.ps1 no longer has: $go" }
    [IO.File]::WriteAllText("$root\gw\energy.ps1", $en.Replace($go, ''), $u8)
    # Icons go to a folder of this copy, never to the real Desktop.
    $sc = [IO.File]::ReadAllText("$root\tools\shortcuts.ps1"); $dirs = "@{ desktop = [Environment]::GetFolderPath('Desktop'); start = [Environment]::GetFolderPath('Programs') }"
    if (-not $sc.Contains($dirs)) { throw "shortcuts.ps1 no longer has: $dirs" }
    [IO.File]::WriteAllText("$root\tools\shortcuts.ps1", $sc.Replace($dirs, "@{ desktop = '$tmp\Desktop'; start = '$tmp\Programs' }"), $u8)
    if ($config['engine-room.json'] -match '"data": "new"') { New-Item -ItemType Directory -Force "$tmp\Chats", "$tmp\Studio" | Out-Null; $o = & "$root\northstar.exe" data import --root $root; if ($LASTEXITCODE) { throw "the move into the store failed: $o" } }
    $keep = @{ ProgramData = $env:ProgramData; USERPROFILE = $env:USERPROFILE }
    try {
        $env:ProgramData = "$tmp\ProgramData"; $env:USERPROFILE = "$tmp\Home"
        $proc = Start-Process powershell.exe -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$root\gateway.ps1`"" -RedirectStandardOutput "$tmp\out.txt" -RedirectStandardError "$tmp\err.txt" -WindowStyle Hidden -PassThru
    } finally { foreach ($k in $keep.Keys) { Set-Item "env:$k" $keep[$k] } }
    $g = @{ tmp = $tmp; root = $root; port = $port; base = "http://127.0.0.1:$port"; proc = $proc; up = $false; why = '' }
    $until = (Get-Date).AddSeconds(90)   # /gw/whoami answers in one step, whatever is set up
    while (-not $g.up -and (Get-Date) -lt $until -and -not $proc.HasExited) { try { $g.up = [bool](Invoke-WebRequest -UseBasicParsing "$($g.base)/gw/whoami" -TimeoutSec 10) } catch { Start-Sleep -Milliseconds 400 } }
    if (-not $g.up) { $g.why = "the gateway did not start: $([IO.File]::ReadAllText("$tmp\err.txt"))" }
    elseif ($env:NORTHSTAR_TEST_DOOR -and $config['engine-room.json'] -match 'new') { try { [void](Invoke-WebRequest -UseBasicParsing "$($g.base)/api/v1/version" -TimeoutSec 10) } catch { $g.up = $false; $g.why = "it runs without the front door: $((Get-Content "$root\logs\front-door.log", "$root\logs\gateway.log" -ErrorAction SilentlyContinue) -join ' | ')" } }
    if ($g.up -and $config['engine-room.json'] -match '"data": "new"') { try { [void](Invoke-WebRequest -UseBasicParsing "$($g.base)/api/v1/data" -TimeoutSec 10) } catch { $g.up = $false; $g.why = "it runs without the store: $((Get-Content "$root\logs\front-door.log" -ErrorAction SilentlyContinue) -join ' | ')" } }
    return $g
}
function Stop-ScratchGateway($g) {
    if (-not $g) { return }
    if ($g.proc -and -not $g.proc.HasExited) { cmd /c "taskkill /PID $($g.proc.Id) /T /F >nul 2>&1" }   # only the one started here, and its children
    Start-Sleep -Milliseconds 500; Remove-Item -Recurse -Force $g.tmp -ErrorAction SilentlyContinue
}
