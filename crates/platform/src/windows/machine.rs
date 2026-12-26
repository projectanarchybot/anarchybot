//! How much room the machine has.

use std::{io, path::Path};

use sysinfo::{Disks, System};

/// Whether listening on every address of IPv6 also takes those of IPv4.
pub const V6_TAKES_V4: bool = false;

/// What the computer calls itself, when the system says.
#[must_use]
pub fn name() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

/// The bytes that may still be written where `folder` is.
///
/// # Errors
///
/// Fails when the folder is on no disk the system lists.
pub fn free_space(folder: &Path) -> io::Result<u64> {
    disk_of(folder, sysinfo::Disk::available_space)
}

/// All the room of the disk that holds `folder`.
///
/// # Errors
///
/// Fails when the system does not say.
pub fn total_space(folder: &Path) -> io::Result<u64> {
    disk_of(folder, sysinfo::Disk::total_space)
}

fn disk_of(folder: &Path, told: fn(&sysinfo::Disk) -> u64) -> io::Result<u64> {
    let folder = super::files::canonicalize(folder)?;
    Disks::new_with_refreshed_list()
        .map_err(io::Error::other)?
        .iter()
        .filter(|disk| folder.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(told)
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

/// The memory in use and all there is. `None` where the system does not say.
#[must_use]
pub fn memory_use() -> Option<(u64, u64)> {
    let all = memory()?;
    Some((all.saturating_sub(memory_left()?), all))
}

/// Which program takes what is not told here.
#[must_use]
pub fn memory_of_own() -> Vec<(String, u64)> {
    Vec::new()
}

/// When the machine was turned on, in milliseconds since 1970. `None` where it is not told.
#[must_use]
pub fn turned_on_at() -> Option<i64> {
    i64::try_from(System::boot_time().ok()?)
        .ok()?
        .checked_mul(1000)
}

/// Windows ends no program for lack of memory: what asks for more is refused.
#[must_use]
pub fn killed_for_memory() -> Option<u64> {
    None
}

/// All the memory of the machine, where it can be told.
#[must_use]
pub fn memory() -> Option<u64> {
    told(System::total_memory)
}

/// The memory the system still has to give, where it can be told.
#[must_use]
pub fn memory_left() -> Option<u64> {
    told(System::available_memory)
}

fn told(bytes: impl FnOnce(&System) -> u64) -> Option<u64> {
    let mut system = System::new().ok()?;
    system.refresh_memory();
    Some(bytes(&system)).filter(|bytes| *bytes > 0)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    #[test]
    fn the_machine_says_what_it_has() -> Result<()> {
        ensure!(free_space(&std::env::temp_dir())? > 0);
        let all = memory().context("no memory told")?;
        ensure!(all > 1_000_000_000);
        ensure!(memory_left().context("no memory left told")? < all);
        Ok(())
    }
}
