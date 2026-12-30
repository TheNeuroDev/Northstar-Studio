# Dot-sourced by the measuring kit (measure.ps1) and its test: which processes are Northstar's, and what they use.
# The gateway runs as a scheduled task with an administrator's rights. An ordinary window may not see the path or command
# line of such a process, so neither is relied on: the gateway says its own process number (/gw/health pid), Windows' list of
# program files answers for every process to anyone, and the rest follows from who started whom.
if (-not ('NsImage' -as [type])) { Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class NsImage {
    [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr Pid; public ushort Length, Room; public IntPtr Text; }
    [DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int what, ref Info i, int size, IntPtr need);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern uint QueryDosDevice(string drive, StringBuilder to, int room);
    // The program file of a process as Windows writes it inside: \Device\HarddiskVolume3\folder\program.exe. "" when there is none.
    public static string Of(int pid) {
        var room = Marshal.AllocHGlobal(4096); var i = new Info { Pid = (IntPtr)pid, Room = 4096, Text = room };
        try { return NtQuerySystemInformation(88, ref i, Marshal.SizeOf(typeof(Info)), IntPtr.Zero) == 0 && i.Text != IntPtr.Zero ? Marshal.PtrToStringUni(i.Text, i.Length / 2) : ""; }
        finally { Marshal.FreeHGlobal(room); }
    }
    public static string Folder(string path) { var b = new StringBuilder(1024); return QueryDosDevice(path.Substring(0, 2), b, 1024) > 0 ? b + path.Substring(2) : path; }
}
'@ }
# pid -> name. $gateway: the number the gateway gives itself; without it the list is empty.
function Get-NorthstarPids([string]$root, [int]$gateway) {
    $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CreationDate); $by = @{}; $set = @{}; $names = @{}
    foreach ($p in $all) { $by[[int]$p.ProcessId] = $p }
    if (-not $gateway -or -not $by[$gateway]) { return $names }
    $older = { param($p) $u = $by[[int]$p.ParentProcessId]; if ($u -and $u.CreationDate -le $p.CreationDate) { $u } }   # a number is used again after its owner ended
    $in = [NsImage]::Folder($root.TrimEnd('\')) + '\'
    foreach ($p in $all) { if ([NsImage]::Of([int]$p.ProcessId).StartsWith($in, [StringComparison]::OrdinalIgnoreCase)) { $set[[int]$p.ProcessId] = 1 } }
    $set[$gateway] = 1
    foreach ($i in @($set.Keys)) {   # up: the gateway in front of the front door, and the window-less cmd.exe that keeps an engine's log
        $p = $by[$i]; while (($p = & $older $p) -and ($p.Name -eq 'cmd.exe' -or ($p.Name -eq 'powershell.exe' -and $by[$i].Name -eq 'northstar.exe'))) { $set[[int]$p.ProcessId] = 1; $i = [int]$p.ProcessId }
    }
    do { $n = $set.Count; foreach ($p in $all) { if (-not $set[[int]$p.ProcessId]) { $u = & $older $p; if ($u -and $set[[int]$u.ProcessId]) { $set[[int]$p.ProcessId] = 1 } } } } while ($set.Count -gt $n)
    foreach ($i in $set.Keys) { if ($i -ne $PID) { $names[$i] = [string]$by[$i].Name } }
    return $names
}
# What they use right now: private memory in MB, the processor time so far, and the memory by program.
function Get-NorthstarUse($pids) {
    $r = @{ mb = 0.0; ticks = @{}; at = 0L; who = @{}; n = 0 }
    foreach ($x in Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PercentProcessorTime, Timestamp_Sys100NS) {
        $i = [int]$x.IDProcess; if (-not $i -or -not $pids.ContainsKey($i)) { continue }
        $m = [double]$x.WorkingSetPrivate / 1MB; $r.mb += $m; $r.n++; $r.who[$pids[$i]] += $m; $r.ticks[$i] = [double]$x.PercentProcessorTime; $r.at = [long]$x.Timestamp_Sys100NS
    }
    return $r
}
# Which programs on this computer are connected to that port: name -> how many. tailscaled stands for another device.
function Get-Connected([int]$port) {
    $w = @{}; foreach ($c in Get-NetTCPConnection -RemotePort $port -State Established -ErrorAction SilentlyContinue) { if ($c.OwningProcess -ne $PID) { $n = (Get-Process -Id $c.OwningProcess -ErrorAction SilentlyContinue).Name; $w[$(if ($n) { $n } else { 'unknown' })] += 1 } }
    return $w
}
