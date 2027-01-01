# What is still being installed, without installing anything (desktop\tools\install-state.ps1, desktop\gw\install.ps1): the
# state files, whether an installer lives, uv's progress lines, and what the gateway starts, holds and says.
# The real thing: get_line_test.ps1, on GitHub.   powershell -File tests\install_parts_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
$Root = Join-Path $env:TEMP "ns-parts-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
New-Item -ItemType Directory -Force "$Root\tools" | Out-Null; Copy-Item "$desk\tools\install-state.ps1", "$desk\tools\setup-*.ps1" "$Root\tools"
$InstalledCache = @{ at = Get-Date; wall = '' }; $script:log = @(); $script:began = @(); $script:ocm = 0
function Log($m) { $script:log += $m }
function Update-OcModels { $script:ocm++ }
$script:chatIn = $true; function Installed { return @{ llm = $script:chatIn } }
function Send-Json($ctx, [int]$code, $obj) { $script:code = $code; $script:answer = $obj }
function Read-Json($ctx) { return $script:body }
. "$desk\gw\install.ps1"
function Get-InstallLockName($kind) { "Local\ns-parts-test-$PID-$kind" }   # not a real installer's
function Start-Installer($kind) { $script:began += $kind }                  # says so instead of starting one
$script:admin = $false; function Install-CanRunCode { return $script:admin }
function Tick { $InstallNow.at = [DateTime]::MinValue; Tick-Install }
function Post($k, $do) { $script:body = @{ key = $k; do = $do }; [void](Handle-Install $null 'POST' '/gw/install'); return $script:code }
try {
    Check 'nothing asked for: nothing to show, nothing started' ($null -eq (Install-Brief) -and (Install-Line) -eq '' -and -not $began.Count)
    Set-InstallPart 'llm' 'waiting'; Set-InstallPart 'voice' 'waiting'; Set-InstallPart 'clip' 'ok'; Tick
    Check 'waiting parts start the installer, once' ($began.Count -eq 1 -and $began[0] -eq 'parts'); Tick; Check 'not again right away' ($began.Count -eq 1)
    $b = Install-Brief; Check 'the page hears the parts in their order, and how many are in' (($b.parts | ForEach-Object { $_.key }) -join ',' -eq 'llm,voice' -and $b.ready -eq 1)
    $mx = New-Object Threading.Mutex($true, (Get-InstallLockName 'parts'))
    Check 'an installer that lives is seen' (Test-Installer 'parts')
    Set-InstallPart 'llm' 'running' 'llama.cpp b1' 430 1000; $InstallNow.started['parts'] = [DateTime]::MinValue; Tick
    Check 'and none is started beside it' ($began.Count -eq 1)
    Check 'the loading screen gets one line with the real percentage' ((Install-Line) -eq 'Installing Chat: llama.cpp b1, 43%')
    Check 'using Chat waits (409), and says for which part' ((Send-InstallWait $null 'llm') -and $code -eq 409 -and $answer.error -eq 'installing' -and $answer.part -eq 'llm')
    Check 'Talk waits for its voice too; pictures don''t wait' ((Send-InstallWait $null 'talk') -and -not (Send-InstallWait $null 'image'))
    Check 'a part that is being installed can''t be left out' ((Post 'llm' 'skip') -eq 409); Check 'a waiting one can' ((Post 'voice' 'skip') -eq 200 -and (Get-InstallPart 'voice')['state'] -eq 'off')
    $InstalledCache.at = Get-Date; Set-InstallPart 'llm' 'ok'; Tick
    Check 'finished: what is installed is looked up again, and nothing is left to show' ($InstalledCache.at -eq [DateTime]::MinValue -and $null -eq (Install-Brief) -and -not (Send-InstallWait $null 'llm'))
    $script:chatIn = $false; Check 'Chat was left out: Chat, Code and Talk say so, pictures don''t care' (@('llm', 'code', 'talk' | Where-Object { (Send-InstallWait $null $_) -and $code -eq 503 -and $answer.error -match 'Chat isn''t added yet' }).Count -eq 3 -and -not (Send-InstallWait $null 'image')); $script:chatIn = $true
    $mx.ReleaseMutex(); $mx.Dispose(); Check 'an installer that ended is not taken for a living one' (-not (Test-Installer 'parts'))
    # Cut off: 'running' with nobody at it. Started again, three times at most.
    $script:began = @(); Set-InstallPart 'music' 'running' 'x'; 1..5 | ForEach-Object { $InstallNow.started['parts'] = [DateTime]::MinValue; Tick }
    Check 'one that keeps stopping is started three times, then says that it failed' ($began.Count -eq 3 -and (Get-InstallPart 'music')['state'] -eq 'failed' -and (Install-Brief).parts[0].error -match 'three times')
    Check 'using it then says why it can''t (503)' ((Send-InstallWait $null 'music') -and $code -eq 503 -and $answer.error -match '^Music could not be installed: ')
    $script:began = @(); Check 'Try again starts it at once' ((Post 'music' 'add') -eq 200 -and $began.Count -eq 1 -and (Get-InstallPart 'music')['state'] -eq 'waiting'); Set-InstallPart 'music' 'off'
    # Code needs administrator rights: the gateway's own where it has them, else the install line's.
    $script:began = @(); Set-InstallPart 'code' 'waiting'; Tick; Check 'without them Code is left to the install line at first' (-not $began.Count)
    $InstallNow.started['code'] = (Get-Date).AddMinutes(-2); Tick; $p = (Install-Brief).parts[0]
    Check 'cut off: it says that only the install line helps' (-not $began.Count -and $p.again -eq 'line' -and $p.error -match 'Paste the install line')
    Set-InstallPart 'code' 'off'; $c = Post 'code' 'add'; $p = (Install-Brief).parts[0]
    Check 'a tick is remembered for the install line, and starts nothing' ($c -eq 200 -and -not $began.Count -and $p.key -eq 'code' -and $p.again -eq 'line')
    $script:admin = $true; Check 'with them the page can' ((Post 'code' 'add') -eq 200 -and $began[0] -eq 'code' -and (Install-Brief).parts[0].again -eq 'page')
    $script:began = @(); $InstallNow.started.Clear(); Tick; Check 'and goes on by itself after a restart' ($began[0] -eq 'code')
    Set-InstallPart 'code' 'ok'; Tick; Check 'Code in: its models are listed' ($ocm -eq 1)
    # uv makes a small .exe for every command of a package, on this computer. Nobody else has that file, so Windows' Smart App Control
    # blocks it. Only python.exe is run from an environment.
    $runs = @(foreach ($f in Get-ChildItem $desk -Recurse -Include *.ps1, *.py) { $n = 0; foreach ($l in [IO.File]::ReadAllLines($f.FullName)) { $n++; if ($l -notmatch '^\s*#' -and $l -notmatch 'Test-Path' -and ($l -match '\.venv\\Scripts\\(?!pythonw?\.exe)[\w-]+\.exe' -or $l -match '(?i)\$uv\b.{0,12}\brun\b')) { "$($f.Name):$n" } } })
    Check "nothing runs a program that was only made on this computer$(if ($runs) { ': ' + ($runs -join ', ') })" (-not $runs.Count)
    Check 'whether Smart App Control is on is a plain yes or no' ((Test-SmartAppControl) -is [bool])
    Check 'unknown parts and actions are refused' ((Post 'x' 'add') -eq 400 -and (Post 'llm' 'x') -eq 400 -and (Post '..\..\a' 'add') -eq 400)
    # The sizes the page shows, and the room they need.
    Check 'every part has its measured sizes: download, kept, needed meanwhile' (-not @($InstallParts.Keys | Where-Object { $s = $InstallSizes[$_]; @($s).Count -ne 3 -or $s[0] -lt 1e8 -or $s[1] -lt $s[0] -or $s[2] -lt $s[1] }).Count)
    Check 'one part needs its own room, none needs nothing' (-not @($InstallParts.Keys | Where-Object { (Get-RoomFor $_) -ne [long]$InstallSizes[$_][2] }).Count -and (Get-RoomFor @()) -eq 0)
    Check 'two parts: both are kept, and one at a time needs more' ((Get-RoomFor 'voice', 'cad') -eq [long]($InstallSizes.voice[1] + $InstallSizes.cad[1] + ($InstallSizes.voice[2] - $InstallSizes.voice[1])))
    $keep = $InstallSizes.music; $InstallSizes.music = @(1e9, 1e15, 1e15)
    Check 'no room for it: refused before anything is downloaded, and it says how much' ((Post 'music' 'add') -eq 409 -and $answer.error -match 'needs about \d+ GB of room' -and (Get-InstallPart 'music')['state'] -eq 'off'); $InstallSizes.music = $keep
    [void][IO.Directory]::CreateDirectory("$InstallRoot\tools\uv-cache\a"); [IO.File]::WriteAllText("$InstallRoot\tools\uv-cache\a\b", 'x'); Clear-SetupCache
    Check 'the second copy of what was downloaded goes' (-not (Test-Path "$InstallRoot\tools\uv-cache"))
    # An update runs a setup script again only when it changed.
    Set-InstallPart 'clip' 'ok'; Check 'a finished part remembers the script that installed it' ((Get-InstallPart 'clip')['by'] -eq (Get-InstallBy 'clip'))
    [IO.File]::WriteAllText("$InstallDir\voice.json", ''); Check 'a file that is being written this moment is read as it was before' ((Get-InstallPart 'voice')['state'] -eq 'off')

    # uv's own lines, as it writes them to a file.
    $u = Get-UvProgress "Using Python 3.11.14`nResolved 98 packages in 1.2s`nDownloading scipy (39.9MiB)`nDownloading numpy (12.0MiB)`nDownloading pandas (30.0MiB)`n Downloaded numpy`n"
    Check 'uv: names the largest download that is still going, with the bytes that are in' ($u.text -eq ': scipy' -and $u.done -eq 12MB -and $u.total -eq [long](39.9 * 1MB) + 42MB)
    $u = Get-UvProgress "Downloading torch (2.3GiB)`nDownloading scipy (39.9MiB)`n Downloaded scipy`n"
    Check 'uv: one file that is most of it: its size, and no number for how far it is' ($u.text -eq ': torch (2.5 GB)' -and -not $u.done -and -not $u.total)
    $u = Get-UvProgress "Downloading torch (2.3GiB)`n Downloaded torch`nPrepared 98 packages in 9s`n"; Check 'uv: all in means unpacking, without a number' ($u.text -eq ', unpacking' -and -not $u.total)
    Check 'uv: nothing to download says nothing' ($null -eq (Get-UvProgress "Audited 3 packages in 5ms`n"))
    # Run by hand (no part named): the setup scripts write no state.
    $env:NORTHSTAR_PART = ''; $n = @(Get-ChildItem $InstallDir).Count; Say-Install 'x' 1 2; Check 'a setup script you run yourself writes nothing down' (@(Get-ChildItem $InstallDir).Count -eq $n)
    $r = Invoke-Setup 'cmd.exe' '/c echo out & echo err 1>&2 & exit 3' $env:TEMP 'x' "$Root\x.log"; Check 'a program''s exit code and last words are kept' ($r -eq 3 -and $SetupSaid.Trim() -eq 'err' -and (Get-Content -Raw "$Root\x.log") -match 'out')
} finally { Remove-Item -LiteralPath $Root -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { "$fails failed"; exit 1 }
'all ok'
exit 0
