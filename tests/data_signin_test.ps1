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
foreach ($t in @(@('Northstar Gateway', "$d\Engine\gateway.ps1"), @('ns-ask', "$d\ask.ps1"), @('ns-look', "$d\look.ps1"))) {
    Register-ScheduledTask $t[0] -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $($t[1])") -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) *>> "$d\moved.txt" }
'done' | Set-Content "$d\set.txt"
'@ | Set-Content "$dir\set.ps1"
'& "C:\ns-signin\Engine\northstar.exe" data locks --root C:\ns-signin\Engine *> C:\ns-signin\looked.tmp; Move-Item -Force C:\ns-signin\looked.tmp C:\ns-signin\looked.txt' | Set-Content "$dir\look.ps1"
function Until($sec, [scriptblock]$ok) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return [Math]::Round($w.Elapsed.TotalSeconds) }; Start-Sleep -Milliseconds 500 }; return $null }
function Session { return ([regex]::Match((quser 2>&1 | Out-String), "$u\s+(?:\S+\s+)?(\d+)\s")).Groups[1].Value }
function Again { Stop-ScheduledTask 'Northstar Gateway'; Start-Sleep 3; Remove-Item "$dir\asked.txt" -ErrorAction SilentlyContinue; Start-ScheduledTask 'Northstar Gateway'; Start-Sleep 3 }
function Last { return "$(Get-Content "$dir\asked.txt" -Tail 1 -ErrorAction SilentlyContinue)" }
try {
    Register-ScheduledTask 'ns-set' -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $dir\set.ps1") -User $u -Password $plain -RunLevel Highest | Out-Null
    Start-ScheduledTask 'ns-set'; $s = Until 60 { Test-Path "$dir\set.txt" }
    Say ($null -ne $s -and (Get-Content "$dir\moved.txt" -Raw) -match 'code 0') 'the data is in the store' (Get-Content "$dir\moved.txt" -Raw -ErrorAction SilentlyContinue)
    # Windows remembers a sign-in for a while after it is over. After a restart of the computer it knows nothing of it, so wait for that.
    $s = Until 240 { Remove-Item "$dir\looked.txt" -ErrorAction SilentlyContinue; Start-ScheduledTask 'ns-look'; $null = Until 20 { Test-Path "$dir\looked.txt" }; Start-Sleep 5; "$(Get-Content "$dir\looked.txt" -Raw -ErrorAction SilentlyContinue)" -match 'windows: no' }
    Say ($null -ne $s) "Windows has forgotten that sign-in, after $s seconds" "$(Get-Content "$dir\looked.txt" -Raw -ErrorAction SilentlyContinue)"
    Start-ScheduledTask 'Northstar Gateway'; Start-ScheduledTask 'ns-ask'
    $s = Until 90 { (Last) -match 'c_signin0001' }
    Say ($null -ne $s -and (Last) -match 'The store is locked' -and (Last) -match 'opens it by itself after that') "before the sign-in it says that the store is locked, and shows the chats from the old files" (Last)
    Start-Sleep 12; Say ((Last) -match 'The store is locked') 'and it doesn''t start again for nothing' (Last)
    # A sign-in without a desktop (runas) doesn't always open Windows' lock. Northstar starts again for it once, not again and again.
    function Restarts { return @(Select-String -LiteralPath "$root\logs\front-door.log" -Pattern 'starting again, to open the store' -ErrorAction SilentlyContinue).Count }
    $r = Start-Process powershell.exe -Credential (New-Object PSCredential $u, $pw) -WorkingDirectory C:\ -ArgumentList '-NoProfile', '-Command', 'Start-Sleep 600' -PassThru
    $s = Until 60 { (Restarts) -eq 1 }; Start-Sleep 40; Say ($null -ne $s -and (Restarts) -eq 1) 'it starts again once for a sign-in, whether that opens the store or not' "$(Restarts) times"
    if ((Last) -match 'The store is locked') {   # that sign-in came while the task was still loading: once more, and only once
        Remove-Item "$root\logs\started-again-for.txt"; Again; $s = Until 60 { (Restarts) -eq 2 }; Start-Sleep 40; Say ($null -ne $s -and (Restarts) -eq 2) 'and once for one that was there before the program looked' "$(Restarts) times"
    } else { '       (it opened the store here, so the next one can not be tried)' }
    Stop-Process $r -Force -ErrorAction SilentlyContinue
    # A real sign-in, with a desktop: a remote one from this computer to itself.
    Set-ItemProperty 'HKLM:\System\CurrentControlSet\Control\Terminal Server' fDenyTSConnections 0; Set-ItemProperty 'HKLM:\System\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp' UserAuthentication 0; Start-Service TermService
    New-Item 'HKCU:\Software\Microsoft\Terminal Server Client' -Force | Out-Null; Set-ItemProperty 'HKCU:\Software\Microsoft\Terminal Server Client' AuthenticationLevelOverride 0
    Add-LocalGroupMember -SID 'S-1-5-32-555' -Member $u -ErrorAction SilentlyContinue; cmdkey /generic:TERMSRV/127.0.0.2 /user:$u /pass:$plain | Out-Null
    $p = Start-Process mstsc.exe '/v:127.0.0.2 /w:800 /h:600' -PassThru
    $s = Until 120 { (Session) }; Say ($null -ne $s) 'the account signs in to a desktop' "$(quser 2>&1)"
    $s = Until 120 { (Last) -match '"store":null' -and (Last) -match '"chats": ?1' }
    Say ($null -ne $s) "after the sign-in the store is open, $s seconds later, with nobody pressing anything" (Last)
    Start-Sleep 15; Say ((Last) -match '"store":null') 'and it stays that way' (Last)
    Stop-Process $p -Force; Start-Sleep 5; Again
    $s = Until 60 { (Last) -match '"store":null' }; Say ($null -ne $s) "it opens at a start while the desktop is signed in but nobody looks at it, after $s seconds" (Last)
    logoff (Session); Start-Sleep 8; Say ((Last) -match '"store":null') 'signing out closes nothing' (Last); Again
    $s = Until 90 { (Last) -match 'c_signin0001' }; Say ($null -ne $s) 'and a start after that shows the chats, from the store or from the old files' (Last)
    Say (-not (Get-ChildItem "$dir\Data" -Filter '*damaged*')) 'nothing was put aside'
} finally {
    if ($bad) { quser; Get-Content "$root\logs\front-door.log" -Tail 40 -ErrorAction SilentlyContinue; Get-Content "$dir\asked.txt" -Tail 5 -ErrorAction SilentlyContinue }
    '' | Set-Content "$dir\stop"; if ($p) { Stop-Process $p -Force -ErrorAction SilentlyContinue }; if (Session) { logoff (Session) }
    foreach ($t in 'Northstar Gateway', 'ns-ask', 'ns-look', 'ns-set') { Stop-ScheduledTask $t -ErrorAction SilentlyContinue; Unregister-ScheduledTask $t -Confirm:$false -ErrorAction SilentlyContinue }
    Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*C:\ns-signin*' -and $_.ProcessId -ne $PID } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
"$bad wrong"; exit $bad
