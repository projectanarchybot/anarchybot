//! The ports listened on by processes working in a folder. What each process has open is read with
//! `find`, which in a container runs as the user of the agents, the only one who may look. macOS
//! has no `/proc`, and says it with `lsof`.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

use tokio::process::Command;

use super::said_by;

/// The state of a listening socket in `/proc/net/tcp`.
const LISTENING: &str = "0A";

/// Empty where processes cannot be looked at.
pub async fn listening(find: &Path, folder: &Path) -> Vec<u16> {
    if cfg!(target_os = "macos") {
        return by_lsof(folder).await;
    }
    let mut ports = HashMap::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(table) = tokio::fs::read_to_string(table).await {
            ports.extend(local_sockets(&table));
        }
    }
    if ports.is_empty() {
        return Vec::new();
    }
    // It says with an error that some processes are not to be looked at, and lists the others.
    let mut listing = Command::new(find);
    listing
        .args([
            "/proc/",
            "-maxdepth",
            "3",
            "(",
            "-regex",
            "/proc/[0-9]+/cwd",
        ])
        .args([
            "-o",
            "-regex",
            "/proc/[0-9]+/fd/[0-9]+",
            "-lname",
            "socket:*",
        ])
        .args([")", "-printf", "%p %l\n"]);
    let Some(listed) = said_by(listing).await else {
        return Vec::new();
    };
    let inodes = sockets_in(&String::from_utf8_lossy(&listed), folder);
    let found: BTreeSet<u16> = inodes
        .iter()
        .filter_map(|inode| ports.get(inode).copied())
        .collect();
    found.into_iter().collect()
}

async fn by_lsof(folder: &Path) -> Vec<u16> {
    let mut listeners = Command::new("/usr/sbin/lsof");
    listeners.args(["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpn"]);
    let Some(listeners) = said_by(listeners).await else {
        return Vec::new();
    };
    let listeners = fields(&String::from_utf8_lossy(&listeners));
    let processes: Vec<_> = listeners
        .iter()
        .map(|(process, _)| process.as_str())
        .collect();
    if processes.is_empty() {
        return Vec::new();
    }
    let mut folders = Command::new("/usr/sbin/lsof");
    folders.args(["-a", "-d", "cwd", "-Fn", "-p", &processes.join(",")]);
    let Some(folders) = said_by(folders).await else {
        return Vec::new();
    };
    ports_below(
        &listeners,
        &fields(&String::from_utf8_lossy(&folders)),
        folder,
    )
}

/// Each name `lsof -F` says, with the process it is of: a line `p<pid>` starts a process.
fn fields(said: &str) -> Vec<(String, String)> {
    let mut process = "";
    let mut found = Vec::new();
    for line in said.lines() {
        if let Some(pid) = line.strip_prefix('p') {
            process = pid;
        } else if let Some(name) = line.strip_prefix('n') {
            found.push((process.to_owned(), name.to_owned()));
        }
    }
    found
}

/// The ports `127.0.0.1` or `::1` reach, of the processes whose folder is `folder` or inside it.
fn ports_below(
    listeners: &[(String, String)],
    folders: &[(String, String)],
    folder: &Path,
) -> Vec<u16> {
    let inside: HashSet<_> = folders
        .iter()
        .filter(|(_, at)| Path::new(at).starts_with(folder))
        .map(|(process, _)| process)
        .collect();
    let ports: BTreeSet<u16> = listeners
        .iter()
        .filter(|(process, _)| inside.contains(process))
        .filter_map(|(_, name)| {
            let (address, port) = name.rsplit_once(':')?;
            let local = ["*", "127.0.0.1", "[::1]"].contains(&address);
            local.then(|| port.parse::<u16>().ok())?
        })
        .collect();
    ports.into_iter().collect()
}

/// The inode and port of each socket listening where `127.0.0.1` or `::1` reach it.
fn local_sockets(table: &str) -> impl Iterator<Item = (u64, u16)> {
    table.lines().skip(1).filter_map(|line| {
        let fields: Vec<_> = line.split_whitespace().collect();
        let (address, port) = fields.get(1)?.split_once(':')?;
        if *fields.get(3)? != LISTENING || !is_local(address) {
            return None;
        }
        let port = u16::from_str_radix(port, 16).ok()?;
        Some((fields.get(9)?.parse().ok()?, port))
    })
}

/// Addresses are written in hexadecimal, each group of four bytes backwards.
fn is_local(address: &str) -> bool {
    const ANY_OR_LOOPBACK: [&str; 6] = [
        "00000000",
        "0100007F",
        "00000000000000000000000000000000",
        "00000000000000000000000001000000",
        // IPv4 ones seen as IPv6.
        "0000000000000000FFFF000000000000",
        "0000000000000000FFFF00000100007F",
    ];
    ANY_OR_LOOPBACK.contains(&address)
}

/// The sockets of the processes whose folder is `folder` or inside it, from lines of
/// `/proc/<pid>/cwd <folder>` and `/proc/<pid>/fd/<number> socket:[<inode>]`.
fn sockets_in(listed: &str, folder: &Path) -> Vec<u64> {
    let mut inside = HashSet::new();
    let mut sockets = Vec::new();
    for line in listed.lines() {
        let Some((path, target)) = line.split_once(' ') else {
            continue;
        };
        let Some((process, what)) = path
            .strip_prefix("/proc/")
            .and_then(|path| path.split_once('/'))
        else {
            continue;
        };
        if what == "cwd" {
            if PathBuf::from(target).starts_with(folder) {
                inside.insert(process);
            }
        } else if let Some(inode) = target
            .strip_prefix("socket:[")
            .and_then(|rest| rest.strip_suffix(']'))
            .and_then(|inode| inode.parse().ok())
        {
            sockets.push((process, inode));
        }
    }
    sockets
        .into_iter()
        .filter(|(process, _)| inside.contains(process))
        .map(|(_, inode)| inode)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_listeners_of_the_folder_count() {
        let table = "  sl  local_address rem_address st tx rx tr tm retr uid timeout inode\n\
            0: 0100007F:1435 00000000:0000 0A 0 0 0 1000 0 11\n\
            1: 0100A8C0:1436 00000000:0000 0A 0 0 0 1000 0 12\n\
            2: 0100007F:1437 0100007F:9999 01 0 0 0 1000 0 13\n";
        let listed = "/proc/10/cwd /work/app/web\n\
            /proc/10/fd/3 socket:[11]\n\
            /proc/20/cwd /work/application\n\
            /proc/20/fd/3 socket:[14]\n";

        let ports: Vec<_> = local_sockets(table).collect();
        assert_eq!(ports, [(11, 5173)]);
        assert_eq!(sockets_in(listed, Path::new("/work/app")), [11]);
    }

    #[test]
    fn what_lsof_says_is_read_by_process_and_folder() {
        let listeners = fields("p10\nf3\nn*:5173\np20\nn127.0.0.1:3000\np30\nn192.168.0.2:8000\n");
        let folders = fields("p10\nn/work/app/web\np20\nn/work/application\np30\nn/work/app\n");
        assert_eq!(
            ports_below(&listeners, &folders, Path::new("/work/app")),
            [5173]
        );
    }
}
