# The parts of Northstar that are still being installed while you use the page. Dot-sourced by gateway.ps1.
# scripts\install.ps1 (or Add on the page) writes down what is wanted; tools\install-state.ps1 says where and how. The gateway
# starts the installer for it, tools\install-parts.ps1, and starts it again when it was cut off (this PC was switched off).
# It runs outside the gateway's task, so it goes on when the gateway restarts.
#   /gw/status install    null = nothing going on, else {parts: [{key, label, state, text, done, total, error, again}], ready}
#                         again: 'page' = Try again works here, 'line' = only the install line can (it needs an administrator)
#   POST /gw/install {key, do}   do: add (also: try again) | skip (leave a waiting or failed part out)
. "$Root\tools\install-state.ps1"
$InstallNow = @{ at = [DateTime]::MinValue; parts = [ordered]@{}; started = @{}; tries = @{}; task = $false; taskAt = [DateTime]::MinValue }

function Read-Install {
    $new = [ordered]@{}
    if ([IO.Directory]::Exists($InstallDir)) { foreach ($k in $InstallParts.Keys) { $p = Get-InstallPart $k; if ($p) { $new[$k] = $p } } }
    foreach ($k in $new.Keys) {   # just finished: what is on the disk counts from now on
        $was = $InstallNow.parts[$k]
        if ($new[$k]['state'] -eq 'ok' -and $was -and $was['state'] -ne 'ok') {
            $InstalledCache.at = [DateTime]::MinValue; $InstallNow.tries.Clear(); Log "install: $k is in"
            if ($k -eq 'code') { try { Update-OcModels } catch { Log "model list for Code: $_" } }
        }
    }
    $InstallNow.parts = $new; $InstallNow.at = Get-Date
}
# waiting | running | failed, or '' when the part is in, left out or was never asked for.
function Install-Pending($key) { $p = $InstallNow.parts[$key]; if ($p -and $p['state'] -in 'waiting', 'running', 'failed') { return [string]$p['state'] }; return '' }
# Is Code's own installer still there? Asked of Windows at most every 20 s (it takes a moment, and every page waits).
function Install-CanRunCode {
    if (((Get-Date) - $InstallNow.taskAt).TotalSeconds -ge 20) { $InstallNow.task = [bool](Get-ScheduledTask -TaskName $InstallTask -ErrorAction SilentlyContinue); $InstallNow.taskAt = Get-Date }
    return $InstallNow.task
}
function Start-Installer($kind) {
    if ($kind -eq 'code') { Start-ScheduledTask -TaskName $InstallTask; return }
    $cmd = "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Root\tools\install-parts.ps1`""
    $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $Root }
    if ($r.ReturnValue -ne 0) { throw "Windows did not start the installer (error $($r.ReturnValue))" }
}
function Tick-Install {
    $busy = @($InstallNow.parts.Values | Where-Object { $_['state'] -in 'waiting', 'running' }).Count
    if (((Get-Date) - $InstallNow.at).TotalSeconds -lt $(if ($busy) { 1.5 } else { 10 })) { return }
    Read-Install
    foreach ($kind in 'parts', 'code') {
        $open = @($InstallNow.parts.Keys | Where-Object { ($_ -eq 'code') -eq ($kind -eq 'code') -and $InstallNow.parts[$_]['state'] -in 'waiting', 'running' })
        if (-not $open.Count -or (Test-Installer $kind)) { continue }
        # Time to begin: Code's is started by the installer itself, after this gateway answered.
        $last = $InstallNow.started[$kind]; if (-not $last) { $InstallNow.started[$kind] = $last = if ($kind -eq 'code') { Get-Date } else { [DateTime]::MinValue } }
        if (((Get-Date) - $last).TotalSeconds -lt $(if ($kind -eq 'code') { 60 } else { 15 })) { continue }
        $InstallNow.started[$kind] = Get-Date; $n = $InstallNow.tries[$kind] = 1 + [int]$InstallNow.tries[$kind]
        $why = ''
        if ($n -gt 3) { $why = "Its installer stopped by itself three times. $Root\logs\install-$kind.log may say why." }
        elseif ($kind -eq 'code' -and -not (Install-CanRunCode)) { $why = 'It was cut off before it was done.' }
        else { try { Start-Installer $kind; Log "install: started for $($open -join ', ')" } catch { $why = "$($_.Exception.Message)" } }
        if ($why) { foreach ($k in $open) { Set-InstallPart $k 'failed' '' 0 0 $why }; $InstallNow.tries[$kind] = 0; Log "install: $($open -join ', ') failed: $why"; Read-Install }
    }
}
function Install-Brief {
    $list = New-Object System.Collections.ArrayList; $ready = 0
    foreach ($k in $InstallNow.parts.Keys) {
        $p = $InstallNow.parts[$k]; if ($p['state'] -eq 'ok') { $ready++ }; if (-not (Install-Pending $k)) { continue }
        [void]$list.Add([ordered]@{ key = $k; label = $InstallParts[$k]; state = [string]$p['state']; text = [string]$p['text']; done = [long]$p['done']; total = [long]$p['total']; error = [string]$p['error']
                                    again = $(if ($p['state'] -eq 'failed' -and $k -eq 'code' -and -not (Install-CanRunCode)) { 'line' } else { 'page' }) })
    }
    if (-not $list.Count) { return $null }
    return [ordered]@{ parts = $list.ToArray(); ready = $ready }
}
# One line for the loading screen's star (Send-Page): "Installing Voice: torch, 43%". '' when nothing is being installed.
function Install-Line {
    foreach ($k in $InstallNow.parts.Keys) {
        $p = $InstallNow.parts[$k]; if ($p['state'] -ne 'running') { continue }
        return "Installing $($InstallParts[$k])$(if ($p['text']) { ": $($p['text'])" })$(if ([long]$p['total'] -gt 0) { ", $([int][Math]::Floor(100 * $p['done'] / $p['total']))%" })"
    }
    return ''
}
# Something was asked of an engine that is still being installed: the page keeps the request and asks again (409), or hears
# why it can't work (503). $true = answered.
function Send-InstallWait($ctx, $engine) {
    $need = switch ($engine) { 'talk' { 'llm', 'voice' } 'code' { 'llm', 'code' } 'freefall' { 'llm' } default { $engine } }
    foreach ($k in @($need)) {
        $s = Install-Pending $k; if (-not $s) { continue }
        if ($s -eq 'failed') { Send-Json $ctx 503 @{ error = "$($InstallParts[$k]) could not be installed: $($InstallNow.parts[$k]['error'])" } }
        else { Send-Json $ctx 409 @{ error = 'installing'; part = $k } }
        return $true
    }
    return $false
}
function Handle-Install($ctx, $m, $path) {
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx; $k = if ($data -is [System.Collections.IDictionary]) { [string]$data['key'] } else { '' }; $do = if ($k) { [string]$data['do'] } else { '' }
    if (-not $InstallParts.Contains($k) -or $do -notin 'add', 'skip') { Send-Json $ctx 400 @{ error = 'key and do (add or skip) are needed.' }; return $true }
    Read-Install; $s = Install-Pending $k; $kind = if ($k -eq 'code') { 'code' } else { 'parts' }
    if ($do -eq 'skip') {
        if ($s -eq 'running' -and (Test-Installer $kind)) { Send-Json $ctx 409 @{ error = "$($InstallParts[$k]) is being installed right now. Let it finish, then remove it." }; return $true }
        if ($s) { Set-InstallPart $k 'off'; Log "install: $k left out" }
    } elseif ($s -notin 'waiting', 'running') {
        if ($k -eq 'code' -and -not (Install-CanRunCode)) { Send-Json $ctx 409 @{ error = 'Code makes a Windows account for its agent, which needs an administrator. Paste the install line from the Northstar GitHub page again.' }; return $true }
        Set-InstallPart $k 'waiting'; $InstallNow.tries.Clear(); $InstallNow.started[$kind] = [DateTime]::MinValue; Log "install: $k added"
    }
    $InstallNow.at = [DateTime]::MinValue; Tick-Install
    Send-Json $ctx 200 @{ ok = $true; install = (Install-Brief) }; return $true
}
Read-Install
