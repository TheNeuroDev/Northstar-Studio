# Phone pings (desktop\gw\notify.ps1): settings, quiet hours, what a ping sends, the agent's one allowed request.
# No desktop, no ntfy account: pings go to a tiny local server.   powershell -File tests\notify_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions, System.Net.Http
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-notify-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory $tmp | Out-Null
# What gateway.ps1 gives the module.
$LlmCfgDir = $tmp; $Root = $tmp; $Code = 'http://127.0.0.1:9'; $PublicHost = 'desk.example.ts.net'
$Json = New-Object Web.Script.Serialization.JavaScriptSerializer; $Utf8 = New-Object Text.UTF8Encoding($false)
$Pending = @{}; $Tasks = @{}; $AgentJobs = New-Object System.Collections.ArrayList   # as gw\agentjob.ps1 sets it
function Log($m) {}
function Port-Listening($url) { $true }   # gw\engines.ps1; here Code always counts as running
function NowMs { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
. (Join-Path $PSScriptRoot '..\desktop\gw\notify.ps1')
try {
    $n = Get-Notify
    Check 'off by default, every ping type on, details off' (-not $n.on -and -not $n.details -and @($n.types.Values | Where-Object { -not $_ }).Count -eq 0)
    Check 'a long random topic is made and kept' ($n.topic -match '^northstar-[0-9a-f]{20}$' -and (Get-Notify).topic -eq $n.topic)
    Check 'off: no ping is sent' ($null -eq (Notify 'studio' 'Image finished' 'a cat' 'archive'))
    $q = @{ on = $true; from = '22:00'; to = '07:00' }
    Check 'quiet hours across midnight' ((Test-QuietNow $q ([datetime]'2026-01-01 23:30')) -and (Test-QuietNow $q ([datetime]'2026-01-01 06:59')) -and -not (Test-QuietNow $q ([datetime]'2026-01-01 12:00')))
    Check 'quiet hours in one day' ((Test-QuietNow @{ on = $true; from = '13:00'; to = '14:00' } ([datetime]'2026-01-01 13:30')) -and -not (Test-QuietNow @{ on = $false; from = '13:00'; to = '14:00' } ([datetime]'2026-01-01 13:30')))
    # A local stand-in for ntfy that records what arrives.
    $port = $(. (Join-Path $PSScriptRoot 'scratch_gateway.ps1'); Free-Port)
    $l = New-Object Net.HttpListener; $l.Prefixes.Add("http://127.0.0.1:$port/"); $l.Start()
    $n.on = $true; $n.server = "http://127.0.0.1:$port"; Save-Notify $n
    $recv = { $c = $l.GetContextAsync(); if (-not $c.Wait(5000)) { return $null }; $x = $c.Result
        $body = (New-Object IO.StreamReader($x.Request.InputStream, $Utf8)).ReadToEnd()
        $r = @{ path = $x.Request.Url.AbsolutePath; body = $body; title = $x.Request.Headers['Title']; click = $x.Request.Headers['Click']; prio = $x.Request.Headers['Priority'] }
        $x.Response.StatusCode = 200; $x.Response.Close(); return $r }
    $t = Notify 'studio' 'Image finished' 'a secret prompt' 'archive'; $r = & $recv; [void]$t.Wait(5000)
    Check 'details off by default: only what happened is sent' ($r.body -eq 'Image finished')
    $n.details = $true; Save-Notify $n
    Check 'details on in a file without detailsSet (the old default) reads as off' (-not (Get-Notify).details)
    # The page's switch (POST /gw/notify {details}) is the user's choice, so it is kept.
    $script:Body = $null; $script:Sent = $null
    function Read-Json($ctx) { $script:Body }
    function Send-Json($ctx, $code, $obj) { $script:Sent = @{ code = $code; obj = $obj } }
    $n.detailsSet = $false; Save-Notify $n
    $script:Body = @{ details = $true }; [void](Handle-Notify $null 'POST' '/gw/notify')
    Check 'details the user turned on in the page stay on' ((Get-Notify).details -and (Get-Notify).detailsSet)
    $n = Get-Notify
    $t = Notify 'studio' 'Image finished' 'a cat   on a hat' 'archive'; $r = & $recv; [void]$t.Wait(5000)
    Check 'a ping goes to the topic, titled Northstar, with details' ($r.path -eq "/$($n.topic)" -and $r.title -eq 'Northstar' -and $r.body -eq 'Image finished: a cat on a hat' -and -not $r.prio)
    Check 'tapping it opens the page' ($r.click -eq 'https://desk.example.ts.net/#archive')
    # Devices that signed up with the front door (engine-room\src\manage\push.rs) hear of it too, whether ntfy is on or not.
    $EngineRoom = "http://127.0.0.1:$port/word"; Check 'nobody signed up with the front door: it isn''t told' (-not (Push-On))
    New-Item -ItemType Directory "$tmp\manage" | Out-Null; [IO.File]::WriteAllText("$tmp\manage\push.json", '{"devices":[{"id":"a","endpoint":"https://web.push.apple.com/x"}],"trial":null}', $Utf8)
    $n.on = $false; Save-Notify $n; $t = Notify 'codeAsk' 'Code needs your OK' 'demo, edit' 'code'; $r = & $recv; $d = $Json.DeserializeObject([string]$r.body)
    Check 'a device that signed up with the front door: it is told, with ntfy off' ($null -eq $t -and $r.path -eq '/word/ping' -and $d['type'] -eq 'codeAsk' -and $d['text'] -eq 'Code needs your OK' -and $d['detail'] -eq 'demo, edit' -and $d['view'] -eq 'code')
    $n.on = $true; Save-Notify $n; $t = Notify 'studio' 'Image finished' 'a cat' 'archive' -Told; $r = & $recv; [void]$t.Wait(5000)
    Check 'what the front door said itself goes to ntfy alone' ($r.path -eq "/$($n.topic)")
    # The network mode: in Offline first nothing leaves for ntfy, and the setting stays.
    [IO.File]::WriteAllText("$tmp\network.json", '{"mode":"offline","was":{}}', $Utf8)
    Check 'Offline first: no ping, not even a test' ($null -eq (Notify 'studio' 'Image finished' 'a cat' 'archive') -and $null -eq (Notify 'test' 'Test' $null $null -Force) -and (Get-Notify).on)
    $script:Body = @{}; [void](Handle-Notify $null 'POST' '/gw/notify/test'); Check 'and the page is told why' ($script:Sent.code -eq 409)
    [IO.File]::WriteAllText("$tmp\network.json", '{"mode":"connected"}', $Utf8); $t = Notify 'studio' 'Image finished' 'a cat' 'archive' -Told; $r = & $recv; [void]$t.Wait(5000)
    Check 'Connected again: it is sent' ($r.path -eq "/$($n.topic)")
    $EngineRoom = ''
    $n.on = $false; Save-Notify $n; $NotifyOc.since = 0; $NotifyOc.next = [datetime]::MinValue; Tick-Notify; Check 'what ended while nobody wanted to know is no news later' ((NowMs) - $NotifyOc.since -lt 5000)
    $n.on = $true
    $n.details = $false; $n.quiet = [ordered]@{ on = $true; from = '00:00'; to = '23:59' }; Save-Notify $n
    $t = Notify 'studio' 'Image finished' 'a secret prompt' 'archive'; $r = & $recv; [void]$t.Wait(5000)
    Check 'details off: only what happened is sent' ($r.body -eq 'Image finished')
    Check 'quiet hours: sent silently' ($r.prio -eq '1')
    $n.types.studio = $false; Save-Notify $n
    Check 'a ping type switched off sends nothing' ($null -eq (Notify 'studio' 'Image finished' 'x' 'archive'))
    Check 'the agent may ping only while its switch is on' ((Test-AgentNotify 'POST' '/gw/notify/send') -and -not (Test-AgentNotify 'POST' '/gw/notify') -and -not (Test-AgentNotify 'POST' '/gw/notify/newtopic'))
    $n.types.agent = $false; Save-Notify $n
    Check 'agent switch off: refused' (-not (Test-AgentNotify 'POST' '/gw/notify/send'))
    $Tasks['t1'] = @{ status = 'running'; kind = 'music' }; $Pending['job_1'] = @{ meta = @{ mode = 'video' } }
    $n.types.studio = $true; $c = Notify-ComingUp $n   # returns its array whole (no @(): that would wrap it twice)
    Check 'Coming up lists running jobs and whether they ping' ($c.Count -eq 2 -and ($c | Where-Object { $_.what -eq 'Studio: music' -and $_.ping }) -and ($c | Where-Object { $_.what -eq 'Studio: video' }))
    # Code chats: a chat waiting for its subagent is not finished, and the subagent's own end is not news.
    function Notify-OcRead($t) { return $Json.DeserializeObject($t.json) }
    function Notify-OcAsync($p) { return $null }
    $sent = New-Object System.Collections.ArrayList
    $details = New-Object System.Collections.ArrayList
    function Notify($type, $short, $detail) { [void]$sent.Add("$type $short"); [void]$details.Add([string]$detail) }
    $tick = { param($rows) $NotifyOc.since = 0; $NotifyOc.list = @{ IsCompleted = $true; json = '{"data":[' + ($rows -join ',') + ']}' }; Tick-Notify }
    $main = { param($busy, $idle) '{"id":"ses_main","outcome":"succeeded","time":{"busy":' + $busy + ',"idle":' + $idle + '},"location":{"directory":"C:\\\\Code\\\\demo"}}' }
    $sub = { param($busy, $idle) '{"id":"ses_sub","parentID":"ses_main","outcome":"succeeded","time":{"busy":' + $busy + ',"idle":' + $idle + '},"location":{"directory":"C:\\\\Code\\\\demo"}}' }
    & $tick @((& $main 10 20), (& $sub 19 0)); & $tick @((& $main 10 20), (& $sub 19 30))
    Check 'no "finished" ping while a subagent works, nor when it ends' ($sent.Count -eq 0)
    & $tick @((& $main 31 40), (& $sub 19 30))
    Check 'one ping when the main chat really finishes' ($sent.Count -eq 1 -and $sent[0] -eq 'codeDone Code finished')
    & $tick @('{"id":"ses_main","outcome":"failed","title":"a chat","time":{"busy":50,"idle":60},"location":{"directory":"C:\\Code\\demo"}}')
    $NotifyOc.busy = @{ ses_main = 'demo' }; $NotifyOc.perms['ses_main'] = @{ IsCompleted = $true; json = '{"data":[{"id":"per_1","action":"edit"}]}' }; $NotifyOc.list = @{ IsCompleted = $false }; Tick-Notify
    Check 'the project is named only in the details, for every ping of Code' ($sent.Count -eq 3 -and -not ($sent -match 'demo') -and $sent[2] -eq 'codeAsk Code needs your OK' -and ($details -join '|') -eq 'demo|demo, a chat|demo, edit')
    $l.Stop()
} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { "notify_test: $fails FAILED"; exit 1 } else { 'notify_test: all passed' }
