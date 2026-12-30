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
$rows = New-Object System.Collections.ArrayList
function Row($id, $what, $unit, $values, $limit, $note = '', $judge = 'worst') {   # $judge: which value has to stay inside the limit
    $v = @($values | ForEach-Object { [double]$_ } | Sort-Object); if (-not $v.Count) { [void]$rows.Add([ordered]@{ id = $id; what = $what; unit = $unit; middle = $null; worst = $null; n = 0; limit = $limit; ok = $null; note = "not measured: $note" }); Write-Host "skip $what`: $note"; return }
    $m = [Math]::Round($(if ($judge -eq 'average') { ($v | Measure-Object -Average).Average } else { $v[[Math]::Floor($v.Count / 2)] }), 2); $w = [Math]::Round($v[-1], 2)
    $ok = if ($null -eq $limit) { $null } else { [bool]($(if ($judge -eq 'average') { $m } else { $w }) -le $limit) }
    [void]$rows.Add([ordered]@{ id = $id; what = $what; unit = $unit; middle = $m; worst = $w; n = $v.Count; limit = $limit; ok = $ok; note = $note })
    Write-Host ("{0} {1}: {2} {3}, highest {4} {5}{6}{7}" -f $(if ($null -eq $ok) { '    ' } elseif ($ok) { 'ok  ' } else { 'OVER' }), $what, $(if ($judge -eq 'average') { 'average' } else { 'middle' }), $m, $w, $unit, $(if ($null -ne $limit) { " (limit $limit)" }), $(if ($note) { ". $note" }))
}
function Get-Json($p) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base$p" }
function Idle($s) { return -not ($s.busy -gt 0 -or $s.answering -gt 0 -or $s.clip -or ($s.switching -and $s.switching.stage -notin 'done', 'error')) }

# Northstar's own processes: every one that runs from its folder or was started by one that does.
function Get-NorthstarPids {
    $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CommandLine, ExecutablePath, CreationDate); $born = @{}; $set = @{}; $names = @{}
    foreach ($p in $all) { $born[[int]$p.ProcessId] = $p.CreationDate }
    $mine = '(^|[\s"''=])' + [regex]::Escape($Root.TrimEnd('\')) + '\\'
    foreach ($p in $all) { if ($p.ProcessId -ne $PID -and ("$($p.ExecutablePath)" -match $mine -or "$($p.CommandLine)" -match $mine) -and "$($p.CommandLine)" -notmatch 'measure\.ps1') { $set[[int]$p.ProcessId] = 1 } }
    do { $n = $set.Count; foreach ($p in $all) { $up = [int]$p.ParentProcessId; if (-not $set[[int]$p.ProcessId] -and $set[$up] -and $p.CreationDate -ge $born[$up]) { $set[[int]$p.ProcessId] = 1 } } } while ($set.Count -gt $n)
    foreach ($p in $all) { if ($set[[int]$p.ProcessId]) { $names[[int]$p.ProcessId] = [string]$p.Name } }
    return $names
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
    if (-not $Job) {   # also with nothing loaded: a freed GPU stays free, so opening Chat doesn't load a model by itself
        [void](Invoke-RestMethod -UseBasicParsing -TimeoutSec 60 -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body '{}' "$Base/gw/unload"); $end = (Get-Date).AddSeconds(120)
        do { Start-Sleep -Seconds 1; $s = Get-Json '/gw/status' } while ((Get-Date) -lt $end -and -not ($s.engine -eq 'off' -and (Idle $s))); if ($s.engine -ne 'off') { throw 'The GPU could not be freed.' }
    }
    if ($Restart) {
        Stop-ScheduledTask -TaskName 'Northstar Gateway'; Get-NorthstarPids | ForEach-Object { $_.GetEnumerator() } | Where-Object { $_.Value -eq 'powershell.exe' } | ForEach-Object { Stop-Process -Id $_.Key -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Seconds 3; $sw = [Diagnostics.Stopwatch]::StartNew(); Start-ScheduledTask -TaskName 'Northstar Gateway'; $up = $false
        while (-not $up -and $sw.Elapsed.TotalSeconds -lt 120) { try { $up = (Invoke-WebRequest -UseBasicParsing "$Base/" -TimeoutSec 5).StatusCode -eq 200 } catch { Start-Sleep -Milliseconds 100 } }
        Row 'start' 'from off to the first page' 'ms' @($(if ($up) { $sw.ElapsedMilliseconds })) $null $(if ($up) { 'no limit was set for this one' } else { 'the gateway did not come back within 2 minutes' }); Start-Sleep -Seconds 5
    }
    # The page's own numbers. Same search for Node, Bun and playwright-core as tests\run.ps1.
    $node = foreach ($c in 'node', 'bun') { $g = Get-Command $c -ErrorAction SilentlyContinue; if ($g) { $g.Source; break } }
    if (-not $node) { $ge = "$Root\tools\code-gate\northstar-gate.exe"; if (Test-Path -LiteralPath $ge) { $node = $ge; $env:BUN_BE_BUN = '1' } }
    $pw = Join-Path $env:TEMP 'northstar-e2e\node_modules'; if (-not $env:NODE_PATH -and (Test-Path "$pw\playwright-core")) { $env:NODE_PATH = $pw }
    if (-not $node -or -not $env:NODE_PATH) { throw 'This needs Node (or Bun) and playwright-core: cd %TEMP%\northstar-e2e && npm i playwright-core' }
    $a = @((Join-Path $PSScriptRoot 'measure.js'), $Base) + @(if ($Job) { '--job'; $Job }) + @(if ($Quick) { '--quick' }); $eap = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    $js = & $node @a 2>&1 | ForEach-Object { if ($_ -is [Management.Automation.ErrorRecord]) { Write-Host "$_" } else { "$_" } }; $ErrorActionPreference = $eap
    $p = $null; try { $p = @($js)[-1] | ConvertFrom-Json } catch {}; if (-not $p) { throw 'tests\measure.js gave no result.' }
    if ($p.error) { throw $p.error }; $out1.browser = "Edge $($p.browser)"; $out1.window = [bool]$p.headed; $out1.version = [string]$p.version; foreach ($r in $p.rows) { [void]$rows.Add($r) }

    if (-not $Job -and $RestMinutes -gt 0) {
        Write-Host "At rest: $RestMinutes minutes. Leave every Northstar page closed."; Start-Sleep -Seconds 10
        $port = ([Uri]$Base).Port; $mem = @(); $use = @(); $gmem = @(); $guse = @(); $open = 0; $last = @{}; $lastT = 0L; $who = @{}; $end = (Get-Date).AddMinutes($RestMinutes); $every = [Math]::Min(5, $RestMinutes * 60 / 6)
        while ((Get-Date) -lt $end) {
            $pids = Get-NorthstarPids; $sum = 0.0; $now = @{}; $t = 0L; $who = @{}
            foreach ($x in Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PercentProcessorTime, Timestamp_Sys100NS) { $i = [int]$x.IDProcess; if ($i -and $pids.ContainsKey($i)) { $sum += [double]$x.WorkingSetPrivate; $now[$i] = [double]$x.PercentProcessorTime; $t = [long]$x.Timestamp_Sys100NS; $who[$pids[$i]] = [double]$who[$pids[$i]] + [double]$x.WorkingSetPrivate / 1MB } }
            $mem += $sum / 1MB
            if ($lastT -and $t -gt $lastT) { $d = 0.0; foreach ($i in $now.Keys) { if ($last.ContainsKey($i)) { $d += [Math]::Max(0, $now[$i] - $last[$i]) } }; $use += 100 * $d / ($t - $lastT) / [Environment]::ProcessorCount }
            $last = $now; $lastT = $t
            try {
                $g = 0.0; foreach ($x in Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Property Name, DedicatedUsage -ErrorAction Stop) { if ($x.Name -match '^pid_(\d+)_' -and $pids.ContainsKey([int]$Matches[1])) { $g += [double]$x.DedicatedUsage } }; $gmem += $g / 1MB
                $g = 0.0; foreach ($x in Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Property Name, UtilizationPercentage -ErrorAction Stop) { if ($x.Name -match '^pid_(\d+)_' -and $pids.ContainsKey([int]$Matches[1])) { $g += [double]$x.UtilizationPercentage } }; $guse += $g
            } catch {}
            if (@(Get-NetTCPConnection -LocalPort $port -State Established -ErrorAction SilentlyContinue).Count) { $open++ }
            Start-Sleep -Milliseconds ([int]($every * 1000))
        }
        $parts = (@($who.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Key -replace '\.exe$', '') $([Math]::Round($_.Value))" }) -join ', ')
        $note = if ($open) { "a page was open in $open of $($mem.Count) looks, so this is not quite at rest" } else { '' }
        Row 'rest-memory' 'memory at rest, no model' 'MB' $mem 100 "MB each: $parts$(if ($note) { ". $note" })"
        Row 'rest-processor' 'processor at rest, share of the whole' '%' $use 0.5 $note 'average'
        $no = if ($gmem.Count) { $note } else { 'Windows gave no graphics card counters' }
        Row 'rest-graphics-memory' 'graphics card memory at rest' 'MB' $gmem 0 $no; Row 'rest-graphics' 'graphics card use at rest' '%' $guse 0 $no 'average'
    }
}
if (-not $out1.version) { try { $out1.version = ([string](Get-Json '/gw/health').deployed -split ' / ')[0] } catch {} }
$file = Join-Path $Out "$Name-$($out1.kind)-$(Get-Date -Format 'yyyyMMdd-HHmm').json"; [IO.File]::WriteAllText($file, (ConvertTo-Json -InputObject $out1 -Depth 6), (New-Object Text.UTF8Encoding $false))
$over = @($rows | Where-Object { $_.ok -eq $false }).Count; $none = @($rows | Where-Object { $_.n -eq 0 }).Count
Write-Host "measured: $($rows.Count - $none) rows, $over over the limit, $none not measured"; Write-Host $file
