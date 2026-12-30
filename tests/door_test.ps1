# The front door in front of the real gateway.ps1 (gw\door.ps1): a scratch copy that runs behind it, a slow device, the
# gateway or the program stopping, and the test copy beside a gateway that runs without it.
#   powershell -File tests\door_test.ps1 [northstar.exe]        safe next to a running Northstar (scratch_gateway.ps1)
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR)
$ErrorActionPreference = 'Stop'
if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) { 'skipped: no northstar.exe (GitHub builds and tests it: .github\workflows\engine-room.yml)'; exit 3 }
$env:NORTHSTAR_TEST_DOOR = (Resolve-Path -LiteralPath $Exe).Path
. (Join-Path $PSScriptRoot 'scratch_gateway.ps1')
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
# Status and text of one request, whatever the status is. 0: no answer.
function Ask($url, $method = 'GET', $headers = @{}, $body = $null, $sec = 20) {
    try { $r = Invoke-WebRequest -UseBasicParsing -Uri $url -Method $method -Headers $headers -Body $body -ContentType 'application/json' -TimeoutSec $sec; return @{ code = [int]$r.StatusCode; text = [string]$r.Content; ms = 0 } }
    catch { $x = $_.Exception.Response; if (-not $x) { return @{ code = 0; text = "$_" } }; $t = (New-Object IO.StreamReader $x.GetResponseStream()).ReadToEnd(); return @{ code = [int]$x.StatusCode; text = $t } }
}
function Wait-For([scriptblock]$ok, [int]$sec = 60) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return [Math]::Round($sw.Elapsed.TotalSeconds, 1) }; Start-Sleep -Milliseconds 300 }; return $null }
function Children($id, $name) { @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$id" | Where-Object { $_.Name -eq $name }) }
$g = $null; $h = $null; $side = $null
try {
    $g = Start-ScratchGateway 'door'
    if (-not $g.up) { $g.why; Get-Content "$($g.root)\logs\*.log" -ErrorAction SilentlyContinue; exit 1 }
    $b = $g.base; $behind = "http://127.0.0.1:$(([regex]'gateway on (\d+)').Match([IO.File]::ReadAllText("$($g.root)\logs\front-door.log")).Groups[1].Value)"; $page = @{ Origin = $b }
    $v = Ask "$b/api/v1/version"; Say ($v.code -eq 200 -and $v.text -match '"version"') 'the program answers on Northstar''s port' $v.text
    $r = Ask "$b/gw/whoami"; Say ($r.text -match '"who":"owner"') 'this account is the owner' $r.text
    $r = Ask "$b/"; Say ($r.text -match 'window\.NORTHSTAR_UI = \{' -and $r.text -match 'core\.js\?v=[0-9a-f]{12}"') 'the page has its settings inside, and its scripts carry their version'
    $r = Ask "$b/gw/uninstall"; Say ($r.text -match '"here":true') 'the gateway takes its word for who is at the computer' $r.text.Substring(0, [Math]::Min(150, $r.text.Length))
    $r = Ask $behind; Say ($r.code -eq 403) 'the gateway behind it answers nobody else' "$($r.code) $($r.text)"
    $r = Ask "$behind/gw/whoami" GET @{ 'X-Northstar-Door' = ('a' * 64); 'X-Northstar-Caller' = 'owner' }; Say ($r.code -eq 403) 'nor anyone with a made-up key' $r.code
    $r = Ask "$b/gw/chats/save" POST @{ Origin = 'http://127.0.0.1:9' } '{}'; Say ($r.code -eq 403) 'a change from another page is refused' $r.code

    # A device that asks for a long chat and then reads nothing: everyone else goes on.
    $big = '{"id":"c_door00000001","title":"Big","updated":1,"messages":[{"role":"user","text":"' + ('A' * 12000000) + '"}]}'
    $r = Ask "$b/gw/chats/save" POST $page $big 60; Say ($r.code -eq 200) 'a chat of 12 MB is saved' "$($r.code) $($r.text)"
    $slow = New-Object Net.Sockets.TcpClient; $slow.ReceiveBufferSize = 8192; $slow.Connect('127.0.0.1', $g.port)
    $q = [Text.Encoding]::ASCII.GetBytes("GET /gw/chats/c_door00000001 HTTP/1.1`r`nHost: 127.0.0.1:$($g.port)`r`n`r`n"); $slow.GetStream().Write($q, 0, $q.Length); Start-Sleep -Milliseconds 1500
    $worst = 0; foreach ($i in 1..5) { $sw = [Diagnostics.Stopwatch]::StartNew(); $r = Ask "$b/gw/status"; if ($r.code -ne 200) { $worst = 99999 }; $worst = [Math]::Max($worst, $sw.ElapsedMilliseconds) }
    $slow.Close(); Say ($worst -lt 1500) "a device that reads nothing slows nobody (others waited $worst ms at most)" $worst

    # A big file goes through whole, and the program doesn't hold it in memory.
    $door = (Children $g.proc.Id 'northstar.exe')[0]
    [void](Ask "$b/gw/code/new" POST $page '{"name":"Big files"}'); $file = "$($g.tmp)\big.bin"
    $f = [IO.File]::Create($file); $junk = New-Object byte[] 1048576; (New-Object Random 1).NextBytes($junk); foreach ($i in 1..300) { $f.Write($junk, 0, $junk.Length) }; $f.Close()
    $was = [Math]::Round((Get-Process -Id $door.ProcessId).PeakWorkingSet64 / 1MB)   # the 12 MB chat above: with the data in the store the program reads it itself
    $r = & curl.exe -s -w '|%{http_code}' -X POST -H "Origin: $b" -H 'Content-Type: application/octet-stream' -H 'Expect:' -T $file "$b/gw/code/upload?project=Big%20files&path=big.bin"
    $there = "$($g.tmp)\Code\Big files\big.bin"; Say ($r -match '\|200$' -and (Test-Path $there) -and (Get-FileHash $there).Hash -eq (Get-FileHash $file).Hash) 'an upload of 300 MB arrives as it was' $r
    $peak = [Math]::Round((Get-Process -Id $door.ProcessId).PeakWorkingSet64 / 1MB); Say ($peak -lt 90 -or ($peak - $was -lt 30 -and $peak -lt 150)) "the program needed $peak MB at most ($was before the upload)" "$peak, $was before the upload"

    # The gateway stops: the program starts it again. Until then the page still opens.
    $inner = (Children $door.ProcessId 'powershell.exe')[0]
    Stop-Process -Id $inner.ProcessId -Force
    $r = Ask "$b/"; Say ($r.code -eq 200) 'with the gateway gone the page still opens' $r.code
    $s = Wait-For { (Ask "$b/gw/status" GET @{} $null 5).code -eq 200 }; Say $s "and the gateway is started again (after $s s)"

    # The program itself stops: the gateway goes on alone, on the same port, and says so.
    Stop-Process -Id $door.ProcessId -Force
    $s = Wait-For { $r = Ask "$b/gw/whoami" GET @{} $null 5; $r.code -eq 200 -and (Ask "$b/api/v1/version" GET @{} $null 5).code -eq 404 }; Say ($s -and $s -lt 60) "with the program gone the gateway answers by itself (after $s s)"
    $r = Ask "$b/gw/health"; Say ($r.text -match 'the front door is not in use') 'and Health says so' $r.text.Substring(0, [Math]::Min(200, $r.text.Length))
    $g.proc.Refresh(); Say (-not $g.proc.HasExited) 'in the same process as before'
    Stop-ScratchGateway $g; $g = $null

    # A test copy beside a gateway that runs without it, as on the owner's computer before the switch.
    $h = Start-ScratchGateway 'beside' @{} @{ 'engine-room.json' = '{ "door": "old" }' }
    if (-not $h.up) { $h.why; exit 1 }
    Say ((Ask "$($h.base)/api/v1/version").code -eq 404) 'door: old leaves the gateway alone on its port'
    $p2 = Free-Port; $b2 = "http://127.0.0.1:$p2"
    $side = Start-Process $env:NORTHSTAR_TEST_DOOR -ArgumentList 'serve', '--root', "`"$($h.root)`"", '--port', $p2, '--beside', $h.port -PassThru -WindowStyle Hidden
    $s = Wait-For { (Ask "$b2/gw/status" GET @{} $null 5).code -eq 200 } 20; Say $s 'the test copy answers on its own port'
    $r = Ask "$b2/gw/memory/enabled" POST @{ Origin = $b2 } '{"on":true}'; Say ($r.code -eq 200) 'and changes through it count' "$($r.code) $($r.text)"
    $r = Ask "$($h.base)/gw/memory/enabled" POST @{ Origin = $b2 } '{"on":true}'; Say ($r.code -eq 403) 'while the gateway itself still refuses another port''s page' $r.code
} finally {
    if ($side -and -not $side.HasExited) { $side.Kill() }
    foreach ($x in $g, $h) { if ($x) { if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$($x.root)\logs\$l" -Tail 20 -ErrorAction SilentlyContinue } }; Stop-ScratchGateway $x } }
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
