# Runs the throwaway try of Northstar's own window (see src\main.rs) and writes down what a person would see:
# the processes and their names, pictures of the screen and of Task Manager, every address outside this computer
# that the engine asked for while the window sat idle, and what the engine left on the disk. Not part of Northstar.
#
# Three tries: A leaves everything to the window library, B sets Northstar's switches on a folder of its own,
# C starts B's folder a second time (how fast a later start is, and what it still asks for outside).
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$Out,
    [int]$Idle = 150
)
$ErrorActionPreference = 'Continue'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$program = Join-Path $temp 'northstar.exe'   # the name the real program has, so that lists show it as they would
Copy-Item (Resolve-Path $Exe).Path $program -Force
$icon = Join-Path $repo 'northstar-icon.ico'
$failed = $false

function Head($text) { ''; "== $text" }

# A picture of the whole screen: kept as a file, and written into the log as text so that it can be read from there.
function Shot($name) {
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
        $bmp.Save((Join-Path $Out "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
        $quality = New-Object System.Drawing.Imaging.EncoderParameters 1
        $quality.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality, [long]62)
        $jpg = Join-Path $Out "$name.jpg"
        $bmp.Save($jpg, $codec, $quality)
        $g.Dispose(); $bmp.Dispose()
        $text = [Convert]::ToBase64String([System.IO.File]::ReadAllBytes($jpg))
        "-----BEGIN PICTURE $name-----"
        for ($i = 0; $i -lt $text.Length; $i += 3000) { $text.Substring($i, [math]::Min(3000, $text.Length - $i)) }
        "-----END PICTURE $name-----"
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

function Left($data) { @(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($data) }).Count }

function Attempt($name, $mode, $data, $seconds, [switch]$Look) {
    Head "TRY $name ($mode, $seconds seconds, data folder $(if (Test-Path $data) { 'from the try before' } else { 'new' }))"
    $report = Join-Path $Out "report-$name.txt"
    $line = "--mode $mode --seconds $seconds --data `"$data`" --report `"$report`" --icon `"$icon`""
    $p = Start-Process -FilePath $program -ArgumentList $line -PassThru `
        -RedirectStandardOutput (Join-Path $Out "stdout-$name.txt") -RedirectStandardError (Join-Path $Out "stderr-$name.txt")
    $null = $p.Handle   # keeps the exit code readable later
    Start-Sleep -Seconds 20

    if ($Look) {
        Head "${name}: the screen, 20 seconds in"
        Shot "screen-$name"
        Head "${name}: the processes of the window (name, what Windows calls it, maker, memory)"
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
        Head "${name}: how the engine was started (its main process)"
        $main = $family | Where-Object { $_.P.Name -like 'msedgewebview2*' -and $_.P.CommandLine -notmatch '--type=' } | Select-Object -First 1
        if ($main) { $main.P.CommandLine } else { 'No main process of the engine was found.' }
        Head "${name}: programs with a window, as Windows lists them"
        Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "$($_.ProcessName) | pid $($_.Id) | `"$($_.MainWindowTitle)`" | `"$($_.Description)`"" }
    }
    if ($Look -and $mode -eq 'hard') {
        Head "${name}: Task Manager"
        $tm = Start-Process taskmgr -PassThru -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 9
        Shot "task-manager-$name"
        if ($tm) { Stop-Process -Id $tm.Id -Force -ErrorAction SilentlyContinue }
    }

    $p.WaitForExit()
    Head "${name}: the end"
    "The program ended with code $($p.ExitCode)."
    $waited = 0
    foreach ($at in 1, 5, 15) {
        Start-Sleep -Seconds ($at - $waited); $waited = $at
        "Processes of the engine still running $at seconds later: $(Left $data)"
    }

    Head "${name}: every address outside this computer that the engine asked for"
    $asked = @(Select-String -Path $report -Pattern '^outside, (\d+) s: (\S+) (\S+)' -ErrorAction SilentlyContinue | ForEach-Object { [pscustomobject]@{ At = [int]$_.Matches[0].Groups[1].Value; What = $_.Matches[0].Groups[3].Value } })
    if ($asked.Count -eq 0) { 'None.' }
    $asked | Group-Object What | Sort-Object { ($_.Group | Measure-Object At -Minimum).Minimum } | ForEach-Object {
        "$($_.Name) | $($_.Count) times | first at $(($_.Group | Measure-Object At -Minimum).Minimum) s, last at $(($_.Group | Measure-Object At -Maximum).Maximum) s"
    }

    Head "${name}: what the engine left on the disk"
    if (Test-Path $data) {
        $files = @(Get-ChildItem $data -Recurse -File -Force -ErrorAction SilentlyContinue)
        "$($files.Count) files, $([math]::Round((($files | Measure-Object Length -Sum).Sum) / 1MB, 1)) MB"
        "In EBWebView: $(@(Get-ChildItem (Join-Path $data 'EBWebView') -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join ', ')"
        foreach ($word in 'try-key-0123456789', 'try-cookie-9876543210') {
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
        'The data folder was never made.'
    }

    Head "${name}: what the program wrote down (without the lines on outside addresses, which are counted above)"
    if (Test-Path $report) { Get-Content $report | Where-Object { $_ -notmatch '^outside, ' } } else { 'It wrote nothing.' }
    $errors = Get-Content (Join-Path $Out "stderr-$name.txt") -ErrorAction SilentlyContinue
    if ($errors) { Head "${name}: its errors"; $errors }
    if (-not (Test-Path $report) -or -not (Select-String -Path $report -Pattern 'the try is over' -SimpleMatch -Quiet)) {
        "FAILED: try $name did not run to its end."
        $script:failed = $true
    }
}

Head 'The machine'
$os = Get-CimInstance Win32_OperatingSystem
"Windows: $($os.Caption), version $($os.Version)"
"A desktop a person could see: $([Environment]::UserInteractive), Explorer running: $([bool](Get-Process explorer -ErrorAction SilentlyContinue))"
"A policy key for the engine (HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2): $(Test-Path 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2')"

$plain = Join-Path $temp 'NorthstarWindowTry-plain'
$hard = Join-Path $temp 'NorthstarWindowTry-hard'
foreach ($folder in $plain, $hard) { if (Test-Path $folder) { throw "A try's data folder is already there: $folder" } }

Attempt 'A' 'plain' $plain $Idle -Look
Attempt 'B' 'hard' $hard $Idle -Look
Attempt 'C' 'hard' $hard 45

if ($failed) { Write-Error 'A try did not run to its end.'; exit 1 }
