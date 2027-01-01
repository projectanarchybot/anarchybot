//! What the bots left running: the processes below the engines that are alive now. An engine is
//! listed while its process is, so nothing that another program of this machine started is here.

use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};

use anarchy_platform::{Listed, process};

use crate::lock;

/// The variable that names the bot an engine works for.
pub const BOT_VARIABLE: &str = "ANARCHY_BOT";

/// The engines alive, by their process, each with the bot it is of when it is of one.
static ENGINES: Mutex<Vec<(u32, Option<String>)>> = Mutex::new(Vec::new());

/// The program that looks at the processes of the bots and ends them, where they are of an
/// account this one cannot look into.
static LOOKS: OnceLock<PathBuf> = OnceLock::new();

/// From now on [`programs`] and [`stop`] ask `program`: `list` answers one [`Listed::line`] for
/// each process, and `end` ends the ones named.
pub fn look_through(program: PathBuf) {
    // Said once, when the server starts.
    let _ = LOOKS.set(program);
}

fn list() -> io::Result<Vec<Listed>> {
    let Some(program) = LOOKS.get() else {
        return process::list();
    };
    let told = Command::new(program).arg("list").output()?;
    if !told.status.success() {
        return Err(io::Error::other("the processes of the bots were not told"));
    }
    let lines = String::from_utf8_lossy(&told.stdout);
    Ok(lines.lines().filter_map(Listed::parse).collect())
}

fn end(pids: &[u32]) -> io::Result<()> {
    let Some(program) = LOOKS.get() else {
        process::end(pids);
        return Ok(());
    };
    let pids = pids.iter().map(u32::to_string);
    Command::new(program).arg("end").args(pids).status()?;
    Ok(())
}

/// Keeps an engine listed while it is held.
#[derive(Debug)]
pub(crate) struct Listing(u32);

impl Listing {
    pub(crate) fn new(pid: u32, bot: Option<String>) -> Self {
        lock(&ENGINES).push((pid, bot));
        Self(pid)
    }
}

impl Drop for Listing {
    fn drop(&mut self) {
        lock(&ENGINES).retain(|(pid, _)| *pid != self.0);
    }
}

/// A program a bot started that is still running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub pid: u32,
    /// Absent when one engine serves several bots.
    pub bot: Option<String>,
    pub seconds: u64,
    pub command: String,
}

/// What the engines started and is still running, the oldest first. It asks the system, so it
/// blocks.
///
/// # Errors
///
/// Fails when the system does not tell what runs.
pub fn programs() -> io::Result<Vec<Program>> {
    let engines = lock(&ENGINES).clone();
    if engines.is_empty() {
        return Ok(Vec::new());
    }
    let listed = list()?;
    let mut programs: Vec<_> = engines
        .into_iter()
        .flat_map(|(pid, bot)| {
            started_by(pid, &listed)
                .into_iter()
                .map(move |one| Program {
                    pid: one.pid,
                    bot: bot.clone(),
                    seconds: one.seconds,
                    command: one.command.clone(),
                })
        })
        .collect();
    programs.sort_by(|a, b| b.seconds.cmp(&a.seconds).then(a.pid.cmp(&b.pid)));
    Ok(programs)
}

/// Ends a program of the list and all it started. Returns `false` for one that is not of the
/// list, which is never touched. It blocks.
///
/// # Errors
///
/// Fails when the system does not tell what runs.
pub fn stop(pid: u32) -> io::Result<bool> {
    if !programs()?.iter().any(|program| program.pid == pid) {
        return Ok(false);
    }
    let listed = list()?;
    let mut pids = vec![pid];
    pids.extend(below(&[pid], &listed).iter().map(|one| one.pid));
    end(&pids)?;
    Ok(true)
}

/// Every process whose line of parents reaches one of `roots`.
fn below<'a>(roots: &[u32], listed: &'a [Listed]) -> Vec<&'a Listed> {
    let mut children: HashMap<u32, Vec<&Listed>> = HashMap::new();
    for one in listed {
        children.entry(one.parent).or_default().push(one);
    }
    let mut seen: HashSet<u32> = roots.iter().copied().collect();
    let mut next = roots.to_vec();
    let mut found = Vec::new();
    while let Some(parent) = next.pop() {
        for &child in children.get(&parent).into_iter().flatten() {
            if seen.insert(child.pid) {
                next.push(child.pid);
                found.push(child);
            }
        }
    }
    found
}

/// What to show of what an engine started: each program it has running, without the shells it was
/// started through nor what it started in turn.
fn started_by(engine: u32, listed: &[Listed]) -> Vec<&Listed> {
    // Who lost its parent is still of the group.
    let mut roots = vec![engine];
    roots.extend(
        listed
            .iter()
            .filter(|one| one.group == Some(engine) && one.pid != engine)
            .map(|one| one.pid),
    );
    let mut theirs = below(&roots, listed);
    theirs.extend(
        listed
            .iter()
            .filter(|one| one.pid != engine && roots.contains(&one.pid)),
    );
    let mut seen = HashSet::new();
    theirs.retain(|one| seen.insert(one.pid) && !is_engine(&one.command));
    let shells: HashSet<u32> = theirs
        .iter()
        .filter(|one| is_shell(&one.command))
        .map(|one| one.pid)
        .collect();
    let programs: HashSet<u32> = theirs
        .iter()
        .map(|one| one.pid)
        .filter(|pid| !shells.contains(pid))
        .collect();
    // A shell with nothing but the shell itself is what runs.
    let working: HashSet<u32> = theirs
        .iter()
        .filter(|one| !shells.contains(&one.pid))
        .map(|one| one.parent)
        .collect();
    theirs.retain(|one| match shells.contains(&one.pid) {
        true => {
            !working.contains(&one.pid)
                && !below(&[one.pid], listed)
                    .iter()
                    .any(|under| programs.contains(&under.pid))
                && !shells.contains(&one.parent)
        }
        false => !programs.contains(&one.parent),
    });
    theirs
}

/// The name of the program of a command line, without folders nor `.exe`.
fn name_of(command: &str) -> String {
    let first = command.trim_start_matches('"');
    let first = first.split(['"', ' ']).next().unwrap_or_default();
    let name = Path::new(first).file_stem();
    name.map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn is_shell(command: &str) -> bool {
    matches!(
        name_of(command).as_str(),
        "sh" | "bash" | "zsh" | "dash" | "cmd" | "powershell" | "pwsh" | "conhost"
    )
}

/// A process of the engine itself.
fn is_engine(command: &str) -> bool {
    matches!(name_of(command).as_str(), "claude" | "codex")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(pid: u32, parent: u32, group: u32, command: &str) -> Listed {
        Listed {
            pid,
            parent,
            group: Some(group),
            seconds: 1,
            command: command.to_owned(),
        }
    }

    #[test]
    fn shows_what_runs_below_an_engine_without_shells_nor_what_is_under_it() {
        let listed = [
            one(10, 1, 10, "claude --print"),
            one(11, 10, 10, "/bin/bash -c serve"),
            one(12, 11, 10, "node server.js"),
            one(13, 12, 10, "node worker.js"),
            // Its parent ended, and it stayed in the group.
            one(14, 1, 10, "python3 watch.py"),
            // A shell that does the work itself.
            one(15, 10, 10, "sh loop.sh"),
            // Of somebody else.
            one(20, 1, 20, "node mine.js"),
        ];

        let shown: Vec<_> = started_by(10, &listed).iter().map(|one| one.pid).collect();

        let mut shown = shown;
        shown.sort_unstable();
        assert_eq!(shown, [12, 14, 15]);
    }
}
