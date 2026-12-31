//! Where the system keeps Northstar's key, so that nobody types anything at a start: each way seals the key into something that only
//! this account on this computer can open again. More than one can be used for the same key; the first that opens it counts.
//!
//!   windows   Windows' own keeping for the account (DPAPI). Only while the account is signed in: Northstar's task starts before that
//!   chip      a key inside the computer's security chip (TPM), for this account only. Works before anyone has signed in. Making it takes the
//!             rights of an administrator, which Northstar's task has. It hangs on
//!             nothing that an update changes (no boot measurements), but a cleared or another chip has lost it: never the only way
//!   keychain  a Mac's keychain. Northstar starts there when its user signs in, and then it is open
//!   none      Linux, which only the tests use: kept as it is
pub struct Keeper { pub kind: &'static str, /// How many of its locks are kept and tried, the newest first.
    pub keep: usize, /// It works only while the account is signed in, so before that it is left as it is.
    pub sign_in: bool, pub seal: fn(&[u8]) -> Result<Vec<u8>, String>, pub open: fn(&[u8]) -> Result<Vec<u8>, String> }

#[cfg(windows)]
pub const KEEPERS: &[Keeper] = &[Keeper { kind: "windows", keep: 4, sign_in: true, seal: windows::seal, open: windows::open }, Keeper { kind: "chip", keep: 1, sign_in: false, seal: windows::chip_seal, open: windows::chip_open }];
#[cfg(target_os = "macos")]
pub const KEEPERS: &[Keeper] = &[Keeper { kind: "keychain", keep: 4, sign_in: false, seal: mac::seal, open: mac::open }];
#[cfg(not(any(windows, target_os = "macos")))]
pub const KEEPERS: &[Keeper] = &[Keeper { kind: "none", keep: 4, sign_in: false, seal: |b| Ok(b.to_vec()), open: |b| Ok(b.to_vec()) },
    // For the tests: one that takes a key and never gives it back. It must not count as a lock.
    #[cfg(test)] Keeper { kind: "one that lies", keep: 1, sign_in: false, seal: |b| Ok(b.to_vec()), open: |_| Ok(vec![0; 32]) }];

/// The security chip can't answer now, or not yet: it is locked for a while (32 wrong tries in two hours), busy, or its service isn't
/// there. Its key is still in it. What a cleared chip says is not known for sure, so everything that isn't in this list counts as lost.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn passing(why: &str) -> bool { ["0x80280921", "0x80280922", "0x80280908", "0x8028090A", "0x80280920", "0x80284", "0x80090030", "0x8009000E", "0x800706"].iter().any(|c| why.contains(c)) }

#[cfg(windows)]
pub mod windows {
    use windows::{Win32::{Foundation::{HLOCAL, LocalFree}, Security::{ACCESS_ALLOWED_ACE, ACL, Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1}, Cryptography::*, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetSecurityDescriptorDacl, GetSecurityDescriptorLength, GetSecurityDescriptorOwner, OBJECT_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID}}, core::{BOOL, HSTRING, Owned, PCWSTR, w}};
    type Out = Result<Vec<u8>, String>;
    fn word(e: windows::core::Error) -> String { format!("0x{:08X} {}", e.code().0, e.message()) }

    fn dpapi(b: &[u8], seal: bool) -> Out {
        let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
        let mut to = CRYPT_INTEGER_BLOB::default();
        // Never CRYPTPROTECT_LOCAL_MACHINE: every account of the computer could open that.
        unsafe {
            if seal { CryptProtectData(&from, w!("Northstar"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.map_err(word)?;
            let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(to.pbData.cast())));
            Ok(v)
        }
    }
    pub fn seal(b: &[u8]) -> Out { dpapi(b, true) }
    pub fn open(b: &[u8]) -> Out { dpapi(b, false) }

    pub fn chip_seal(b: &[u8]) -> Out { seal_with(MS_PLATFORM_CRYPTO_PROVIDER, b) }
    pub fn chip_open(b: &[u8]) -> Out { open_with(MS_PLATFORM_CRYPTO_PROVIDER, b) }
    struct Made(Owned<NCRYPT_KEY_HANDLE>, #[allow(dead_code)] Owned<NCRYPT_PROV_HANDLE>); // the key goes first
    /// A key of the computer, not of the account's profile: Windows can use that one before the account has signed in. Who may use it
    /// stands on the key itself: this account and the system. `provider`: the chip, or in the tests Windows' own software.
    fn key(provider: PCWSTR, new: bool) -> Result<Made, String> { key_of(provider, new, &super::super::own_user().ok_or("whose account this is can't be read")?) }
    fn key_of(provider: PCWSTR, new: bool, me: &str) -> Result<Made, String> {
        let name = HSTRING::from(format!("Northstar {me}"));
        unsafe {
            let mut p = Owned::<NCRYPT_PROV_HANDLE>::default();
            NCryptOpenStorageProvider(&mut *p, provider, 0).map_err(word)?;
            let mut k = Owned::<NCRYPT_KEY_HANDLE>::default();
            if !new { NCryptOpenKey(*p, &mut *k, &name, CERT_KEY_SPEC(0), NCRYPT_MACHINE_KEY_FLAG | NCRYPT_SILENT_FLAG).map_err(|e| format!("finding the key: {}", word(e)))?; return Ok(Made(k, p)); }
            NCryptCreatePersistedKey(*p, &mut *k, BCRYPT_RSA_ALGORITHM, &name, CERT_KEY_SPEC(0), NCRYPT_MACHINE_KEY_FLAG | NCRYPT_OVERWRITE_KEY_FLAG).map_err(|e| format!("making a key: {}", word(e)))?;
            NCryptSetProperty((*k).into(), NCRYPT_LENGTH_PROPERTY, &2048u32.to_ne_bytes(), NCRYPT_FLAGS(0)).map_err(word)?;
            let sd = Local::from_words(&format!("O:{me}D:P(A;;GA;;;{me})(A;;GA;;;SY)"))?;
            let bytes = std::slice::from_raw_parts(sd.0.0.cast::<u8>(), GetSecurityDescriptorLength(sd.0) as usize);
            NCryptSetProperty((*k).into(), NCRYPT_SECURITY_DESCR_PROPERTY, bytes, NCRYPT_FLAGS(DACL_SECURITY_INFORMATION.0)).map_err(|e| format!("closing the key to others: {}", word(e)))?;
            NCryptFinalizeKey(*k, NCRYPT_SILENT_FLAG).map_err(|e| format!("keeping the key: {}", word(e)))?;
            Ok(Made(k, p))
        }
    }
    struct Local(PSECURITY_DESCRIPTOR);
    impl Local { fn from_words(t: &str) -> Result<Local, String> { let mut sd = PSECURITY_DESCRIPTOR::default(); unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(t), SDDL_REVISION_1, &mut sd, None) }.map_err(word)?; Ok(Local(sd)) } }
    impl Drop for Local { fn drop(&mut self) { unsafe { LocalFree(Some(HLOCAL(self.0.0))); } } }
    /// Only this account and the system may use the key, and nobody else owns it, who could change that: read back from the key itself.
    /// Another account could have made one under our name before us.
    fn only_ours(k: &Made) -> Result<(), String> {
        let me = super::super::own_user().ok_or("whose account this is can't be read")?;
        let known = Local::from_words(&format!("D:(A;;GA;;;{me})(A;;GA;;;SY)(A;;GA;;;BA)"))?; // the three accounts, to compare with
        unsafe {
            let sids = |sd: PSECURITY_DESCRIPTOR| -> Result<Vec<PSID>, String> {
                let (mut there, mut given, mut acl) = (BOOL(0), BOOL(0), std::ptr::null_mut::<ACL>());
                GetSecurityDescriptorDacl(sd, &mut there, &mut acl, &mut given).map_err(word)?;
                if !there.as_bool() || acl.is_null() { return Err("everybody may use the key".into()); }
                let mut l = Vec::new();
                for i in 0..u32::from((*acl).AceCount) {
                    let mut a = std::ptr::null_mut();
                    GetAce(acl, i, &mut a).map_err(word)?;
                    let a = a.cast::<ACCESS_ALLOWED_ACE>();
                    if (*a).Header.AceType != 0 { return Err("the key has a rule of another kind".into()); }
                    l.push(PSID((&raw mut (*a).SidStart).cast()));
                }
                Ok(l)
            };
            let known = sids(known.0)?;
            let (us, mut buf, mut n) = (known.get(..2).unwrap_or_default(), vec![0u64; 512], 0u32); // u64: a security descriptor wants to be aligned
            let b = std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), 4096);
            NCryptGetProperty((*k.0).into(), NCRYPT_SECURITY_DESCR_PROPERTY, Some(b), &mut n, OBJECT_SECURITY_INFORMATION(DACL_SECURITY_INFORMATION.0 | OWNER_SECURITY_INFORMATION.0)).map_err(|e| format!("who may use the key can't be read: {}", word(e)))?;
            let sd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
            let l = sids(sd)?;
            if l.is_empty() || !l.iter().all(|s| us.iter().any(|u| EqualSid(*s, *u).is_ok())) { return Err("another account may use the key".into()); }
            let (mut owner, mut given) = (PSID::default(), BOOL(0));
            GetSecurityDescriptorOwner(sd, &mut owner, &mut given).map_err(word)?;
            if owner.is_invalid() || !known.iter().any(|u| EqualSid(owner, *u).is_ok()) { return Err("the key belongs to another account".into()); }
            Ok(())
        }
    }
    fn turn(k: &Made, b: &[u8], seal: bool) -> Out {
        let pad = BCRYPT_OAEP_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM, ..Default::default() };
        let (pad, mut out, mut n) = (Some((&raw const pad).cast()), vec![0u8; 1024], 0u32);
        let how = NCRYPT_PAD_OAEP_FLAG | NCRYPT_SILENT_FLAG;
        unsafe { if seal { NCryptEncrypt(*k.0, Some(b), pad, Some(&mut out), &mut n, how) } else { NCryptDecrypt(*k.0, Some(b), pad, Some(&mut out), &mut n, how) } }.map_err(word)?;
        out.truncate(n as usize);
        Ok(out)
    }
    pub fn open_with(provider: PCWSTR, b: &[u8]) -> Out { turn(&key(provider, false)?, b, false) }
    /// With the key that is there, when it is ours alone and still works both ways: sealing alone also works with one that the chip has
    /// lost. Otherwise with a new one in its place, but not when the chip only can't answer now. Tried once: a chip that is asked wrongly again and again locks itself for hours.
    pub fn seal_with(provider: PCWSTR, b: &[u8]) -> Out {
        let with = |k: Made| { only_ours(&k)?; let s = turn(&k, b, true)?; if turn(&k, &s, false)? == b { Ok(s) } else { Err("it gave something else back".to_string()) } };
        key(provider, false).and_then(with).or_else(|e| if super::passing(&e) { Err(e) } else { key(provider, true).and_then(with) })
    }
    /// What another account would try: the key of this one, by its name.
    #[cfg(test)]
    pub fn open_as_other(provider: PCWSTR, whose: &str, b: &[u8]) -> Out { turn(&key_of(provider, false, whose)?, b, false) }
    /// For the test of a key that somebody else had made under our name.
    #[cfg(test)]
    pub fn open_to_all(provider: PCWSTR) -> Result<(), String> {
        let (k, sd) = (key(provider, true)?, Local::from_words("D:P(A;;GA;;;WD)")?);
        unsafe { NCryptSetProperty((*k.0).into(), NCRYPT_SECURITY_DESCR_PROPERTY, std::slice::from_raw_parts(sd.0.0.cast::<u8>(), GetSecurityDescriptorLength(sd.0) as usize), NCRYPT_FLAGS(DACL_SECURITY_INFORMATION.0)) }.map_err(word)
    }
}

#[cfg(target_os = "macos")]
mod mac {
    //! One secret in the login keychain seals the key of every store. Through Apple's own command: an update of Northstar is another
    //! program to the keychain, and it would ask again after each one. The secret goes in through its input, where no other program sees it.
    use std::{io::Write, process::{Command, Stdio}};
    type Out = Result<Vec<u8>, String>;
    const NAME: [&str; 4] = ["-s", "Northstar", "-a", "store"];
    fn find() -> Result<[u8; 32], String> {
        let o = Command::new("/usr/bin/security").arg("find-generic-password").args(NAME).arg("-w").output().map_err(|e| e.to_string())?;
        if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()); }
        let t = String::from_utf8_lossy(&o.stdout);
        let b: Vec<u8> = t.trim().as_bytes().chunks(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
        b.try_into().map_err(|_| "what the keychain has under Northstar's name is no key".into())
    }
    fn make() -> Result<(), String> {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(|e| e.to_string())?;
        let hex: String = b.iter().map(|b| format!("{b:02x}")).collect();
        let mut c = Command::new("/usr/bin/security").arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        if let Some(i) = &mut c.stdin { writeln!(i, "add-generic-password {} -w {hex}", NAME.join(" ")).map_err(|e| e.to_string())?; }
        c.wait().map_err(|e| e.to_string())?; // two at once: the second fails, and both then find the first one's
        Ok(())
    }
    pub fn seal(b: &[u8]) -> Out { let k = find().or_else(|_| make().and_then(|()| find()))?; crate::seal::seal(&k, "keychain", b) }
    pub fn open(b: &[u8]) -> Out { crate::seal::open(&find()?, "keychain", b).ok_or_else(|| "it was sealed with another keychain".into()) }
}
