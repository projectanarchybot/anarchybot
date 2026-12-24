//! How much room the machine has.

use std::{fs, io, path::Path};

/// Whether listening on every address of IPv6 also takes those of IPv4.
pub const V6_TAKES_V4: bool = true;

/// The bytes that may still be written where `folder` is.
///
/// # Errors
///
/// Fails when the system does not say.
pub fn free_space(folder: &Path) -> io::Result<u64> {
    let found = nix::sys::statvfs::statvfs(folder)?;
    Ok(bytes(found.blocks_available(), found.fragment_size()))
}

/// All the room of the disk that holds `folder`.
///
/// # Errors
///
/// Fails when the system does not say.
pub fn total_space(folder: &Path) -> io::Result<u64> {
    let found = nix::sys::statvfs::statvfs(folder)?;
    Ok(bytes(found.blocks(), found.fragment_size()))
}

/// The systems count the blocks of a disk in numbers of different sizes.
fn bytes(blocks: impl Into<u64>, size: impl Into<u64>) -> u64 {
    blocks.into() * size.into()
}

/// All the memory of the machine, where it can be told.
#[must_use]
pub fn memory() -> Option<u64> {
    told("MemTotal:")
}

/// The memory the system still has to give, where it can be told.
#[must_use]
pub fn memory_left() -> Option<u64> {
    told("MemAvailable:")
}

/// The bytes on one line of what the system tells of its memory.
fn told(name: &str) -> Option<u64> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find_map(|line| line.strip_prefix(name))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes * 1024)
}
