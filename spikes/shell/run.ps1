# Runs the throwaway try of Northstar's own window (see src\main.rs) and writes down what a person would see:
# pictures of the screen and of Task Manager, the names the taskbar and Task Manager give, every address outside this
# computer that the engine asked for while the window sat idle, and what stays behind. Not part of Northstar.
#
# Fourth round. The third showed the star on the taskbar only when the program does not name itself to the taskbar,
# and its try E never ended (the run was stopped by its time limit), so this one asks what the third did not get to:
#   F  Northstar's switches, killed by force (does the engine go away, can its folder be removed?)
#   G  all left to the window library, windows of the engine's own refused (does a page's message reach the program?)
#   E  Northstar's switches without naming itself to the taskbar, looked at as before (does it end this time?)
#   H  the same, not looked at
#   I  naming itself to the taskbar, looked at
# A try that does not end by itself is stopped after 45 more seconds, and what it wrote down is shown.
# Fifth round: in the fourth, E, H and I sat alive and did their timed steps only when something touched their window, so
# the window library's "wake me at this time" had stopped waking them. Now the program wakes its own window from a thread
# (E, H, I), and J leaves it to the library once more, to see the two side by side. The kill and G were answered.
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$Out,
    [int]$Idle = 40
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
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Head($text) { ''; "== $text" }

# A picture of the whole screen: kept as a file, and written into the log as text so that it can be read from there.
function Shot($name) {
    try {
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

# The words a screen reader would be given for the parts of a window: the same words a person reads there.
function Words($window, $kinds, $most = 80) {
    try {
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        $n = 0
        foreach ($e in $all) {
            $kind = $e.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
            if ($kinds -contains $kind -and $e.Current.Name) {
                "  [$kind] $($e.Current.Name)"
                if (++$n -ge $most) { '  (and more)'; break }
            }
        }
        if ($n -eq 0) { '  (nothing of that kind was found)' }
    } catch {
        "  (could not be read: $($_.Exception.Message))"
    }
}

function Taskbar {
    try {
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        $root = [System.Windows.Automation.AutomationElement]::RootElement
        $bar = $root.FindFirst([System.Windows.Automation.TreeScope]::Children,
            (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')))
        if ($bar) { Words $bar @('Button', 'ListItem', 'MenuItem') 40 } else { '  (no taskbar was found)' }
    } catch {
        "  (could not be read: $($_.Exception.Message))"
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

function Attempt($name, $mode, $data, $seconds, $more = '', [switch]$Look, [switch]$Manager, [int]$KillAt = 0) {
    Head "TRY $name ($mode $more, $(if ($KillAt) { "killed by force at $KillAt" } else { $seconds }) seconds)"
    $report = Join-Path $Out "report-$name.txt"
    $line = "--mode $mode $more --seconds $seconds --data `"$data`" --report `"$report`" --icon `"$icon`""
    $p = Start-Process -FilePath $program -ArgumentList $line -PassThru `
        -RedirectStandardOutput (Join-Path $Out "stdout-$name.txt") -RedirectStandardError (Join-Path $Out "stderr-$name.txt")
    $null = $p.Handle   # keeps the exit code readable later
    Start-Sleep -Seconds 20

    if ($Look) {
        Head "${name}: the screen, 20 seconds in"
        Shot "screen-$name"
        Head "${name}: what the taskbar says"
        Taskbar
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
        Head "${name}: programs with a window, as Windows lists them"
        Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "$($_.ProcessName) | pid $($_.Id) | `"$($_.MainWindowTitle)`" | `"$($_.Description)`"" }
    }
    if ($Manager) {
        Head "${name}: Task Manager"
        $tm = Start-Process taskmgr -PassThru -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 9
        Shot "task-manager-$name"
        try {
            $shell = New-Object -ComObject WScript.Shell
            $window = $null
            $shown = Get-Process Taskmgr -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
            if ($shown) {
                Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
                $window = [System.Windows.Automation.AutomationElement]::FromHandle($shown.MainWindowHandle)
            }
            foreach ($word in 'northstar', 'webview') {
                if ($shown) { $null = $shell.AppActivate($shown.Id) }
                Start-Sleep -Milliseconds 800
                [System.Windows.Forms.SendKeys]::SendWait('^f'); Start-Sleep -Milliseconds 800
                [System.Windows.Forms.SendKeys]::SendWait('^a'); Start-Sleep -Milliseconds 300
                [System.Windows.Forms.SendKeys]::SendWait($word); Start-Sleep -Seconds 4
                Head "${name}: Task Manager, searched for `"$word`""
                Shot "task-manager-$name-$word"
                if ($window) { Words $window @('DataItem', 'TreeItem', 'ListItem', 'Group', 'Text') 60 }
            }
        } catch {
            "Task Manager could not be searched ($($_.Exception.Message))"
        }
        if ($tm) { Stop-Process -Id $tm.Id -Force -ErrorAction SilentlyContinue }
        Get-Process Taskmgr -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    }

    if ($KillAt) {
        Start-Sleep -Seconds ([math]::Max(0, $KillAt - 20))
        Head "${name}: killed by force"
        "Processes of the engine before the kill: $(Left $data)"
        Stop-Process -Id $p.Id -Force
    }
    if (-not $p.WaitForExit(($seconds + 45) * 1000)) {
        Head "${name}: THE PROGRAM DID NOT END BY ITSELF, 45 seconds after it should have"
        "Answering Windows: $($p.Responding). Threads: $($p.Threads.Count). Processes of the engine: $(Left $data)."
        'What it wrote down so far:'
        if (Test-Path $report) { Get-Content $report | Where-Object { $_ -notmatch '^outside, ' } | Select-Object -Last 25 | ForEach-Object { "    $_" } }
        Shot "stuck-$name"
        Stop-Process -Id $p.Id -Force
        $p.WaitForExit()
        $script:failed = $true
    }
    Head "${name}: the end"
    "The program ended with code $($p.ExitCode)."
    $waited = 0
    foreach ($at in 1, 5, 15) {
        Start-Sleep -Seconds ($at - $waited); $waited = $at
        "Processes of the engine still running $at seconds later: $(Left $data)"
    }
    if ($KillAt) {
        try {
            Remove-Item -LiteralPath $data -Recurse -Force -ErrorAction Stop
            "The engine's folder could be removed 15 seconds after the kill: $(-not (Test-Path $data))"
        } catch {
            "The engine's folder could NOT be removed 15 seconds after the kill: $($_.Exception.Message)"
        }
        return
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
    } else {
        'The data folder was never made.'
    }

    Head "${name}: what the program wrote down (without the lines on outside addresses, which are counted above)"
    if (Test-Path $report) { Get-Content $report | Where-Object { $_ -notmatch '^outside, |^window: pid \d+ \| class (CASCADIA|Progman)' } } else { 'It wrote nothing.' }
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
$words = (Get-Item $program).VersionInfo
"The program's own words, as Windows reads them: `"$($words.FileDescription)`", product `"$($words.ProductName)`", file `"$($words.OriginalFilename)`", version $($words.FileVersion)"
Head 'What the taskbar says before anything is started'
Taskbar

$folders = 'F', 'G', 'E', 'H', 'I' | ForEach-Object { Join-Path $temp "NorthstarWindowTry-$_" }
foreach ($folder in $folders) { if (Test-Path $folder) { throw "A try's data folder is already there: $folder" } }

Attempt 'E' 'hard' $folders[2] $Idle '--no-app-id' -Look
Attempt 'H' 'hard' $folders[3] $Idle '--no-app-id'
Attempt 'I' 'hard' $folders[4] $Idle
Attempt 'J' 'hard' $folders[0] $Idle '--no-app-id --library-clock'

if ($failed) { Write-Error 'A try did not run to its end.'; exit 1 }
