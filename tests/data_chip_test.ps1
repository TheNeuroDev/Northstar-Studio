# The security chip's key: its account uses it with nothing to type, also before the sign-in, and no other ordinary account can.
# GitHub's machines have no chip, so Windows' own software stands in for it: the same calls, the same rights on the key. It runs the
# program's own test "the_way_of_the_chip" (engine-room\src\data\key_test.rs) as several Windows accounts, so only on GitHub.
param([string]$Unit)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: makes Windows accounts, so it runs only on GitHub'; exit 3 }
$script:bad = 0; $d = 'C:\ns-chip'
function Check($what, $r, $want) { if ($r.code -eq 0 -and $r.text -match '1 passed' -and $r.text -match $want) { "ok    $what" } else { "FAIL  $what   $($r.text -replace '\s+', ' ')"; $script:bad++ } }
New-Item -ItemType Directory -Force $d | Out-Null; icacls $d /grant '*S-1-1-0:(OI)(CI)F' | Out-Null; Copy-Item (Resolve-Path $Unit).Path "$d\unit.exe"
$pw = 'K3y!' + [guid]::NewGuid().ToString('N').Substring(0, 12)
foreach ($u in 'nsowner', 'nsplain', 'nsthird') { New-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $u -ErrorAction SilentlyContinue }
Add-LocalGroupMember -SID 'S-1-5-32-544' -Member nsowner   # an administrator, as on most home computers
@'
param($do, $name, $file)
$ErrorActionPreference = 'Continue'; $d = 'C:\ns-chip'; $env:NS_CHIP = $do; $env:NS_CHIP_FILE = "$d\$file.bin"; $env:TEMP = $d; $env:TMP = $d
if ($do -eq 'task') { try { Register-ScheduledTask 'ns-chip-before' -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\as.ps1 open before owner") -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) -ErrorAction Stop | Out-Null; $t = '1 passed'; $c = 0 } catch { $t = "$_"; $c = 1 } }
else { $t = (cmd /c "$d\unit.exe --ignored --exact data::key_test::the_way_of_the_chip --nocapture 2>&1" | Out-String); $c = $LASTEXITCODE }
[IO.File]::WriteAllText("$d\$name.tmp", "$c`n$t"); Move-Item -Force "$d\$name.tmp" "$d\$name.out"
'@ | Set-Content "$d\as.ps1"
function Wait-Out($name) { for ($i = 0; $i -lt 120 -and -not (Test-Path "$d\$name.out"); $i++) { Start-Sleep -Milliseconds 500 }; if (-not (Test-Path "$d\$name.out")) { return @{ code = -1; text = 'no answer' } }; $t = [IO.File]::ReadAllText("$d\$name.out"); $i = $t.IndexOf("`n"); return @{ code = [int]$t.Substring(0, $i); text = $t.Substring($i + 1) } }
# As a person who starts a program: an administrator too has no special rights then.
function As($who, $do, $file = 'owner') {
    $n = "c$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    Start-Process powershell.exe -Credential (New-Object PSCredential $who, (ConvertTo-SecureString $pw -AsPlainText -Force)) -WorkingDirectory C:\ -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$d\as.ps1", $do, $n, $file
    return Wait-Out $n
}
# As Northstar's task: with the rights of an administrator.
function As-Task($do, $file = 'owner') {
    $n = "t$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    Register-ScheduledTask $n -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\as.ps1 $do $n $file") -User nsowner -Password $pw -RunLevel Highest | Out-Null
    Start-ScheduledTask $n; $r = Wait-Out $n; Start-Sleep -Milliseconds 300; Unregister-ScheduledTask $n -Confirm:$false; return $r
}
Check 'the owner''s task seals the key' (As-Task 'seal') ''
Check 'and opens it' (As-Task 'open') ''
Check 'a program without an administrator''s rights opens it too, for the same account' (As nsowner 'open') ''
Check 'a second, ordinary account of this computer can''t' (As nsplain 'refused') 'refused: '
Check 'nor when it asks for the key by its owner''s name' (As nsplain 'as-owner') 'refused: '
Check 'an ordinary account can have a key of its own' (As nsplain 'seal' 'plain') ''
Check 'and opens it' (As nsplain 'open' 'plain') ''
Check 'a third one can''t' (As nsthird 'as-owner' 'plain') 'refused: '
Check 'a key that others may use too is replaced, not used' (As-Task 'foreign') ''
Check 'and the new one is closed to them' (As nsplain 'as-owner') 'refused: '
Check 'a lock whose key is gone gets a new one' (As-Task 'lost') ''
Check 'the task that starts with the computer is made' (As-Task 'task') ''
Start-Sleep 6   # nobody is signed in to that account now
Start-ScheduledTask 'ns-chip-before'; Check 'it opens the key before anyone has signed in' (Wait-Out 'before') ''
"$bad wrong"; exit $bad
