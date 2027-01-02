# Measures the Northstar that runs on this computer against the limits of version 1.0: how fast it opens and reacts, long
# chats, one slow device (tests\measure.js, in Microsoft Edge), then memory, processor and graphics card at rest. Writes one
# JSON file and prints one line per limit.
#   powershell -ExecutionPolicy Bypass -File tests\measure.ps1 -Name desktop              # about 2 minutes, and 10 at rest
#   ... -Job image   or  -Job video     pressing while a real picture or video is made. USES THE GPU; what it makes goes to the trash
#   ... -Phone                          the last ten times a phone or tablet opened Northstar, as the page itself wrote them down
#   ... -Restart                        restarts the gateway first and times it from off to the first page
#   ... -RestMinutes 0                  leaves the ten minutes at rest out (-Quick: fewer openings and presses, for the tests)
# Run it when nobody uses Northstar, with every Northstar page closed. It loads no model and changes no setting. A model that
# is loaded makes it stop: free the GPU first (the power button in Northstar), or give -FreeGpu.
# No names or addresses go into the file: only what you give as -Name, and which processor, graphics card and Windows this is.
param([Parameter(Mandatory)][ValidatePattern('^[a-z0-9-]{1,20}$')][string]$Name, [ValidatePattern('^http://127\.0\.0\.1:\d+$')][string]$Base = 'http://127.0.0.1:1240',
      [ValidateSet('', 'image', 'video')][string]$Job = '', [switch]$Phone, [switch]$Restart, [switch]$FreeGpu, [switch]$Quick, [double]$RestMinutes = 10,
      [string]$Root = $(try { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' }),
      [string]$Out = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Northstar-handoff\measurements'))
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
$rows = New-Object System.Collections.ArrayList; $why = ''
function Row($id, $what, $unit, $values, $limit, $note = '', $judge = 'worst') {   # $judge: which value has to stay inside the limit
    $v = @($values | ForEach-Object { [double]$_ } | Sort-Object); if (-not $v.Count) { [void]$rows.Add([ordered]@{ id = $id; what = $what; unit = $unit; middle = $null; worst = $null; n = 0; limit = $limit; ok = $null; note = "not measured: $note" }); Write-Host "skip $what`: $note"; return }
    $m = [Math]::Round($(if ($judge -eq 'average') { ($v | Measure-Object -Average).Average } else { $v[[Math]::Floor($v.Count / 2)] }), 2); $w = [Math]::Round($v[-1], 2)
    $ok = if ($null -eq $limit) { $null } else { [bool]($(if ($judge -eq 'average') { $m } else { $w }) -le $limit) }
    [void]$rows.Add([ordered]@{ id = $id; what = $what; unit = $unit; middle = $m; worst = $w; n = $v.Count; limit = $limit; ok = $ok; note = $note })
    Write-Host ("{0} {1}: {2} {3}, highest {4} {5}{6}{7}" -f $(if ($null -eq $ok) { '    ' } elseif ($ok) { 'ok  ' } else { 'OVER' }), $what, $(if ($judge -eq 'average') { 'average' } else { 'middle' }), $m, $w, $unit, $(if ($null -ne $limit) { " (limit $limit)" }), $(if ($note) { ". $note" }))
}
function Get-Json($p) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base$p" }
function Idle($s) { return -not ($s.busy -gt 0 -or $s.answering -gt 0 -or $s.clip -or ($s.switching -and $s.switching.stage -notin 'done', 'error')) }

. (Join-Path $PSScriptRoot 'northstar_processes.ps1')   # which processes are Northstar's, also from a window without administrator rights
function Free-Gpu {   # also with nothing loaded: a freed GPU stays free, so opening a page doesn't load a model by itself
    [void](Invoke-RestMethod -UseBasicParsing -TimeoutSec 60 -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body '{}' "$Base/gw/unload"); $end = (Get-Date).AddSeconds(120)
    do { Start-Sleep -Seconds 1; $s = Get-Json '/gw/status' } while ((Get-Date) -lt $end -and -not ($s.engine -eq 'off' -and (Idle $s))); if ($s.engine -ne 'off') { throw 'The GPU could not be freed.' }
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1; $os = Get-CimInstance Win32_OperatingSystem
$out1 = [ordered]@{ kit = 1; name = $Name; at = (Get-Date).ToString('yyyy-MM-dd HH:mm'); version = ''; kind = $(if ($Phone) { 'phone' } elseif ($Job) { $Job } else { 'computer' })
    processor = "$($cpu.Name)".Trim(); threads = [int][Environment]::ProcessorCount; memory_gb = [int][Math]::Round($os.TotalVisibleMemorySize / 1MB); graphics = @(Get-CimInstance Win32_VideoController | ForEach-Object { [string]$_.Name }); windows = "$($os.Caption) $($os.BuildNumber)"; browser = ''; window = $null; rows = $rows }

if ($Phone) {   # The page writes one line each time it opens (main.js): "... opened 1432 ms view=chat touch=true 393x852".
    $log = "$Root\logs\chat-debug.log"; $seen = @(); if (Test-Path -LiteralPath $log) { $seen = @(Select-String -LiteralPath $log -Pattern 'page .*\bopened (\d+) ms view=(\w+) touch=true (\d+x\d+)' | Select-Object -Last 10) }
    $ms = @($seen | ForEach-Object { [int]$_.Matches[0].Groups[1].Value }); $screen = @($seen | ForEach-Object { $_.Matches[0].Groups[3].Value } | Select-Object -Unique) -join ', '
    if ($ms.Count -lt 10) { Row 'phone-open' 'Northstar opens on the phone' 'ms' @() 2000 "only $($ms.Count) of 10 openings so far. Close Northstar fully on the phone, open it again, and repeat" } else { Row 'phone-open' 'Northstar opens on the phone' 'ms' $ms 2000 "the last ten, screen $screen" }
} else {
    $s = Get-Json '/gw/status'
    if (-not (Idle $s)) { throw 'Northstar is working right now (a job, an answer or a model loading). Try again when it is idle.' }
    if ($s.engine -ne 'off' -and -not $FreeGpu -and -not $Job) { throw "A model is loaded ($($s.engine)). Free the GPU first (the power button in Northstar), or run this again with -FreeGpu." }
    if ($Restart) {   # before the GPU is freed: a restarted gateway no longer knows that it was
        $old = Get-NorthstarPids $Root ([int](Get-Json '/gw/health').pid); Stop-ScheduledTask -TaskName 'Northstar Gateway'; $old.GetEnumerator() | Where-Object { $_.Value -eq 'powershell.exe' } | ForEach-Object { Stop-Process -Id $_.Key -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Seconds 3; try { [void](Invoke-WebRequest -UseBasicParsing "$Base/" -TimeoutSec 5); throw 'still there' } catch { if ("$_" -eq 'still there') { throw 'The gateway did not stop, so its start cannot be timed. Run this in a window opened as administrator, or without -Restart.' } }
        $sw = [Diagnostics.Stopwatch]::StartNew(); Start-ScheduledTask -TaskName 'Northstar Gateway'; $up = $false
        while (-not $up -and $sw.Elapsed.TotalSeconds -lt 120) { try { $up = (Invoke-WebRequest -UseBasicParsing "$Base/" -TimeoutSec 5).StatusCode -eq 200 } catch { Start-Sleep -Milliseconds 100 } }
        Row 'start' 'from off to the first page' 'ms' @($(if ($up) { $sw.ElapsedMilliseconds })) $null $(if ($up) { 'no limit was set for this one' } else { 'the gateway did not come back within 2 minutes' }); Start-Sleep -Seconds 5
    }
    $me = [int](Get-Json '/gw/health').pid
    if (-not $Job) {
        Free-Gpu
        if ($RestMinutes -gt 0) { if (-not $me) { throw 'This Northstar is older than the measuring kit: it does not say which process it is, so nothing at rest can be measured. Update it first, or give -RestMinutes 0.' }; if (-not (Get-NorthstarPids $Root $me).Count) { throw "Northstar's processes can't be seen, so nothing at rest can be measured. Give -RestMinutes 0 to leave that out." } }
    }
    $node = & (Join-Path $PSScriptRoot 'find_node.ps1')   # for the page's own numbers
    if (-not $node -or -not $env:NODE_PATH) { throw "This needs $(if (-not $node) { 'Node, Bun or an installed Code' } else { 'playwright-core: cd %TEMP%\northstar-e2e && npm i playwright-core' })" }
    $a = @((Join-Path $PSScriptRoot 'measure.js'), $Base) + @(if ($Job) { '--job'; $Job }) + @(if ($Quick) { '--quick' }); $eap = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    $js = & $node @a 2>&1 | ForEach-Object { if ($_ -is [Management.Automation.ErrorRecord]) { Write-Host "$_" } else { "$_" } }; $ErrorActionPreference = $eap
    $p = $null; try { $p = @($js)[-1] | ConvertFrom-Json } catch {}; if (-not $p) { throw 'tests\measure.js gave no result.' }
    if ($p.error) { throw $p.error }; $out1.browser = "Edge $($p.browser)"; $out1.window = [bool]$p.headed; $out1.version = [string]$p.version; foreach ($r in $p.rows) { [void]$rows.Add($r) }

    if (-not $Job -and $RestMinutes -gt 0) {
        $s = Get-Json '/gw/status'; $again = if ($s.engine -ne 'off' -or -not (Idle $s)) { Free-Gpu; "opening the pages had loaded a model ($($s.engine)), so the GPU was freed again" } else { '' }
        Write-Host "At rest: $RestMinutes minutes. Leave every Northstar page closed."; Start-Sleep -Seconds 10
        $port = ([Uri]$Base).Port; $mem = @(); $use = @(); $gmem = @(); $guse = @(); $looks = 0; $blind = 0; $from = @{}; $last = @{}; $lastT = 0L; $who = @{}; $end = (Get-Date).AddMinutes($RestMinutes); $every = [Math]::Min(5, $RestMinutes * 60 / 6)
        while ((Get-Date) -lt $end -or ($mem.Count -lt 2 -and $looks -lt 6)) {   # how busy the processor is needs two looks, and on a slow computer one can take longer than all of the time
            $looks++; $pids = Get-NorthstarPids $Root $me; $u = Get-NorthstarUse $pids
            if (-not $u.n -or -not $u.ticks.ContainsKey($me)) { $blind++; Start-Sleep -Milliseconds ([int]($every * 1000)); continue }   # not seen is not the same as nothing used
            $mem += $u.mb; $who = $u.who
            if ($lastT -and $u.at -gt $lastT) { $d = 0.0; foreach ($i in $u.ticks.Keys) { if ($last.ContainsKey($i)) { $d += [Math]::Max(0, $u.ticks[$i] - $last[$i]) } }; $use += 100 * $d / ($u.at - $lastT) / [Environment]::ProcessorCount }
            $last = $u.ticks; $lastT = $u.at
            try {
                $g = 0.0; foreach ($x in Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Property Name, DedicatedUsage -ErrorAction Stop) { if ($x.Name -match '^pid_(\d+)_' -and $pids.ContainsKey([int]$Matches[1])) { $g += [double]$x.DedicatedUsage } }; $gmem += $g / 1MB
                $g = 0.0; foreach ($x in Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Property Name, UtilizationPercentage -ErrorAction Stop) { if ($x.Name -match '^pid_(\d+)_' -and $pids.ContainsKey([int]$Matches[1])) { $g += [double]$x.UtilizationPercentage } }; $guse += $g
            } catch {}
            foreach ($c in (Get-Connected $port).Keys) { $from[$c] += 1 }
            Start-Sleep -Milliseconds ([int]($every * 1000))
        }
        $s = Get-Json '/gw/status'; $why = if ($s.engine -ne 'off') { "a model was loaded meanwhile ($($s.engine))" } elseif ($blind) { "Northstar's processes were not seen in $blind of $looks looks" } else { '' }
        if ($why) { $mem = @(); $use = @(); $gmem = @(); $guse = @() }
        $parts = (@($who.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Key -replace '\.exe$', '') $([Math]::Round($_.Value))" }) -join ', ')
        $seen = (@($from.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Key) in $($_.Value) of $looks looks" }) -join ', ')   # tailscaled: another device; msedge: a page on this computer
        $note = (@($why, $again, $(if ($seen) { "connected meanwhile: $seen" })) | Where-Object { $_ }) -join '. '
        Row 'rest-memory' 'memory at rest, no model' 'MB' $mem 100 $(if ($why) { $note } else { "MB each: $parts$(if ($note) { ". $note" })" })
        Row 'rest-processor' 'processor at rest, share of the whole' '%' $use 0.5 $note 'average'
        $no = if ($gmem.Count -or $why) { $note } else { 'Windows gave no graphics card counters' }
        Row 'rest-graphics-memory' 'graphics card memory at rest' 'MB' $gmem 0 $no; Row 'rest-graphics' 'graphics card use at rest' '%' $guse 0 $no 'average'
    }
}
if (-not $out1.version) { try { $h = Get-Json '/gw/health'; $out1.version = ([string]$(if ($h.version) { $h.version } else { $h.deployed }) -split ' / ')[0] } catch {} }
if (-not $out1.version) { $out1.version = 'not recorded'; Write-Host 'Which version this is: not recorded. Run Install.cmd or scripts\deploy.ps1 from a current repo, and Northstar knows it.' }
$file = Join-Path $Out "$Name-$($out1.kind)-$(Get-Date -Format 'yyyyMMdd-HHmm').json"; [IO.File]::WriteAllText($file, (ConvertTo-Json -InputObject $out1 -Depth 6), (New-Object Text.UTF8Encoding $false))
$over = @($rows | Where-Object { $_.ok -eq $false }).Count; $none = @($rows | Where-Object { $_.n -eq 0 }).Count
Write-Host "measured: $($rows.Count - $none) rows, $over over the limit, $none not measured"; Write-Host $file
if ($why) { exit 1 }   # asked for numbers at rest and got none
