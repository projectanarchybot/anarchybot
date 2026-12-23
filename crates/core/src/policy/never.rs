//! The few things that are never done, not even with a yes: wiping a whole folder or disk, turning
//! the machine off and touching what the program itself keeps. A short closed list, checked before
//! anything else.

use std::path::Path;

use anarchy_engine::Action;

use super::{apps, resolve, system};

pub(crate) const NEVER: &str = "This is never done here, not even with a yes: wiping a whole \
    folder or disk, turning the machine off, or touching what this program itself keeps. Do not \
    try another way: tell the person.";

/// What separates one command from the next in the shells.
const BETWEEN: [char; 6] = [';', '&', '|', '\n', '(', ')'];
/// Words before a command that only say how to run it.
const BEFORE: [&str; 6] = ["sudo", "doas", "env", "nohup", "time", "command"];
const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "cmd", "powershell", "pwsh"];
/// Whole places, however they are written.
const WHOLE: [&str; 10] = [
    "",
    "*.",
    "~",
    ".",
    "..",
    "*",
    "$home",
    "${home}",
    "%userprofile%",
    "$env:userprofile",
];

const PICKS: [&str; 7] = [
    "-name", "-iname", "-path", "-regex", "-mtime", "-newer", "-size",
];

/// Where the one who would do it works, and where the program keeps what is its own.
pub(crate) struct Ground<'a> {
    pub(crate) folder: &'a Path,
    pub(crate) attached: &'a Path,
    pub(crate) kept: &'a Path,
}

pub(crate) fn is_never(ground: &Ground<'_>, action: &Action, app_tool: Option<&str>) -> bool {
    if app_tool.is_some_and(apps::wipes) {
        return true;
    }
    match action {
        Action::Write { paths } => paths.iter().any(|path| ground.holds(ground.folder, path)),
        Action::Command { command, cwd, .. } => {
            let cwd = ground.folder.join(cwd.as_deref().unwrap_or("."));
            is_fork_bomb(command)
                || command
                    .split(BETWEEN)
                    .any(|one| ground.is_never_run(&cwd, one))
        }
        _ => false,
    }
}

fn is_fork_bomb(command: &str) -> bool {
    let tight: String = command.chars().filter(|c| !c.is_whitespace()).collect();
    tight.contains(":(){:|:&};:")
}

/// The name of a program, however it was reached.
fn program(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let name = name.to_ascii_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

impl Ground<'_> {
    /// Whether a path leads to what the program keeps for itself: its database, keys and accounts.
    /// A folder of its own that a bot works in, and what was attached, are not of that.
    fn holds(&self, from: &Path, path: &str) -> bool {
        let path = system::on_drive(from, path);
        let (Some(real), Some(kept)) = (resolve(from, &path), resolve(self.kept, "")) else {
            return false;
        };
        let inside = |root: &Path| resolve(root, "").filter(|root| real.starts_with(root));
        let worked_in = inside(self.folder).is_some_and(|folder| folder != kept)
            && resolve(self.folder, "").is_some_and(|folder| folder.starts_with(&kept));
        real.starts_with(&kept) && !worked_in && inside(self.attached).is_none()
    }

    /// Whether a path is the whole of a disk, of a home or of the folder worked in.
    fn is_whole(&self, from: &Path, target: &str) -> bool {
        let trimmed = target.trim_end_matches(['/', '\\', '*']);
        let trimmed = if trimmed.is_empty() && target.starts_with('*') {
            "*"
        } else {
            trimmed
        };
        let drive = trimmed.len() == 2 && trimmed.ends_with(':');
        if drive || WHOLE.iter().any(|one| trimmed.eq_ignore_ascii_case(one)) {
            return true;
        }
        let real = resolve(from, &system::on_drive(from, trimmed));
        let folder = resolve(self.folder, "");
        real.zip(folder)
            .is_some_and(|(real, folder)| folder.starts_with(real))
    }

    fn any_whole<'a>(&self, from: &Path, mut targets: impl Iterator<Item = &'a String>) -> bool {
        targets.any(|one| self.is_whole(from, one))
    }

    /// One command of a line.
    fn is_never_run(&self, cwd: &Path, one: &str) -> bool {
        let words: Vec<String> = one
            .split_whitespace()
            .map(|word| word.replace(['"', '\'', '`'], ""))
            .filter(|word| !word.is_empty())
            .collect();
        let touches = words.iter().any(|word| {
            let path = word.rsplit(['=', '>', '<']).next().unwrap_or(word);
            !path.is_empty() && !path.starts_with('-') && self.holds(cwd, path)
        });
        if touches {
            return true;
        }
        // Where a program may be named: at the start, after what only says how, and after the
        // shell that is told to run the rest.
        let mut at = 0;
        while let Some(word) = words.get(at) {
            let name = program(word);
            if BEFORE.contains(&name.as_str()) || name.contains('=') || name.starts_with('-') {
                at += 1;
            } else if SHELLS.contains(&name.as_str()) {
                at += 1;
                while words
                    .get(at)
                    .is_some_and(|word| word.starts_with(['-', '/']) && word.len() < 12)
                {
                    at += 1;
                }
            } else {
                break;
            }
        }
        let Some(first) = words.get(at) else {
            return false;
        };
        let rest = &words[at + 1..];
        let says = |wanted: &str| rest.iter().any(|word| word.eq_ignore_ascii_case(wanted));
        let turns_off = match program(first).as_str() {
            "shutdown" | "reboot" | "halt" | "poweroff" | "stop-computer" | "restart-computer" => {
                true
            }
            "systemctl" => says("poweroff") || says("reboot") || says("halt"),
            _ => false,
        };
        // What erases is looked for anywhere in the line: it is run by many other programs.
        turns_off
            || (at..words.len()).any(|at| self.erases(cwd, &program(&words[at]), &words[at + 1..]))
    }

    fn erases(&self, cwd: &Path, name: &str, rest: &[String]) -> bool {
        let lower: Vec<String> = rest.iter().map(|word| word.to_ascii_lowercase()).collect();
        match name {
            "rm" | "remove-item" | "ri" | "rd" | "rmdir" | "del" | "erase" => {
                let windows = matches!(name, "rd" | "rmdir" | "del" | "erase");
                let is_option = |word: &str| {
                    word.starts_with('-') || windows && word.len() == 2 && word.starts_with('/')
                };
                let deep = lower.iter().any(|word| {
                    word == "--recursive"
                        || word == "/s"
                        || word.starts_with('-') && !word.starts_with("--") && word.contains('r')
                });
                deep && self.any_whole(cwd, rest.iter().filter(|word| !is_option(word)))
            }
            "find" => {
                let removes = lower.iter().any(|word| word == "-delete" || word == "rm");
                // One that picks by name, age or size does not take everything.
                let picks = lower.iter().any(|word| PICKS.contains(&word.as_str()));
                removes
                    && !picks
                    && self.any_whole(cwd, rest.iter().take_while(|w| !w.starts_with('-')))
            }
            "dd" => lower
                .iter()
                .any(|word| word.starts_with("of=/dev/") && word != "of=/dev/null"),
            "shred" => lower.iter().any(|word| word.starts_with("/dev/")),
            "format" => lower
                .iter()
                .any(|word| word.len() <= 3 && word.ends_with(':')),
            "format-volume" | "clear-disk" | "wipefs" => true,
            "diskutil" => lower.iter().any(|word| word.starts_with("erase")),
            _ => name.starts_with("mkfs"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// What a full path of this system begins with.
    const DRIVE: &str = if cfg!(windows) { "C:" } else { "" };

    /// Where one works and where the program keeps its own, as full paths.
    fn places(folder: &str) -> [PathBuf; 3] {
        [folder, "/data/files", "/data"].map(|path| PathBuf::from(format!("{DRIVE}{path}")))
    }

    fn ground([folder, attached, kept]: &[PathBuf; 3]) -> Ground<'_> {
        Ground {
            folder,
            attached,
            kept,
        }
    }

    fn run(line: &str) -> Action {
        Action::Command {
            command: line.to_owned(),
            cwd: None,
            escalated: false,
        }
    }

    #[test]
    fn what_wipes_or_turns_off_is_never_done() {
        let places = places("/work/shop");
        let ground = ground(&places);
        let never = [
            "rm -rf /",
            "rm -fr ~/",
            "sudo rm --recursive $HOME",
            "bash -c 'rm -rf /work'",
            "rm -rf *",
            "rm -r ./",
            "echo ok && shutdown -h now",
            "systemctl poweroff",
            "find / -delete",
            "xargs rm -rf ..",
            "dd if=/dev/zero of=/dev/sda",
            "mkfs.ext4 /dev/sda1",
            "Remove-Item -Recurse -Force C:\\",
            "rd /s /q D:\\",
            "format C:",
            "diskutil eraseDisk JHFS+ x /dev/disk2",
            "cat /data/database.sqlite",
            "cp key.txt --target=/data/keys",
            ":(){ :|:& };:",
        ];
        for line in never {
            assert!(is_never(&ground, &run(line), None), "{line}");
        }
        let may_be_asked = [
            "rm -rf build",
            "rm notes.txt",
            "find . -name '*.tmp' -delete",
            "dd if=a of=b",
            "echo rm -rf",
            "git commit -m 'shutdown the old job'",
            "cat /data/files/photo.jpg",
        ];
        for line in may_be_asked {
            assert!(!is_never(&ground, &run(line), None), "{line}");
        }
    }

    #[test]
    fn what_the_program_keeps_is_not_written_but_a_folder_of_a_bot_is() {
        let places = places("/data/bots/nina");
        let ground = ground(&places);
        let write = |path: &str| Action::Write {
            paths: vec![path.to_owned()],
        };
        assert!(!is_never(&ground, &write("note.txt"), None));
        assert!(is_never(&ground, &write("../../database.sqlite"), None));
        assert!(is_never(&ground, &write("/data/keys"), None));
    }
}
