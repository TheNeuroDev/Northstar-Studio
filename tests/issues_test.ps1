# Issues from GitHub (desktop\gw\issues.ps1): whose issues count, one at a time, waits for the GPU, what the agent gets.
# No desktop, no GitHub, no OpenCode: their answers are made up here.   powershell -File tests\issues_test.ps1
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion.Major -le 5) { Add-Type -AssemblyName System.Web.Extensions, System.Net.Http }
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name (stage $($IssueRun.stage), note: $($IssueRun.note))"; $script:fails++ } }
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-issues-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory "$tmp\Code\app" -Force | Out-Null
# What gateway.ps1 gives the module.
$LlmCfgDir = $tmp; $CodeRoot = "$tmp\Code"; $NotifyHttp = $null; $Parked = $false; $Switch = $null; $AgentJobs = New-Object System.Collections.ArrayList; $RecentChats = @{}
$Json = New-Object Web.Script.Serialization.JavaScriptSerializer; $Utf8 = New-Object Text.UTF8Encoding($false)
$St = @{ engine = 'off'; ready = $false; busy = 0; answering = 0; clip = $null }; $Pings = @(); $Posts = @(); $Asked = @(); $Switched = @(); $Active = @{}
function Log($m) {}
function Status { return $St }
function Project-Dir($n) { if ($n -and (Test-Path -LiteralPath "$CodeRoot\$n")) { return "$CodeRoot\$n" } }
function Start-Switch($e, $p) { $script:Switched += $e; $script:Switch = @{ engine = $e; stage = 'engine' } }
function Notify($type, $short, $detail, $view) { $script:Pings += $short }
function Reply($obj, $code = 200) {
    $r = New-Object System.Net.Http.HttpResponseMessage ([System.Net.HttpStatusCode]$code); $r.Content = New-Object System.Net.Http.StringContent($Json.Serialize($obj), $Utf8, 'application/json')
    $s = New-Object 'System.Threading.Tasks.TaskCompletionSource[System.Net.Http.HttpResponseMessage]'; $s.SetResult($r); return $s.Task
}
function Notify-OcAsync($p) { return Reply @{ data = $Active } }
function Notify-OcRead($t) { if (-not $t.Result.IsSuccessStatusCode) { return $null }; return $Json.DeserializeObject($t.Result.Content.ReadAsStringAsync().Result) }
function AgentJob-OcPost($p, $o) { [void]$Json.Serialize($o); $script:Posts += , @($p, $o); return Reply @{ data = @{ id = 'x' } } $OcCode }
. (Join-Path $PSScriptRoot '..\desktop\gw\issues.ps1')
$IssuesFile = Join-Path $tmp 'issues.json'
$GhCode = 200; $OcCode = 200
function Issues-Get($p) {
    $script:Asked += $p
    if ($p -match '/issues/(\d+)/events') { return Reply $Events[$matches[1]] $GhCode }
    if ($p -match '/pulls\?') { return Reply $Pulls $GhCode }
    return Reply @($Issues.ToArray()) $GhCode
}
$Issues = New-Object System.Collections.ArrayList; $Events = @{}; $Pulls = @()
# foreach statements, not ForEach-Object: what a pipeline hands out is wrapped, and Windows PowerShell's serializer refuses it.
function Add-Issue($n, $author, $by, $ev, [string[]]$labels = @('local')) {
    [void]$Issues.Add(@{ number = $n; title = "title $n"; body = "body $n"; user = @{ login = $author }; labels = @(foreach ($l in $labels) { @{ name = $l } }) })
    $Events["$n"] = @(@{ id = 1; event = 'closed'; actor = @{ login = 'owner' } }, @{ id = $ev; event = 'labeled'; actor = @{ login = $by }; label = @{ name = 'local' } })
}
function Look($ticks = 12) { $script:Posts = @(); $script:Asked = @(); $IssueRun.stage = 'idle'; $IssueRun.next = [datetime]::MinValue; for ($i = 0; $i -lt $ticks; $i++) { Tick-Issues; if ($IssueRun.stage -eq 'gpu') { $IssueRun.next = [datetime]::MinValue } } }
try {
    Look; Check 'off by default: nothing is asked' (-not (Get-Issues).on -and -not $Asked.Count)
    $c = Get-Issues; $c.on = $true; $c.repo = 'owner/app'; $c.project = 'app'; Save-Issues $c
    $c = Get-Issues; Check 'settings are kept' ($c.on -and $c.repo -eq 'owner/app' -and $c.minutes -eq 10)
    Look; Check 'nothing labeled: says so, no model switch' ($IssueRun.note -match 'is waiting' -and -not $Switched.Count)

    Add-Issue 3 'stranger' 'owner' 11; Add-Issue 4 'owner' 'stranger' 12; Add-Issue 5 'owner' 'owner' 13 @('local', 'working')
    [void]$Issues.Add(@{ number = 6; title = 'a PR'; user = @{ login = 'owner' }; labels = @(@{ name = 'local' }); pull_request = @{} })
    Look; Check "a stranger's issue, a stranger's label, 'working' and PRs are left alone" (-not $Switched.Count -and -not $Posts.Count -and $IssueRun.note -match '#4 was labeled by someone' -and @($Asked | Where-Object { $_ -match 'issues/[356]/' }).Count -eq 0)

    Add-Issue 7 'owner' 'owner' 14; Add-Issue 8 'owner' 'owner' 15
    $Parked = $true; Look; Check 'GPU freed on purpose: waits' (-not $Switched.Count -and $IssueRun.note -match 'freed on purpose')
    $Parked = $false; $St.busy = 1; Look; Check 'a running job: waits' (-not $Switched.Count -and $IssueRun.note -match 'other work')
    $St.busy = 0; $RecentChats['a'] = 1; Look; Check 'a chat that just answered: waits' (-not $Switched.Count); $RecentChats.Clear()
    Look; Check 'loads the Code model once' ($Switched.Count -eq 1 -and $Switched[0] -eq 'code' -and $IssueRun.stage -eq 'load')
    $Switch.stage = 'done'; $St.engine = 'code'; $St.ready = $true; $Active['ses_a'] = @{}
    Tick-Issues; Tick-Issues; Check 'the agent works in another chat: waits' ($IssueRun.note -match 'another chat' -and -not $Posts.Count); $Active.Clear()
    $OcCode = 500; Look; Check 'Code refuses: nothing is marked as taken' ($IssueRun.note -match 'Trying again' -and -not (Get-Issues).taken.Count)
    $OcCode = 200; Look
    $p = if ($Posts.Count -eq 2) { $Posts[1][1].text } else { '' }
    Check 'starts the oldest issue: one chat, in the project' ($Posts.Count -eq 2 -and $Posts[0][0] -eq '/session' -and $Posts[0][1].location.directory -match 'app$' -and $Posts[0][1].title -eq '#7 title 7')
    Check 'the agent gets the issue and how to hand over' ($p -match 'body 7' -and $p -match 'Closes #7' -and $p -match '-Issue 7')
    Check 'remembers it and pings' ((Get-Issues).last -eq 7 -and $Pings.Count -eq 1)

    Look; Check 'the next one waits until #7 has a PR' (-not $Posts.Count -and $IssueRun.note -match '#8 waits: #7')
    $Pulls = @(@{ body = 'Closes #77' }, @{ body = $null }); Look; Check 'a PR for #77 is not one for #7' (-not $Posts.Count)
    $Pulls = @(@{ body = "Closes #7`n`n## Done" }); Look; Check 'then #8 starts, #7 does not start twice' ($Posts.Count -eq 2 -and $Posts[0][1].title -eq '#8 title 8')
    $Events['8'] += @{ id = 16; event = 'labeled'; actor = @{ login = 'owner' }; label = @{ name = 'local' } }
    Look; Check 'labeled again: runs again in a new chat' ($Posts.Count -eq 2 -and $Posts[0][1].id -match '16$')
    $Issues.RemoveAt($Issues.Count - 1); Look; Check 'closed: no longer waited for' ((Get-Issues).last -eq 0)

    $Issues.Clear(); Add-Issue 9 'owner' 'owner' 20; $Events['9'] = @(foreach ($k in 1..100) { @{ id = $k; event = 'renamed' } }); $IssueRun.queue = @()
    $script:pages = 0; Look 4; Check 'a long history is read to its end' (@($Asked | Where-Object { $_ -match 'page=2' }).Count -eq 1)
    $GhCode = 403; Look; Check "GitHub's limit: says so and waits" ($IssueRun.note -match 'hourly limit' -and $IssueRun.stage -eq 'idle')
    [IO.File]::WriteAllText($IssuesFile, '{"on":true,"repo"'); Look; Check 'unreadable settings: stays off' (-not (Get-Issues).on -and -not $Asked.Count)

    # The settings route
    $Sent = $null; $Body = @{}
    function Read-Json($ctx) { return $Body }
    function Send-Json($ctx, $code, $o) { [void]$Json.Serialize($o); $script:Sent = @{ code = $code; o = $o } }
    Remove-Item -LiteralPath $IssuesFile
    $Body = @{ on = $true }; [void](Handle-Issues $null 'POST' '/gw/code/issues'); Check 'turning on needs a repo and a project' ($Sent.code -eq 400 -and -not (Get-Issues).on)
    $Body = @{ repo = 'https://github.com/Some-One/my.app.git'; project = 'app'; people = @(' @me ', ''); on = $true }; [void](Handle-Issues $null 'POST' '/gw/code/issues')
    Check 'a pasted address and @names are cleaned up' ($Sent.code -eq 200 -and (Get-Issues).repo -eq 'Some-One/my.app' -and @((Get-Issues).people)[0] -eq 'me' -and @((Get-Issues).people).Count -eq 1)
    $no = 0; foreach ($b in @{ repo = 'a/b/../c' }, @{ repo = 'a' }, @{ project = '..\x' }, @{ label = 'working' }, @{ label = 'a,b' }, @{ minutes = 1 }, @{ minutes = 'x' }, @{ people = @('a b') }) { $Body = $b; [void](Handle-Issues $null 'POST' '/gw/code/issues'); if ($Sent.code -eq 400) { $no++ } }
    Check 'bad values are refused' ($no -eq 8)
} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { "$fails failed"; exit 1 }
'issues: all ok'; exit 0
