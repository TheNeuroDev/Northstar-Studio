# Phone pings through ntfy (https://ntfy.sh, or the user's own ntfy server). Off until the user turns it on.
# Details (prompts, project names, the agent's words) are left out until the user turns them on: ntfy's server, and
# anyone who learns the topic, sees what is sent. detailsSet marks a choice the user made: files from before it (which
# saved the old default, details on, the first time they were read) start with details off again.
# Settings in <config>\notify.json; every ping type is a switch, quiet hours make pings silent (they still arrive).
#   GET  /gw/notify                 settings + what's running that will ping ("Coming up") + the last send error
#   POST /gw/notify {on, server, topic, details, quiet: {on, from, to}, types: {studio, codeDone, codeAsk, agent}}
#   POST /gw/notify/newtopic        a new random topic (the old one stops getting pings)
#   POST /gw/notify/test            sends a test ping now; the answer (sent when the ping ends) says whether ntfy took it
#   POST /gw/notify/send {text}     a ping from the Code agent's `notify` tool (type 'agent'); the agent's Windows user
#                                   may make this one request while pings and 'agent' are on (gateway.ps1)
# Beside it, and by the same settings (kinds, quiet hours, details): the front door sends to devices that signed up with it (new Manage >
# Notifications on your phone, engine-room\src\manage\push.rs). It hears here of what only this gateway sees end (Push-On, Notify).
# Dot-sourced by gateway.ps1; uses its $LlmCfgDir, $Json, $Utf8, $PublicHost, $Code, $Root, $Pending, $Tasks, Send-Json,
# Read-Json, Log, NowMs.

$NotifyFile = "$LlmCfgDir\notify.json"
$NotifyTypes = [ordered]@{ studio = 'Studio jobs finish or fail'; codeDone = 'Code finishes a reply'; codeAsk = 'Code needs your OK'; agent = 'The Code agent sends you a ping' }
$NotifyHttp = New-Object System.Net.Http.HttpClient; $NotifyHttp.Timeout = [TimeSpan]::FromSeconds(10)
$NotifyLast = @{ task = $null; error = '' }

function New-NotifyTopic { 'northstar-' + [Guid]::NewGuid().ToString('N').Substring(0, 20) }   # the topic is the only key: keep it long and random
function Get-Notify {
    $n = [ordered]@{ on = $false; server = 'https://ntfy.sh'; topic = ''; details = $false; detailsSet = $false; quiet = [ordered]@{ on = $false; from = '22:00'; to = '07:00' }; types = [ordered]@{} }
    foreach ($k in $NotifyTypes.Keys) { $n.types[$k] = $true }
    if (Test-Path -LiteralPath $NotifyFile) {
        try {
            $d = $Json.DeserializeObject([IO.File]::ReadAllText($NotifyFile, $Utf8))
            if ($d.ContainsKey('on')) { $n.on = [bool]$d['on'] }
            if ($d['detailsSet'] -eq $true -and $d.ContainsKey('details')) { $n.details = [bool]$d['details']; $n.detailsSet = $true }
            foreach ($k in 'server', 'topic') { if ($d[$k]) { $n[$k] = [string]$d[$k] } }
            if ($d['quiet']) { foreach ($k in 'on', 'from', 'to') { if ($d['quiet'].ContainsKey($k)) { $n.quiet[$k] = $d['quiet'][$k] } }; $n.quiet.on = [bool]$n.quiet.on }
            if ($d['types']) { foreach ($k in @($NotifyTypes.Keys)) { if ($d['types'].ContainsKey($k)) { $n.types[$k] = [bool]$d['types'][$k] } } }
        } catch { Log "notify: unreadable $NotifyFile ($($_.Exception.Message))" }
    }
    if (-not $n.topic) { $n.topic = New-NotifyTopic; Save-Notify $n }
    return $n
}
function Save-Notify($n) { [IO.File]::WriteAllText($NotifyFile, $Json.Serialize($n), $Utf8) }

# Quiet hours: 'HH:mm' to 'HH:mm', across midnight when from > to.
function Test-QuietNow($q, [datetime]$now = (Get-Date)) {
    if (-not $q.on) { return $false }
    try { $f = [TimeSpan]::Parse([string]$q.from); $t = [TimeSpan]::Parse([string]$q.to) } catch { return $false }
    $c = $now.TimeOfDay
    if ($f -le $t) { return ($c -ge $f -and $c -lt $t) }
    return ($c -ge $f -or $c -lt $t)
}

# Has a device signed up with the front door?
function Push-On {
    if (-not $EngineRoom) { return $false }
    try { return [IO.File]::ReadAllText("$Root\manage\push.json", $Utf8).Contains('"endpoint"') } catch { return $false }
}

# The network mode Offline first (engine-room\src\network.rs): nothing goes to ntfy then, and the setting itself stays as it is.
function Test-OfflineFirst {
    try { return ([string]($Json.DeserializeObject([IO.File]::ReadAllText("$LlmCfgDir\network.json", $Utf8)))['mode'] -eq 'offline') } catch { return $false }
}

# One ping. $short = what happened, always sent; $detail = prompt, project or title, left out when 'details' is off
# (ntfy's server sees what is sent). Returns the send task, or $null when this ping type is off. -Told: the front door knows it already.
function Notify($type, $short, $detail, $view, [switch]$Force, [switch]$Told) {
    if (Test-OfflineFirst) { return $null }
    $n = Get-Notify
    if (-not $Force -and -not $Told -and (Push-On)) {
        try { [void]$NotifyHttp.PostAsync("$EngineRoom/ping", (New-Object System.Net.Http.StringContent($Json.Serialize(@{ type = [string]$type; text = [string]$short; detail = [string]$detail; view = [string]$view }), $Utf8, 'application/json'))) } catch {}
    }
    if (-not $Force -and (-not $n.on -or -not $n.types[$type])) { return $null }
    $text = [string]$short
    if ($n.details -and $detail) { $d = ([string]$detail -replace '\s+', ' ').Trim(); if ($d.Length -gt 300) { $d = $d.Substring(0, 300) + [char]0x2026 }; $text += ": $d" }
    $msg = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Post, ($n.server.TrimEnd('/') + '/' + $n.topic))
    $msg.Content = New-Object System.Net.Http.StringContent($text, $Utf8, 'text/plain')
    [void]$msg.Headers.TryAddWithoutValidation('Title', 'Northstar')
    [void]$msg.Headers.TryAddWithoutValidation('Tags', $(switch ($type) { 'codeAsk' { 'raising_hand' } 'agent' { 'speech_balloon' } default { 'sparkles' } }))
    if (Test-QuietNow $n.quiet) { [void]$msg.Headers.TryAddWithoutValidation('Priority', '1') }   # quiet hours: no sound, still listed
    if ($PublicHost) { [void]$msg.Headers.TryAddWithoutValidation('Click', "https://$PublicHost/" + $(if ($view) { "#$view" } else { '' })) }
    try { $t = $NotifyHttp.SendAsync($msg); $script:NotifyLast.task = $t; return $t } catch { $script:NotifyLast.error = $_.Exception.Message; return $null }
}
function Notify-LastError {
    $t = $NotifyLast.task
    if ($t -and $t.IsCompleted) {
        $NotifyLast.task = $null
        if ($t.Status -ne 'RanToCompletion') { $NotifyLast.error = "couldn't reach the ntfy server" }
        elseif (-not $t.Result.IsSuccessStatusCode) { $NotifyLast.error = "the ntfy server answered HTTP $([int]$t.Result.StatusCode)" }
        else { $NotifyLast.error = '' }
    }
    return $NotifyLast.error
}

# ---- Code: pings when a reply ends or the agent waits for an OK. Polls OpenCode's chat list every 5 s without
# waiting on it (a slow answer is picked up on a later pass, so the gateway's loop never stalls).
$NotifyOc = @{ since = (NowMs); next = [datetime]::MinValue; list = $null; perms = @{}; idle = @{}; asked = @{}; busy = @{} }
function Notify-OcAsync($pathAndQuery) {
    $pw = ''; $pf = "$Root\secrets\opencode-server-key.txt"; if (Test-Path -LiteralPath $pf) { $pw = ([IO.File]::ReadAllText($pf)).Trim() }
    $msg = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Get, "$Code/api$pathAndQuery")
    if ($pw) { $msg.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue('Basic', [Convert]::ToBase64String($Utf8.GetBytes("opencode:$pw"))) }
    return $NotifyHttp.SendAsync($msg)
}
function Notify-OcRead($t) {
    if ($t.Status -ne 'RanToCompletion' -or -not $t.Result.IsSuccessStatusCode) { return $null }
    try { return $Json.DeserializeObject($t.Result.Content.ReadAsStringAsync().Result) } catch { return $null }
}
function Tick-Notify {
    $s = $NotifyOc
    if ($s.list -and $s.list.IsCompleted) {
        $d = Notify-OcRead $s.list; $s.list = $null
        if ($d) {
            $busy = @{}
            # A chat that waits for its subagent is not finished, and a subagent's end is not news: the main chat goes on.
            $waits = @{}
            foreach ($x in @($d['data'])) { if ($x -and $x['parentID'] -and $x['time'] -and [long]$x['time']['busy'] -gt [long]$x['time']['idle']) { $waits[[string]$x['parentID']] = 1 } }
            foreach ($x in @($d['data'])) {
                if (-not $x) { continue }
                $id = [string]$x['id']; $tm = $x['time']; if (-not $tm) { continue }
                $loc = $x['location']; $name = if ($loc -and $loc['directory']) { Split-Path -Leaf ([string]$loc['directory']) } else { 'a project' }
                $idle = [long]$tm['idle']; $b = [long]$tm['busy']
                if ($b -gt $idle) { $busy[$id] = $name; continue }
                if ($idle -gt $s.since -and $s.idle[$id] -ne $idle) {
                    $s.idle[$id] = $idle
                    if ($x['parentID'] -or $waits.ContainsKey($id)) { continue }
                    $what = if ([string]$x['outcome'] -in '', 'succeeded') { 'Code finished' } else { "Code stopped ($($x['outcome']))" }
                    [void](Notify 'codeDone' $what ((@($name, [string]$x['title']) | Where-Object { $_ }) -join ', ') 'code')   # the project's name is a detail: sent only with those
                }
            }
            $s.busy = $busy
        }
    }
    foreach ($id in @($s.perms.Keys)) {
        $t = $s.perms[$id]; if (-not $t.IsCompleted) { continue }
        $s.perms.Remove($id)
        $d = Notify-OcRead $t
        if (-not $d) { continue }   # OpenCode didn't answer (restarting, or the model is switching): ask again next pass
        foreach ($r in @($d['data'])) {
            if (-not $r -or $s.asked.ContainsKey([string]$r['id'])) { continue }
            $s.asked[[string]$r['id']] = 1
            [void](Notify 'codeAsk' 'Code needs your OK' ((@([string]$s.busy[$id], [string]$r['action']) | Where-Object { $_ }) -join ', ') 'code')
        }
    }
    if ((Get-Date) -lt $s.next -or $s.list) { return }
    $s.next = (Get-Date).AddSeconds(5)
    $n = Get-Notify
    if (-not ($n.on -or (Push-On)) -or -not ($n.types.codeDone -or $n.types.codeAsk)) { $s.since = NowMs; return }   # what ended before somebody wanted to know is no news
    if (-not (Port-Listening $Code)) { return }   # Code is off: nothing to ask
    try { $s.list = Notify-OcAsync '/session?limit=30' } catch {}
    if ($n.types.codeAsk) { foreach ($id in @($s.busy.Keys)) { if (-not $s.perms.ContainsKey($id)) { try { $s.perms[$id] = Notify-OcAsync "/session/$id/permission" } catch {} } } }
    if ($s.asked.Count -gt 500) { $s.asked.Clear() }
}

# What's running now that will ping when it ends (built from the real job lists, nothing guessed).
function Notify-ComingUp($n) {
    $out = New-Object System.Collections.ArrayList
    foreach ($id in @($Pending.Keys)) {
        $m = $Pending[$id]['meta']; $mode = if ($m -and $m['mode']) { [string]$m['mode'] } else { 'image' }
        [void]$out.Add([ordered]@{ what = "Studio: $mode"; ping = [bool]($n.on -and $n.types.studio) })
    }
    foreach ($t in @($Tasks.Values)) { if ($t.status -eq 'running' -and $t.kind -ne 'import') { [void]$out.Add([ordered]@{ what = "Studio: $($t.kind)"; ping = [bool]($n.on -and $n.types.studio) }) } }
    if ($EngineRoom) { foreach ($j in @((Inside-State)['line'])) { if ($j -and -not $j['agent']) { [void]$out.Add([ordered]@{ what = "Studio: $(if ($j['mode']) { $j['mode'] } else { $InsideWord[[string]$j['kind']] })"; ping = [bool]($n.on -and $n.types.studio) }) } } }   # the front door's own list
    foreach ($j in @($AgentJobs)) { [void]$out.Add([ordered]@{ what = "Code agent's Studio job: $($j.mode)"; ping = [bool]($n.on -and $n.types.studio) }) }
    foreach ($name in @($NotifyOc.busy.Values)) { [void]$out.Add([ordered]@{ what = "Code: working in $name"; ping = [bool]($n.on -and $n.types.codeDone) }) }
    return , $out.ToArray()
}
function Notify-Out($n) {
    $o = [ordered]@{}; foreach ($k in $n.Keys) { $o[$k] = $n[$k] }
    $o.labels = $NotifyTypes; $o.coming = (Notify-ComingUp $n); $o.error = (Notify-LastError); $o.click = [bool]$PublicHost
    return $o
}
# The one request the Code agent's Windows user may make here (see gateway.ps1): its notify tool, while allowed.
function Test-AgentNotify($m, $path) {
    if ($m -ne 'POST' -or $path -ne '/gw/notify/send') { return $false }
    $n = Get-Notify; return ($n.on -and $n.types.agent)
}

# The test ping's answer, sent when its task ends (or 30 s in, whichever first): the route itself never waits.
function Notify-Test-Done($ctx, $task, $st, $late) {
    $err = "couldn't reach the ntfy server"
    if (-not $late -and $task.Status -eq 'RanToCompletion') {
        $r = $task.Result
        $err = if ($r.IsSuccessStatusCode) { '' } else { "the ntfy server answered HTTP $([int]$r.StatusCode)" }
    }
    $NotifyLast.task = $null; $NotifyLast.error = $err
    if ($err) { Send-Json $ctx 502 @{ error = "Not sent: $err." }; return }
    Send-Json $ctx 200 (Notify-Out (Get-Notify))
}

function Handle-Notify($ctx, $m, $path) {
    if ($path -ne '/gw/notify' -and $path -notlike '/gw/notify/*') { return $false }
    if ($m -eq 'GET' -and $path -eq '/gw/notify') { Send-Json $ctx 200 (Notify-Out (Get-Notify)); return $true }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx
    $n = Get-Notify
    switch ($path) {
        '/gw/notify' {
            if ($data.ContainsKey('on')) { $n.on = [bool]$data['on'] }
            if ($data.ContainsKey('details')) { $n.details = [bool]$data['details']; $n.detailsSet = $true }
            if ($data.ContainsKey('server')) {
                $sv = ([string]$data['server']).Trim().TrimEnd('/')
                if ($sv -notmatch '^https://[^\s/]+(/[^\s]*)?$' -and $sv -notmatch '^http://(127\.0\.0\.1|localhost)(:\d+)?$') { Send-Json $ctx 400 @{ error = 'The ntfy server must be an https:// address (plain http only on this computer).' }; return $true }
                $n.server = $sv
            }
            if ($data.ContainsKey('topic')) {
                $tp = ([string]$data['topic']).Trim()
                if ($tp -notmatch '^[A-Za-z0-9_-]{1,64}$') { Send-Json $ctx 400 @{ error = 'A topic is letters, numbers, - and _ only (64 at most). Anyone who knows it can read your pings: keep it long.' }; return $true }
                $n.topic = $tp
            }
            if ($data['quiet']) {
                foreach ($k in 'from', 'to') { if ($data['quiet'].ContainsKey($k)) { $v = [string]$data['quiet'][$k]; if ($v -notmatch '^([01]\d|2[0-3]):[0-5]\d$') { Send-Json $ctx 400 @{ error = 'Quiet hours are times like 22:00.' }; return $true }; $n.quiet[$k] = $v } }
                if ($data['quiet'].ContainsKey('on')) { $n.quiet.on = [bool]$data['quiet']['on'] }
            }
            if ($data['types']) { foreach ($k in @($NotifyTypes.Keys)) { if ($data['types'].ContainsKey($k)) { $n.types[$k] = [bool]$data['types'][$k] } } }
            Save-Notify $n; Log "notify: on=$($n.on) details=$($n.details) quiet=$($n.quiet.on)"
        }
        '/gw/notify/newtopic' { $n.topic = New-NotifyTopic; Save-Notify $n; Log 'notify: new topic' }
        '/gw/notify/test' {
            if (Test-OfflineFirst) { Send-Json $ctx 409 @{ error = 'Notifications are unavailable in Offline first.' }; return $true }
            $t = Notify 'test' 'Test ping. Pings from Northstar will look like this.' $null $null -Force
            if (-not $t) { Send-Json $ctx 502 @{ error = 'Not sent: the ping could not be started.' }; return $true }
            # The answer comes when the ping task ends (Park): the main loop never waits on ntfy.
            Park $ctx $t ${function:Notify-Test-Done} $null 30
            return $true
        }
        '/gw/notify/send' {
            $text = ([string]$data['text']).Trim()
            if (-not $text) { Send-Json $ctx 400 @{ error = 'Nothing to send.' }; return $true }
            if (-not ($n.on -and $n.types.agent)) { Send-Json $ctx 403 @{ error = 'Pings from the agent are off.' }; return $true }
            [void](Notify 'agent' 'Message from the Code agent' $text 'code')
        }
        default { Send-Json $ctx 404 @{ error = 'not found' }; return $true }
    }
    Send-Json $ctx 200 (Notify-Out $n); return $true
}
