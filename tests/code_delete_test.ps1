# Deleting a Code project on the real gateway.ps1 (a scratch copy), on real Windows, with real programs in the way: a
# project Code still has loaded goes at once, one the agent works in stays, other projects keep theirs, and when something
# else holds it the message names what, and never blames the user for what Code holds. Renaming has the same obstacle.
# OpenCode is a stand-in (code_delete_opencode.js) whose watches on the folders are real.
#   powershell -File tests\code_delete_test.ps1
$ErrorActionPreference = 'Stop'
$node = & (Join-Path $PSScriptRoot 'find_node.ps1')
if (-not $node) { 'skipped: no Node, Bun or OpenCode program found'; exit 3 }
. (Join-Path $PSScriptRoot 'scratch_gateway.ps1')
$fails = 0; function Check($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what  $got"; $script:fails++ } }
$g = $null; $oc = $null; $other = @(); $port = Free-Port
try {
    $g = Start-ScratchGateway 'delete' @{ '$Code   = ''http://127.0.0.1:4096''' = "`$Code   = 'http://127.0.0.1:$port'" }
    if (-not $g.up) { throw $g.why }
    function Post($p, $o) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 60 -Method Post -ContentType 'application/json' -Headers @{ Origin = $g.base } -Body ($o | ConvertTo-Json -Compress) "$($g.base)$p" }
    function Scene($o) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 10 -Method Post -ContentType 'application/json' -Body ($o | ConvertTo-Json -Compress) "http://127.0.0.1:$port/test" }
    function Remove($n) { $t = [Diagnostics.Stopwatch]::StartNew(); $r = Post '/gw/code/delete' @{ names = @($n) }; $script:secs = $t.Elapsed.TotalSeconds; $r }
    # A project with files in folders and a .git, as a clone has.
    function Project($n) {
        [void](Post '/gw/code/new' @{ name = $n }); $d = "$($g.tmp)\Code\$n"
        New-Item -ItemType Directory -Force "$d\.git\refs", "$d\src\app" | Out-Null; foreach ($f in $files) { Set-Content -LiteralPath "$d\$f" 'x' }
        return $d
    }
    $files = '.git\HEAD', 'readme.md', 'src\main.js', 'src\app\page.js'
    function Whole($d) { -not @($files | Where-Object { -not (Test-Path -LiteralPath "$d\$_") }).Count }
    function Left { @(Get-ChildItem -LiteralPath "$($g.tmp)\Code" -Directory | ForEach-Object Name | Sort-Object) -join ',' }

    '== Code off'
    $d = Project 'off'; $r = Remove 'off'
    Check ($r.ok -and $r.deleted -contains 'off' -and -not (Test-Path $d)) 'a project goes' ($r | ConvertTo-Json -Compress -Depth 4)

    # Named opencode.exe, as the program the gateway looks for.
    $exe = "$($g.root)\tools\opencode\opencode.exe"; New-Item -ItemType Directory -Force (Split-Path $exe) | Out-Null; Copy-Item -LiteralPath $node $exe
    $oc = Start-Process $exe -ArgumentList "`"$(Join-Path $PSScriptRoot 'code_delete_opencode.js')`"", $port -WindowStyle Hidden -PassThru
    for ($i = 0; $i -lt 50; $i++) { try { [void](Scene @{}); break } catch { Start-Sleep -Milliseconds 200 } }
    for ($i = 0; $i -lt 50 -and -not (Invoke-RestMethod -UseBasicParsing "$($g.base)/gw/status").ws; $i++) { Start-Sleep -Milliseconds 300 }

    '== Code has it loaded, nobody uses it'
    $a = Project 'mine'; $b = Project 'other'
    foreach ($n in 'mine', 'other') { [void](Post '/gw/code/chats/new' @{ project = $n }) }
    $s = Scene @{}; Check ($s.loaded -contains $a -and $s.loaded -contains $b) 'Code has both projects loaded' ($s | ConvertTo-Json -Compress)
    $r = Remove 'mine'; $s = Scene @{}
    Check ($r.ok -and -not (Test-Path $a)) "it goes ($([Math]::Round($secs, 1)) s)" ($r | ConvertTo-Json -Compress -Depth 4)
    Check (-not ($s.sessions -contains $a)) 'and its chat with it'
    Check ($s.loaded -contains $b -and $s.sessions -contains $b -and (Whole $b)) 'the other project stays loaded, with its chat and files' ($s | ConvertTo-Json -Compress)
    $a = Project 'tab'; [void](Scene @{ load = $a; tab = "$a\src\main.js" }); $r = Remove 'tab'
    Check ($r.ok -and -not (Test-Path $a)) "one with a file open in Code's tabs goes too ($([Math]::Round($secs, 1)) s)" ($r | ConvertTo-Json -Compress -Depth 4)

    '== the agent works in it'
    $a = Project 'busy'; $id = (Post '/gw/code/chats/new' @{ project = 'busy' }).id; [void](Scene @{ active = @{ $id = @{ type = 'running' } } })
    $r = Remove 'busy', 'other'; $s = Scene @{}
    Check ($r.failed.Count -eq 1 -and $r.failed[0].name -eq 'busy' -and $r.failed[0].error -match 'agent is working' -and (Whole $a) -and $s.loaded -contains $a) 'it stays, whole and loaded, and the message says why' ($r | ConvertTo-Json -Compress -Depth 4)
    Check ($r.deleted -contains 'other' -and -not (Test-Path $b)) 'one nobody uses goes meanwhile'
    [void](Scene @{ active = @{}; broken = $true }); $r = Remove 'busy'; [void](Scene @{ broken = $false })
    Check ($r.failed.Count -eq 1 -and $r.failed[0].error -match "isn't answering" -and (Whole $a)) 'when Code can''t say whether it is, it stays' ($r | ConvertTo-Json -Compress -Depth 4)

    '== the agent waits for something from Studio'
    # Its turn has ended, so Code calls the project idle. The result still goes into the folder (gw\agentjob.ps1).
    New-Item -ItemType Directory -Force "$($g.root)\audio\ace-step\.venv" | Out-Null
    $w = Project 'waits'; $id = (Post '/gw/code/chats/new' @{ project = 'waits' }).id; $j = $null
    for ($i = 0; $i -lt 20 -and -not $j.id; $i++) {   # what is installed is looked up every 30 s
        if ($i) { Start-Sleep 2 }
        $j = try { Post '/gw/agent/job' @{ session = $id; mode = 'music'; prompt = 'calm'; options = @{ instrumental = $true } } } catch { @{ why = "$_ $($_.ErrorDetails.Message)" } }
    }
    Start-Sleep 4
    $r = Remove 'waits'; Check ($j.id -and $r.failed.Count -eq 1 -and $r.failed[0].error -match 'waits for something that Studio' -and (Whole $w)) 'it stays, and the message says what it waits for' "$($j | ConvertTo-Json -Compress) $($r | ConvertTo-Json -Compress -Depth 4)"
    $r = try { Post '/gw/code/rename' @{ from = 'waits'; to = 'waited' } } catch { "$($_.ErrorDetails.Message)" }; Check ($r -match 'waits for something that Studio' -and (Whole $w)) 'and keeps its name' "$r"
    [void](Post '/gw/agent/job/cancel' @{}); $r = Remove 'waits'; Check ($r.ok -and -not (Test-Path $w)) 'once that is stopped, it goes' ($r | ConvertTo-Json -Compress -Depth 4)

    '== something really holds it'
    [void](Scene @{ stuck = $true }); $r = Remove 'busy'; $e = $r.failed[0]
    Check ($r.failed.Count -eq 1 -and $e.error -match 'Code itself still has \.git open' -and $e.restart -eq $true -and (Whole $a)) 'Code that doesn''t let go: the message says it is Code, and offers its restart' ($r | ConvertTo-Json -Compress -Depth 4)
    [void](Scene @{ stuck = $false }); $r = Remove 'busy'; Check ($r.ok -and -not (Test-Path $a)) 'once it lets go, the project goes'
    $a = Project 'open'; $other += Start-Process powershell.exe -ArgumentList '-NoProfile', '-Command', "`$f = [IO.File]::Open('$a\src\app\page.js', 'Open', 'Read', 'Read'); Start-Sleep 120" -WindowStyle Hidden -PassThru
    Start-Sleep 3; $slow = Start-Job { param($u, $b) Invoke-RestMethod -UseBasicParsing -TimeoutSec 60 -Method Post -ContentType 'application/json' -Headers @{ Origin = $u } -Body $b "$u/gw/code/delete" } -ArgumentList $g.base, '{"names":["open"]}'
    $worst = 0; while ($slow.State -in 'NotStarted', 'Running') { $t = [Diagnostics.Stopwatch]::StartNew(); [void](Invoke-RestMethod -UseBasicParsing "$($g.base)/gw/whoami" -TimeoutSec 20); $worst = [Math]::Max($worst, $t.ElapsedMilliseconds); Start-Sleep -Milliseconds 50 }
    $r = Receive-Job $slow; $e = $r.failed[0]
    Check ($e.error -match "PowerShell.* \(process $($other[0].Id)\) has src\\app\\page\.js open" -and -not $e.restart -and (Whole $a)) 'another program: the message names it and the file' ($r | ConvertTo-Json -Compress -Depth 4)
    Check ($worst -lt 1000) "and the page stays quick while that is found out ($worst ms at most)"
    Stop-Process -Id $other[0].Id -Force; $r = Remove 'open'; Check $r.ok 'once it is closed, the project goes' ($r | ConvertTo-Json -Compress -Depth 4)
    $mine = "$($g.tmp)\Other\opencode.exe"; New-Item -ItemType Directory -Force (Split-Path $mine) | Out-Null; Copy-Item -LiteralPath $node $mine; $a = Project 'yours'
    $other += Start-Process $mine -ArgumentList '-e', "`"require('fs').openSync('$("$a\readme.md".Replace('\', '/'))','r+');setTimeout(()=>{},120000)`"" -WindowStyle Hidden -PassThru
    Start-Sleep 3; $r = Remove 'yours'; $e = $r.failed[0]
    Check ($e.error -match "\(process $($other[-1].Id)\) has readme\.md open" -and -not $e.restart -and (Whole $a)) 'an OpenCode of your own is another program, not Northstar''s Code' ($r | ConvertTo-Json -Compress -Depth 4)
    Stop-Process -Id $other[-1].Id -Force; Start-Sleep 1; $r = Remove 'yours'; Check $r.ok 'and once it is closed, the project goes' ($r | ConvertTo-Json -Compress -Depth 4)
    $a = Project 'left'; [void](Scene @{ load = $a; run = $a }); Start-Sleep 2; $r = Remove 'left'; $e = $r.failed[0]
    Check ($e.error -match '^Windows Command Processor \(process \d+\), which the agent started, still has its folder open' -and (Whole $a)) 'a program the agent left running there: the message says the agent started it' ($r | ConvertTo-Json -Compress -Depth 4)

    '== rename'
    $a = Project 'before'; [void](Post '/gw/code/chats/new' @{ project = 'before' }); $r = try { Post '/gw/code/rename' @{ from = 'before'; to = 'after' } } catch { "$_" }
    Check ($r.ok -and $r.sessions -eq 1 -and (Whole "$($g.tmp)\Code\after") -and -not (Test-Path $a)) 'a project Code has loaded can be renamed, its chat goes along' ($r | ConvertTo-Json -Compress)
    Check ((Left) -eq 'after,left') 'nothing else is left behind' (Left)
    $l = [IO.File]::ReadAllText("$($g.root)\logs\gateway.log"); Check ($l -match 'a code project was renamed' -and $l -notmatch 'renamed.*(before|after)') 'and the log says so without a name'
} finally {
    foreach ($p in $other) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    if ($oc) { cmd /c "taskkill /PID $($oc.Id) /T /F >nul 2>&1" }
    if ($g) { if ($fails) { 'gateway log:'; Get-Content "$($g.root)\logs\gateway.log" -Tail 25 -ErrorAction SilentlyContinue | ForEach-Object { "  $_" } }; Stop-ScratchGateway $g }
}
if ($fails) { "$fails failed"; exit 1 }; 'all ok'
