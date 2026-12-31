# The measuring kit finds Northstar's programs (northstar_processes.ps1), also from an account that may not look into them:
# the gateway by its own number, a program from Northstar's folder with the cmd.exe that keeps its log, and what that one
# started; never someone else's. No desktop, no GPU. On GitHub's throwaway machine it also asks from a second account.
$ErrorActionPreference = 'Stop'; $script:bad = 0
function Check($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
. (Join-Path $PSScriptRoot 'scratch_gateway.ps1'); . (Join-Path $PSScriptRoot 'northstar_processes.ps1')
$g = $null; $mine = @(); $dir = ''
try {
    $g = Start-ScratchGateway 'rest'; if (-not $g.up) { throw $g.why }
    $me = [int](Invoke-RestMethod -UseBasicParsing "$($g.base)/gw/health").pid
    Check ($me -eq $g.proc.Id) 'the gateway says which process it is' "$me, started as $($g.proc.Id)"
    # A program in Northstar's folder, started the way mode.ps1 starts an engine, which starts one from outside that folder.
    New-Item -ItemType Directory -Force "$($g.root)\sd" | Out-Null; Copy-Item "$env:SystemRoot\System32\cmd.exe" "$($g.root)\sd\ns-engine.exe"
    $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd.exe /c `"`"$($g.root)\sd\ns-engine.exe`" /c ping -n 120 127.0.0.1 > `"$($g.tmp)\engine.txt`" 2>&1`"" }; $mine += [int]$r.ProcessId
    $other = Start-Process powershell.exe '-NoProfile -Command Start-Sleep 120' -WindowStyle Hidden -PassThru; $mine += $other.Id; Start-Sleep -Seconds 3
    $p = Get-NorthstarPids $g.root $me; $names = (@($p.Values) | Sort-Object) -join ' '
    Check ($p[$me] -eq 'powershell.exe' -and $names -match 'ns-engine\.exe' -and $names -match 'ping\.exe' -and $p[[int]$r.ProcessId] -eq 'cmd.exe') 'it finds the gateway, an engine, its cmd.exe and what it started' $names
    Check (-not $p.ContainsKey($other.Id) -and -not $p.ContainsKey($PID)) 'and no other PowerShell, nor itself' $names
    Check (-not (Get-NorthstarPids $g.root 0).Count) 'a gateway that does not say its number gives nothing, not a guess'
    $u = Get-NorthstarUse $p; Check ($u.n -eq $p.Count -and $u.mb -gt 20 -and $u.ticks[$me] -gt 0) "their memory and processor time ($([Math]::Round($u.mb)) MB)" "$($u.n) of $($p.Count), $($u.mb) MB"
    if ($env:GITHUB_ACTIONS) {
        $dir = 'C:\ns-rest'; New-Item -ItemType Directory -Force $dir | Out-Null; & icacls $dir /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null; Copy-Item (Join-Path $PSScriptRoot 'northstar_processes.ps1') $dir
        $pw = ConvertTo-SecureString ('Aa1!' + [guid]::NewGuid().ToString('N')) -AsPlainText -Force; New-LocalUser nsrest -Password $pw | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member nsrest -ErrorAction SilentlyContinue
        [IO.File]::WriteAllText("$dir\ask.ps1", ". $dir\northstar_processes.ps1; `$p = Get-NorthstarPids '$($g.root)' $me; `$u = Get-NorthstarUse `$p; `$c = Get-CimInstance Win32_Process -Filter 'ProcessId=$me'`r`n" +
            "@{ names = (@(`$p.Values) | Sort-Object) -join ' '; n = `$u.n; mb = `$u.mb; ticks = `$u.ticks[$me]; hidden = -not `$c.CommandLine } | ConvertTo-Json | Set-Content $dir\said.json")
        $q = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $dir\ask.ps1" -Credential (New-Object Management.Automation.PSCredential("$env:COMPUTERNAME\nsrest", $pw)) -WorkingDirectory $dir -RedirectStandardError "$dir\err.txt" -RedirectStandardOutput "$dir\out.txt" -PassThru; $null = $q.Handle
        if (-not $q.WaitForExit(90000)) { $q.Kill() }; $said = if (Test-Path "$dir\said.json") { Get-Content "$dir\said.json" -Raw | ConvertFrom-Json }
        Check ($said.hidden) 'a second account may not see the gateway''s command line' (Get-Content "$dir\err.txt" -Raw)
        Check ($said.names -eq $names -and $said.n -eq $p.Count) 'and still finds the same programs' "$($said.names) / $names"
        Check ($said.mb -gt 20 -and $said.ticks -gt 0) "with their memory and processor time ($([Math]::Round([double]$said.mb)) MB)"
    } else { '  (asking from a second account is checked on GitHub only: it makes a Windows account)' }
} catch { "  FAIL $($_.Exception.Message)"; $script:bad++ } finally {
    foreach ($i in $mine) { cmd /c "taskkill /PID $i /T /F >nul 2>&1" }   # only the ones started here
    if ($dir) { Remove-LocalUser nsrest -ErrorAction SilentlyContinue; Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue }
    Stop-ScratchGateway $g
}
if ($script:bad) { "$script:bad FAILED"; exit 1 }; 'all ok'; exit 0
