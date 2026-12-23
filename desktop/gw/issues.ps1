# Code picks up GitHub issues: every few minutes Northstar looks for an open issue with your label (default `local`) and
# starts the Code agent on it in the project you chose. Off until the user turns it on (Code > Settings).
# Settings and what was already taken: <config>\issues.json. Reads GitHub's public API without a token (public repos).
#   GET  /gw/code/issues            settings + what it is doing now
#   POST /gw/code/issues {on, repo, project, label, people, minutes}
#   POST /gw/code/issues/check      look now instead of at the next turn
# Anyone can write in a public repo, so an issue counts only when both its author and the person who added the label are
# in `people` (empty = the repo's owner). Comments are never sent to the agent.
# One issue at a time: the next one waits until the last one has a pull request that says "Closes #N", is closed, or
# lost its label. An issue labeled `working` is someone else's. To run one again: take off `working` and the label, then
# add the label again.
# Dot-sourced by gateway.ps1; uses its $LlmCfgDir, $Json, $Utf8, $NotifyHttp, $AgentJobs, $RecentChats, Status,
# Start-Switch, Project-Dir, AgentJob-OcPost, Notify-OcAsync, Notify-OcRead, Notify, Read-Json, Send-Json, Log.

$IssuesFile = "$LlmCfgDir\issues.json"
$IssuesApi = 'https://api.github.com'
$IssueRun = @{ stage = 'idle'; http = $null; next = (Get-Date).AddMinutes(1); at = Get-Date; note = ''; queue = @(); issue = $null; event = ''; page = 1 }

function Get-Issues {
    $c = [ordered]@{ on = $false; repo = ''; project = ''; label = 'local'; people = @(); minutes = 10; last = 0; taken = [ordered]@{} }
    if (Test-Path -LiteralPath $IssuesFile) {
        try {
            $d = $Json.DeserializeObject([IO.File]::ReadAllText($IssuesFile, $Utf8))
            foreach ($k in 'repo', 'project', 'label') { if ($d[$k]) { $c[$k] = [string]$d[$k] } }
            foreach ($k in 'minutes', 'last') { if ($d[$k] -is [int]) { $c[$k] = $d[$k] } }
            $c.on = [bool]$d['on']; $c.people = @(foreach ($p in @($d['people'])) { if ($p) { [string]$p } })
            if ($d['taken']) { foreach ($k in $d['taken'].Keys) { $c.taken[$k] = [string]$d['taken'][$k] } }
        } catch { Log "issues: unreadable $IssuesFile ($($_.Exception.Message))"; $c.on = $false }   # never start work on half-read settings
    }
    return $c
}
function Save-Issues($c) { [IO.File]::WriteAllText($IssuesFile, $Json.Serialize($c), $Utf8) }
function Issues-People($c) { if (@($c.people).Count) { return @($c.people) }; return @(($c.repo -split '/')[0]) }
function Issues-Out($c) {
    $r = $script:IssueRun
    return [ordered]@{ on = $c.on; repo = $c.repo; project = $c.project; label = $c.label; people = @($c.people); minutes = $c.minutes; last = $c.last; note = $r.note; stage = $r.stage }
}

function Issues-Get($path) {
    $msg = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Get, "$IssuesApi/$path")
    [void]$msg.Headers.TryAddWithoutValidation('User-Agent', 'Northstar')   # GitHub refuses requests without one
    [void]$msg.Headers.TryAddWithoutValidation('Accept', 'application/vnd.github+json')
    return $NotifyHttp.SendAsync($msg)
}
function Issues-Stage($stage, $http) { $r = $script:IssueRun; $r.stage = $stage; $r.http = $http; $r.at = Get-Date }
# Back to waiting for the next look; $note is what the Settings tab shows.
function Issues-Rest($note) { if ($script:IssueRun.note -ne $note) { Log "issues: $note" }; $script:IssueRun.note = $note; Issues-Stage 'idle' $null }
# The answer of a GitHub request, or $null after saying what went wrong.
function Issues-Read($t) {
    if ($t.Status -ne 'RanToCompletion') { Issues-Rest "Couldn't reach GitHub. Trying again later."; return $null }
    $code = [int]$t.Result.StatusCode
    if ($code -eq 404) { Issues-Rest 'GitHub does not show this repo. Check the name; private repos are not supported.'; return $null }
    if ($code -in 403, 429) { Issues-Rest "GitHub's hourly limit for requests without a sign-in is used up. Trying again later."; return $null }
    if ($code -ne 200) { Issues-Rest "GitHub answered HTTP $code. Trying again later."; return $null }
    return , @($Json.DeserializeObject($t.Result.Content.ReadAsStringAsync().Result))
}
# The next candidate's label history (who added the label), or rest when there are none left.
function Issues-Candidate($c, $note) {
    $r = $script:IssueRun
    if (-not @($r.queue).Count) { Issues-Rest $note; return }
    $r.issue = $r.queue[0]; $r.queue = @($r.queue | Select-Object -Skip 1); $r.event = ''; $r.by = ''; $r.page = 1
    Issues-Stage 'events' (Issues-Get "repos/$($c.repo)/issues/$($r.issue['number'])/events?per_page=100")
}
function Issues-Prompt($c, $i) {
    $n = $i['number']
    return "[Northstar] The user picked GitHub issue #$n of $($c.repo) for you. Do this one issue, then stop.`n`n# $($i['title'])`n`n$($i['body'])`n`n---`n" +
        "Follow this project's own rules (AGENTS.md, if there is one), also for starting the work and handing it over. If it has scripts\handoff.ps1, start with: -Issue $n. " +
        "The pull request must say: Closes #$n. Nobody is watching live, so do everything you can before you ask. If the issue is unclear, or the folder holds unfinished work, stop and ask here."
}

function Tick-Issues {
    $r = $script:IssueRun
    if ($r.http -and -not $r.http.IsCompleted) { return }
    if ($r.stage -eq 'idle' -and (Get-Date) -lt $r.next) { return }
    if ($r.stage -eq 'gpu' -and (Get-Date) -lt $r.next) { return }
    $c = Get-Issues
    if (-not $c.on) { $r.next = (Get-Date).AddMinutes(1); $r.note = ''; Issues-Stage 'idle' $null; return }
    $t = $r.http; $r.http = $null
    switch ($r.stage) {
        'idle' {
            $r.next = (Get-Date).AddMinutes($c.minutes)
            if (-not (Project-Dir $c.project)) { Issues-Rest "The project '$($c.project)' is gone. Pick another one."; return }
            Issues-Stage 'list' (Issues-Get "repos/$($c.repo)/issues?state=open&sort=created&direction=asc&per_page=100&labels=$([Uri]::EscapeDataString($c.label))")
        }
        'list' {
            $d = Issues-Read $t; if ($null -eq $d) { return }
            $people = Issues-People $c
            $all = @($d | Where-Object { $_ -and -not $_.ContainsKey('pull_request') })
            if ($c.last -and @($all | ForEach-Object { $_['number'] }) -notcontains $c.last) { $c.last = 0; Save-Issues $c }   # closed or label removed
            $r.queue = @($all | Where-Object { $people -contains [string]$_['user']['login'] -and @($_['labels'] | ForEach-Object { $_['name'] }) -notcontains 'working' })
            Issues-Candidate $c "No issue labeled '$($c.label)' is waiting."
        }
        'events' {
            $d = Issues-Read $t; if ($null -eq $d) { return }
            foreach ($e in $d) { if ($e -and $e['event'] -eq 'labeled' -and $e['label']['name'] -eq $c.label) { $r.event = [string]$e['id']; $r.by = [string]$e['actor']['login'] } }
            $n = [int]$r.issue['number']
            if (@($d).Count -ge 100) { $r.page++; Issues-Stage 'events' (Issues-Get "repos/$($c.repo)/issues/$n/events?per_page=100&page=$($r.page)"); return }
            if (-not $r.event -or (Issues-People $c) -notcontains $r.by) { Issues-Candidate $c "#$n was labeled by someone who isn't on your list, so it was left alone."; return }
            if ($c.taken["$n"] -eq $r.event) { Issues-Candidate $c "No new issue is waiting. #$n was already started."; return }
            if ($c.last -and $c.last -ne $n) { Issues-Stage 'pulls' (Issues-Get "repos/$($c.repo)/pulls?state=open&per_page=100"); return }
            Issues-Stage 'gpu' $null; $r.until = (Get-Date).AddMinutes($c.minutes); $r.next = Get-Date
        }
        'pulls' {
            $d = Issues-Read $t; if ($null -eq $d) { return }
            if (-not @($d | Where-Object { $_ -and [string]$_['body'] -match "(?i)\b(close[sd]?|fix(e[sd])?|resolve[sd]?):?\s+#$($c.last)\b" }).Count) { Issues-Rest "#$($r.issue['number']) waits: #$($c.last) has no pull request yet."; return }
            Issues-Stage 'gpu' $null; $r.until = (Get-Date).AddMinutes($c.minutes); $r.next = Get-Date
        }
        'gpu' {
            # Never interrupts anything: waits for jobs, chats and switches to end, and while the GPU was freed on purpose.
            if ((Get-Date) -gt $r.until) { Issues-Rest $r.note; return }   # look again: the label may be gone by now
            $r.next = (Get-Date).AddSeconds(2)
            $st = Status
            if ($script:Parked) { $r.note = "#$($r.issue['number']) waits: the GPU was freed on purpose. Load any model to let it start."; return }
            if (($script:Switch -and $script:Switch.stage -notin 'done', 'error') -or $AgentJobs.Count -or $st.busy -gt 0 -or $st.answering -gt 0 -or $st.clip -or $RecentChats.Count) { $r.note = "#$($r.issue['number']) waits for other work to finish."; return }
            if ($st.engine -eq 'code' -and $st.ready) { Issues-Stage 'active' (Notify-OcAsync '/session/active'); return }
            $r.note = "Loading the Code model for #$($r.issue['number'])."
            Start-Switch 'code' $null; Issues-Stage 'load' $null
        }
        'load' {
            $sw = $script:Switch
            if ($sw -and $sw.stage -eq 'error') { Issues-Rest "The Code model didn't load: $($sw.error)"; return }
            if ($sw -and $sw.stage -ne 'done') { return }
            Issues-Stage 'active' (Notify-OcAsync '/session/active')
        }
        'active' {
            $d = Notify-OcRead $t
            if (-not $d) { Issues-Rest 'Code did not answer. Trying again later.'; return }
            if ($d['data'].Count) { Issues-Rest "#$($r.issue['number']) waits: the agent is still working in another chat."; return }
            # Our own ids (from the label event) make a retry safe: OpenCode returns the first chat and message again.
            Issues-Stage 'create' (AgentJob-OcPost '/session' ([ordered]@{ id = "ses_northstarissue$($r.event)"; title = "#$($r.issue['number']) $($r.issue['title'])"; location = @{ directory = [string](Project-Dir $c.project) } }))
        }
        'create' {
            if (-not (Notify-OcRead $t)) { Issues-Rest "Couldn't start a chat in Code. Trying again later."; return }
            Issues-Stage 'prompt' (AgentJob-OcPost "/session/ses_northstarissue$($r.event)/prompt" ([ordered]@{ id = "msg_northstarissue$($r.event)"; text = [string](Issues-Prompt $c $r.issue); delivery = 'queue' }))
        }
        'prompt' {
            if (-not (Notify-OcRead $t)) { Issues-Rest "Couldn't hand the issue to Code. Trying again later."; return }
            $n = [int]$r.issue['number']
            $c.taken["$n"] = $r.event; $c.last = $n; Save-Issues $c
            [void](Notify 'agent' "Code started on issue #$n" ([string]$r.issue['title']) 'code')
            Issues-Rest "Started #$n in $($c.project)."
        }
    }
}

function Handle-Issues($ctx, $m, $path) {
    if ($path -ne '/gw/code/issues' -and $path -ne '/gw/code/issues/check') { return $false }
    $c = Get-Issues
    if ($m -eq 'GET' -and $path -eq '/gw/code/issues') { Send-Json $ctx 200 (Issues-Out $c); return $true }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    if ($path -eq '/gw/code/issues') {
        $d = Read-Json $ctx; $old = $c.repo; $bad = ''
        if ($d.ContainsKey('repo')) { $c.repo = (([string]$d['repo']).Trim() -replace '^https?://(www\.)?github\.com/', '' -replace '(\.git)?/?$', '') }
        foreach ($k in 'project', 'label') { if ($d.ContainsKey($k)) { $c[$k] = ([string]$d[$k]).Trim() } }
        if ($d.ContainsKey('people')) { $c.people = @(foreach ($p in @($d['people'])) { $p = ([string]$p).Trim().TrimStart('@'); if ($p) { $p } }) }
        if ($d.ContainsKey('minutes')) { if ($d['minutes'] -is [int] -and $d['minutes'] -ge 5 -and $d['minutes'] -le 1440) { $c.minutes = $d['minutes'] } else { $bad = 'Minutes between looks: a whole number from 5 to 1440 (GitHub allows 60 requests an hour without a sign-in).' } }
        if ($d.ContainsKey('on')) { $c.on = [bool]$d['on'] }
        if ($c.repo -and $c.repo -notmatch '^[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9._-]+$') { $bad = 'Repo: owner/name, as in its GitHub address.' }
        elseif (-not $c.label -or $c.label.Length -gt 50 -or $c.label -match '[,\x00-\x1f]' -or $c.label -eq 'working') { $bad = "Label: one GitHub label, without commas, and not 'working'." }
        elseif (@($c.people | Where-Object { $_ -notmatch '^[A-Za-z0-9][A-Za-z0-9-]{0,38}$' }).Count) { $bad = 'People: GitHub user names, separated by commas.' }
        elseif ($c.project -and -not (Project-Dir $c.project)) { $bad = 'That project is not in Code.' }
        elseif ($c.on -and -not ($c.repo -and $c.project)) { $bad = 'Fill in the repo and the project first.' }
        if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true }
        if ($c.repo -ne $old) { $c.last = 0; $c.taken = [ordered]@{} }
        Save-Issues $c; Log "issues: on=$($c.on) repo=$($c.repo) project=$($c.project) label=$($c.label) every $($c.minutes) min"
        Issues-Stage 'idle' $null   # drop a half-done look made with the old settings
        $script:IssueRun.note = ''
    }
    if ($script:IssueRun.stage -eq 'idle') { $script:IssueRun.next = Get-Date }
    Send-Json $ctx 200 (Issues-Out $c); return $true
}
