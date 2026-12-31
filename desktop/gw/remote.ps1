# Phone and laptop access (optional): the welcome screen's Your way card (web\setup.js) walks the user through Tailscale.
# Nothing else needs it: Studio and Chat work on this PC without it. Dot-sourced by gateway.ps1 after gw\setup.ps1.
#   GET  /gw/remote          {here, admin, state, name, host, shared, funnel, address, devices:[{name, os, online}], busy, authUrl, consentUrl, error}
#                            state: none (not installed), NeedsLogin, NeedsMachineAuth, Stopped, Starting, Running, unknown
#   POST /gw/remote/install  downloads Tailscale's own Windows installer, checks it is signed by Tailscale, installs it
#   POST /gw/remote/signin   tailscale up --json: its sign-in link comes back as authUrl (the page shows it as a QR code)
#   POST /gw/remote/share {on}  on: tailscale serve --bg --https=443 -> this gateway, then publicHost = this PC's tailnet
#                            name (config\northstar.json). If HTTPS is off in the tailnet, Tailscale's consent link comes
#                            back as consentUrl. off: removes only that 443 entry. Never funnel.
# The POSTs answer 202 at once and run in the background ($Remote.busy); the page polls GET. Only the Windows user who
# runs Northstar, on this PC, may change anything (Test-OwnerHere, gw\setup.ps1): a phone on the tailnet only reads.
$TsExe = "${env:ProgramFiles}\Tailscale\tailscale.exe"
$Remote = [hashtable]::Synchronized(@{ busy = ''; authUrl = ''; consentUrl = ''; error = ''; newHost = '' })

# Shared by the main loop and the background scripts (each runspace builds them from this text).
$TsLib = @'
# A link Tailscale printed, if it is a plain https address (shown as a link and a QR code, so nothing else gets through).
function Get-TsUrl([string]$text, [string]$hostLike) {
    foreach ($m in [regex]::Matches([string]$text, 'https://[A-Za-z0-9.-]+(/[A-Za-z0-9/_\-.?=&%~+:#]*)?')) {
        $u = $m.Value.TrimEnd('.', ',', ')')
        if ($u.Length -le 300 -and ((([Uri]$u).Host) -like $hostLike)) { return $u }
    }
    return ''
}
# tailscale status --json -> what the page shows. $null when the text is not Tailscale's JSON.
function Read-TsStatus([string]$text) {
    $st = $null; try { $st = $text | ConvertFrom-Json } catch {}
    if (-not $st -or -not $st.BackendState) { return $null }
    $self = $st.Self; $devices = @()
    if ($st.Peer) {
        foreach ($p in @($st.Peer.PSObject.Properties | ForEach-Object { $_.Value })) {
            $n = [string]$p.HostName; if (-not $n) { $n = ([string]$p.DNSName -split '\.')[0] }
            if ($n.Length -gt 63) { $n = $n.Substring(0, 63) }
            $devices += [ordered]@{ name = $n; os = [string]$p.OS; online = [bool]$p.Online }
        }
    }
    $devices = @($devices | Sort-Object { -not $_.online }, { $_.name } | Select-Object -First 20)
    return [ordered]@{ state = [string]$st.BackendState; name = $(if ($self) { [string]$self.HostName } else { '' })
                       host = $(if ($self) { ([string]$self.DNSName).TrimEnd('.') } else { '' }); devices = $devices }
}
# tailscale status --json -> the login (lower case) of the account this PC is signed in with: Self.UserID looked up in
# User. '' when signed out, not Tailscale's JSON, or a tagged device (it belongs to tags, not to an account).
function Read-TsOwner([string]$text) {
    $st = $null; try { $st = $text | ConvertFrom-Json } catch {}
    if (-not $st -or [string]$st.BackendState -ne 'Running' -or -not $st.Self -or -not $st.User) { return '' }
    if ($st.Self.Tags -and @($st.Self.Tags).Count) { return '' }
    $u = $st.User.PSObject.Properties | Where-Object { $_.Name -eq [string]$st.Self.UserID } | Select-Object -First 1
    if (-not $u) { return '' }
    $l = ([string]$u.Value.LoginName).Trim().ToLowerInvariant()
    if (-not $l -or $l -eq 'tagged-devices' -or $l.Length -gt 254 -or $l -match '\s') { return '' }
    return $l
}
# tailscale serve status --json -> whether https 443 points at this gateway, and whether funnel is on for anything.
function Read-TsServe([string]$text, [int]$port) {
    $s = $null; try { $s = $text | ConvertFrom-Json } catch {}
    $out = [ordered]@{ shared = $false; funnel = $false }
    if (-not $s) { return $out }
    if ($s.Web) {
        foreach ($w in @($s.Web.PSObject.Properties)) {
            if ($w.Name -notlike '*:443') { continue }
            foreach ($h in @($w.Value.Handlers.PSObject.Properties)) { if ([string]$h.Value.Proxy -match "^https?://(127\.0\.0\.1|localhost):$port/?$") { $out.shared = $true } }
        }
    }
    if ($s.AllowFunnel) { foreach ($f in @($s.AllowFunnel.PSObject.Properties)) { if ($f.Value -eq $true) { $out.funnel = $true } } }
    return $out
}
# Runs tailscale.exe with fixed arguments and a time limit -> @{ code; out; err }. Arguments never come from a request.
function Invoke-Ts([string]$exe, [string[]]$argv, [int]$ms = 10000) {
    $psi = New-Object Diagnostics.ProcessStartInfo $exe
    $psi.Arguments = ($argv -join ' '); $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $p = [Diagnostics.Process]::Start($psi)
    $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync()
    if (-not $p.WaitForExit($ms)) { try { $p.Kill() } catch {}; return @{ code = -1; out = ''; err = 'Tailscale did not answer in time.' } }
    $p.WaitForExit()
    return @{ code = $p.ExitCode; out = $o.Result; err = $e.Result }
}
# The last useful line of what tailscale.exe printed on failure, short enough for the page.
function Get-TsError([string]$text) {
    $l = @(([string]$text -split "`r?`n") | ForEach-Object { $_.Trim() } | Where-Object { $_ }) | Select-Object -Last 1
    if (-not $l) { return '' }; if ($l.Length -gt 300) { $l = $l.Substring(0, 300) }; return [string]$l
}
'@
. ([scriptblock]::Create($TsLib))

# GET: reads Tailscale off the main loop (two quick tailscale.exe calls) and answers.
$TsStatusScript = {
    param($ctx, $out, $exe, $lib, $port, $R)
    . ([scriptblock]::Create($lib))
    try {
        $r = Invoke-Ts $exe @('status', '--json') 8000
        $st = Read-TsStatus $r.out
        if ($st) { foreach ($k in $st.Keys) { $out[$k] = $st[$k] } } else { $out['state'] = 'unknown'; if (-not $out['error']) { $out['error'] = Get-TsError ($r.err + "`n" + $r.out) } }
        if ($out['state'] -eq 'Running') {
            $sv = Read-TsServe (Invoke-Ts $exe @('serve', 'status', '--json') 8000).out $port
            $out['shared'] = $sv.shared; $out['funnel'] = $sv.funnel
            if ($sv.shared -and $out['host']) { $out['address'] = "https://$($out['host'])/" }
            if ($sv.shared -and -not $R.busy) { $R.error = ''; $out['error'] = '' }   # done since, another way: the old error no longer applies
        }
    } catch { $out['state'] = 'unknown'; $out['error'] = "Tailscale could not be read: $($_.Exception.Message)" }
    Add-Type -AssemblyName System.Web.Extensions
    $res = $ctx.Response
    try {
        $buf = [Text.Encoding]::UTF8.GetBytes((New-Object System.Web.Script.Serialization.JavaScriptSerializer).Serialize($out))
        $res.StatusCode = 200; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $buf.Length
        $res.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
# Install: Tailscale's own MSI, only if Windows says Tailscale signed it, installed quietly (no tray window pops up;
# it starts at the next sign-in to Windows). Needs the gateway to run with administrator rights.
$TsInstallScript = {
    param($R, $exe, $lib)
    . ([scriptblock]::Create($lib))
    $msi = Join-Path $env:TEMP "northstar-tailscale-$([guid]::NewGuid().ToString('N').Substring(0, 8)).msi"
    try {
        & curl.exe -fsSL --max-time 900 -o $msi 'https://pkgs.tailscale.com/stable/tailscale-setup-latest-amd64.msi' 2>$null
        if ($LASTEXITCODE -or -not (Test-Path -LiteralPath $msi)) { throw 'The download from Tailscale failed. Check the internet connection and try again, or install it from tailscale.com/download.' }
        $sig = Get-AuthenticodeSignature -LiteralPath $msi
        if ($sig.Status -ne 'Valid' -or [string]$sig.SignerCertificate.Subject -notmatch '(^|,\s*)O="?Tailscale Inc\.?"?(,|$)') { throw 'The downloaded installer is not signed by Tailscale, so it was deleted and not run.' }
        $p = Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -ArgumentList @('/i', "`"$msi`"", '/qn', '/norestart', 'TS_NOLAUNCH=1') -Wait -PassThru -WindowStyle Hidden
        if ($p.ExitCode -notin 0, 3010) { throw "Tailscale's installer stopped (Windows Installer code $($p.ExitCode))." }
        # The service needs a few seconds before tailscale.exe answers.
        $until = (Get-Date).AddSeconds(60)
        while ((Get-Date) -lt $until) { if ((Test-Path -LiteralPath $exe) -and (Read-TsStatus (Invoke-Ts $exe @('status', '--json') 5000).out)) { break }; Start-Sleep -Seconds 2 }
    } catch { $R.error = $_.Exception.Message }
    finally { Remove-Item -LiteralPath $msi -Force -ErrorAction SilentlyContinue; $R.busy = '' }
}
# Sign-in: tailscale up --json prints a block with AuthURL, then (once someone signs in at that link) a block with
# BackendState Running. --unattended keeps this PC on the tailnet while nobody is signed in to Windows (admin only).
$TsSignInScript = {
    param($R, $exe, $lib, $unattended)
    . ([scriptblock]::Create($lib))
    try {
        $psi = New-Object Diagnostics.ProcessStartInfo $exe
        $psi.Arguments = 'up --json' + $(if ($unattended) { ' --unattended' } else { '' })
        $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
        $p = [Diagnostics.Process]::Start($psi); $err = $p.StandardError.ReadToEndAsync(); $all = ''
        $until = (Get-Date).AddMinutes(10); $line = $p.StandardOutput.ReadLineAsync()
        while ((Get-Date) -lt $until) {
            if (-not $line.Wait(1000)) { continue }
            if ($null -eq $line.Result) { break }
            $all += $line.Result + "`n"
            if (-not $R.authUrl -and $all -match '"AuthURL"\s*:\s*"([^"]+)"') { $R.authUrl = Get-TsUrl $Matches[1] '*' }
            $line = $p.StandardOutput.ReadLineAsync()
        }
        if (-not $p.HasExited) { try { $p.Kill() } catch {}; throw 'Nobody signed in within 10 minutes. Press Sign in to try again.' }
        $p.WaitForExit()
        if ($p.ExitCode) {
            $e = Get-TsError ($err.Result + "`n" + $all)
            if ($e -match 'non-default flags') { $e = 'Tailscale already has its own settings on this computer. Sign in from its icon by the clock, then press Check again.' }
            throw $(if ($e) { $e } else { "Tailscale stopped (code $($p.ExitCode))." })
        }
    } catch { $R.error = $_.Exception.Message }
    finally { $R.authUrl = ''; $R.busy = '' }
}
# Share: tailscale serve on https 443 -> this gateway. Tailscale prints a consent link when HTTPS certificates are off in
# the tailnet and waits until they are on. When it is done, the main loop saves this PC's tailnet name as publicHost.
$TsShareScript = {
    param($R, $exe, $lib, $port, $on)
    . ([scriptblock]::Create($lib))
    try {
        if (-not $on) {
            $r = Invoke-Ts $exe @('serve', '--https=443', 'off') 15000
            if ($r.code) { throw $(Get-TsError ($r.err + "`n" + $r.out)) }
            return
        }
        $psi = New-Object Diagnostics.ProcessStartInfo $exe
        $psi.Arguments = "serve --bg --yes --https=443 http://127.0.0.1:$port"
        $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
        $p = [Diagnostics.Process]::Start($psi); $err = $p.StandardError.ReadToEndAsync(); $all = ''
        $until = (Get-Date).AddMinutes(10); $line = $p.StandardOutput.ReadLineAsync()
        while ((Get-Date) -lt $until) {
            if (-not $line.Wait(1000)) { continue }
            if ($null -eq $line.Result) { break }
            $all += $line.Result + "`n"
            if (-not $R.consentUrl) { $R.consentUrl = Get-TsUrl $line.Result '*tailscale.com' }
            $line = $p.StandardOutput.ReadLineAsync()
        }
        if (-not $p.HasExited) { try { $p.Kill() } catch {}; throw 'HTTPS was not turned on within 10 minutes. Press Share again to retry.' }
        $p.WaitForExit()
        if ($p.ExitCode) { $e = Get-TsError ($err.Result + "`n" + $all); throw $(if ($e) { $e } else { "Tailscale stopped (code $($p.ExitCode))." }) }
        $st = Read-TsStatus (Invoke-Ts $exe @('status', '--json') 8000).out
        if (-not $st -or -not $st.host) { throw 'Shared, but this computer''s tailnet name could not be read. Press Check again.' }
        $R.newHost = $st.host
    } catch { $R.error = [string]$_.Exception.Message }
    finally { $R.consentUrl = ''; $R.busy = '' }
}

# A finished share: save the tailnet name, and let the page's new address pass the Origin check without a restart.
function Use-RemoteHost {
    $h = [string]$Remote.newHost; $Remote.newHost = ''
    if (-not $h -or $h -notmatch '^[A-Za-z0-9.-]{1,253}$' -or $h -eq $PublicHost) { return }
    $bad = Set-NorthstarCfg @{ publicHost = $h }
    if ($bad) { $Remote.error = $bad; return }
    Set-RemoteHost $h
    Log "remote: shared with the tailnet as $h"
}
# From now on, without a restart: also when the front door saved the name itself (/gw/inside/host, gw\engineroom.ps1).
function Set-RemoteHost([string]$h) {
    if ($h -notmatch '^[A-Za-z0-9.-]{1,253}$') { return }
    $script:PublicHost = $h
    $script:OriginOk = '^https?://(' + [regex]::Escape($h) + '|127\.0\.0\.1|localhost)(:\d+)?$'
}

function Handle-Remote($ctx, $m, $path) {
    if ($path -notin '/gw/remote', '/gw/remote/install', '/gw/remote/signin', '/gw/remote/share') { return $false }
    if ($Remote.newHost) { Use-RemoteHost }
    $here = Test-OwnerHere $ctx.Request
    if ($path -eq '/gw/remote') {
        if ($m -ne 'GET') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
        $out = [ordered]@{ here = [bool]$here; admin = [bool]$IsAdmin; state = 'none'; name = ''; host = ''; shared = $false; funnel = $false
                           address = ''; devices = @(); busy = [string]$Remote.busy; authUrl = [string]$Remote.authUrl
                           consentUrl = [string]$Remote.consentUrl; error = [string]$Remote.error }
        if (-not (Test-Path -LiteralPath $TsExe)) { Send-Json $ctx 200 $out; return $true }
        # Just signed in on this card? Learn this PC's own tailnet account soon, so your phone gets in (gw\agentguard.ps1).
        if (-not $TailnetOwner.login -and ((Get-Date) - $TailnetOwner.checked).TotalSeconds -ge 15) { Update-TailnetOwner }
        Start-Work $TsStatusScript @($ctx, $out, $TsExe, $TsLib, [int]$Port, $Remote) | Out-Null; return $true
    }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    if (-not $here) { Send-Json $ctx 403 @{ error = 'Set this up on the computer that runs Northstar, as the Windows user it runs as.' }; return $true }
    if ($Remote.busy) { Send-Json $ctx 409 @{ error = 'Tailscale is still busy with the last step. Wait for it, then try again.' }; return $true }
    $data = Read-Json $ctx; if ($data -isnot [System.Collections.IDictionary]) { Send-Json $ctx 400 @{ error = 'JSON object expected.' }; return $true }
    $Remote.error = ''
    if ($path -eq '/gw/remote/install') {
        if (Test-Path -LiteralPath $TsExe) { Send-Json $ctx 200 @{ ok = $true }; return $true }
        if (-not $IsAdmin) { Send-Json $ctx 409 @{ error = 'Northstar runs without administrator rights, so it can''t install Tailscale itself. Install it from tailscale.com/download, then press Check again.' }; return $true }
        $Remote.busy = 'install'; Log 'remote: installing Tailscale'
        Start-Work $TsInstallScript @($Remote, $TsExe, $TsLib) | Out-Null
    }
    elseif (-not (Test-Path -LiteralPath $TsExe)) { Send-Json $ctx 409 @{ error = 'Tailscale is not installed yet.' }; return $true }
    elseif ($path -eq '/gw/remote/signin') {
        $Remote.busy = 'signin'; $Remote.authUrl = ''; Log 'remote: Tailscale sign-in started'
        Start-Work $TsSignInScript @($Remote, $TsExe, $TsLib, [bool]$IsAdmin) | Out-Null
    }
    else {
        if ($data['on'] -isnot [bool]) { Send-Json $ctx 400 @{ error = 'on must be true or false.' }; return $true }
        $Remote.busy = 'share'; $Remote.consentUrl = ''; Log "remote: sharing $(if ($data['on']) { 'on' } else { 'off' })"
        Start-Work $TsShareScript @($Remote, $TsExe, $TsLib, [int]$Port, [bool]$data['on']) | Out-Null
    }
    Send-Json $ctx 202 @{ ok = $true }; return $true
}
