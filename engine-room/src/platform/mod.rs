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
