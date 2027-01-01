# Runs the throwaway try of Northstar's own window (see src\main.rs) and writes down what a person would see:
# the processes and their names, a picture of the screen, a picture of Task Manager, the addresses the engine
# reached while the window sat idle, and what the engine left on the disk. Not part of Northstar.
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$Out,
    [int]$Seconds = 80
)
$ErrorActionPreference = 'Continue'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$data = Join-Path $temp 'NorthstarWindowTry'
$report = Join-Path $Out 'report.txt'
$program = Join-Path $temp 'northstar.exe'   # the name the real program has, so that lists show it as they would
Copy-Item (Resolve-Path $Exe).Path $program -Force
if (Test-Path $data) { throw "The try's data folder is already there: $data" }

function Head($text) { ''; "== $text" }

function Shot($name) {
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
        $file = Join-Path $Out "$name.png"
        $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose(); $bmp.Dispose()
        "picture: $name.png ($($b.Width) x $($b.Height))"
    } catch {
        "picture: $name could not be taken ($($_.Exception.Message))"
    }
}

function Family($root) {
    $all = @(Get-CimInstance Win32_Process)
    $found = New-Object System.Collections.Generic.List[object]
    $wave = @($all | Where-Object { $_.ProcessId -eq $root })
    $depth = 0
    while ($wave.Count -gt 0 -and $depth -lt 6) {
        foreach ($p in $wave) { $found.Add([pscustomobject]@{ P = $p; Depth = $depth }) }
        $ids = @($wave | ForEach-Object { $_.ProcessId })
        $wave = @($all | Where-Object { $ids -contains $_.ParentProcessId -and $_.ProcessId -ne $_.ParentProcessId })
        $depth++
    }
    $found
}

Head 'The machine'
$os = Get-CimInstance Win32_OperatingSystem
"Windows: $($os.Caption), version $($os.Version)"
foreach ($key in 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
                 'HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') {
    $pv = (Get-ItemProperty $key -ErrorAction SilentlyContinue).pv
    "The engine (WebView2 Runtime) in $($key.Substring(0, 4)): $(if ($pv) { $pv } else { 'not listed' })"
}
"A desktop a person could see: $([Environment]::UserInteractive), session $((Get-Process -Id $PID).SessionId), Explorer running: $([bool](Get-Process explorer -ErrorAction SilentlyContinue))"
"A policy key for the engine (HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2): $(Test-Path 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2')"

Clear-DnsClientCache
$argsLine = "--seconds $Seconds --data `"$data`" --report `"$report`" --icon `"$(Join-Path $repo 'northstar-icon.ico')`""
$p = Start-Process -FilePath $program -ArgumentList $argsLine -PassThru `
    -RedirectStandardOutput (Join-Path $Out 'stdout.txt') -RedirectStandardError (Join-Path $Out 'stderr.txt')
$null = $p.Handle   # keeps the exit code readable later
Start-Sleep -Seconds 19

Head 'What stands on the screen, 19 seconds in'
Shot 'screen-window'

Head 'The processes of the window (name, what Windows calls it, maker, memory)'
$family = Family $p.Id
$total = 0
foreach ($f in $family) {
    $q = $f.P
    $info = if ($q.ExecutablePath) { (Get-Item $q.ExecutablePath -ErrorAction SilentlyContinue).VersionInfo } else { $null }
    $mb = [math]::Round($q.WorkingSetSize / 1MB)
    $total += $mb
    $kind = if ($q.CommandLine -match '--type=([a-z-]+)') { $Matches[1] } elseif ($q.Name -like 'msedgewebview2*') { 'the main one' } else { '' }
    $sub = if ($q.CommandLine -match '--utility-sub-type=([A-Za-z_.]+)') { " ($($Matches[1]))" } else { '' }
    "$('  ' * $f.Depth)$($q.Name) | pid $($q.ProcessId) | `"$($info.FileDescription)`" | $($info.CompanyName) | $mb MB | $kind$sub"
}
"Together: $($family.Count) processes, $total MB"
Head 'How the engine was started (its main process)'
$main = $family | Where-Object { $_.P.Name -like 'msedgewebview2*' -and $_.P.CommandLine -notmatch '--type=' } | Select-Object -First 1
if ($main) { $main.P.CommandLine } else { 'No main process of the engine was found.' }
Head 'Programs with a window, as Windows lists them'
Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "$($_.ProcessName) | pid $($_.Id) | `"$($_.MainWindowTitle)`" | `"$($_.Description)`"" }

Head 'Task Manager'
$tm = Start-Process taskmgr -PassThru -ErrorAction SilentlyContinue
Start-Sleep -Seconds 8
Shot 'screen-task-manager'
if ($tm) { Stop-Process -Id $tm.Id -Force -ErrorAction SilentlyContinue }

Head 'Addresses the window''s processes were connected to, watched until it closed'
$seen = @{}
while (-not $p.HasExited) {
    $names = @{}
    foreach ($f in (Family $p.Id)) { $names[[int]$f.P.ProcessId] = $f.P.Name }
    Get-NetTCPConnection -ErrorAction SilentlyContinue |
        Where-Object { $names.ContainsKey([int]$_.OwningProcess) -and $_.RemoteAddress -notin '127.0.0.1', '::1', '0.0.0.0', '::' } |
        ForEach-Object { $seen["$($_.RemoteAddress):$($_.RemotePort)"] = $names[[int]$_.OwningProcess] }
    Start-Sleep -Milliseconds 500
}
$cache = @(Get-DnsClientCache -ErrorAction SilentlyContinue)
if ($seen.Count -eq 0) { 'None but this computer itself.' }
foreach ($k in ($seen.Keys | Sort-Object)) {
    $ip = $k.Substring(0, $k.LastIndexOf(':'))
    $name = @($cache | Where-Object { $_.Data -eq $ip } | ForEach-Object { $_.Entry } | Select-Object -Unique) -join ', '
    "$k | $($seen[$k]) | $(if ($name) { $name } else { 'no name in the cache' })"
}
Head 'Names this whole machine looked up meanwhile (any program, not only the window)'
$cache | ForEach-Object { $_.Entry } | Sort-Object -Unique

Head 'The end'
"The program ended with code $($p.ExitCode)."
Start-Sleep -Seconds 4
$left = @(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($data) })
"Processes of the engine still running 4 seconds later: $($left.Count)$(if ($left.Count) { ' (' + (($left | ForEach-Object { $_.Name }) -join ', ') + ')' })"

Head 'What the engine left on the disk'
if (Test-Path $data) {
    $files = @(Get-ChildItem $data -Recurse -File -Force -ErrorAction SilentlyContinue)
    "$data : $($files.Count) files, $([math]::Round((($files | Measure-Object Length -Sum).Sum) / 1MB, 1)) MB"
    Get-ChildItem $data -Force | ForEach-Object { "  $($_.Name)" }
    Get-ChildItem (Join-Path $data 'EBWebView') -Force -ErrorAction SilentlyContinue | ForEach-Object { "    EBWebView\$($_.Name)" }
    foreach ($word in 'try-key-0123456789', 'try-cookie-9876543210', 'nsw') {
        $hits = @()
        foreach ($file in $files) {
            if ($file.Length -gt 40MB) { continue }
            try {
                $stream = [System.IO.File]::Open($file.FullName, 'Open', 'Read', 'ReadWrite,Delete')
                $bytes = New-Object byte[] $stream.Length
                $null = $stream.Read($bytes, 0, $bytes.Length)
                $stream.Dispose()
                if ([System.Text.Encoding]::GetEncoding(28591).GetString($bytes).Contains($word)) { $hits += $file.FullName.Substring($data.Length + 1) }
            } catch { }
        }
        "Files that hold `"$word`" in plain text: $(if ($hits.Count) { $hits -join ', ' } else { 'none' })"
    }
} else {
    "The data folder was never made: $data"
}

Head 'What the program wrote down'
if (Test-Path $report) { Get-Content $report } else { 'It wrote nothing.' }
Head 'Its errors'
Get-Content (Join-Path $Out 'stderr.txt') -ErrorAction SilentlyContinue

if (-not (Test-Path $report) -or -not (Select-String -Path $report -Pattern 'the try is over' -SimpleMatch -Quiet)) {
    Write-Error 'The try did not run to its end.'
    exit 1
}
