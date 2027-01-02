# Grant or remove a Windows user right (e.g. SeBatchLogonRight) for one account, via the LSA API (setup-agent-user.ps1; uninstall.ps1 has a copy of this in itself).
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Security.Principal;
public static class NsLsa {
    [StructLayout(LayoutKind.Sequential)] struct LSA_UNICODE_STRING { public ushort Length, MaximumLength; public IntPtr Buffer; }
    [StructLayout(LayoutKind.Sequential)] struct LSA_OBJECT_ATTRIBUTES { public int Length; public IntPtr RootDirectory, ObjectName; public uint Attributes; public IntPtr SecurityDescriptor, SecurityQualityOfService; }
    [DllImport("advapi32.dll")] static extern uint LsaOpenPolicy(IntPtr system, ref LSA_OBJECT_ATTRIBUTES attr, uint access, out IntPtr handle);
    [DllImport("advapi32.dll")] static extern uint LsaAddAccountRights(IntPtr h, byte[] sid, LSA_UNICODE_STRING[] rights, uint count);
    [DllImport("advapi32.dll")] static extern uint LsaRemoveAccountRights(IntPtr h, byte[] sid, bool all, LSA_UNICODE_STRING[] rights, uint count);
    [DllImport("advapi32.dll")] static extern uint LsaClose(IntPtr h);
    [DllImport("advapi32.dll")] static extern int LsaNtStatusToWinError(uint status);
    static LSA_UNICODE_STRING Str(string s) { var u = new LSA_UNICODE_STRING(); u.Buffer = Marshal.StringToHGlobalUni(s); u.Length = (ushort)(s.Length * 2); u.MaximumLength = (ushort)(u.Length + 2); return u; }
    public static int Set(string sid, string right, bool add) {
        var a = new LSA_OBJECT_ATTRIBUTES(); IntPtr h;
        uint st = LsaOpenPolicy(IntPtr.Zero, ref a, 0x00000800 | 0x00000010 /* LOOKUP_NAMES | CREATE_ACCOUNT */, out h);
        if (st != 0) return LsaNtStatusToWinError(st);
        try {
            var s = new SecurityIdentifier(sid); byte[] b = new byte[s.BinaryLength]; s.GetBinaryForm(b, 0);
            var r = new[] { Str(right) };
            st = add ? LsaAddAccountRights(h, b, r, 1) : LsaRemoveAccountRights(h, b, false, r, 1);
            Marshal.FreeHGlobal(r[0].Buffer);
            return st == 0 ? 0 : LsaNtStatusToWinError(st);
        } finally { LsaClose(h); }
    }
}
'@
