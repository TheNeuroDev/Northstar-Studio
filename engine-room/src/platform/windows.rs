//! Windows: who opened a connection, the job objects that keep child programs with this one, hidden console windows, graphics cards.
use super::{Adapter, Ends, Local, Program, Right, Trace};
use std::{ffi::c_void, net::IpAddr, path::PathBuf};
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{
        Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE, HLOCAL, LocalFree, STATUS_INFO_LENGTH_MISMATCH, SYSTEMTIME, WAIT_OBJECT_0},
        Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1},
        NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_CONNECTIONS},
        Networking::WinSock::{AF_INET, AF_INET6},
        Security::{ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, GetAce, PSECURITY_DESCRIPTOR, Authentication::Identity::{LsaEnumerateLogonSessions, LsaFreeReturnBuffer, LsaGetLogonSessionData, SECURITY_LOGON_TYPE as Kind}, Authorization::{ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT}, PSID, GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser},
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumePathNameW},
        System::{
            JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject, TerminateJobObject},
            Performance::{PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW},
            Power::{PowerClearRequest, PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest},
            Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW},
            Services::{CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_QUERY_STATUS, SERVICE_STATUS_PROCESS},
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            SystemServices::POWER_REQUEST_CONTEXT_VERSION,
            Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, GetCurrentProcess, POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0, INFINITE, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_NAME_WIN32, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject},
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
        },
    },
    core::{PCWSTR, PWSTR, w},
};

struct Owned(HANDLE);
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}
impl Drop for Owned {
    fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } }
}

/// The connection table of this computer, one address family. Another connection can open between asking for its size and
/// reading it, so a table that no longer fits is asked for again.
fn table(family: u32) -> Option<Vec<u32>> {
    let mut size = 0u32;
    for _ in 0..5 {
        let mut buf = vec![0u32; (size as usize + 4096).div_ceil(4)]; // u32: the rows need 4-byte alignment
        size = (buf.len() * 4) as u32;
        let r = unsafe { GetExtendedTcpTable(Some(buf.as_mut_ptr().cast::<c_void>()), &mut size, false, family, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) };
        if r == 0 { return Some(buf); }
        if r != ERROR_INSUFFICIENT_BUFFER.0 { return None; }
    }
    None
}
fn port(raw: u32) -> u16 { u16::from_be((raw & 0xffff) as u16) }
fn rows<T: Copy>(buf: &[u32]) -> Vec<T> {
    let n = buf.first().copied().unwrap_or(0) as usize;
    let fits = (buf.len() * 4).saturating_sub(4) / size_of::<T>();
    let first = unsafe { buf.as_ptr().add(1).cast::<T>() };
    (0..n.min(fits)).map(|i| unsafe { first.add(i).read_unaligned() }).collect()
}
/// The process at the caller's end: the row whose own end is the caller and whose other end is ours, address and port both.
/// (Ports alone are not enough: a program can use the browser's port number on another loopback address.)
fn pid_of(e: Ends) -> Result<Option<u32>, ()> {
    match (e.caller.ip(), e.here.ip()) {
        (IpAddr::V4(c), IpAddr::V4(h)) => {
            let (c, h) = (u32::from_ne_bytes(c.octets()), u32::from_ne_bytes(h.octets()));
            let t = table(AF_INET.0 as u32).ok_or(())?;
            Ok(rows::<MIB_TCPROW_OWNER_PID>(&t).iter().find(|r| r.dwLocalAddr == c && port(r.dwLocalPort) == e.caller.port() && r.dwRemoteAddr == h && port(r.dwRemotePort) == e.here.port()).map(|r| r.dwOwningPid))
        }
        (IpAddr::V6(c), IpAddr::V6(h)) => {
            let (c, h) = (c.octets(), h.octets());
            let t = table(AF_INET6.0 as u32).ok_or(())?;
            Ok(rows::<MIB_TCP6ROW_OWNER_PID>(&t).iter().find(|r| r.ucLocalAddr == c && port(r.dwLocalPort) == e.caller.port() && r.ucRemoteAddr == h && port(r.dwRemotePort) == e.here.port()).map(|r| r.dwOwningPid))
        }
        _ => Ok(None),
    }
}
/// The account a process runs as, as Windows writes it (S-1-5-...). None: this program may not read it.
unsafe fn sid_text(sid: PSID) -> Option<String> {
    unsafe {
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut text).ok()?;
        let s = text.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        s
    }
}
fn user_of(process: HANDLE) -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned(token);
        let mut buf = [0u64; 32]; // a SID is 68 bytes at most
        let mut len = 0;
        GetTokenInformation(token.0, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut len).ok()?;
        let user = &*buf.as_ptr().cast::<TOKEN_USER>();
        sid_text(user.User.Sid)
    }
}
/// The process of a Windows service. Any account may ask.
fn service_pid(name: PCWSTR) -> Option<u32> {
    unsafe {
        let m = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT).ok()?;
        let s = OpenServiceW(m, name, SERVICE_QUERY_STATUS);
        let mut st = SERVICE_STATUS_PROCESS::default();
        let mut need = 0;
        let ok = s.as_ref().is_ok_and(|s| {
            let b = std::slice::from_raw_parts_mut((&raw mut st).cast::<u8>(), size_of::<SERVICE_STATUS_PROCESS>());
            QueryServiceStatusEx(*s, SC_STATUS_PROCESS_INFO, Some(b), &mut need).is_ok()
        });
        if let Ok(s) = s { let _ = CloseServiceHandle(s); }
        let _ = CloseServiceHandle(m);
        (ok && st.dwProcessId != 0).then_some(st.dwProcessId)
    }
}
/// The start of a row in Windows' own list of processes (SYSTEM_PROCESS_INFORMATION).
#[repr(C)]
#[derive(Clone, Copy)]
struct ProcessRow { next: u32, _threads: u32, _private: i64, _faults: u32, _threads_at_most: u32, _cycles: u64, created: i64, _user: i64, _kernel: i64, name_bytes: u16, _name_room: u16, name: *const u16, _priority: i32, pid: usize, parent: usize }
struct Process { pid: u32, parent: u32, created: i64, name: String }
/// Every process. Any account may ask, also about processes it may not open.
fn processes() -> Vec<Process> {
    let mut out = Vec::new();
    let mut size = 512 * 1024u32;
    for _ in 0..5 {
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let room = (buf.len() * 8) as u32;
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast(), room, &mut size) };
        if r == STATUS_INFO_LENGTH_MISMATCH { size += 64 * 1024; continue; }
        if r.is_err() { return out; }
        let (start, len) = (buf.as_ptr().cast::<u8>(), room as usize);
        let mut at = 0usize;
        while at + size_of::<ProcessRow>() <= len {
            let row = unsafe { start.add(at).cast::<ProcessRow>().read_unaligned() };
            let name = if row.name.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(row.name, usize::from(row.name_bytes / 2)) }) };
            out.push(Process { pid: row.pid as u32, parent: row.parent as u32, created: row.created, name });
            if row.next == 0 { break; }
            at += row.next as usize;
        }
        return out;
    }
    out
}
/// Is this process that service, or started by it? Tailscale's service starts a second tailscaled that does the work, and
/// the SSH service a process per connection. A process number is used again after its owner ended, so a parent only counts
/// when it is older than its child.
fn belongs_to(pid: u32, service: PCWSTR, all: &[Process]) -> bool {
    let Some(service) = service_pid(service) else { return false };
    let mut at = pid;
    for _ in 0..4 {
        if at == service { return true; }
        let Some(p) = all.iter().find(|p| p.pid == at) else { return false };
        if !all.iter().any(|q| q.pid == p.parent && q.created <= p.created) { return false; }
        at = p.parent;
    }
    false
}

pub fn trace(e: Ends) -> Trace {
    let mut pid = None;
    for _ in 0..3 {
        match pid_of(e) { Err(()) => return Trace::NotHere, Ok(Some(p)) => { pid = Some(p); break; } Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)) }
    }
    let Some(pid) = pid.filter(|p| *p != 0) else { return Trace::NoOne };
    let all = processes();
    // By its service, not by name or account: a standard account may not read a system service's account, and anyone can
    // give a program the name tailscaled.
    if belongs_to(pid, w!("Tailscale"), &all) { return Trace::Tailscale; }
    let program = all.iter().find(|p| p.pid == pid).map(|p| p.name.clone()).unwrap_or_default();
    let id = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Owned).and_then(|h| user_of(h.0));
    // A tunnel that the SSH service itself carries. (Mostly its part for the signed-in user does, and that has the user's account.)
    if id.as_deref() == Some("S-1-5-18") && belongs_to(pid, w!("sshd"), &all) { return Trace::Ssh; }
    match id { Some(id) => Trace::User { id, program }, None => Trace::Unreadable { program } }
}
/// The times that this account signed in to Windows and is still signed in, each with a number of its own. A task that starts without a
/// sign-in is not among them.
pub fn sign_ins() -> Vec<i64> {
    let Some(me) = own_user() else { return Vec::new() };
    let (mut n, mut l, mut out) = (0u32, std::ptr::null_mut(), Vec::new());
    unsafe {
        if LsaEnumerateLogonSessions(&mut n, &mut l).is_err() { return out; }
        for i in 0..n as usize {
            let mut d = std::ptr::null_mut();
            if LsaGetLogonSessionData(l.add(i), &mut d).is_err() || d.is_null() { continue; }
            let at_the_computer = [Kind::Interactive, Kind::RemoteInteractive, Kind::CachedInteractive, Kind::CachedRemoteInteractive, Kind::Unlock, Kind::CachedUnlock].iter().any(|k| k.0 as u32 == (*d).LogonType);
            if at_the_computer && !(*d).Sid.is_invalid() && sid_text((*d).Sid).as_deref() == Some(&me) { out.push(i64::from((*d).LogonId.HighPart) << 32 | i64::from((*d).LogonId.LowPart)); }
            let _ = LsaFreeReturnBuffer(d.cast());
        }
        let _ = LsaFreeReturnBuffer(l.cast());
    }
    out
}
pub fn own_user() -> Option<String> { user_of(unsafe { GetCurrentProcess() }) }
/// Has this program an administrator's rights?
pub fn elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() { return false; }
        let token = Owned(token);
        let (mut is, mut len) = (TOKEN_ELEVATION::default(), 0);
        GetTokenInformation(token.0, TokenElevation, Some((&raw mut is).cast()), size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok() && is.TokenIsElevated != 0
    }
}
pub fn tailscale() -> Option<PathBuf> { std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Tailscale\\tailscale.exe")).filter(|p| p.is_file()) }

/// Programs put in here end when this one does, however it ends. What they start does not: a model that is loaded stays
/// loaded when the gateway restarts, as before.
pub struct Together(Owned);
fn job_object(more: JOB_OBJECT_LIMIT) -> windows::core::Result<Owned> {
    unsafe {
        let job = Owned(CreateJobObjectW(None, PCWSTR::null())?);
        let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | more;
        SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const i).cast(), size_of_val(&i) as u32)?;
        Ok(job)
    }
}
impl Together {
    pub fn new() -> Option<Self> { job_object(JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK).ok().map(Together) }
    pub fn add(&self, c: &tokio::process::Child) -> bool { c.raw_handle().is_some_and(|h| unsafe { AssignProcessToJobObject(self.0.0, HANDLE(h)) }.is_ok()) }
}
// Lets a process that was started standing still run. (ntdll has it since Windows XP; the usual way needs the thread's handle, which
// Rust's own process type throws away.)
windows_link::link!("ntdll.dll" "system" fn NtResumeProcess(process: *mut c_void) -> i32);

/// One engine with everything it starts. All of it ends with this value, and with this program, however that ends: the engine is put
/// in here before its first instruction runs, and nothing it starts can leave.
/// One moment is left: this program ended between the two (seen in the tests). That engine stays paused, without memory or graphics card,
/// until the next start ends it (engines\old.rs) or the old gateway's next switch does (mode.ps1).
pub struct Group(Owned);
impl Group {
    pub fn new() -> std::io::Result<Group> { Ok(Group(job_object(JOB_OBJECT_LIMIT(0))?)) }
    pub fn start(&self, c: &mut tokio::process::Command) -> std::io::Result<tokio::process::Child> {
        c.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0).kill_on_drop(true);
        let mut child = c.spawn()?;
        let r = child.raw_handle().ok_or_else(|| std::io::Error::other("it ended at once")).and_then(|h| unsafe {
            AssignProcessToJobObject(self.0.0, HANDLE(h))?;
            if NtResumeProcess(h) < 0 { return Err(std::io::Error::other("it could not be let go")); }
            Ok(())
        });
        if let Err(e) = r { let _ = child.start_kill(); return Err(e); }
        Ok(child)
    }
    pub fn end(&self) { unsafe { let _ = TerminateJobObject(self.0.0, 1); } }
    /// The processes that still run. None: Windows doesn't say.
    pub fn pids(&self) -> Option<Vec<u32>> {
        let mut buf = [0usize; 513]; // two numbers, then the list
        unsafe {
            QueryInformationJobObject(Some(self.0.0), JobObjectBasicProcessIdList, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32, None).ok()?;
            let n = (*buf.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>()).NumberOfProcessIdsInList as usize;
            Some(buf.iter().skip(1).take(n).map(|p| *p as u32).collect())
        }
    }
}

struct Key(HKEY);
impl Drop for Key { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }
fn key(base: HKEY, path: &str) -> Option<Key> {
    let p: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let mut k = HKEY::default();
    unsafe { RegOpenKeyExW(base, PCWSTR(p.as_ptr()), None, KEY_READ, &mut k) }.ok().ok()?;
    Some(Key(k))
}
fn value(k: &Key, name: &str) -> Option<Vec<u8>> {
    let n: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let (mut buf, mut len, mut kind) = ([0u8; 1024], 1024u32, REG_VALUE_TYPE::default());
    unsafe { RegQueryValueExW(k.0, PCWSTR(n.as_ptr()), None, Some(&mut kind), Some(buf.as_mut_ptr()), Some(&mut len)) }.ok().ok()?;
    buf.get(..len as usize).map(<[u8]>::to_vec)
}
fn words(b: &[u8]) -> String { String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()).trim_end_matches('\0').to_string() }
/// The graphics cards that Windows has a driver for, from the driver's own entry in the registry: its memory size is right for every
/// card (other places stop at 4 GB). Needs no administrator.
pub fn adapters() -> Vec<Adapter> { adapters_in(HKEY_LOCAL_MACHINE, "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}") }
fn adapters_in(base: HKEY, path: &str) -> Vec<Adapter> {
    (0..64).filter_map(|i| {
        let k = key(base, &format!("{path}\\{i:04}"))?;
        let id = words(&value(&k, "MatchingDeviceId")?).to_ascii_lowercase();
        let vendor = id.split_once("ven_")?.1.get(..4)?.to_string(); // no PCI card (a virtual display) has none
        let size = value(&k, "HardwareInformation.qwMemorySize").and_then(|b| b.first_chunk::<8>().map(|b| u64::from_le_bytes(*b))).unwrap_or(0);
        Some(Adapter { vendor, name: value(&k, "DriverDesc").map(|b| words(&b)).unwrap_or_default(), memory: size })
    }).collect()
}

/// This computer's memory in bytes: what programs can have right now, and all of it.
pub fn ram() -> Option<(u64, u64)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some((m.ullAvailPhys, m.ullTotalPhys))
}
struct Query(PDH_HQUERY);
impl Drop for Query { fn drop(&mut self) { unsafe { PdhCloseQuery(self.0); } } }
/// One of Windows' own counters for every graphics card, as Task Manager shows them: the counter's name for the card, and bytes.
fn counters(path: PCWSTR) -> Option<Vec<(String, u64)>> {
    let mut q = PDH_HQUERY::default();
    if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut q) } != 0 { return None; }
    let q = Query(q);
    let mut c = PDH_HCOUNTER::default();
    if unsafe { PdhAddEnglishCounterW(q.0, path, 0, &mut c) } != 0 || unsafe { PdhCollectQueryData(q.0) } != 0 { return None; }
    let (mut size, mut n) = (0u32, 0u32);
    for _ in 0..5 {
        let mut buf = vec![0u64; (size as usize).div_ceil(8)]; // u64: the items need 8-byte alignment. The names lie behind them.
        let at = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        match unsafe { PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut size, &mut n, (!buf.is_empty()).then_some(at)) } {
            PDH_MORE_DATA => {}
            0 if buf.is_empty() => return Some(Vec::new()),
            0 => {
                let fits = (buf.len() * 8) / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                return Some((0..(n as usize).min(fits)).filter_map(|i| unsafe { let x = at.add(i).read(); (x.FmtValue.CStatus < 2).then(|| Some((x.szName.to_string().ok()?.to_ascii_lowercase(), u64::try_from(x.FmtValue.Anonymous.largeValue).ok()?)))? }).collect());
            }
            _ => return None,
        }
    }
    None
}
/// How much of this graphics card's memory all programs together use, and how much it has, in bytes. For cards whose driver has no meter
/// of its own. A card inside the processor uses the computer's memory: that counts for it.
pub fn card_in_use(name: &str) -> Option<(u64, u64)> {
    let f: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let all = (0..64).map_while(|i| unsafe { f.EnumAdapters1(i) }.ok()).filter_map(|a| unsafe { a.GetDesc1() }.ok());
    let card = all.filter(|d| words(&d.Description.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).trim().eq_ignore_ascii_case(name.trim())).max_by_key(|d| d.DedicatedVideoMemory)?;
    let own = format!("luid_0x{:08x}_0x{:08x}_", card.AdapterLuid.HighPart, card.AdapterLuid.LowPart);
    let used = |path| Some(counters(path)?.into_iter().filter(|(n, _)| n.starts_with(&own)).map(|(_, b)| b).sum::<u64>());
    let (mut busy, mut has) = (used(w!("\\GPU Adapter Memory(*)\\Dedicated Usage"))?, card.DedicatedVideoMemory as u64);
    if has < 3 << 30 { busy += used(w!("\\GPU Adapter Memory(*)\\Shared Usage"))?; has += card.SharedSystemMemory as u64; }
    (has > 0).then_some((busy, has))
}

/// The computer doesn't go to sleep by itself while this lives. The screen may.
pub struct Awake(Owned);
impl Awake {
    pub fn new(why: &str) -> Option<Awake> {
        let mut text: Vec<u16> = why.encode_utf16().chain([0]).collect();
        unsafe {
            let c = REASON_CONTEXT { Version: POWER_REQUEST_CONTEXT_VERSION, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(text.as_mut_ptr()) } };
            let h = Owned(PowerCreateRequest(&c).ok()?);
            PowerSetRequest(h.0, PowerRequestSystemRequired).ok()?;
            Some(Awake(h))
        }
    }
}
impl Drop for Awake { fn drop(&mut self) { unsafe { let _ = PowerClearRequest(self.0.0, PowerRequestSystemRequired); } } }

/// A folder that only this account, administrators and Windows itself may open from now on, with all that is in it. A folder at the top of a
/// drive lets every account of the computer change what lies in it.
pub fn only_mine(d: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let me = own_user().ok_or("this account has no name")?;
    let exe = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("System32").join("icacls.exe");
    let mut c = std::process::Command::new(exe);
    c.arg(d).args(["/inheritance:r", "/grant:r", &format!("*{me}:(OI)(CI)F"), "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F", "/Q"]).creation_flags(0x0800_0000);
    let o = c.output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}
/// Who may do what in a folder. None: this account can't read that. A drive that keeps no such lists (a USB drive, mostly) lets everybody
/// do everything.
pub fn rights(folder: &std::path::Path) -> Option<Vec<Right>> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let (mut acl, mut all, mut l) = (std::ptr::null_mut::<ACL>(), PSECURITY_DESCRIPTOR::default(), Vec::new());
    unsafe {
        GetNamedSecurityInfoW(PCWSTR(wide.as_ptr()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(&mut acl), None, &mut all).ok().ok()?;
        if acl.is_null() { l.push(Right { yes: true, who: "S-1-1-0".into(), may: 0x1000_0000 }); } else {
            for i in 0..u32::from((*acl).AceCount) {
                let mut a = std::ptr::null_mut();
                if GetAce(acl, i, &mut a).is_err() { continue; }
                let a = a.cast::<ACCESS_ALLOWED_ACE>(); // one that keeps out is built the same way
                let kind = (*a).Header.AceType;
                if kind > 1 { continue; } // for programs of a kind, or for a log
                if let Some(who) = sid_text(PSID((&raw mut (*a).SidStart).cast())) { l.push(Right { yes: kind == 0, who, may: (*a).Mask }); }
            }
        }
        let _ = LocalFree(Some(HLOCAL(all.0)));
    }
    Some(l)
}
pub fn hide(c: &mut tokio::process::Command) { c.creation_flags(0x0800_0000); } // CREATE_NO_WINDOW
pub fn wait_for_end(pid: u32) {
    if let Ok(h) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } { let h = Owned(h); unsafe { WaitForSingleObject(h.0, INFINITE); } }
}
/// A link or junction: it could lead out of a folder. A file that OneDrive keeps carries the same mark (0x400) and is none: what lies in
/// such a folder would stay out of an export, without a word.
pub fn is_link(m: &std::fs::Metadata) -> bool { m.file_type().is_symlink() }
/// Which program is connected to which address, also on this computer.
pub fn peers() -> Vec<(u32, IpAddr)> {
    let four = table(AF_INET.0 as u32).map(|t| rows::<MIB_TCPROW_OWNER_PID>(&t)).unwrap_or_default();
    let six = table(AF_INET6.0 as u32).map(|t| rows::<MIB_TCP6ROW_OWNER_PID>(&t)).unwrap_or_default();
    four.iter().map(|r| (r.dwOwningPid, IpAddr::from(r.dwRemoteAddr.to_ne_bytes()))).chain(six.iter().map(|r| (r.dwOwningPid, IpAddr::from(r.ucRemoteAddr)))).collect()
}
/// `ms` since 1970, in this computer's time zone.
pub fn local(ms: i64) -> Local {
    let t = (ms + 11_644_473_600_000).max(0) as u64 * 10_000; // Windows counts from 1601, in tenths of a microsecond
    let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe { if FileTimeToSystemTime(&f, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() { l = u; } }
    Local { year: i32::from(l.wYear), month: l.wMonth.into(), day: l.wDay.into(), hour: l.wHour.into(), minute: l.wMinute.into(), second: l.wSecond.into() }
}
fn path_of(pid: u32) -> Option<PathBuf> {
    let h = Owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let (mut buf, mut len) = ([0u16; 1024], 1024u32);
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    buf.get(..len as usize).map(|b| String::from_utf16_lossy(b).into())
}
/// Every running program. A child counts as one only when it is younger than the parent that Windows names: numbers are used again.
pub fn programs() -> Vec<Program> {
    let all = processes();
    all.iter().map(|p| Program { pid: p.pid, parent: if all.iter().any(|q| q.pid == p.parent && q.created <= p.created) { p.parent } else { 0 }, name: p.name.clone(), path: path_of(p.pid).unwrap_or_default() }).collect()
}
/// Ends one program, if it is still the same one. False: it still runs (this account may not end it).
pub fn end_program(p: &Program) -> bool {
    let Ok(h) = (unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, p.pid) }) else { return !processes().iter().any(|q| q.pid == p.pid && q.name == p.name) };
    let h = Owned(h);
    if path_of(p.pid).unwrap_or_default() != p.path { return true; }
    unsafe { let _ = TerminateProcess(h.0, 1); WaitForSingleObject(h.0, 30_000) == WAIT_OBJECT_0 }
}
/// Python's place in one of its environments.
pub const PYTHON: &str = "Scripts\\python.exe";
/// Which disk a folder is on (or will be), how much of it is free for this user, and how big it is.
pub fn disk(folder: &std::path::Path) -> Option<(String, u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    let at = folder.ancestors().find(|p| p.exists())?;
    let wide: Vec<u16> = at.as_os_str().encode_wide().chain([0]).collect();
    let mut volume = [0u16; 512];
    let (mut free, mut all) = (0u64, 0u64);
    unsafe {
        GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), Some(&mut all), None).ok()?;
        GetVolumePathNameW(PCWSTR(wide.as_ptr()), &mut volume).ok()?;
    }
    Some((String::from_utf16_lossy(&volume).trim_end_matches('\0').to_lowercase(), free, all))
}
windows_link::link!("kernel32.dll" "system" fn GetLogicalDrives() -> u32);
windows_link::link!("kernel32.dll" "system" fn GetDiskFreeSpaceW(root: *const u16, sectors: *mut u32, bytes: *mut u32, free: *mut u32, all: *mut u32) -> i32);
windows_link::link!("kernel32.dll" "system" fn GetDriveTypeW(root: *const u16) -> u32);
windows_link::link!("kernel32.dll" "system" fn SetThreadErrorMode(mode: u32, was: *mut u32) -> i32);
windows_link::link!("kernel32.dll" "system" fn GetVolumeInformationW(root: *const u16, name: *mut u16, name_len: u32, serial: *mut u32, longest: *mut u32, flags: *mut u32, system: *mut u16, system_len: u32) -> i32);
windows_link::link!("kernel32.dll" "system" fn GetVolumeNameForVolumeMountPointW(at: *const u16, volume: *mut u16, len: u32) -> i32);
windows_link::link!("kernel32.dll" "system" fn DeviceIoControl(device: *mut c_void, what: u32, from: *const c_void, from_len: u32, to: *mut c_void, to_len: u32, got: *mut u32, later: *mut c_void) -> i32);
fn up_to_zero(b: &[u16]) -> String { String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or_default()) }
/// The numbers of the disks that a folder's drive lies on: C: and D: can be two parts of one. Empty: another computer's, or Windows doesn't
/// say. It takes no special rights.
pub fn pieces(folder: &std::path::Path) -> Vec<String> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    let of = || -> Option<Vec<String>> {
        let at: Vec<u16> = disk(folder)?.0.encode_utf16().chain([0]).collect();
        let mut volume = [0u16; 64];
        if unsafe { GetVolumeNameForVolumeMountPointW(at.as_ptr(), volume.as_mut_ptr(), 64) } == 0 { return None; }
        let volume = up_to_zero(&volume);
        // Without the last \ it is the drive itself, not its topmost folder. Nothing is read from it.
        let f = std::fs::File::options().access_mode(0).share_mode(7).open(volume.trim_end_matches('\\')).ok()?;
        // IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: how many, then 24 bytes for each, which begin with the disk's number.
        let (mut b, mut got) = ([0u64; 97], 0u32);
        if unsafe { DeviceIoControl(f.as_raw_handle(), 0x0056_0000, std::ptr::null(), 0, b.as_mut_ptr().cast(), size_of_val(&b) as u32, &mut got, std::ptr::null_mut()) } == 0 { return None; }
        let n = (*b.first()? as u32) as usize;
        b.get(1..)?.chunks(3).take(n).map(|c| c.first().map(|c| (*c as u32).to_string())).collect()
    };
    of().unwrap_or_default()
}
/// The biggest file that a folder's drive can hold. None: as big as the drive.
pub fn largest_file(folder: &std::path::Path) -> Option<u64> {
    let root: Vec<u16> = disk(folder)?.0.encode_utf16().chain([0]).collect();
    let (mut system, none) = ([0u16; 32], std::ptr::null_mut);
    if unsafe { GetVolumeInformationW(root.as_ptr(), std::ptr::null_mut(), 0, none(), none(), none(), system.as_mut_ptr(), 32) } == 0 { return None; }
    up_to_zero(&system).to_uppercase().starts_with("FAT").then_some(u32::MAX.into()) // FAT32 and FAT; exFAT begins otherwise
}
/// Every file takes whole blocks of this size on a folder's drive: 128 KB each on a big exFAT stick.
pub fn block(folder: &std::path::Path) -> Option<u64> {
    let root: Vec<u16> = disk(folder)?.0.encode_utf16().chain([0]).collect();
    let (mut sectors, mut bytes, mut free, mut all) = (0u32, 0u32, 0u32, 0u32);
    (unsafe { GetDiskFreeSpaceW(root.as_ptr(), &mut sectors, &mut bytes, &mut free, &mut all) } != 0).then(|| u64::from(sectors) * u64::from(bytes)).filter(|n| *n > 0)
}
/// From now on this thread gets an error for a drive without a disk in it, and the screen no window that asks for one.
pub fn no_windows() { unsafe { SetThreadErrorMode(1, std::ptr::null_mut()); } }
/// Every drive with a letter that something can be copied to: disks, USB drives and shares. A reader without a card in it is none.
pub fn drives() -> Vec<super::Drive> {
    let mut was = 0;
    unsafe { SetThreadErrorMode(1, &mut was); } // no window that asks for a disk
    let all = unsafe { GetLogicalDrives() };
    let l = (0..26u8).filter(|i| all >> i & 1 == 1).filter_map(|i| {
        let letter = format!("{}:", char::from(b'A' + i));
        let root: Vec<u16> = format!("{letter}\\").encode_utf16().chain([0]).collect();
        // 2 can be pulled out, 3 is built in, 4 is another computer's.
        if !(2..=4).contains(&unsafe { GetDriveTypeW(root.as_ptr()) }) { return None; }
        let mut name = [0u16; 261];
        let none = std::ptr::null_mut;
        if unsafe { GetVolumeInformationW(root.as_ptr(), name.as_mut_ptr(), 261, none(), none(), none(), std::ptr::null_mut(), 0) } == 0 { return None; }
        let path = PathBuf::from(format!("{letter}\\"));
        let (_, free, total) = disk(&path)?;
        let name = up_to_zero(&name);
        Some(super::Drive { path, name: if name.is_empty() { letter } else { format!("{name} ({letter})") }, free, total })
    }).collect();
    unsafe { SetThreadErrorMode(was, std::ptr::null_mut()); }
    l
}
/// The number that a drive got when it was formatted: two drives at the same letter have two. None: it doesn't say, or it isn't there.
pub fn volume(folder: &std::path::Path) -> Option<String> {
    let root: Vec<u16> = disk(folder)?.0.encode_utf16().chain([0]).collect();
    let (mut number, none) = (0u32, std::ptr::null_mut);
    (unsafe { GetVolumeInformationW(root.as_ptr(), std::ptr::null_mut(), 0, &mut number, none(), none(), std::ptr::null_mut(), 0) } != 0 && number != 0).then(|| format!("{number:08x}"))
}
/// Is there a drive at this letter? Nothing is read from it, so one that sleeps goes on sleeping. Without a letter nobody can tell: true.
pub fn connected(folder: &std::path::Path) -> bool {
    let Some([d, b':', ..]) = folder.to_str().map(str::as_bytes) else { return true };
    let i = d.to_ascii_uppercase().wrapping_sub(b'A');
    i >= 26 || unsafe { GetLogicalDrives() } >> i & 1 == 1
}
/// What this computer calls itself.
pub fn name() -> String { std::env::var("COMPUTERNAME").ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "this computer".into()) }
/// The folder that browsers save into. It can have been moved, and then only the registry knows where.
pub fn downloads() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let moved = key(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders").and_then(|k| value(&k, "{374DE290-123F-4565-9164-39C4925E467B}")).map(|b| words(&b));
    let moved = moved.and_then(|m| match m.strip_prefix("%USERPROFILE%\\") { Some(r) => Some(home.join(r)), None => Some(PathBuf::from(m)).filter(|p| p.is_absolute()) });
    Some(moved.unwrap_or_else(|| home.join("Downloads"))).filter(|p| p.is_dir())
}
windows_link::link!("kernel32.dll" "system" fn ProcessIdToSessionId(process: u32, session: *mut u32) -> i32);
/// Can this program open a window on the desktop? Not when it was started at boot, before anybody signed in.
pub fn has_desktop() -> bool { let mut s = 0; unsafe { ProcessIdToSessionId(std::process::id(), &mut s) != 0 && s != 0 } }
/// Opens the folder of a file, with the file marked.
pub fn show(p: &std::path::Path) -> bool {
    use std::os::windows::process::CommandExt;
    let Some(at) = std::env::var_os("WINDIR").filter(|_| has_desktop() && !p.to_string_lossy().contains('"')) else { return false };
    std::process::Command::new(PathBuf::from(at).join("explorer.exe")).raw_arg(format!("/select,\"{}\"", p.display())).spawn().is_ok()
}
/// A file that was unpacked may be run: Windows needs no word for that.
pub fn runnable(_: &std::path::Path) {}
fn quoted(t: &str) -> String { format!("'{}'", t.replace('\'', "''")) } // for PowerShell
/// Handed over in PowerShell's own way (base64), so that no quote is lost and the script's words don't stand in its own command line, where it would find itself.
fn powershell(script: &str) -> Result<String, String> {
    use {base64::Engine, std::os::windows::process::CommandExt};
    let script = base64::engine::general_purpose::STANDARD.encode(format!("$ProgressPreference = 'SilentlyContinue'; {script}").encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    let o = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &script]).stdin(std::process::Stdio::null()).creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(format!("{} {}", String::from_utf8_lossy(&o.stdout).trim(), String::from_utf8_lossy(&o.stderr).trim())) }
}
/// Starts a program that goes on when this one and everything it belongs to is ended. Windows starts it itself (as gw\setup.ps1 has the
/// uninstaller started), so that it isn't part of Northstar's scheduled task, and without a window.
pub fn detached(exe: &std::path::Path, args: &[String]) -> Result<(), String> {
    let line = std::iter::once(exe.display().to_string()).chain(args.iter().cloned()).map(|a| format!("\"{}\"", a.trim_end_matches('\\'))).collect::<Vec<_>>().join(" ");
    powershell(&format!("$ErrorActionPreference = 'Stop'; $s = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{{ ShowWindow = [uint16]0 }}; $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{{ CommandLine = {}; CurrentDirectory = $env:TEMP; ProcessStartupInformation = $s }}; if ($r.ReturnValue -ne 0) {{ throw \"Windows error $($r.ReturnValue)\" }}", quoted(&line))).map(|_| ())
}
/// Ends Northstar with everything in it, or starts it: its scheduled task, as scripts\engine-room.ps1 does.
pub fn northstar(root: &std::path::Path, on: bool) -> Result<(), String> {
    if on { return powershell("$ErrorActionPreference = 'Stop'; Start-ScheduledTask -TaskName 'Northstar Gateway'").map(|_| ()); }
    let (script, exe) = (quoted(&format!("*{}*", root.join("gateway.ps1").display())), quoted(&root.join("northstar.exe").display().to_string()));
    powershell(&format!("$ErrorActionPreference = 'Stop'; Stop-ScheduledTask -TaskName 'Northstar Gateway'; $ErrorActionPreference = 'SilentlyContinue'
Get-CimInstance Win32_Process -Filter \"Name='powershell.exe'\" | Where-Object {{ $_.CommandLine -like {script} }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}
for ($i = 0; $i -lt 40 -and (Get-Process northstar | Where-Object {{ $_.Path -eq {exe} }}); $i++) {{ Start-Sleep -Milliseconds 250 }}
Get-Process northstar | Where-Object {{ $_.Path -eq {exe} }} | Stop-Process -Force
Start-Sleep -Milliseconds 500
if (Get-Process northstar | Where-Object {{ $_.Path -eq {exe} }}) {{ [Console]::Out.Write('northstar.exe does not end'); exit 1 }}; exit 0")).map(|_| ())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_ALL_ACCESS, REG_BINARY, REG_OPTION_VOLATILE, REG_SZ, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW};
    fn wide(t: &str) -> Vec<u16> { t.encode_utf16().chain([0]).collect() }
    #[test]
    fn cards_as_windows_lists_them() {
        let base = format!("Software\\northstar-test-{}", std::process::id());
        let put = |n: &str, id: &str, name: &str, size: Option<u64>| unsafe {
            let mut k = HKEY::default();
            assert!(RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(wide(&format!("{base}\\{n}")).as_ptr()), None, PCWSTR::null(), REG_OPTION_VOLATILE, KEY_ALL_ACCESS, None, &mut k, None).is_ok());
            let k = Key(k);
            let text = |v: &str, t: &str| { let b: Vec<u8> = wide(t).iter().flat_map(|c| c.to_le_bytes()).collect(); assert!(RegSetValueExW(k.0, PCWSTR(wide(v).as_ptr()), None, REG_SZ, Some(&b)).is_ok()); };
            text("MatchingDeviceId", id);
            text("DriverDesc", name);
            if let Some(s) = size { assert!(RegSetValueExW(k.0, PCWSTR(wide("HardwareInformation.qwMemorySize").as_ptr()), None, REG_BINARY, Some(&s.to_le_bytes())).is_ok()); }
        };
        put("0000", "PCI\\VEN_10DE&DEV_0001", "Card One", Some(12 << 30));
        put("0001", "pci\\ven_1002&dev_0002", "Built in", None);
        put("0002", "ROOT\\BasicDisplay", "No card", None);
        let l: Vec<_> = adapters_in(HKEY_CURRENT_USER, &base).into_iter().map(|a| (a.vendor, a.name, a.memory >> 30)).collect();
        unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide(&base).as_ptr())); }
        assert_eq!(l, [("10de".into(), "Card One".into(), 12), ("1002".into(), "Built in".into(), 0)]);
    }
    #[test]
    fn programs_are_known_by_their_path_and_ended_by_it() {
        let mut c = std::process::Command::new("ping.exe").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let p = programs().into_iter().find(|p| p.pid == c.id()).unwrap();
        assert!(p.path.ends_with("ping.exe") || p.path.ends_with("PING.EXE"), "{p:?}");
        assert_eq!(p.parent, std::process::id());
        assert!(end_program(&Program { path: "C:\\another.exe".into(), ..p.clone() }) && c.try_wait().unwrap().is_none(), "another program got that number");
        assert!(end_program(&p));
        assert!(c.wait().is_ok() && end_program(&p));
        let l = local(1_767_225_599_000); // the last second of 2025 in universal time
        assert!(l.year == 2025 || l.year == 2026, "{l:?}");
        assert_eq!((l.minute % 15, l.second), (14, 59), "{l:?}");
    }
    #[test]
    fn a_drive_has_a_number_of_its_own() {
        let c = std::env::temp_dir();
        let n = volume(&c).unwrap();
        assert!(n.len() == 8 && volume(c.ancestors().last().unwrap()) == Some(n), "the same from any folder of it");
        assert!(connected(&c) && connected(std::path::Path::new("\\\\server\\share")));
        let free = (b'D'..=b'Z').rev().map(|l| PathBuf::from(format!("{}:\\", char::from(l)))).find(|p| !connected(p)).unwrap();
        assert!(volume(&free).is_none() && !free.exists());
        assert!(block(&c).is_some_and(|n| n.is_power_of_two() && n >= 512), "{:?}", block(&c));
    }
    #[test]
    fn memory_is_read_from_windows_own_counters() {
        let (free, all) = ram().unwrap();
        assert!(free > 0 && free < all && all > 1 << 30, "{free} of {all}");
        // A computer without a graphics card has no counter, and one with a card has it for that one only.
        for a in adapters() { if let Some((used, has)) = card_in_use(&a.name) { assert!(has > 0 && used < 1 << 40, "{a:?}: {used} of {has}"); } }
        assert_eq!(card_in_use("No card of this name"), None);
    }
    #[test]
    fn a_connection_is_seen_with_its_program() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let _c = std::net::TcpStream::connect(l.local_addr().expect("its address")).expect("connected");
        assert!(peers().contains(&(std::process::id(), IpAddr::from([127, 0, 0, 1]))));
    }
    #[test]
    fn a_junction_is_a_link_and_a_folder_is_none() {
        let d = std::env::temp_dir().join(format!("ns-link-{}", std::process::id()));
        std::fs::create_dir_all(d.join("there")).unwrap();
        assert!(std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/J"]).arg(d.join("way")).arg(d.join("there")).stdout(std::process::Stdio::null()).status().unwrap().success());
        let is = |n: &str| is_link(&std::fs::symlink_metadata(d.join(n)).unwrap());
        assert!(is("way") && !is("there"));
        std::fs::remove_dir(d.join("way")).unwrap();
        assert!(d.join("there").is_dir());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn a_folder_says_who_else_may_change_it() {
        use super::super::others_may_write; // this file stands in other programs too (tests\open)
        let d = std::env::temp_dir().join(format!("ns-rights-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let icacls = |a: &[&str]| assert!(std::process::Command::new("icacls.exe").arg(&d).args(a).stdout(std::process::Stdio::null()).status().unwrap().success(), "{a:?}");
        only_mine(&d).unwrap();
        assert!(rights(&d).unwrap().len() == 3 && !others_may_write(&d), "{:?}", rights(&d));
        // Users may read, then change; then everybody who signed in, only what is made in it later; then one is kept out first.
        icacls(&["/grant", "*S-1-5-32-545:(OI)(CI)RX"]);
        assert!(!others_may_write(&d), "{:?}", rights(&d));
        icacls(&["/grant", "*S-1-5-32-545:(OI)(CI)M"]);
        assert!(others_may_write(&d), "{:?}", rights(&d));
        icacls(&["/remove", "*S-1-5-32-545"]);
        assert!(!others_may_write(&d), "{:?}", rights(&d));
        icacls(&["/grant", "*S-1-5-11:(OI)(CI)(IO)M"]);
        assert!(others_may_write(&d), "{:?}", rights(&d));
        icacls(&["/remove", "*S-1-5-11"]);
        icacls(&["/grant", "*S-1-5-32-545:M"]);
        icacls(&["/deny", "*S-1-5-32-545:(WD,AD,DE)"]);
        assert!(!others_may_write(&d), "{:?}", rights(&d));
        icacls(&["/remove", "*S-1-5-32-545"]);
        assert_eq!(rights(&d.join("none")), None);
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn staying_awake_works_or_says_no() { drop(Awake::new("a test")); let _ = adapters(); }
}
