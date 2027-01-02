# Fetching models over to the front door and back with scripts\engine-room.ps1, as on a real computer, with a made-up internet
# (download_site.js): the way back starts from every state in the table (northstar/part-4/states.md, "The switch"). After each one
# today's gateway answers, no half file has the name of a whole one, and what had arrived is still there for the next time.
# It registers the "Northstar Gateway" task and uses port 1240, so it runs only on GitHub's throwaway machine. -Exe is a debug build:
# only that one can be given another internet.
param([string]$Exe = $env:NORTHSTAR_TEST_DEBUG, [string]$StandIn = $env:NORTHSTAR_TEST_STANDIN)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: registers the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
. (Join-Path $PSScriptRoot 'stand_ins.ps1')
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-fetch'; $root = "$dir\Engine"; $u8 = New-Object Text.UTF8Encoding $false; $b = 'http://127.0.0.1:1240'; $site = "$dir\site"
New-Item -ItemType Directory -Force $dir, $site, "$dir\Chats\.trash", "$dir\Studio\.trash" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"
Get-ChildItem "$root\config" -Filter *.json | Remove-Item
Put-StandIns $root $StandIn
[IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json), $u8)
[IO.File]::WriteAllText("$dir\Chats\c_made0001.json", '{"id":"c_made0001","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}', $u8)
$node = Start-Process node -ArgumentList "`"$PSScriptRoot\download_site.js`"", 18790, "`"$site`"" -WindowStyle Hidden -PassThru
[Environment]::SetEnvironmentVariable('NORTHSTAR_TEST_SITE', 'http://127.0.0.1:18790', 'Machine')   # a task gets the computer's own variables
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
function Room([string[]]$x) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" @x -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' '; Write-Host "       $($x -join ' '): $o"; return $o }
function Get-It($p) { $w = New-Object Net.WebClient; $w.Encoding = $u8; try { return $w.DownloadString("$b$p") } catch { return "error: $_" } finally { $w.Dispose() } }
function Post-It($p, $t) { $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $b; $w.Headers['Content-Type'] = 'application/json'; try { return $w.UploadString("$b$p", $t) } catch { return "error: $_" } finally { $w.Dispose() } }
function Until([scriptblock]$ok, [int]$sec = 40) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 200 }; return $false }
function See($id) { try { return @((Get-It '/api/v1/downloads' | ConvertFrom-Json).list | Where-Object { $_.id -eq $id })[0] } catch { return $null } }
function Slow([bool]$on) { if ($on) { [IO.File]::WriteAllText("$site\slow", '') } else { Remove-Item "$site\slow" -Force -ErrorAction SilentlyContinue } }
function Fetch-It($name) { $r = Post-It '/api/v1/downloads' "{`"kind`":`"llm`",`"url`":`"https://models.example/$name.gguf`"}"; if ($r -match '^error') { throw $r }; return ($r | ConvertFrom-Json).id }
function Sum($name) { return [string](& node "$PSScriptRoot\download_site.js" 0 $name) }
function Whole($name) { $f = "$root\models\$name.gguf"; return ((Test-Path $f) -and (Test-Path "$f.done") -and (Get-FileHash $f).Hash -eq (Sum $name)) }
function Make-Sure($name) {
    $s = try { Get-It '/gw/status' | ConvertFrom-Json } catch { $null }
    Say ($s -and $s.engine) "$name Northstar answers" (Get-It '/gw/status')
    Say ((Get-It '/api/v1/downloads') -match '^error') "$name the front door fetches nothing any more"
    Say ([IO.File]::ReadAllText("$root\config\engine-room.json") -match '"manage":\s*"old"') "$name the new Settings went back with it" ([IO.File]::ReadAllText("$root\config\engine-room.json"))
    Say ((Get-It '/gw/models') -match '"downloads"' -and (Get-It '/gw/chats') -match 'c_made0001') "$name today's gateway answers for the models, and the chats are there" (Get-It '/gw/models')
}
try {
    $o = Room new; Say ($o -match 'The front door is in use') 'the front door runs' $o
    $o = Room downloads-new; Say ($o -match 'has to run the engines first') 'fetching needs the engines' $o
    [void](Room data-new); $o = Room engines-new; Say ($o -match 'The front door runs the AI engines') 'the engines run' $o
    $o = Room downloads-new; Say ($o -match 'The front door finds and fetches models') 'the switch' $o
    $o = Room status; Say ($o -match 'models: the front door finds and fetches them \(0 unfinished') 'status says so' $o
    # The new Manage stands on all of it, and on the new look.
    $o = Room manage-new; Say ($o -match 'the new look has to be on first' -and (Get-It '/api/v1/manage') -match '^error') 'the new Settings needs the new look' $o
    [void](Room frame-new); $o = Room manage-new; Say ($o -match 'The new Settings page is on' -and (Get-It '/') -match 'data-manage="new"' -and (Get-It '/api/v1/manage') -match '"version"') 'manage-new: a page of the new look' $o
    $o = Room manage-old; Say ((Get-It '/') -notmatch 'data-manage' -and (Get-It '/') -match 'data-frame="new"' -and (Get-It '/api/v1/manage') -match '^error') 'manage-old: today''s again, and the look stays' $o
    $o = Room setup-new; Say ($o -match 'has to be on first' -and (Get-It '/') -notmatch 'data-setup') 'the new setup needs the new Settings' $o
    [void](Room manage-new); $o = Room setup-new; Say ($o -match 'Setup in the new look is on' -and (Get-It '/') -match 'data-setup="new"') 'setup-new: its screens in the new look' $o
    $o = Room setup-old; Say ((Get-It '/') -notmatch 'data-setup' -and (Get-It '/') -match 'data-manage="new"') 'setup-old: today''s again, and the new Settings stays' $o
    $id = Fetch-It 'first'; Say ((Until { (See $id).state -eq 'done' }) -and (Whole 'first')) 'a model is fetched, and it is what the site has' (Get-It '/api/v1/downloads')
    Say ((Get-It '/gw/models') -match 'first\.gguf') 'Settings shows it' (Get-It '/gw/models')
    $r = Post-It '/api/v1/models/open' '{"open":true}'; Say ([IO.File]::ReadAllText("$root\config\northstar.json") -match '"openModels":\s*true') 'the choice Censored / Uncensored is kept' $r

    # ---- a restart in the middle: it goes on by itself, from where it was ----
    Slow $true; $id = Fetch-It 'restarted'; [void](Until { (See $id).have -gt 3MB })
    Stop-ScheduledTask 'Northstar Gateway'; [void](Until { -not (Get-Process northstar -ErrorAction SilentlyContinue) }); Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Start-ScheduledTask 'Northstar Gateway'; Slow $false
    Say ((Until { (See $id).state -eq 'done' } 90) -and (Whole 'restarted')) 'a restart in the middle costs nothing' (Get-It '/api/v1/downloads')
    $l = @([IO.File]::ReadAllLines("$site\asked.txt") | Where-Object { $_ -match 'restarted' }); Say ($l.Count -gt 1 -and $l[-1] -match 'bytes=([1-9]\d{6,})-') 'the second time only the rest was asked for' ($l -join '; ')

    # ---- the way back from every state ----
    $states = [ordered]@{
        'nothing to fetch' = { $null }
        'half way'         = { Slow $true; $script:names = @('half'); $script:id = Fetch-It 'half'; [void](Until { (See $script:id).have -gt 2MB }) }
        'paused'           = { Slow $true; $script:names = @('paused'); $script:id = Fetch-It 'paused'; [void](Until { (See $script:id).have -gt 2MB }); [void](Post-It "/api/v1/downloads/$($script:id)/pause" '') }
        'two and one waits' = { Slow $true; $script:names = 'one', 'three'; $script:id = Fetch-It 'one'; [void](Fetch-It 'two'); $script:last = Fetch-It 'three'; [void](Until { (See $script:id).have -gt 1MB -and (See $script:last).state -eq 'waiting' }) }
        'failed'           = { $script:id = ((Post-It '/api/v1/downloads' '{"kind":"llm","url":"https://models.example/not there.gguf"}') | ConvertFrom-Json).id; [void](Until { (See $script:id).state -eq 'failed' }) }
        'the program crashed' = { Slow $true; $script:names = @('crashed'); $script:id = Fetch-It 'crashed'; [void](Until { (See $script:id).have -gt 2MB }); Get-Process northstar | Stop-Process -Force; [void](Until { (Get-It '/gw/whoami') -notmatch '^error' } 60) }
    }
    foreach ($name in $states.Keys) {
        "`n$name"; $script:id = ''; $script:last = ''
        if ((Get-It '/api/v1/downloads') -match '^error') { $o = Room downloads-new; Say ($o -match 'The front door finds and fetches models') "$name (forward again)" $o }
        . $states[$name]; $st = if ($script:id) { (See $script:id).state } else { '' }
        if ($name -in 'half way', 'two and one waits') { $o = Room downloads-old; Say ($o -match 'Northstar is downloading' -and (See $script:id)) 'refused while something arrives' $o; $o = Room downloads-old, -Force } elseif ($name -eq 'the program crashed') { $o = Room downloads-old, -Force } else { $o = Room downloads-old }
        Say ($o -match 'The old gateway finds and fetches models again') 'the way back' $o
        Make-Sure $name
        $half = @(Get-ChildItem "$root\models" -Filter *.gguf | Where-Object { -not (Test-Path "$($_.FullName).done") }); Say (-not $half.Count) 'no half file looks like a whole one' ($half.Name -join ', ')
        Slow $false
        if ($script:id) {
            Say ($o -match 'unfinished downloads? stays?|not finished stays') 'it says what stays' $o
            $o = Room downloads-new; $d = See $script:id; Say ($d) 'it is still on the list' (Get-It '/api/v1/downloads')
            if ($name -in 'paused', 'failed') { Say ($d.state -eq $st) "and still $st" $d.state }
            if ($name -eq 'paused') { [void](Post-It "/api/v1/downloads/$($script:id)/go-on" '') }
            if ($name -eq 'failed') { [void](Post-It "/api/v1/downloads/$($script:id)/stop" ''); [void](Post-It '/api/v1/downloads/clear' ''); Say (-not (See $script:id)) 'and it can be taken off the list' (Get-It '/api/v1/downloads') } else { $ids = @($script:id, $script:last | Where-Object { $_ }); for ($i = 0; $i -lt $ids.Count; $i++) { Say ((Until { (See $ids[$i]).state -eq 'done' } 90) -and (Whole $script:names[$i])) "$($script:names[$i]) is finished after all, and right" (Get-It '/api/v1/downloads') } }
        }
    }

    # ---- every way back at once ----
    if ((Get-It '/api/v1/downloads') -match '^error') { [void](Room downloads-new) }
    $o = Room engines-old; Say ($o -match 'mode.ps1 runs the AI engines again') 'the engines go back, and the downloads with them' $o; Make-Sure 'engines-old'
    [void](Room engines-new); [void](Room downloads-new); $o = Room data-old; Say ($o -match 'The old gateway answers for your data again') 'the data goes back, and the rest with it' $o; Make-Sure 'data-old'
    [void](Room data-new); [void](Room engines-new); [void](Room downloads-new); $o = Room old; Say ($o -match 'gateway alone, [\d.]+ seconds') 'the gateway alone' $o; Make-Sure 'old'
    Say ([IO.File]::ReadAllText("$root\config\engine-room.json") -notmatch '"(door|engines|downloads)":\s*"new"') 'nothing is left on new' ([IO.File]::ReadAllText("$root\config\engine-room.json"))
    foreach ($n in 'first', 'restarted', 'half', 'paused', 'one', 'three', 'crashed') { Say (Whole $n) "$n is whole" }
} finally {
    if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$root\logs\$l" -Tail 60 -ErrorAction SilentlyContinue } }
    Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Unregister-ScheduledTask 'Northstar Gateway' -Confirm:$false
    [Environment]::SetEnvironmentVariable('NORTHSTAR_TEST_SITE', $null, 'Machine'); if (-not $node.HasExited) { $node.Kill() }
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
