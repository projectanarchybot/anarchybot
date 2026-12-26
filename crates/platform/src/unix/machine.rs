//! How much room the machine has.

use std::{fs, io, path::Path};

/// Whether listening on every address of IPv6 also takes those of IPv4.
pub const V6_TAKES_V4: bool = true;

/// What the computer calls itself, when the system says.
#[must_use]
pub fn name() -> Option<String> {
    let name = nix::unistd::gethostname().ok()?;
    name.into_string().ok()
}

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
    line_of(&fs::read_to_string("/proc/meminfo").ok()?, name)
}

fn line_of(info: &str, name: &str) -> Option<u64> {
    let line = info.lines().find_map(|line| line.strip_prefix(name))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes * 1024)
}

/// The memory in use and all there is, of the machine or of the container when it was given
/// less than the machine has. `None` where the system does not say.
#[must_use]
#[cfg(not(target_os = "macos"))]
pub fn memory_use() -> Option<(u64, u64)> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    let own = fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
    let folder = own.lines().find_map(|line| line.strip_prefix("0::"));
    let folder = format!(
        "/sys/fs/cgroup{}",
        folder.unwrap_or("/").trim_end_matches('/')
    );
    let file = |name: &str| fs::read_to_string(format!("{folder}/{name}")).ok();
    let limited = || {
        Some((
            file("memory.max")?,
            file("memory.current")?,
            file("memory.stat")?,
        ))
    };
    let limited = limited();
    let limited = limited
        .as_ref()
        .map(|(most, current, stat)| (most.as_str(), current.as_str(), stat.as_str()));
    reading(&info, limited)
}

/// What the files of the system say, with those of cgroup v2 when there is one: its limit, what
/// it holds, and the parts of that.
fn reading(info: &str, limited: Option<(&str, &str, &str)>) -> Option<(u64, u64)> {
    let all = line_of(info, "MemTotal:")?;
    if let Some((most, current, stat)) = limited
        && let Ok(most) = most.trim().parse::<u64>()
        && most < all
    {
        let current: u64 = current.trim().parse().ok()?;
        // Pages of files the system lets go of as soon as something else asks.
        let droppable = stat
            .lines()
            .find_map(|line| line.strip_prefix("inactive_file "))
            .and_then(|bytes| bytes.trim().parse().ok())
            .unwrap_or(0);
        return Some((current.saturating_sub(droppable).min(most), most));
    }
    Some((all.saturating_sub(line_of(info, "MemAvailable:")?), all))
}

/// The memory in use and all there is. `None` where the system does not say.
#[must_use]
#[cfg(target_os = "macos")]
pub fn memory_use() -> Option<(u64, u64)> {
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_memory();
    let all = system.total_memory();
    (all > 0).then(|| (all.saturating_sub(system.available_memory()), all))
}

/// When the machine was turned on, in milliseconds since 1970. `None` where it is not told.
#[must_use]
#[cfg(not(target_os = "macos"))]
pub fn turned_on_at() -> Option<i64> {
    let seconds = counter(&fs::read_to_string("/proc/stat").ok()?, "btime ")?;
    i64::try_from(seconds).ok()?.checked_mul(1000)
}

#[must_use]
#[cfg(target_os = "macos")]
pub fn turned_on_at() -> Option<i64> {
    i64::try_from(sysinfo::System::boot_time().ok()?)
        .ok()?
        .checked_mul(1000)
}

/// How many programs the system ended for lack of memory since it was turned on. `None` where
/// it is not told.
#[must_use]
pub fn killed_for_memory() -> Option<u64> {
    counter(&fs::read_to_string("/proc/vmstat").ok()?, "oom_kill ")
}

fn counter(text: &str, name: &str) -> Option<u64> {
    let line = text.lines().find_map(|line| line.strip_prefix(name))?;
    line.trim().parse().ok()
}

/// The name and the memory of this program and of each it started. Empty where the system does
/// not tell it by files.
#[must_use]
pub fn memory_of_own() -> Vec<(String, u64)> {
    let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
    let running: Vec<(u32, u32, String, u64)> = entries
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let status = fs::read_to_string(entry.path().join("status")).ok()?;
            let line = |name| status.lines().find_map(|line| line.strip_prefix(name));
            let parent = line("PPid:")?.trim().parse().ok()?;
            let name = line("Name:")?.trim().to_owned();
            Some((id, parent, name, line_of(&status, "VmRSS:").unwrap_or(0)))
        })
        .collect();
    let mut own = vec![std::process::id()];
    let mut next = 0;
    while let Some(&parent) = own.get(next) {
        next += 1;
        let children = running
            .iter()
            .filter(|one| one.1 == parent)
            .map(|one| one.0);
        own.extend(children.collect::<Vec<_>>());
    }
    running
        .into_iter()
        .filter(|one| own.contains(&one.0))
        .map(|one| (one.2, one.3))
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    const INFO: &str = "MemTotal:       8000 kB\nMemAvailable:   2000 kB\n";

    #[test]
    fn a_counter_of_the_system_is_read_by_its_whole_name() {
        let vmstat = "oom_kill_disable 9\noom_kill 3\n";
        assert_eq!(counter(vmstat, "oom_kill "), Some(3));
        assert_eq!(counter(vmstat, "btime "), None);
    }

    #[test]
    fn the_machine_and_a_container_are_both_read() -> Result<()> {
        ensure!(reading(INFO, None) == Some((6000 * 1024, 8000 * 1024)));
        // A container without a limit of its own is read as the machine.
        ensure!(reading(INFO, Some(("max\n", "1", ""))) == reading(INFO, None));
        let limited = Some(("4096000\n", "3000000\n", "anon 1\ninactive_file 1000000\n"));
        ensure!(reading(INFO, limited) == Some((2_000_000, 4_096_000)));
        ensure!(reading("nothing", None).is_none());
        Ok(())
    }
}
