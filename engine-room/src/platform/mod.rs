//! Everything that depends on the operating system. The rest of the program may not name one.
//! A piece that a system does not have yet answers "not available here" (`None`, `Trace::NotHere`) and never stops the program.
use std::net::SocketAddr;

pub mod keep;

#[cfg(test)]
mod res; // build.rs's own: the program's icon. Here only for its tests.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;
#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;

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
