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
function Go($name, $user, $how, $do, $file, $scope = 'CurrentUser') {
    $a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\p.ps1 $do $d\$file $scope"; $t = "probe-$([guid]::NewGuid().ToString('N').Substring(0,6))"
    if ($how -eq 'password') { Register-ScheduledTask $t -Action $a -User $user -Password $pw -RunLevel Highest | Out-Null } elseif ($how -eq 'system') { Register-ScheduledTask $t -Action $a -User 'SYSTEM' | Out-Null } else { Register-ScheduledTask $t -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType S4U -RunLevel Highest) | Out-Null }
    Remove-Item "$d\$file.$do.$scope.txt" -ErrorAction SilentlyContinue; Start-ScheduledTask $t
    for ($i = 0; $i -lt 60 -and -not (Test-Path "$d\$file.$do.$scope.txt"); $i++) { Start-Sleep -Milliseconds 500 }; Start-Sleep -Milliseconds 300
    "{0,-70} {1}" -f $name, (Get-Content "$d\$file.$do.$scope.txt" -ErrorAction SilentlyContinue); Unregister-ScheduledTask $t -Confirm:$false
}
"Windows: $([Environment]::OSVersion.Version)  TPM: $((Get-Tpm -ErrorAction SilentlyContinue | Select-Object TpmPresent, TpmReady | Out-String).Trim() -replace '\s+', ' ')"
Go 'signed in with the password: make a key' $u password make a.bin
Go 'signed in with the password: open it' $u password open a.bin
Go 'S4U: open the key made with the password' $u s4u open a.bin
Go 'S4U: make a key' $u s4u make b.bin
Go 'S4U: open the one made in S4U' $u s4u open b.bin
Go 'signed in with the password: open the one made in S4U' $u password open b.bin
Start-Sleep 5; Go 'S4U again: open the key made with the password' $u s4u open a.bin
$me = $env:USERNAME
& powershell -NoProfile -ExecutionPolicy Bypass -File "$d\p.ps1" make "$d\c.bin"; "this session makes a key: $(Get-Content "$d\c.bin.make.CurrentUser.txt")"
Go "S4U as $me, who is signed in: open it" $me s4u open c.bin
Go 'another account: open the key of the first' $me s4u open a.bin
Go 'whole-computer key, made in S4U' $u s4u make m.bin LocalMachine
Go 'whole-computer key, opened by ANOTHER account' $me s4u open m.bin LocalMachine
# Restarting the service that keeps keys is not possible here; the nearest: the account's sessions are gone and its profile unloaded.
quser 2>&1 | Out-String
foreach ($p in 'Microsoft Platform Crypto Provider', 'Microsoft Software Key Storage Provider') {
    try { $k = [Security.Cryptography.CngKeyCreationParameters]::new(); $k.Provider = [Security.Cryptography.CngProvider]::new($p); $k.KeyCreationOptions = 'MachineKey, OverwriteExistingKey'; $x = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::Rsa, 'ns-probe', $k); "$p, machine key: made ($($x.KeySize) bits)"; $x.Delete() } catch { "$p, machine key: FAILED $($_.Exception.InnerException.Message) $($_.Exception.Message)" }
}
