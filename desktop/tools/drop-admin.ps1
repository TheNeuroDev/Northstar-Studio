# Gives up administrator rights that Windows hands out anyway.
# A scheduled task that runs at boot without a stored password (logon type S4U) gets an administrator's FULL rights, even
# when the task says "Limited" (seen 2026-12-24: the task was Limited, the gateway still ran as administrator). So:
#   gateway.ps1            starts itself again without them (Invoke-WithoutAdmin). What stays behind with admin rights is
#                          one loop that answers one question over a private pipe: which Windows user runs process <pid>?
#                          The gateway needs that to know your phone (tailscale serve, a Windows service) from the Code
#                          agent, and Windows only tells an administrator about other users' processes.
#   agent-launch.ps1       the same for OpenCode when it runs as you (no pipe).
# This keeps a bug in the page or the agent's commands away from Windows itself. It is no wall against a program that
# already runs as you: that can change Northstar's own files, and the task starts them with these rights.
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Principal;
public static class NsRights {
    [StructLayout(LayoutKind.Sequential)] struct SidAttr { public IntPtr Sid; public uint Attr; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct StartInfo {
        public int cb; public string r1, desktop, title; public int x, y, xs, ys, xc, yc, fill, flags; public short show, cbr2; public IntPtr r2, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct ProcInfo { public IntPtr process, thread; public int pid, tid; }
    [StructLayout(LayoutKind.Sequential)] struct Priv { public int count; public long luid; public int attr; }
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetNamedPipeClientProcessId(IntPtr pipe, out int pid);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool GetTokenInformation(IntPtr t, int cls, IntPtr info, int len, out int ret);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool SetTokenInformation(IntPtr t, int cls, IntPtr info, int len);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr t, uint flags, uint n1, IntPtr p1, uint n2, IntPtr p2, uint n3, IntPtr p3, out IntPtr made);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool LookupPrivilegeValue(string sys, string name, out long luid);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool AdjustTokenPrivileges(IntPtr t, bool off, ref Priv p, int len, IntPtr a, IntPtr b);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool CreateProcessAsUser(IntPtr t, string app, System.Text.StringBuilder cmd,
        IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string cwd, ref StartInfo si, out ProcInfo pi);
    const int TokenUser = 1, TokenOwner = 4, TokenDefaultDacl = 6, TokenElevation = 20, TokenIntegrity = 25;
    static void Must(bool ok, string what) { if (!ok) { int e = Marshal.GetLastWin32Error(); throw new Win32Exception(e, what + ": " + new Win32Exception(e).Message); } }
    static IntPtr TokenOf(int pid) {
        IntPtr p = OpenProcess(0x1000 /* QUERY_LIMITED_INFORMATION */, false, pid), t = IntPtr.Zero;
        if (p == IntPtr.Zero) return t;
        try { if (!OpenProcessToken(p, 0x0008 /* TOKEN_QUERY */, out t)) t = IntPtr.Zero; } finally { CloseHandle(p); }
        return t;
    }
    // The SID of the user a process runs as; null if it can't be read.
    public static string SidOf(int pid) {
        IntPtr t = TokenOf(pid); if (t == IntPtr.Zero) return null;
        try {
            int len; GetTokenInformation(t, TokenUser, IntPtr.Zero, 0, out len);
            IntPtr b = Marshal.AllocHGlobal(len);
            try { return GetTokenInformation(t, TokenUser, b, len, out len) ? new SecurityIdentifier(Marshal.ReadIntPtr(b)).Value : null; }
            finally { Marshal.FreeHGlobal(b); }
        } finally { CloseHandle(t); }
    }
    // Whether a process runs with administrator rights (false when it can't be read).
    public static bool Elevated(int pid) {
        IntPtr t = TokenOf(pid); if (t == IntPtr.Zero) return false;
        IntPtr b = Marshal.AllocHGlobal(4); int len;
        try { return GetTokenInformation(t, TokenElevation, b, 4, out len) && Marshal.ReadInt32(b) != 0; }
        finally { Marshal.FreeHGlobal(b); CloseHandle(t); }
    }
    public static int PipeClient(IntPtr pipe) { int pid; return GetNamedPipeClientProcessId(pipe, out pid) ? pid : 0; }
    static void SetPtr(IntPtr t, int cls, byte[] data, uint attr, bool withAttr) {
        IntPtr d = Marshal.AllocHGlobal(data.Length), b = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(SidAttr)));
        try {
            Marshal.Copy(data, 0, d, data.Length); Marshal.StructureToPtr(new SidAttr { Sid = d, Attr = attr }, b, false);
            Must(SetTokenInformation(t, cls, b, withAttr ? Marshal.SizeOf(typeof(SidAttr)) + data.Length : IntPtr.Size), "token setting " + cls);
        } finally { Marshal.FreeHGlobal(b); Marshal.FreeHGlobal(d); }
    }
    static byte[] Bytes(SecurityIdentifier s) { var b = new byte[s.BinaryLength]; s.GetBinaryForm(b, 0); return b; }
    // Starts a program as the same user with the rights a normal window has: Administrators only used to refuse, no
    // administrator privileges, medium integrity. Returns its process id.
    public static int Start(string cmd, string cwd) {
        IntPtr me, low;
        Must(OpenProcessToken(GetCurrentProcess(), 0x01AB /* assign, duplicate, query, adjust privileges/default/session */, out me), "own token");
        try {
            long luid; if (LookupPrivilegeValue(null, "SeIncreaseQuotaPrivilege", out luid)) { var p = new Priv { count = 1, luid = luid, attr = 2 }; AdjustTokenPrivileges(me, false, ref p, 0, IntPtr.Zero, IntPtr.Zero); }
            Must(CreateRestrictedToken(me, 4 /* LUA_TOKEN */, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out low), "token without admin");
        } finally { CloseHandle(me); }
        try {
            SecurityIdentifier user = WindowsIdentity.GetCurrent().User, system = new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null);
            SetPtr(low, TokenIntegrity, Bytes(new SecurityIdentifier("S-1-16-8192")), 0x20, true);
            SetPtr(low, TokenOwner, Bytes(user), 0, false);
            var acl = new RawAcl(2, 2);
            acl.InsertAce(0, new CommonAce(AceFlags.None, AceQualifier.AccessAllowed, 0x10000000, user, false, null));
            acl.InsertAce(1, new CommonAce(AceFlags.None, AceQualifier.AccessAllowed, 0x10000000, system, false, null));
            var ab = new byte[acl.BinaryLength]; acl.GetBinaryForm(ab, 0); SetPtr(low, TokenDefaultDacl, ab, 0, false);
            var si = new StartInfo(); si.cb = Marshal.SizeOf(typeof(StartInfo)); ProcInfo pi;
            Must(CreateProcessAsUser(low, null, new System.Text.StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, false, 0x08000000 /* no window */, IntPtr.Zero, cwd, ref si, out pi), "start without admin");
            CloseHandle(pi.thread); CloseHandle(pi.process);
            return pi.pid;
        } finally { CloseHandle(low); }
    }
}
'@
$WhoPipe = $null   # in the gateway without admin rights: @{ in; out } to the part that kept them
function Test-IsElevated { [NsRights]::Elevated($PID) }

# Runs a script again without admin rights and answers its questions until it ends. Returns its exit code, or $null when
# it could not be started that way (the caller decides what then); $script:DropAdminError says why.
function Invoke-WithoutAdmin([string]$file, [int]$waitSec = 60) {
    $script:DropAdminError = ''
    $name = "northstar-who-$([guid]::NewGuid().ToString('N'))"; $pipe = $null; $child = $null
    try {
        $sec = New-Object IO.Pipes.PipeSecurity
        $sec.AddAccessRule((New-Object IO.Pipes.PipeAccessRule([Security.Principal.WindowsIdentity]::GetCurrent().User, 'FullControl', 'Allow')))
        $pipe = New-Object IO.Pipes.NamedPipeServerStream($name, 'InOut', 1, 'Byte', 'Asynchronous', 4096, 4096, $sec)   # with a buffer, so asking never blocks
        $env:NORTHSTAR_WHO = $name
        try { $id = [NsRights]::Start("powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$file`"", (Split-Path -Parent $file)) }
        finally { Remove-Item Env:NORTHSTAR_WHO -ErrorAction SilentlyContinue }
        $child = [Diagnostics.Process]::GetProcessById($id); $null = $child.Handle   # keeps ExitCode readable
        $wait = $pipe.WaitForConnectionAsync(); $end = (Get-Date).AddSeconds($waitSec)
        while (-not $wait.Wait(250)) { if ($child.HasExited) { throw "it ended at once (code $($child.ExitCode))" }; if ((Get-Date) -gt $end) { throw 'it did not answer' } }
        if ([NsRights]::PipeClient($pipe.SafePipeHandle.DangerousGetHandle()) -ne $id) { throw 'another program answered' }
        $r = New-Object IO.StreamReader($pipe); $w = New-Object IO.StreamWriter($pipe); $w.AutoFlush = $true
    } catch {
        $script:DropAdminError = "$($_.Exception.Message)"
        if ($child -and -not $child.HasExited) { try { $child.Kill(); $null = $child.WaitForExit(5000) } catch {} }
        if ($pipe) { $pipe.Dispose() }
        return $null
    }
    # The only thing done with admin rights from here on: a process id in, its user's SID (or an empty line) out.
    try {
        while ($null -ne ($q = $r.ReadLine())) {
            $n = 0; $a = ''
            if ([int]::TryParse($q, [ref]$n) -and $n -gt 0) { $a = [string][NsRights]::SidOf($n) }
            $w.WriteLine($a)
        }
    } catch {}   # the pipe broke: the other end is gone
    $child.WaitForExit(); $pipe.Dispose()
    return $child.ExitCode
}
# In the started-again script: connect to the part that kept the rights. No-op otherwise.
function Connect-WhoPipe {
    $name = $env:NORTHSTAR_WHO; if (-not $name) { return }
    Remove-Item Env:NORTHSTAR_WHO   # programs started from here have no use for it
    $c = New-Object IO.Pipes.NamedPipeClientStream('.', $name, 'InOut', 'Asynchronous')
    $c.Connect(20000)
    $w = New-Object IO.StreamWriter($c); $w.AutoFlush = $true
    $script:WhoPipe = @{ in = (New-Object IO.StreamReader($c)); out = $w }
}
# The SID of the user a process runs as, '' when nobody can tell (callers refuse or log that).
#   the part with the rights is stuck: end with code 3, and it starts the script again (gateway.ps1)
#   it is gone: $WhoLost. Your own programs can still be read, so the page on this PC goes on; Test-Access refuses the rest.
$WhoLost = $false
function Get-ProcSid([int]$id) {
    $s = [NsRights]::SidOf($id)
    if ($s -or -not $script:WhoPipe -or $script:WhoLost) { return [string]$s }
    $why = 'gone'
    try {
        $script:WhoPipe.out.WriteLine([string]$id)
        $t = $script:WhoPipe.in.ReadLineAsync()
        if (-not $t.Wait(10000)) { $why = 'stuck' } elseif ($null -ne $t.Result) { return [string]$t.Result }
    } catch {}
    $canLog = [bool](Get-Command Log -ErrorAction SilentlyContinue)
    if ($why -eq 'stuck') {
        if ($canLog) { Log 'the part that knows callers (tools\drop-admin.ps1) does not answer: starting again' }
        [Environment]::Exit(3)
    }
    $script:WhoLost = $true
    if ($canLog) { Log 'the part that knows callers (tools\drop-admin.ps1) is gone: your phone is refused until the "Northstar Gateway" task is restarted' }
    return ''
}
# Northstar programs still running with admin rights (started before this change) can't be stopped by the gateway once it
# has none: stop them now. Returns whether Code's workspace was one of them, so it can be opened again.
function Stop-ElevatedLeftovers([string[]]$roots) {
    $code = $false
    foreach ($p in @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID })) {
        $f = ''; try { $f = [string]$p.MainModule.FileName } catch {}
        if (-not $f -or -not ($roots | Where-Object { $f.StartsWith("$($_.TrimEnd('\'))\", [StringComparison]::OrdinalIgnoreCase) })) { continue }
        if (-not [NsRights]::Elevated($p.Id)) { continue }
        if ($p.ProcessName -in 'opencode', 'northstar-gate') { $code = $true }
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    }
    # Two of Northstar's scripts that stay running, too: the Magnitude bridge (it holds the model's port) and OpenCode's launcher.
    foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -match '\\magnitude-bridge\.ps1|\\agent\\launch\.ps1' })) {
        if ($p.ProcessId -ne $PID -and [NsRights]::Elevated($p.ProcessId)) { Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue }
    }
    return $code
}
