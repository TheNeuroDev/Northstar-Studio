# Giving up administrator rights (desktop\tools\drop-admin.ps1): starts a real script the way the gateway starts itself again
# and asks it what it has. Works from a normal and from an administrator PowerShell; changes nothing on the PC.
#   powershell -File tests\drop_admin_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tool = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\desktop\tools\drop-admin.ps1'))
. $tool
$tmp = Join-Path $env:TEMP "ns-rights-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory $tmp | Out-Null
$own = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
try {
    [IO.File]::WriteAllText("$tmp\child.ps1", ". '$tool'`r`n" + @'
$had = [bool]$env:NORTHSTAR_WHO
Connect-WhoPipe
$id = [Security.Principal.WindowsIdentity]::GetCurrent()
$svc = [int](Get-CimInstance Win32_Service -Filter "Name='Schedule'").ProcessId
$sw = [Diagnostics.Stopwatch]::StartNew(); for ($i = 0; $i -lt 50; $i++) { $null = Get-ProcSid $svc }
$o = [ordered]@{ had = $had; left = [bool]$env:NORTHSTAR_WHO; pipe = [bool]$WhoPipe; user = $id.User.Value; elevated = (Test-IsElevated)
    admin = (New-Object Security.Principal.WindowsPrincipal($id)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    me = (Get-ProcSid $PID); none = (Get-ProcSid 999999); service = (Get-ProcSid $svc); direct = [string][NsRights]::SidOf($svc); ms = [int]($sw.ElapsedMilliseconds / 50) }
$sys = "$env:windir\ns-rights-test.txt"; try { [IO.File]::WriteAllText($sys, ''); $o.windows = $true; Remove-Item $sys } catch { $o.windows = $false }
$f = "$PSScriptRoot\by-child.txt"; [IO.File]::WriteAllText($f, 'x'); $o.owner = (Get-Acl $f).GetOwner([Security.Principal.SecurityIdentifier]).Value
[IO.File]::WriteAllText("$PSScriptRoot\out.json", ($o | ConvertTo-Json)); exit 7
'@)
    $code = Invoke-WithoutAdmin "$tmp\child.ps1"
    Check "a script starts again and its exit code comes back ($code $DropAdminError)" ($code -eq 7)
    $o = [IO.File]::ReadAllText("$tmp\out.json") | ConvertFrom-Json
    Check 'as the same user, without administrator rights' ($o.user -eq $own -and -not $o.admin -and -not $o.elevated)
    Check 'it cannot write in the Windows folder, and owns what it makes' (-not $o.windows -and $o.owner -eq $own)
    Check 'the pipe name is not passed on to programs it starts' ($o.had -and $o.pipe -and -not $o.left -and -not $env:NORTHSTAR_WHO)
    Check "its own processes have a user, a process that isn't there has none" ($o.me -eq $own -and $o.none -eq '')
    if (Test-IsElevated) { Check "a Windows service's user: unreadable directly, answered by the part with the rights ($($o.ms) ms)" ($o.direct -eq '' -and $o.service -eq 'S-1-5-18') }
    else { "  (not an administrator PowerShell: the answer about Windows services can only be checked from one; asked directly here: '$($o.direct)')" }
    # A script that dies at once, and one that never connects: no hang, $null and a reason.
    [IO.File]::WriteAllText("$tmp\dies.ps1", 'exit 9'); $r = Invoke-WithoutAdmin "$tmp\dies.ps1"
    Check "a script that ends at once is reported ($DropAdminError)" ($null -eq $r -and $DropAdminError -match 'ended at once')
    [IO.File]::WriteAllText("$tmp\mute.ps1", '[IO.File]::WriteAllText("$PSScriptRoot\mute.pid", "$PID"); Start-Sleep 60'); $r = Invoke-WithoutAdmin "$tmp\mute.ps1" 5
    $left = Get-Process -Id ([int](Get-Content "$tmp\mute.pid" -ErrorAction SilentlyContinue)) -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -eq 'powershell' }
    Check "a script that never answers is stopped ($DropAdminError)" ($null -eq $r -and $DropAdminError -match 'did not answer' -and -not $left)
    # The other half goes away: noticed once, own programs still read, no hang.
    [IO.File]::WriteAllText("$tmp\orphan.ps1", ". '$tool'`r`n`$b = [IO.MemoryStream]::new(); `$script:WhoPipe = @{ in = [IO.StreamReader]::new(`$b); out = [IO.StreamWriter]::new(`$b) }; `$b.Dispose(); `$a = Get-ProcSid 999999; if (`$a -eq '' -and `$WhoLost -and (Get-ProcSid `$PID)) { exit 0 }; exit 1")
    & powershell -NoProfile -ExecutionPolicy Bypass -File "$tmp\orphan.ps1" | Out-Null
    Check 'when the part with the rights is gone, that is known and your own programs are still read' ($LASTEXITCODE -eq 0)
    # It is there but never answers: end with 3, so gateway.ps1 starts it again.
    [IO.File]::WriteAllText("$tmp\stuck.ps1", ". '$tool'`r`n`$s = New-Object IO.Pipes.NamedPipeServerStream('ns-stuck-$PID', 'InOut', 1, 'Byte', 'Asynchronous', 4096, 4096); `$c = New-Object IO.Pipes.NamedPipeClientStream('.', 'ns-stuck-$PID', 'InOut', 'Asynchronous'); `$c.Connect(5000); `$s.WaitForConnection(); `$w = New-Object IO.StreamWriter(`$c); `$w.AutoFlush = `$true; `$script:WhoPipe = @{ in = (New-Object IO.StreamReader(`$c)); out = `$w }; `$null = Get-ProcSid 999999; exit 0")
    & powershell -NoProfile -ExecutionPolicy Bypass -File "$tmp\stuck.ps1" | Out-Null
    Check 'when it never answers, the script ends with 3 to be started again' ($LASTEXITCODE -eq 3)
    # Engines started by mode.ps1 while it has admin rights (an SSH login): the helper command line, with quotes and spaces in it.
    $root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\desktop')); $src = [IO.File]::ReadAllText("$root\mode.ps1")
    foreach ($n in 'Get-LowRightsCommand', 'Stop-Others') {
        $f = [Management.Automation.Language.Parser]::ParseInput($src, [ref]$null, [ref]$null).Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $n }, $true)
        . ([scriptblock]::Create($f.Extent.Text))
    }
    $odd = Join-Path $tmp "it's a dir"; New-Item -ItemType Directory $odd | Out-Null
    $r = Invoke-CimMethod Win32_Process Create -Arguments @{ CommandLine = (Get-LowRightsCommand "cmd.exe /c `"set A=1&& whoami /groups > `"$odd\who.txt`" 2>&1`"" $odd) }
    for ($i = 0; $i -lt 60 -and -not ((Test-Path "$odd\who.txt") -and (Get-Item "$odd\who.txt").Length); $i++) { Start-Sleep -Milliseconds 250 }
    Start-Sleep -Milliseconds 300; $who = [string](Get-Content "$odd\who.txt" -Raw -ErrorAction SilentlyContinue)
    Check 'an engine started through the helper runs, at medium rights, with its quotes intact' ($r.ReturnValue -eq 0 -and $who -match 'S-1-16-8192' -and $who -notmatch 'S-1-16-12288')
    Check 'mode.ps1 uses the helper when it has admin rights' ($src -match 'if \(Test-ModeElevated\) \{ \$cim\.CommandLine = Get-LowRightsCommand')
    # An engine that can't be stopped is reported, not called gone.
    function Stop-MagnitudeModel { }; function Fail($m) { throw $m }; function Stop-Process { }; function Wait-Process { }
    function Get-Engine($n) { if ($n -eq 'llm') { return Get-Process -Id $PID } }
    $said = ''; try { Stop-Others @('magnitude') } catch { $said = "$_" }
    Check "an engine that is still there after stopping is reported" ($said -match 'still running and could not be stopped')
    Remove-Item function:Stop-Process, function:Wait-Process
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "drop_admin_test: $fails FAILED"; exit 1 } else { Write-Host 'drop_admin_test: all passed'; exit 0 }
