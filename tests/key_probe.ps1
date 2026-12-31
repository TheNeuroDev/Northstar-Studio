# TEMPORARY: can a task that starts before anyone signs in (S4U, as Northstar's) open a key that Windows keeps for the account?
$ErrorActionPreference = 'Continue'; $d = 'C:\ns-key'; New-Item -ItemType Directory -Force $d | Out-Null; icacls $d /grant '*S-1-1-0:(OI)(CI)F' | Out-Null
$pw = 'Pr0be!' + [guid]::NewGuid().ToString('N').Substring(0, 12); $u = 'nsprobe'
New-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $u; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $u -ErrorAction SilentlyContinue
@'
param($do, $file, $scope = 'CurrentUser')
Add-Type -AssemblyName System.Security; $o = "$file.$do.$scope.txt"
try {
    if ($do -like 'make*') { [IO.File]::WriteAllBytes($file, [Security.Cryptography.ProtectedData]::Protect([Text.Encoding]::UTF8.GetBytes('the key'), $null, $scope)); $r = 'made' }
    else { $r = 'opened: ' + [Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($file), $null, $scope)) }
} catch { $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }; $r = 'FAILED: 0x{0:X8} {1}' -f $e.HResult, $e.Message }
"$r   (as $env:USERNAME, session $([Diagnostics.Process]::GetCurrentProcess().SessionId), profile $env:USERPROFILE)" | Set-Content $o
'@ | Set-Content "$d\p.ps1"
# An account can only make such a task for itself, so the account makes them, signed in with its password. Then it is signed out.
@'
$d = 'C:\ns-key'; try {
foreach ($x in 'open-a.bin', 'make-b.bin', 'open-b.bin') { $do, $f = $x -split '-'
  $a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\p.ps1 $do $d\$f"
  Register-ScheduledTask "s4u-$x" -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) -ErrorAction Stop | Out-Null }
'made' } catch { "$_" } finally { 'end' } *>&1 | Set-Content "$d\tasks.txt"
'@ | Set-Content "$d\t.ps1"
function WaitFor($f) { for ($i = 0; $i -lt 80 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 500 }; Start-Sleep -Milliseconds 500 }
function Go($name, $how, $do, $file) {
    $o = "$d\$file.$do.CurrentUser.txt"; Remove-Item $o -ErrorAction SilentlyContinue
    if ($how -eq 's4u') { Start-ScheduledTask "s4u-$do-$file" }
    else { $t = "pw-$([guid]::NewGuid().ToString('N').Substring(0,6))"; Register-ScheduledTask $t -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\p.ps1 $do $d\$file") -User $u -Password $pw -RunLevel Highest | Out-Null; Start-ScheduledTask $t }
    WaitFor $o; "{0,-70} {1}" -f $name, "$(Get-Content $o -ErrorAction SilentlyContinue)"
    if ($t) { Unregister-ScheduledTask $t -Confirm:$false }
}
function Sessions { @(Get-CimInstance Win32_LoggedOnUser | Where-Object { $_.Antecedent.Name -eq $u }).Count }
"Windows: $([Environment]::OSVersion.Version)  TPM: $((Get-Tpm -ErrorAction SilentlyContinue | Select-Object TpmPresent, TpmReady | Out-String).Trim() -replace '\s+', ' ')"
Go 'signed in with the password: make a key' password make a.bin
$t = 'maketasks'; Register-ScheduledTask $t -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\t.ps1") -User $u -Password $pw -RunLevel Highest | Out-Null; Start-ScheduledTask $t; WaitFor "$d\tasks.txt"; "tasks: $(Get-Content "$d\tasks.txt")"; Unregister-ScheduledTask $t -Confirm:$false
for ($i = 0; $i -lt 60 -and (Sessions); $i++) { Start-Sleep 1 }; "sessions of the account left: $(Sessions)"
Go 'S4U, nobody signed in: open the key made with the password' s4u open a.bin
Go 'S4U: make a key' s4u make b.bin
Go 'S4U: open the one made in S4U' s4u open b.bin
Go 'signed in with the password: open the one made in S4U' password open b.bin
"now the password is changed by an administrator (Windows can't open the key after that without the old one)"
$pw = 'N3w!' + [guid]::NewGuid().ToString('N').Substring(0, 12); Set-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force)
Go 'S4U after that' s4u open a.bin
Go 'new password after that' password open a.bin
& powershell -NoProfile -ExecutionPolicy Bypass -File "$d\p.ps1" open "$d\a.bin"; "another account, an administrator: $(Get-Content "$d\a.bin.open.CurrentUser.txt")"
