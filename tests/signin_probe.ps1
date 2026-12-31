# TEMPORARY: after a real sign-in (a remote desktop session to this same computer), who can open what Windows keeps for the account?
$ErrorActionPreference = 'Continue'; $d = 'C:\ns-si'; New-Item -ItemType Directory -Force $d | Out-Null; icacls $d /grant '*S-1-1-0:(OI)(CI)F' | Out-Null
$u = 'nssi'; $pw = 'Pr0be!' + [guid]::NewGuid().ToString('N').Substring(0, 12)
New-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $u; Add-LocalGroupMember -SID 'S-1-5-32-555' -Member $u
@'
param($do, $name)
Add-Type -AssemblyName System.Security; $d = 'C:\ns-si'; $f = "$d\key.bin"; $P = [Security.Cryptography.ProtectedData]
try { switch ($do) {
    'make' { [IO.File]::WriteAllBytes($f, $P::Protect([byte[]](1..32), $null, 'CurrentUser')); foreach ($x in 'S4U open', 'Interactive open', 'S4U seal', 'Interactive open2', 'S4U ask') { $k, $w = $x -split ' '; Register-ScheduledTask "si-$k-$w" -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File $d\p.ps1 $w $k-$w") -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType $k -RunLevel Highest) -ErrorAction Stop | Out-Null }; $r = 'made' }
    'seal' { $b = $P::Protect([byte[]](1..32), $null, 'CurrentUser'); [IO.File]::WriteAllBytes("$d\key2.bin", $b); $r = "sealed, and opened again $($P::Unprotect($b, $null, 'CurrentUser').Length) bytes" }
    'open2' { $r = "opened what S4U sealed: $($P::Unprotect([IO.File]::ReadAllBytes("$d\key2.bin"), $null, 'CurrentUser').Length) bytes" }
    'ask' { Register-ScheduledTask 'si-asked' -Force -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File $d\p.ps1 open asked") -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive) -ErrorAction Stop | Out-Null; $t = [Diagnostics.Stopwatch]::StartNew(); Remove-Item "$d\asked.txt" -ErrorAction SilentlyContinue; Start-ScheduledTask 'si-asked'; while ($t.Elapsed.TotalSeconds -lt 12 -and -not (Test-Path "$d\asked.txt")) { Start-Sleep -Milliseconds 100 }; $i = Get-ScheduledTaskInfo 'si-asked'; Start-Sleep -Milliseconds 300; $r = "asked the session: '$(Get-Content "$d\asked.txt" -ErrorAction SilentlyContinue)' after $([int]$t.Elapsed.TotalMilliseconds) ms, result 0x$('{0:X}' -f $i.LastTaskResult)" }
    'open' { $r = "opened $($P::Unprotect([IO.File]::ReadAllBytes($f), $null, 'CurrentUser').Length) bytes" }
} } catch { $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }; $r = 'FAILED: 0x{0:X8} {1}' -f $e.HResult, $e.Message }
"$r (session $([Diagnostics.Process]::GetCurrentProcess().SessionId))" | Set-Content "$d\$name.txt"
'@ | Set-Content "$d\p.ps1"
function See($name, $file, [scriptblock]$go) { Remove-Item "$d\$file.txt" -ErrorAction SilentlyContinue; & $go; for ($i = 0; $i -lt 40 -and -not (Test-Path "$d\$file.txt"); $i++) { Start-Sleep -Milliseconds 500 }; Start-Sleep -Milliseconds 300; "{0,-55} {1}" -f $name, "$(Get-Content "$d\$file.txt" -ErrorAction SilentlyContinue)" }
See 'make' 'm' { Register-ScheduledTask 'si-m' -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File $d\p.ps1 make m") -User $u -Password $pw -RunLevel Highest | Out-Null; Start-ScheduledTask 'si-m' }
function All($when) { foreach ($x in @('a task like Northstar''s opens it', 'S4U-open'), @('it seals and opens', 'S4U-seal'), @('a task in the session opens it', 'Interactive-open'), @('and what S4U sealed', 'Interactive-open2'), @('S4U asks the session', 'S4U-ask')) { See "$when | $($x[0])" $x[1] { Start-ScheduledTask "si-$($x[1])" } } }
Start-Sleep 5
All 'before the sign-in'
Set-ItemProperty 'HKLM:\System\CurrentControlSet\Control\Terminal Server' fDenyTSConnections 0; Set-ItemProperty 'HKLM:\System\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp' UserAuthentication 0
Start-Service TermService; New-Item 'HKCU:\Software\Microsoft\Terminal Server Client' -Force | Out-Null; Set-ItemProperty 'HKCU:\Software\Microsoft\Terminal Server Client' AuthenticationLevelOverride 0
cmdkey /generic:TERMSRV/127.0.0.2 /user:$u /pass:$pw | Out-Null
Start-Process mstsc.exe '/v:127.0.0.2 /w:800 /h:600'
for ($i = 0; $i -lt 60; $i++) { Start-Sleep 2; $q = (quser 2>&1 | Out-String); if ($q -match $u) { break } }; $q
Start-Sleep 25
All 'signed in'
Get-Process mstsc -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 5; quser 2>&1 | Out-String
All 'disconnected'
$id = ([regex]::Match((quser 2>&1 | Out-String), "$u\s+(?:\S+\s+)?(\d+)")).Groups[1].Value; if ($id) { logoff $id }; Start-Sleep 8; quser 2>&1 | Out-String
All 'signed out'
