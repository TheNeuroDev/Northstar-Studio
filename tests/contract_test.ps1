# Runs tests\contract.js (what the page may count on from any gateway) against the real gateway.ps1: a scratch copy on a
# spare port, with empty folders of its own.   powershell -File tests\contract_test.ps1 [node.exe or bun.exe]
# Safe next to a running Northstar (scratch_gateway.ps1). Then the measuring kit measures that same copy: every row it can
# fill there has to have a number, so it works before anyone runs it on a real computer.
param([string]$Node = '')
$ErrorActionPreference = 'Stop'
if (-not $Node) { $Node = & (Join-Path $PSScriptRoot 'find_node.ps1') }
if (-not $Node) { 'skipped: no Node, Bun or OpenCode program found'; exit 3 }
. (Join-Path $PSScriptRoot 'scratch_gateway.ps1')
$g = $null; $code = 1
try {
    $g = Start-ScratchGateway 'contract' @{ "'http://127.0.0.1:8099'" = "'http://127.0.0.1:1'" }   # nobody listens there: something else on this computer can have Chat's own port
    if (-not $g.up) { $g.why } else { & $Node (Join-Path $PSScriptRoot 'contract.js') $g.base; $code = $LASTEXITCODE }
    if (-not $code -and $env:NODE_PATH -and (Test-Path (Join-Path $env:NODE_PATH 'playwright-core'))) {
        $page = @{ Origin = $g.base }; $say = { param($p, $b) [void](Invoke-RestMethod -UseBasicParsing -Method Post -ContentType 'application/json' -Headers $page -Body $b "$($g.base)$p") }
        & $say '/gw/setup' '{"done":true}'   # the welcome screen lies over everything there is to press
        & $say '/gw/chats/save' ('{"id":"c_measure0001","title":"Big","updated":1,"messages":[{"role":"user","text":"' + ('A' * 12000000) + '"}]}')
        & $say '/gw/debug' (@{ lines = @(1..10 | ForEach-Object { "10:00:00.000 test opened $(1000 + $_) ms view=chat touch=true 393x852" }) + 'opened 9 ms view=chat touch=false 1366x860' } | ConvertTo-Json -Compress)
        $kit = { param($more) $o = @(& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'measure.ps1') -Name test -Base $g.base -Root $g.root -Out "$($g.tmp)\measured" @more); $o | ForEach-Object { Write-Host "       $_" }; try { [IO.File]::ReadAllText($o[-1]) | ConvertFrom-Json } catch {} }
        $m = & $kit @('-RestMinutes', '0.2', '-Quick'); $p = & $kit @('-Phone')
        $want = 'open', 'open-first', 'open-chat', 'press', 'chat-open', 'scroll', 'crawl', 'rest-memory', 'rest-processor'; $none = @($want | Where-Object { $id = $_; -not @($m.rows | Where-Object { $_.id -eq $id -and $_.n -gt 0 }).Count })
        if ($none) { "  FAIL the measuring kit gave no number for: $($none -join ', ')"; $code = 1 } else { '  ok   the measuring kit fills every row' }
        $crawl = @($m.rows | Where-Object { $_.id -eq 'crawl' })[0]; if ($env:NORTHSTAR_TEST_DOOR) { if ($crawl.ok) { "  ok   behind the front door a device held at a crawl slows nobody (others waited $($crawl.worst) ms at most)" } else { "  FAIL behind the front door a device held at a crawl slows nobody: $($crawl | ConvertTo-Json -Compress)"; $code = 1 } }
        $mem = @($m.rows | Where-Object { $_.id -eq 'rest-memory' })[0]; if ($mem.middle -gt 20 -and $mem.note -match 'powershell \d+') { '  ok   it counts the gateway''s own memory' } else { "  FAIL it counts the gateway's own memory: $($mem.middle) MB, $($mem.note)"; $code = 1 }
        if ($p.rows[0].worst -eq 1010 -and $p.rows[0].n -eq 10) { '  ok   and reads the times a phone wrote down' } else { "  FAIL it reads the times a phone wrote down: $($p.rows[0] | ConvertTo-Json -Compress)"; $code = 1 }
    }
    if ($code) { "chat engines that run: $((Get-Process llama-server -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Id) $($_.Path)" }) -join ', ')"; 'gateway log:'; Get-Content "$($g.root)\logs\gateway.log" -Tail 15 -ErrorAction SilentlyContinue | ForEach-Object { "  $_" } }
} finally { Stop-ScratchGateway $g }
exit $code
