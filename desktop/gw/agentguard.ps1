# Northstar Code's agent runs as its own Windows user (tools\setup-agent-user.ps1). This gateway runs as the PC's
# user, so a request from the agent's user could change the agent's own switches, delete files or start jobs.
# Every loopback request is traced to the process that opened it (Windows' TCP table -> process ->
# its user) and the agent's user is refused. Nothing happens when the agent user isn't set up.
# config\agent-sandbox.json (written by setup-agent-user.ps1): { user, sid, ... }
Add-Type -TypeDefinition @'
using System;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.Principal;
public static class NsCaller {
    [DllImport("iphlpapi.dll", SetLastError = true)]
    static extern uint GetExtendedTcpTable(IntPtr table, ref int size, bool sort, int af, int tableClass, uint reserved);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)]
    static extern bool GetTokenInformation(IntPtr token, int cls, IntPtr info, int len, out int retLen);
    const int AF_INET = 2, AF_INET6 = 23, TCP_TABLE_OWNER_PID_CONNECTIONS = 4;
    static int Port(uint raw) { return (int)(((raw & 0xFF) << 8) | ((raw >> 8) & 0xFF)); }
    // The process that owns the client end of a loopback connection to serverPort from clientPort; 0 if not found.
    public static int Pid(int clientPort, int serverPort, bool v6) {
        int af = v6 ? AF_INET6 : AF_INET, size = 0;
        GetExtendedTcpTable(IntPtr.Zero, ref size, false, af, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
        IntPtr buf = Marshal.AllocHGlobal(size);
        try {
            if (GetExtendedTcpTable(buf, ref size, false, af, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0) return 0;
            int n = Marshal.ReadInt32(buf);
            // MIB_TCPROW_OWNER_PID: state, localAddr, localPort, remoteAddr, remotePort, pid (6 x 4 bytes)
            // MIB_TCP6ROW_OWNER_PID: localAddr[16], localScope, localPort, remoteAddr[16], remoteScope, remotePort, state, pid (56 bytes)
            int rowSize = v6 ? 56 : 24;
            for (int i = 0; i < n; i++) {
                IntPtr r = IntPtr.Add(buf, 4 + i * rowSize);
                int lp, rp, pid;
                if (v6) { lp = Port((uint)Marshal.ReadInt32(r, 20)); rp = Port((uint)Marshal.ReadInt32(r, 44)); pid = Marshal.ReadInt32(r, 52); }
                else { lp = Port((uint)Marshal.ReadInt32(r, 8)); rp = Port((uint)Marshal.ReadInt32(r, 16)); pid = Marshal.ReadInt32(r, 20); }
                if (lp == clientPort && rp == serverPort) return pid;
            }
            return 0;
        } finally { Marshal.FreeHGlobal(buf); }
    }
    // The SID of the user a process runs as; null if it can't be read.
    public static string Sid(int pid) {
        IntPtr p = OpenProcess(0x1000 /* QUERY_LIMITED_INFORMATION */, false, pid);
        if (p == IntPtr.Zero) return null;
        IntPtr tok = IntPtr.Zero;
        try {
            if (!OpenProcessToken(p, 0x0008 /* TOKEN_QUERY */, out tok)) return null;
            int len; GetTokenInformation(tok, 1 /* TokenUser */, IntPtr.Zero, 0, out len);
            IntPtr info = Marshal.AllocHGlobal(len);
            try {
                if (!GetTokenInformation(tok, 1, info, len, out len)) return null;
                return new SecurityIdentifier(Marshal.ReadIntPtr(info)).Value;
            } finally { Marshal.FreeHGlobal(info); }
        } finally { if (tok != IntPtr.Zero) CloseHandle(tok); CloseHandle(p); }
    }
}
'@
$AgentSandboxFile = "$LlmCfgDir\agent-sandbox.json"
$AgentGuard = @{ sid = $null; stamp = [datetime]::MinValue; checked = [datetime]::MinValue }
function Get-AgentSid {
    if (((Get-Date) - $script:AgentGuard.checked).TotalSeconds -lt 10) { return $script:AgentGuard.sid }
    $script:AgentGuard.checked = Get-Date
    $t = if (Test-Path -LiteralPath $AgentSandboxFile) { (Get-Item -LiteralPath $AgentSandboxFile).LastWriteTimeUtc } else { [datetime]::MinValue }
    if ($t -ne $script:AgentGuard.stamp) {
        $script:AgentGuard.stamp = $t; $script:AgentGuard.sid = $null
        if ($t -ne [datetime]::MinValue) { try { $script:AgentGuard.sid = [string]($LlmSer.DeserializeObject([IO.File]::ReadAllText($AgentSandboxFile)))['sid'] } catch {} }
    }
    return $script:AgentGuard.sid
}
# '' = fine; otherwise why the request is refused. Fails closed: with the agent user set up, a loopback caller whose
# user can't be read is refused too (the page's own callers, the browser and tailscale serve, are always readable).
function Test-AgentCaller($req) {
    $d = Get-DoorWord $req; if ($d) { return $(if ($d.who -eq 'agent') { 'Northstar Code agent' } else { '' }) }
    $sid = Get-AgentSid
    if (-not $sid) { return '' }
    $ep = $req.RemoteEndPoint
    $procId = [NsCaller]::Pid($ep.Port, $req.LocalEndPoint.Port, $ep.AddressFamily -eq 'InterNetworkV6')
    if (-not $procId) { return 'caller not found' }
    $who = [NsCaller]::Sid($procId)
    if (-not $who) { return "caller's user unreadable (process $procId)" }
    if ($who -eq $sid) { return 'Northstar Code agent' }
    return ''
}

# Who may use Northstar at all (the Code agent's user is handled by Test-AgentCaller above, with its exceptions):
#   - you, at this PC: the Windows user Northstar runs as (your browser, the laptop's SSH tunnel, Northstar's own tools)
#   - devices on your tailnet through tailscale serve: it runs as SYSTEM, adds Tailscale-User-Login and removes any copy
#     a client sent. By default only YOUR tailnet account gets in: the account this PC itself is signed in to Tailscale
#     with (Get-TailnetOwner, read from tailscale status). allowedTailnetUsers in config\northstar.json
#     (["friend@example.test"]) lets those accounts in too; ["*"] = every account and device your tailnet's access rules
#     let reach this PC (how it was before 2026-12-25)
#     A program on this PC coming in through the tailnet name is refused while the agent user is set up (above)
#   - another Windows user, or another program running as SYSTEM: refused, unless allowOtherWindowsUsers is true
# A caller that can't be traced is let in, as before, so a Windows change can't lock you out; it is logged.
$AccessPids = @{}
function Get-CallerInfo($req) {
    $ep = $req.RemoteEndPoint
    $procId = [NsCaller]::Pid($ep.Port, $req.LocalEndPoint.Port, $ep.AddressFamily -eq 'InterNetworkV6')
    if (-not $procId) { return $null }
    $c = $script:AccessPids[$procId]
    if ($c -and ((Get-Date) - $c.at).TotalSeconds -lt 15) { return $c }
    $name = ''; try { $name = [Diagnostics.Process]::GetProcessById($procId).ProcessName } catch {}
    $c = @{ pid = $procId; sid = [NsCaller]::Sid($procId); name = [string]$name; at = Get-Date }
    if ($script:AccessPids.Count -gt 200) { $script:AccessPids.Clear() }
    $script:AccessPids[$procId] = $c
    return $c
}
function Get-TailnetAllowList {
    $l = $NorthstarCfg['allowedTailnetUsers']
    return @(foreach ($x in @($l)) { $v = ([string]$x).Trim().ToLowerInvariant(); if ($v) { $v } })
}
# Your own tailnet account: the login this PC is signed in to Tailscale with ('' while unknown: Tailscale not installed,
# signed out, or this PC is a tagged device, which belongs to no account). Read from `tailscale status --json` once at
# start and then in the background at most every 10 minutes, never on the main loop. Written to
# config\tailnet-owner.txt too, so Code's sign-in gate (tools\code-gate.js) applies the same rule.
$TailnetOwner = [hashtable]::Synchronized(@{ login = ''; checked = [datetime]::MinValue; busy = $false })
$TailnetOwnerFile = "$LlmCfgDir\tailnet-owner.txt"
$TsOwnerScript = {
    param($O, $exe, $lib, $file)
    . ([scriptblock]::Create($lib))
    try {
        $r = Invoke-Ts $exe @('status', '--json') 8000
        if ($r.code -eq 0) {
            $l = Read-TsOwner $r.out
            if ($l -ne $O.login) { $O.login = $l; try { [IO.File]::WriteAllText($file, $l, (New-Object Text.UTF8Encoding($false))) } catch {} }
        }
    } catch {} finally { $O.checked = Get-Date; $O.busy = $false }
}
# $Wait: read it now (at start, before the first request; at most about 8 s). Otherwise start a background read.
function Update-TailnetOwner([switch]$Wait) {
    if ($script:TailnetOwner.busy -or -not (Test-Path -LiteralPath $TsExe)) { $script:TailnetOwner.checked = Get-Date; return }
    $script:TailnetOwner.busy = $true
    if ($Wait) { & $TsOwnerScript $script:TailnetOwner $TsExe $TsLib $TailnetOwnerFile; return }
    [void](Start-Work $TsOwnerScript @($script:TailnetOwner, $TsExe, $TsLib, $TailnetOwnerFile))
}
function Get-TailnetOwner {
    if (((Get-Date) - $script:TailnetOwner.checked).TotalMinutes -ge 10) { Update-TailnetOwner }
    return [string]$script:TailnetOwner.login
}
$SystemSid = 'S-1-5-18'
# A program on this PC can also come in through this PC's own tailnet name (https://<publicHost>/): tailscale serve
# then hands the request on as tailscaled, so the trace above sees SYSTEM, not the program, and the agent user would
# get past Test-AgentCaller. tailscale serve puts the sender's tailnet address in X-Forwarded-For (it replaces any copy
# a client sent): when that is one of this PC's own addresses, the request came from a program here. With the agent
# user set up, those are refused (at this PC the page is http://127.0.0.1:1240). "allowTailnetFromThisPC": true in
# config\northstar.json lets them in again.
$FromThisPCWhy = 'a program on this computer through the tailnet name'
$LocalAddrs = @{ set = $null; at = [datetime]::MinValue }
function Addr-Key([Net.IPAddress]$a) {
    if ($a.IsIPv4MappedToIPv6) { $a = $a.MapToIPv4() }
    return [BitConverter]::ToString($a.GetAddressBytes())   # no IPv6 zone (%12): the same address compares equal
}
# This PC's own addresses, its Tailscale ones included; read again at most every 30 s.
function Get-LocalAddrs {
    if ($script:LocalAddrs.set -and ((Get-Date) - $script:LocalAddrs.at).TotalSeconds -lt 30) { return $script:LocalAddrs.set }
    $s = New-Object 'System.Collections.Generic.HashSet[string]'
    try {
        foreach ($ni in [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
            foreach ($u in $ni.GetIPProperties().UnicastAddresses) { [void]$s.Add((Addr-Key $u.Address)) }
        }
    } catch { Log "access: could not list this computer's addresses ($($_.Exception.Message))" }
    $script:LocalAddrs.set = $s; $script:LocalAddrs.at = Get-Date
    return $s
}
# True when a request that tailscale serve handed on came from this PC. No readable X-Forwarded-For counts as this PC:
# tailscale serve always sets it, so its absence can't be trusted (fails closed).
function Test-FromThisPC($req) {
    $f = ([string]$req.Headers['X-Forwarded-For']).Split(',')[-1].Trim()
    $a = $null
    if (-not [Net.IPAddress]::TryParse($f, [ref]$a)) { return $true }
    if ([Net.IPAddress]::IsLoopback($a)) { return $true }
    return (Get-LocalAddrs).Contains((Addr-Key $a))
}
# '' = this caller may use Northstar; otherwise why not (for the log).
function Test-Access($req) {
    $c = Get-CallerInfo $req
    if (-not $c -or -not $c.sid) {
        if (-not $script:AccessUntraced) { $script:AccessUntraced = $true; Log 'access: a caller could not be traced to a Windows user; let in (logged once)' }
        return ''
    }
    if ($c.sid -eq $OwnSid) { return '' }
    if ($c.sid -eq $SystemSid -and $c.name -eq 'tailscaled') {
        if ((Get-AgentSid) -and $NorthstarCfg['allowTailnetFromThisPC'] -ne $true -and (Test-FromThisPC $req)) { return $FromThisPCWhy }
        $allow = Get-TailnetAllowList
        if ($allow -contains '*') { return '' }   # everyone the tailnet lets reach this PC, as before 2026-12-25
        $login = ([string]$req.Headers['Tailscale-User-Login']).Trim().ToLowerInvariant()
        if (-not $login) { return 'a tailnet device with no account (a tagged device)' }
        $owner = Get-TailnetOwner
        if (($owner -and $login -eq $owner) -or $allow -contains $login) { return '' }
        # Signed in to Tailscale with another account since the last read? Check again soon (in the background).
        if (((Get-Date) - $script:TailnetOwner.checked).TotalSeconds -ge 30) { Update-TailnetOwner }
        if (-not $owner) { return "tailnet account ${login}: this PC's own Tailscale account is not known yet (signed out or a tagged device), and the account is not in allowedTailnetUsers" }
        return "tailnet account $login is not this PC's owner ($owner) and not in allowedTailnetUsers"
    }
    $agent = Get-AgentSid
    if ($agent -and $c.sid -eq $agent) { return '' }
    if ($c.sid -eq $SystemSid -and $c.name -eq 'sshd') { return '' }   # an SSH tunnel whose forwarding runs as SYSTEM
    if ($NorthstarCfg['allowOtherWindowsUsers'] -eq $true) { return '' }
    return "another Windows user or program ($($c.name), $($c.sid))"
}
# The owner: you at this PC, or your own tailnet account on any device. Somebody you let in (allowedTailnetUsers, "*",
# allowOtherWindowsUsers) uses Northstar but doesn't own it. A caller that can't be traced counts as you only without
# tailscale serve's headers, which it puts on everything it hands on.
function Test-Owner($req) {
    $d = Get-DoorWord $req
    if ($d) { $who = $d.who; $login = $d.login }
    else {
        $c = Get-CallerInfo $req; $login = [string]$req.Headers['Tailscale-User-Login']
        $who = if (-not $c -or -not $c.sid) { if ($login -or $req.Headers['X-Forwarded-For']) { 'tailnet' } else { 'owner' } }
               elseif ($c.sid -eq $OwnSid -or ($c.sid -eq $SystemSid -and $c.name -eq 'sshd')) { 'owner' }
               elseif ($c.sid -eq $SystemSid -and $c.name -eq 'tailscaled') { 'tailnet' } else { 'other' }
    }
    if ($who -eq 'owner') { return $true }
    $owner = Get-TailnetOwner
    return [bool]($who -eq 'tailnet' -and $owner -and ([string]$login).Trim().ToLowerInvariant() -eq $owner)
}
# Changes that are the owner's alone: models, their downloads, and adding or removing a whole feature. Deleting an engine's
# own model files is for the owner at this PC (Test-OwnerHere, gw\setup.ps1). '' = go on, otherwise what to answer.
function Get-OwnersOnly($req, [string]$m, [string]$path) {
    if ($m -in 'GET', 'HEAD', 'OPTIONS' -or $path -notmatch '^/gw/(models|picker|install|setup/remove)(/|$)') { return '' }
    if (-not (Test-Owner $req)) { return 'Only the owner of this PC can change models, downloads and features.' }
    if ($path -eq '/gw/models/engine-delete' -and -not (Test-OwnerHere $req)) { return 'Engine models can only be deleted at the PC that runs Northstar.' }
    return ''
}
# GET /gw/whoami: who this device is to Northstar, so the page (and you) can see what to put in allowedTailnetUsers.
# At start: who this PC's own tailnet account is, before the first request arrives.
try { Update-TailnetOwner -Wait } catch { Log "access: could not read this PC's tailnet account: $_" }
if ($TailnetOwner.login) { Log "access: tailnet requests allowed for $($TailnetOwner.login)$(if (@(Get-TailnetAllowList).Count) { ' + allowedTailnetUsers' })" }
function Who-Am-I($req) {
    $c = Get-CallerInfo $req
    $who = if (-not $c -or -not $c.sid) { 'unknown' } elseif ($c.sid -eq $OwnSid) { 'owner' } elseif ($c.sid -eq $SystemSid -and $c.name -eq 'tailscaled') { 'tailnet' } else { 'other' }
    $login = if ($who -eq 'tailnet') { [string]$req.Headers['Tailscale-User-Login'] } else { '' }
    $owner = Get-TailnetOwner
    # limited: only your own account (and anyone in allowedTailnetUsers) gets in through the tailnet; false only with ["*"].
    return [ordered]@{ who = $who; login = $login; owner = $owner; isOwner = [bool]($owner -and $login -and $login.Trim().ToLowerInvariant() -eq $owner)
                       limited = -not ((Get-TailnetAllowList) -contains '*'); allowed = @(Get-TailnetAllowList) }
}
