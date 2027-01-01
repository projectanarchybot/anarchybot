//! The ports listened on by processes working in a folder. Which process listens where is what
//! `netstat` says; which folder each works in is read from the process itself.

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    path::{Path, PathBuf},
};

use anarchy_platform::{files, process, relayed};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tokio::{process::Command, task::spawn_blocking};

use super::said_by;

/// Empty where processes cannot be looked at: nothing is then listed. Where the bots have an
/// account of their own, only it can tell the folder its processes work in, and `find` stands for
/// it; the `find` of Unix is not used here.
pub async fn listening(find: &Path, folder: &Path) -> Vec<u16> {
    if relayed(find) {
        let mut asking = Command::new(find);
        asking.arg("ports").arg(folder);
        process::without_window(&mut asking);
        let told = said_by(asking).await.unwrap_or_default();
        let told = String::from_utf8_lossy(&told);
        return told
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect();
    }
    let Some(system) = env::var_os("SystemRoot") else {
        return Vec::new();
    };
    let mut listing = Command::new(PathBuf::from(system).join(r"System32\netstat.exe"));
    listing.arg("-ano");
    process::without_window(&mut listing);
    let Some(listed) = said_by(listing).await else {
        return Vec::new();
    };
    let listeners = listeners(&String::from_utf8_lossy(&listed));
    let folder = folder.to_owned();
    // Reading processes waits on the system.
    let found = spawn_blocking(move || working_in(&folder, &listeners)).await;
    found.unwrap_or_default()
}

/// The process and port of each socket listening where this computer reaches it, from lines like
/// `TCP    127.0.0.1:5173    0.0.0.0:0    LISTENING    4321`. The word for the state changes with
/// the language of the system, so it is told by having no other end.
fn listeners(table: &str) -> Vec<(u32, u16)> {
    const LOCAL: [&str; 4] = ["127.0.0.1", "0.0.0.0", "[::1]", "[::]"];
    table
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let ["TCP", here, "0.0.0.0:0" | "[::]:0", .., process] = fields.as_slice() else {
                return None;
            };
            let (address, port) = here.rsplit_once(':')?;
            LOCAL.contains(&address).then_some(())?;
            Some((process.parse().ok()?, port.parse().ok()?))
        })
        .collect()
}

/// The ports of those processes whose folder is `folder` or inside it.
fn working_in(folder: &Path, listeners: &[(u32, u16)]) -> Vec<u16> {
    let mut ports: BTreeMap<u32, Vec<u16>> = BTreeMap::new();
    for (process, port) in listeners {
        ports.entry(*process).or_default().push(*port);
    }
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    let processes: Vec<_> = ports.keys().map(|id| Pid::from_u32(*id)).collect();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&processes),
        true,
        ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always),
    );
    let found: BTreeSet<u16> = ports
        .into_iter()
        .filter(|(id, _)| {
            let process = system.process(Pid::from_u32(*id));
            // As the folder is written: in any case, and by any link.
            let working = process.and_then(|process| files::canonicalize(process.cwd()?).ok());
            working.is_some_and(|working| working.starts_with(folder))
        })
        .flat_map(|(_, ports)| ports)
        .collect();
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use anyhow::Result;

    use super::*;

    #[test]
    fn only_local_listeners_count() {
        let table = "  Proto  Local Address   Foreign Address    State       PID\r\n  \
            TCP    127.0.0.1:5173    0.0.0.0:0    LISTENING    11\r\n  \
            TCP    [::]:8080         [::]:0       ABHÖREN      12\r\n  \
            TCP    192.168.0.2:81    0.0.0.0:0    LISTENING    13\r\n  \
            TCP    127.0.0.1:82      127.0.0.1:9  ESTABLISHED  14\r\n  \
            UDP    0.0.0.0:53        *:*                       15\r\n";

        assert_eq!(listeners(table), [(11, 5173), (12, 8080)]);
    }

    #[tokio::test]
    async fn the_port_of_a_process_working_in_the_folder_is_found() -> Result<()> {
        let server = TcpListener::bind("127.0.0.1:0")?;
        let port = server.local_addr()?.port();
        let here = files::canonicalize(&env::current_dir()?)?;
        let elsewhere = tempfile::tempdir()?;

        assert!(listening(Path::new(""), &here).await.contains(&port));
        let found = listening(Path::new(""), elsewhere.path()).await;
        assert!(!found.contains(&port), "{found:?}");
        Ok(())
    }
}
