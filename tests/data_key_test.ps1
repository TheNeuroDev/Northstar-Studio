# Who can open Northstar's store on a real Windows: the account it belongs to, nobody else, and whoever has the recovery code. And what
# happens when Northstar starts before anyone has signed in. Makes an account of its own, so it is only for GitHub's machines.
# Everything in it is made up.
param([string]$Exe)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'This test makes a Windows account. It runs on GitHub only.'; exit 2 }
$Exe = (Resolve-Path $Exe).Path; $script:bad = 0
function Check($what, $ok, $more = '') { if ($ok) { "ok    $what" } else { "FAIL  $what $more"; $script:bad++ } }
$d = 'C:\ns-key'; New-Item -ItemType Directory -Force "$d\Engine\config", "$d\Engine\web", "$d\Mine\Chats\.trash", "$d\Mine\Studio\.trash" | Out-Null
icacls $d /grant '*S-1-1-0:(OI)(CI)F' | Out-Null   # every account may read and write here: only the key keeps the others out
Copy-Item $Exe "$d\northstar.exe"; $U8 = New-Object Text.UTF8Encoding $false
[IO.File]::WriteAllText("$d\Engine\config\paths.json", (ConvertTo-Json @{ chats = "$d\Mine\Chats"; studio = "$d\Mine\Studio" }), $U8)
[IO.File]::WriteAllText("$d\Mine\Chats\c_winkey0001.json", '{"id":"c_winkey0001","title":"Made up","created":1,"updated":2,"messages":[{"id":"m0","role":"user","text":"Nine herons keep the blue buttons"}]}', $U8)

$u = 'nskeytest'; $pw = 'K3y!' + [guid]::NewGuid().ToString('N').Substring(0, 12)
function Set-Password { if (Get-LocalUser $u -ErrorAction SilentlyContinue) { Set-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) } else { New-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $u } }
Set-Password
@'
param($name)
$d = 'C:\ns-key'; $a = @(Get-Content "$d\$name.args")
if ($a[0] -eq 'make-task') {
    # Northstar's own task is of this kind (scripts\install.ps1). An account can only make one for itself.
    try { Register-ScheduledTask 'ns-before' -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\as.ps1 before") -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) -ErrorAction Stop | Out-Null; $t = 'made'; $c = 0 } catch { $t = "$_"; $c = 1 }
} else { $t = (Get-Content "$d\$name.in" -ErrorAction SilentlyContinue | & "$d\northstar.exe" data @a --root "$d\Engine" 2>&1 | Out-String); $c = $LASTEXITCODE }
[IO.File]::WriteAllText("$d\$name.tmp", "$c`n$t"); Move-Item -Force "$d\$name.tmp" "$d\$name.out"
'@ | Set-Content "$d\as.ps1"
function Wait-Out($name) { for ($i = 0; $i -lt 240 -and -not (Test-Path "$d\$name.out"); $i++) { Start-Sleep -Milliseconds 500 }; if (-not (Test-Path "$d\$name.out")) { return @{ code = -1; text = 'no answer' } }; $t = [IO.File]::ReadAllText("$d\$name.out"); $i = $t.IndexOf("`n"); return @{ code = [int]$t.Substring(0, $i); text = $t.Substring($i + 1) } }
# As that account, signed in with its password for as long as it takes.
function As-Owner([string[]]$a, [string]$in = '') {
    $n = "o$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $a | Set-Content "$d\$n.args"; if ($in) { $in | Set-Content "$d\$n.in" }
    Register-ScheduledTask $n -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\as.ps1 $n") -User $u -Password $pw -RunLevel Highest | Out-Null
    Start-ScheduledTask $n; $r = Wait-Out $n; Start-Sleep -Milliseconds 500; Unregister-ScheduledTask $n -Confirm:$false; return $r
}
# As the task that starts with the computer, when nobody has signed in.
function Before-SignIn { Remove-Item "$d\before.out" -ErrorAction SilentlyContinue; 'check' | Set-Content "$d\before.args"; Start-ScheduledTask 'ns-before'; return Wait-Out 'before' }
# As the account that runs this test: another one, and an administrator.
function As-Other([string[]]$a, [string]$in = '') { $ErrorActionPreference = 'Continue'; $t = ($in | & "$d\northstar.exe" data @a --root "$d\Engine" 2>&1 | Out-String); return @{ code = $LASTEXITCODE; text = $t } }

$r = As-Owner @('import'); Check 'the account moves its data into the store' ($r.code -eq 0) $r.text
$r = As-Owner @('check'); Check 'and opens it again, with nothing to type' ($r.code -eq 0 -and $r.text -match 'opens with windows: yes' -and $r.text -match '"chats": 1') $r.text
$chip = $r.text -match 'opens with chip: yes'; "      a security chip that Northstar can use: $chip"
$r = As-Owner @('recovery-code'); $code = [regex]::Match($r.text, '(?m)^\s*((?:[0-9A-Z]{4}-){6}[0-9A-Z]{4})\s*$').Groups[1].Value
Check 'it makes a recovery code' ($code.Length -eq 34) $r.text
$was = (Get-FileHash "$d\Mine\Data\northstar.db").Hash
$r = As-Other @('check'); Check 'another account, an administrator, reads every file and still can''t open it' ($r.code -eq 1 -and $r.text -match 'The store is locked') $r.text
Check 'and nothing was replaced by that' ((Get-FileHash "$d\Mine\Data\northstar.db").Hash -eq $was -and -not (Get-ChildItem "$d\Mine\Data" -Filter '*damaged*'))
$r = As-Owner @('make-task'); Check 'a task as Northstar''s own' ($r.code -eq 0) $r.text
# Windows remembers a sign-in for a while after it is over. After a restart of the computer it knows nothing of it, so wait for that.
$t = [Diagnostics.Stopwatch]::StartNew(); do { Start-Sleep 5; $r = Before-SignIn } while (-not $chip -and $r.code -eq 0 -and $t.Elapsed.TotalSeconds -lt 240)
if ($chip) { Check 'before anyone has signed in the chip opens it' ($r.code -eq 0 -and $r.text -match 'opens with windows: no') $r.text }
else { Check 'before anyone has signed in, and with no chip, it stays locked and says why' ($r.code -eq 1 -and $r.text -match 'Before you have signed in to this computer that is normal') $r.text }
Check 'and nothing was replaced by that' (-not (Get-ChildItem "$d\Mine\Data" -Filter '*damaged*'))
$r = As-Owner @('check'); Check 'signed in, it opens as before' ($r.code -eq 0 -and $r.text -match '"chats": 1') $r.text
# Windows was reset, or somebody gave the account a new password: what Windows kept for it is gone.
$pw = 'N3w!' + [guid]::NewGuid().ToString('N').Substring(0, 12); Set-Password
$r = As-Owner @('check')
if (-not $chip) { Check 'after a reset of the password it is locked' ($r.code -eq 1 -and $r.text -match 'The store is locked') $r.text }
$r = As-Owner @('recover') $code; Check 'the recovery code opens it' ($r.code -eq 0 -and $r.text -match 'opens on this computer from now on') $r.text
$r = As-Owner @('check'); Check 'and from then on it opens by itself again' ($r.code -eq 0 -and $r.text -match 'opens with windows: yes' -and $r.text -match '"chats": 1') $r.text
$r = As-Other @('recover') $code; Check 'the code also opens it for another account, as on another computer' ($r.code -eq 0) $r.text
$r = As-Other @('check'); Check 'which then needs no code' ($r.code -eq 0 -and $r.text -match '"chats": 1') $r.text
$r = As-Owner @('check'); Check 'and the first account still opens it too' ($r.code -eq 0) $r.text

"$bad wrong"; exit $bad
