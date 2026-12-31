# Northstar starts with the computer, before anyone has signed in, on a computer without a security chip (GitHub's have none). The store
# can't be opened then. Northstar says so, answers from the old files, and opens the store by itself once its user has signed in.
# The whole of it, with the real gateway, front door and task. It makes a Windows account, so it runs only on GitHub.
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: makes a Windows account and the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-signin'; $root = "$dir\Engine"; $u8 = New-Object Text.UTF8Encoding $false
New-Item -ItemType Directory -Force $dir, "$dir\Chats\.trash", "$dir\Studio\.trash" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"
Get-ChildItem "$root\config" -Filter *.json | Remove-Item; icacls $dir /grant '*S-1-1-0:(OI)(CI)F' /T /Q | Out-Null
[IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json), $u8)
[IO.File]::WriteAllText("$dir\Chats\c_signin0001.json", '{"id":"c_signin0001","title":"Made up","created":1,"updated":2,"messages":[{"id":"m0","role":"user","text":"x"}]}', $u8)
$u = 'nssignin'; $pw = ConvertTo-SecureString ('K3y!' + [guid]::NewGuid().ToString('N').Substring(0, 12)) -AsPlainText -Force
New-LocalUser $u -Password $pw | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $u; $plain = (New-Object PSCredential $u, $pw).GetNetworkCredential().Password
# The front door answers only its own account, so that account asks, from a task of the same kind.
@'
$d = 'C:\ns-signin'
function Ask($p) { try { return (Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:1240$p" -TimeoutSec 10).Content } catch { return '-' } }
while (-not (Test-Path "$d\stop")) { $v = Ask '/api/v1/version'; $s = Ask '/api/v1/data'; $c = Ask '/gw/chats'
    Add-Content "$d\asked.txt" ("{0:HH:mm:ss} {1} | {2} | {3}" -f (Get-Date), $v, ($s -replace '\s+', ' '), $c); Start-Sleep 1 }
'@ | Set-Content "$dir\ask.ps1"
@'
$d = 'C:\ns-signin'; $ErrorActionPreference = 'Continue'
& "$d\Engine\northstar.exe" data import --root "$d\Engine" *> "$d\moved.txt"; "code $LASTEXITCODE" | Add-Content "$d\moved.txt"
[IO.File]::WriteAllText("$d\Engine\config\engine-room.json", '{"door":"new","data":"new"}')
foreach ($t in @(@('Northstar Gateway', "$d\Engine\gateway.ps1"), @('ns-ask', "$d\ask.ps1"))) {
    Register-ScheduledTask $t[0] -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $($t[1])") -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) *>> "$d\moved.txt" }
'done' | Set-Content "$d\set.txt"
'@ | Set-Content "$dir\set.ps1"
function Until($sec, [scriptblock]$ok) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return [Math]::Round($w.Elapsed.TotalSeconds) }; Start-Sleep -Milliseconds 500 }; return $null }
function Last { return "$(Get-Content "$dir\asked.txt" -Tail 1 -ErrorAction SilentlyContinue)" }
try {
    Register-ScheduledTask 'ns-set' -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $dir\set.ps1") -User $u -Password $plain -RunLevel Highest | Out-Null
    Start-ScheduledTask 'ns-set'; $s = Until 60 { Test-Path "$dir\set.txt" }
    Say ($s -and (Get-Content "$dir\moved.txt" -Raw) -match 'code 0') 'the data is in the store' (Get-Content "$dir\moved.txt" -Raw -ErrorAction SilentlyContinue)
    Start-Sleep 5   # that sign-in is over
    Start-ScheduledTask 'Northstar Gateway'; Start-ScheduledTask 'ns-ask'
    $s = Until 90 { (Last) -match 'c_signin0001' }
    Say ($s -and (Last) -match 'The store is locked' -and (Last) -match 'opens it by itself after that') "before the sign-in it says that the store is locked, and shows the chats from the old files" (Last)
    Start-Sleep 12; Say ((Last) -match 'The store is locked') 'and it doesn''t start again for nothing' (Last)
    $p = Start-Process powershell.exe -Credential (New-Object PSCredential $u, $pw) -WorkingDirectory C:\ -ArgumentList '-NoProfile', '-Command', 'Start-Sleep 150' -PassThru
    $s = Until 100 { (Last) -match '"store":null' -and (Last) -match '"chats": ?1' }
    Say $s "after the sign-in the store is open, $s seconds later, with nobody pressing anything" (Last)
    Start-Sleep 15; Say ((Last) -match '"store":null') 'and it stays that way' (Last)
    Say (-not (Get-ChildItem "$dir\Data" -Filter '*damaged*')) 'nothing was put aside'
} finally {
    if ($bad) { Get-Content "$root\logs\front-door.log" -Tail 40 -ErrorAction SilentlyContinue; Get-Content "$dir\asked.txt" -Tail 5 -ErrorAction SilentlyContinue }
    '' | Set-Content "$dir\stop"; if ($p) { Stop-Process $p -Force -ErrorAction SilentlyContinue }
    foreach ($t in 'Northstar Gateway', 'ns-ask', 'ns-set') { Stop-ScheduledTask $t -ErrorAction SilentlyContinue; Unregister-ScheduledTask $t -Confirm:$false -ErrorAction SilentlyContinue }
    Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*C:\ns-signin*' -and $_.ProcessId -ne $PID } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
"$bad wrong"; exit $bad
