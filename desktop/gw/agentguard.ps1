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
#     a client sent. allowedTailnetUsers in config\northstar.json (["you@example.test"]) lets only those accounts in;
#     empty = every account and device your tailnet's access rules let reach this PC (as before)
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
        if (-not $allow.Count) { return '' }
        $login = ([string]$req.Headers['Tailscale-User-Login']).Trim().ToLowerInvariant()
        if ($login -and $allow -contains $login) { return '' }
        return $(if ($login) { "tailnet account $login is not in allowedTailnetUsers" } else { 'a tailnet device with no account (a tagged device)' })
    }
    $agent = Get-AgentSid
    if ($agent -and $c.sid -eq $agent) { return '' }
    if ($c.sid -eq $SystemSid -and $c.name -eq 'sshd') { return '' }   # an SSH tunnel whose forwarding runs as SYSTEM
    if ($NorthstarCfg['allowOtherWindowsUsers'] -eq $true) { return '' }
    return "another Windows user or program ($($c.name), $($c.sid))"
}
# GET /gw/whoami: who this device is to Northstar, so the page (and you) can see what to put in allowedTailnetUsers.
function Who-Am-I($req) {
    $c = Get-CallerInfo $req
    $who = if (-not $c -or -not $c.sid) { 'unknown' } elseif ($c.sid -eq $OwnSid) { 'owner' } elseif ($c.sid -eq $SystemSid -and $c.name -eq 'tailscaled') { 'tailnet' } else { 'other' }
    $login = if ($who -eq 'tailnet') { [string]$req.Headers['Tailscale-User-Login'] } else { '' }
    return [ordered]@{ who = $who; login = $login; limited = [bool](Get-TailnetAllowList).Count }
}
