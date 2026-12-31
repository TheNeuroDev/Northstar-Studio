# TEMPORARY: can a task that starts before anyone signs in (S4U, as Northstar's) open a key that Windows keeps for the account?
$ErrorActionPreference = 'Continue'; $d = 'C:\ns-key'; New-Item -ItemType Directory -Force $d | Out-Null; icacls $d /grant '*S-1-1-0:(OI)(CI)F' | Out-Null
$pw = 'Pr0be!' + [guid]::NewGuid().ToString('N').Substring(0, 12); $u = 'nsprobe'
New-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $u; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $u -ErrorAction SilentlyContinue
@'
param($do, $file)
Add-Type -AssemblyName System.Security; $o = "$file.$do.CurrentUser.txt"; $P = [Security.Cryptography.ProtectedData]; $soft = [Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
function Why($e) { $e = $e.Exception; while ($e.InnerException) { $e = $e.InnerException }; 'FAILED: 0x{0:X8} {1}' -f $e.HResult, $e.Message }
try {
    switch ($do) {
        'make' { [IO.File]::WriteAllBytes($file, $P::Protect([Text.Encoding]::UTF8.GetBytes('the key'), $null, 'CurrentUser')); $r = 'made' }
        'open' { $r = 'opened: ' + [Text.Encoding]::UTF8.GetString($P::Unprotect([IO.File]::ReadAllBytes($file), $null, 'CurrentUser')) }
        'hold' { Start-Sleep 25; $r = 'was signed in for 25 seconds' }
        'watch' { $l = @(); $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt 70) { $x = try { $null = $P::Unprotect([IO.File]::ReadAllBytes("$file"), $null, 'CurrentUser'); 'opens' } catch { 'no' }; if ($l.Count -eq 0 -or $l[-1] -notlike "*$x") { $l += "$([int]$t.Elapsed.TotalSeconds)s $x" }; Start-Sleep 1 }; $r = $l -join ', ' }
        'cngmake' {
            $k = [Security.Cryptography.CngKeyCreationParameters]::new(); $k.Provider = $soft; $k.KeyCreationOptions = 'MachineKey, OverwriteExistingKey'
            $sd = [Security.AccessControl.RawSecurityDescriptor]::new("D:P(A;;GA;;;$([Security.Principal.WindowsIdentity]::GetCurrent().User))(A;;GA;;;SY)"); $b = New-Object byte[] $sd.BinaryLength; $sd.GetBinaryForm($b, 0)
            $k.Parameters.Add([Security.Cryptography.CngProperty]::new('Security Descr', $b, [Security.Cryptography.CngPropertyOptions]4)); $k.Parameters.Add([Security.Cryptography.CngProperty]::new('Length', [BitConverter]::GetBytes(2048), 'None'))
            $c = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::Rsa, 'ns-probe-key', $k); $rsa = [Security.Cryptography.RSACng]::new($c)
            [IO.File]::WriteAllBytes($file, $rsa.Encrypt([Text.Encoding]::UTF8.GetBytes('the key'), [Security.Cryptography.RSAEncryptionPadding]::OaepSHA256)); $r = 'made' }
        'cngopen' { $c = [Security.Cryptography.CngKey]::Open('ns-probe-key', $soft, 'MachineKey'); $r = 'opened: ' + [Text.Encoding]::UTF8.GetString([Security.Cryptography.RSACng]::new($c).Decrypt([IO.File]::ReadAllBytes($file), [Security.Cryptography.RSAEncryptionPadding]::OaepSHA256)) }
    }
} catch { $r = Why $_ }
"$r   (as $env:USERNAME, session $([Diagnostics.Process]::GetCurrentProcess().SessionId))" | Set-Content $o
'@ | Set-Content "$d\p.ps1"
# An account can only make such a task for itself, so the account makes them, signed in with its password. Then it is signed out.
@'
$d = 'C:\ns-key'; try {
foreach ($x in 'open-a.bin', 'watch-a.bin', 'cngopen-c.bin', 'cngmake-e.bin') { $do, $f = $x -split '-'
  $a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\p.ps1 $do $d\$f"
  Register-ScheduledTask "s4u-$x" -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) -ErrorAction Stop | Out-Null }
'made' } catch { "$_" } finally { 'end' } *>&1 | Set-Content "$d\tasks.txt"
'@ | Set-Content "$d\t.ps1"
function WaitFor($f) { for ($i = 0; $i -lt 180 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 500 }; Start-Sleep -Milliseconds 500 }
function Go($name, $how, $do, $file) {
    $o = "$d\$file.$do.CurrentUser.txt"; Remove-Item $o -ErrorAction SilentlyContinue
    $t = $null; if ($how -eq 's4u') { Start-ScheduledTask "s4u-$do-$file" }
    else { $t = "pw-$([guid]::NewGuid().ToString('N').Substring(0,6))"; Register-ScheduledTask $t -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\p.ps1 $do $d\$file") -User $u -Password $pw -RunLevel Highest | Out-Null; Start-ScheduledTask $t }
    WaitFor $o; "{0,-70} {1}" -f $name, "$(Get-Content $o -ErrorAction SilentlyContinue)"
    if ($t) { Unregister-ScheduledTask $t -Confirm:$false }
}
function Sessions { @(Get-CimInstance Win32_LoggedOnUser | Where-Object { $_.Antecedent.Name -eq $u }).Count }
"Windows: $([Environment]::OSVersion.Version)  TPM: $((Get-Tpm -ErrorAction SilentlyContinue | Select-Object TpmPresent, TpmReady | Out-String).Trim() -replace '\s+', ' ')"
Go 'signed in with the password: make a key' password make a.bin
$t = 'maketasks'; Register-ScheduledTask $t -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\t.ps1") -User $u -Password $pw -RunLevel Highest | Out-Null; Start-ScheduledTask $t; WaitFor "$d\tasks.txt"; "tasks: $(Get-Content "$d\tasks.txt")"; Unregister-ScheduledTask $t -Confirm:$false
Go 'a key of the computer, for this account only: made signed in' password cngmake c.bin
Start-Sleep 5; "sessions of the account left: $(Sessions)"
Go 'before sign-in: the key Windows keeps for the account' s4u open a.bin
Go 'before sign-in: the key of the computer' s4u cngopen c.bin
Remove-Item "$d\a.bin.watch.CurrentUser.txt" -ErrorAction SilentlyContinue; Start-ScheduledTask 's4u-watch-a.bin'; Start-Sleep 20
Go 'the account signs in, while a program from before runs' password hold a.bin
WaitFor "$d\a.bin.watch.CurrentUser.txt"; "that program saw: $(Get-Content "$d\a.bin.watch.CurrentUser.txt")"
& powershell -NoProfile -ExecutionPolicy Bypass -File "$d\p.ps1" cngopen "$d\c.bin"; "the key of the computer, another account (an administrator): $(Get-Content "$d\c.bin.cngopen.CurrentUser.txt")"
Go 'before sign-in: make a key of the computer' s4u cngmake e.bin
$pw = 'N3w!' + [guid]::NewGuid().ToString('N').Substring(0, 12); Set-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force)
Go 'password reset by an administrator: the key Windows keeps' password open a.bin
Go 'password reset by an administrator: the key of the computer' password cngopen e.bin
