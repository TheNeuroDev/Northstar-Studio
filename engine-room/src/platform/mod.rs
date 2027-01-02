//! Everything that depends on the operating system. The rest of the program may not name one.
//! A piece that a system does not have yet answers "not available here" (`None`, `Trace::NotHere`) and never stops the program.
use std::{net::SocketAddr, path::PathBuf};

pub mod keep;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;
#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;

/// Which disk a folder is on (or will be), and how much of it is free for this user.
pub fn space(folder: &std::path::Path) -> Option<(String, u64)> { disk(folder).map(|d| (d.0, d.1)) }

/// One line of a folder's list of who may do what: lets in or keeps out, whom (S-1-5-...), and the rights as Windows counts them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Right { pub yes: bool, pub who: String, pub may: u32 }
/// Adding or changing a file, deleting one, or changing the list itself, each by its own number or as "change" and "everything".
const CHANGES: u32 = 0x2 | 0x4 | 0x40 | 0x1_0000 | 0x4_0000 | 0x8_0000 | 0x1000_0000 | 0x4000_0000;
/// May an ordinary other account of this computer change something there? It is in all three of these groups: Everyone, Authenticated Users,
/// Users. As Windows does it: the first line that speaks of a right decides.
fn open_to_others(l: &[Right]) -> bool {
    let (mut yes, mut no) = (0, 0);
    for r in l.iter().filter(|r| matches!(r.who.as_str(), "S-1-1-0" | "S-1-5-11" | "S-1-5-32-545")) { if r.yes { yes |= r.may & !no; } else { no |= r.may & !yes; } }
    yes & CHANGES != 0
}
/// The same for a folder. What can't be read, or has no such list, isn't said to be open.
pub fn others_may_write(folder: &std::path::Path) -> bool { rights(folder).is_some_and(|l| open_to_others(&l)) }

/// A drive that something can be copied to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive { pub path: PathBuf, pub name: String, pub free: u64, pub total: u64 }

/// Who opened a connection to this computer's own address, as far as the system tells.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))] // most answers come from the Windows part
pub enum Trace {
    /// A program that runs as this user account.
    User { id: String, program: String },
    /// Tailscale's own service: it hands on requests from other devices.
    Tailscale,
    /// The SSH service, or a program it started: a tunnel from another computer.
    Ssh,
    /// A running program whose user this one may not read: another account's, or a system service.
    Unreadable { program: String },
    /// No program holds that connection (any more).
    NoOne,
    /// This system can't tell yet.
    NotHere,
}

/// What a caller trace needs: the two ends of the connection as this program sees them.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Ends {
    pub here: SocketAddr,
    pub caller: SocketAddr,
}

/// A graphics card that the system has a driver for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Adapter {
    /// The maker's PCI number, in small letters: 10de is NVIDIA, 1002 AMD, 8086 Intel.
    pub vendor: String,
    pub name: String,
    /// Its own memory in bytes. 0: it has none, or doesn't say.
    pub memory: u64,
}

/// A moment as the clock on the wall shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local { pub year: i32, pub month: u32, pub day: u32, pub hour: u32, pub minute: u32, pub second: u32 }
/// A running program. `path` is empty when this one may not ask for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program { pub pid: u32, pub parent: u32, pub name: String, pub path: PathBuf }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_else_may_change_a_folder() {
        let r = |yes: bool, who: &str, may: u32| Right { yes, who: who.into(), may };
        let (me, system, admins, users, known, all) = ("S-1-5-21-1-2-3-1001", "S-1-5-18", "S-1-5-32-544", "S-1-5-32-545", "S-1-5-11", "S-1-1-0");
        let (read, change, full) = (0x12_00a9, 0x13_01bf, 0x1f_01ff);
        let own = [r(true, me, full), r(true, system, full), r(true, admins, full)];
        assert!(!open_to_others(&own) && !open_to_others(&[]));
        let with = |more: &[Right]| open_to_others(&[more, &own].concat());
        // As Windows makes a folder at the top of a drive.
        assert!(with(&[r(true, users, read), r(true, known, change)]) && with(&[r(true, known, 0xe001_0000)]));
        for (who, may) in [(all, full), (users, change), (known, 0x2), (users, 0x4), (users, 0x4_0000), (all, 0x1000_0000)] { assert!(with(&[r(true, who, may)]), "{who} {may:x}"); }
        // As in Program Files: they read and start what is there.
        assert!(!with(&[r(true, users, read), r(true, users, 0xa000_0000), r(true, known, read)]));
        // Somebody that you let in by name is your choice.
        assert!(!with(&[r(true, "S-1-5-21-1-2-3-1002", change)]));
        // Kept out comes first, or too late.
        assert!(!with(&[r(false, all, full), r(true, users, change)]) && with(&[r(true, users, change), r(false, all, full)]) && with(&[r(false, users, 0x2), r(true, known, change)]));
    }
}
