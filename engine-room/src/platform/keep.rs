//! Where the system keeps Northstar's key, so that nobody types anything at a start: each way seals the key into something that only
//! this account on this computer can open again. More than one can be used for the same key; the first that opens it counts.
//!
//!   windows   Windows' own keeping for the account (DPAPI). Only while the account is signed in: Northstar's task starts before that
//!   chip      a key inside the computer's security chip (TPM), for this account only. Works before anyone has signed in
//!   keychain  a Mac's keychain
//!   none      Linux, which only the tests use: kept as it is
pub struct Keeper { pub kind: &'static str, pub seal: fn(&[u8]) -> Result<Vec<u8>, String>, pub open: fn(&[u8]) -> Result<Vec<u8>, String> }

#[cfg(windows)]
pub const KEEPERS: &[Keeper] = &[Keeper { kind: "windows", seal: windows::seal, open: windows::open }, Keeper { kind: "chip", seal: windows::chip_seal, open: windows::chip_open }];
#[cfg(target_os = "macos")]
pub const KEEPERS: &[Keeper] = &[Keeper { kind: "keychain", seal: mac::seal, open: mac::open }];
#[cfg(not(any(windows, target_os = "macos")))]
pub const KEEPERS: &[Keeper] = &[Keeper { kind: "none", seal: |b| Ok(b.to_vec()), open: |b| Ok(b.to_vec()) }];

#[cfg(windows)]
pub mod windows {
    use windows::{Win32::{Foundation::{HLOCAL, LocalFree}, Security::{Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1}, Cryptography::*, GetSecurityDescriptorLength, OBJECT_SECURITY_INFORMATION, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR}}, core::{HSTRING, Owned, PCWSTR, w}};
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

    pub fn chip_seal(b: &[u8]) -> Out { with_key(MS_PLATFORM_CRYPTO_PROVIDER, b, true) }
    pub fn chip_open(b: &[u8]) -> Out { with_key(MS_PLATFORM_CRYPTO_PROVIDER, b, false) }
    /// A key of the computer, not of the account's profile: Windows can use that one before the account has signed in. Who may use it
    /// stands on the key itself: this account and the system. `provider`: the chip, or in the tests Windows' own software.
    pub fn with_key(provider: PCWSTR, b: &[u8], seal: bool) -> Out {
        let me = super::super::own_user().ok_or("whose account this is can't be read")?;
        let name = HSTRING::from(format!("Northstar {me}"));
        unsafe {
            let mut p = Owned::<NCRYPT_PROV_HANDLE>::default();
            NCryptOpenStorageProvider(&mut *p, provider, 0).map_err(word)?;
            let mut k = Owned::<NCRYPT_KEY_HANDLE>::default();
            let there = NCryptOpenKey(*p, &mut *k, &name, CERT_KEY_SPEC(0), NCRYPT_MACHINE_KEY_FLAG | NCRYPT_SILENT_FLAG);
            if let Err(e) = there {
                if !seal || e.code() != windows::Win32::Foundation::NTE_BAD_KEYSET { return Err(word(e)); }
                NCryptCreatePersistedKey(*p, &mut *k, BCRYPT_RSA_ALGORITHM, &name, CERT_KEY_SPEC(0), NCRYPT_MACHINE_KEY_FLAG).map_err(word)?;
                NCryptSetProperty((*k).into(), NCRYPT_LENGTH_PROPERTY, &2048u32.to_ne_bytes(), NCRYPT_FLAGS(0)).map_err(word)?;
                let mut sd = PSECURITY_DESCRIPTOR::default();
                ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(format!("D:P(A;;GA;;;{me})(A;;GA;;;SY)")), SDDL_REVISION_1, &mut sd, None).map_err(word)?;
                let set = NCryptSetProperty((*k).into(), NCRYPT_SECURITY_DESCR_PROPERTY, std::slice::from_raw_parts(sd.0.cast::<u8>(), GetSecurityDescriptorLength(sd) as usize), NCRYPT_FLAGS(DACL_SECURITY_INFORMATION.0));
                LocalFree(Some(HLOCAL(sd.0)));
                set.map_err(word)?; // a key that others may use too is not made at all
                NCryptFinalizeKey(*k, NCRYPT_SILENT_FLAG).map_err(word)?;
            }
            let pad = BCRYPT_OAEP_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM, ..Default::default() };
            let (pad, mut out, mut n) = (Some((&raw const pad).cast()), vec![0u8; 1024], 0u32);
            let how = NCRYPT_PAD_OAEP_FLAG | NCRYPT_SILENT_FLAG;
            if seal { NCryptEncrypt(*k, Some(b), pad, Some(&mut out), &mut n, how) } else { NCryptDecrypt(*k, Some(b), pad, Some(&mut out), &mut n, how) }.map_err(word)?;
            out.truncate(n as usize);
            Ok(out)
        }
    }
    const _: OBJECT_SECURITY_INFORMATION = DACL_SECURITY_INFORMATION;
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
