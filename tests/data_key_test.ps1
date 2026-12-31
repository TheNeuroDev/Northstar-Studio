# Who can open Northstar's store on a real Windows: the account it belongs to, nobody else, and whoever has the recovery code. And what
# happens when Northstar starts before anyone has signed in. Makes an account of its own, so it is only for GitHub's machines.
# Everything in it is made up.
param([string]$Exe, [string]$Unit = '')   # -Unit: the program's own tests, for the way of the security chip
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
Start-Sleep 5
$r = Before-SignIn
if ($chip) { Check 'before anyone has signed in the chip opens it' ($r.code -eq 0 -and $r.text -match 'opens with windows: no') $r.text }
else { Check 'before anyone has signed in, and with no chip, it stays locked and says why' ($r.code -eq 1 -and $r.text -match 'normal before anyone has signed in') $r.text }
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

# The security chip. GitHub's machines have none, so Windows' own software stands in for it: the same calls, the same rights on the key.
if ($Unit) {
    Copy-Item (Resolve-Path $Unit).Path "$d\unit.exe"
    $p2 = 'Pl4in!' + [guid]::NewGuid().ToString('N').Substring(0, 12); $plain = 'nsplain'
    New-LocalUser $plain -Password (ConvertTo-SecureString $p2 -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $plain -ErrorAction SilentlyContinue
    @'
param($do, $name)
$env:NS_CHIP = $do; $env:NS_CHIP_FILE = 'C:\ns-key\chip.bin'; $env:TEMP = 'C:\ns-key'; $env:TMP = 'C:\ns-key'
$t = (& C:\ns-key\unit.exe --ignored --exact data::key_test::the_way_of_the_chip --nocapture 2>&1 | Out-String); $c = $LASTEXITCODE
[IO.File]::WriteAllText("C:\ns-key\$name.tmp", "$c`n$t"); Move-Item -Force "C:\ns-key\$name.tmp" "C:\ns-key\$name.out"
'@ | Set-Content "$d\chip.ps1"
    # As the owner, signed in, or as an ordinary account without any rights of an administrator.
    function Chip($do, $who = $u, $word = $pw) {
        $n = "c$([guid]::NewGuid().ToString('N').Substring(0, 8))"
        Start-Process powershell.exe -Credential (New-Object PSCredential $who, (ConvertTo-SecureString $word -AsPlainText -Force)) -WorkingDirectory C:\ -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$d\chip.ps1", $do, $n
        return Wait-Out $n
    }
    $r = Chip 'seal'; Check 'chip: its account seals the key' ($r.code -eq 0 -and $r.text -match '1 passed') $r.text
    $r = Chip 'open'; Check 'chip: and opens it' ($r.code -eq 0 -and $r.text -match '1 passed') $r.text
    $r = Chip 'refused' $plain $p2; Check 'chip: a second, ordinary account of this computer can''t' ($r.code -eq 0 -and $r.text -match 'refused: 0x') $r.text
    $r = Chip 'seal-as-owner' $plain $p2; Check 'chip: nor does it get in by asking under the owner''s name' ($r.code -eq 0 -and $r.text -match 'refused: 0x') $r.text
    $r = Chip 'foreign'; Check 'chip: a key that others may use too is replaced, not used' ($r.code -eq 0 -and $r.text -match '1 passed') $r.text
    $r = Chip 'refused' $plain $p2; Check 'chip: and the new one is closed to them' ($r.code -eq 0 -and $r.text -match 'refused: 0x') $r.text
    $r = Chip 'lost'; Check 'chip: one that lost its key gets a new one' ($r.code -eq 0 -and $r.text -match '1 passed') $r.text
    # And before anyone has signed in.
    Start-Sleep 5; Copy-Item "$d\chip.ps1" "$d\as.ps1" -Force; $t = Get-Content "$d\as.ps1" -Raw; Set-Content "$d\as.ps1" ($t -replace 'param\(\$do, \$name\)', "param(`$name); `$do = 'open'")
    Remove-Item "$d\before.out" -ErrorAction SilentlyContinue; Start-ScheduledTask 'ns-before'; $r = Wait-Out 'before'
    Check 'chip: it opens before anyone has signed in' ($r.code -eq 0 -and $r.text -match '1 passed') $r.text
}
"$bad wrong"; exit $bad
