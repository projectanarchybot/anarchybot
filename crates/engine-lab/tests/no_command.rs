//! No screen asks for a command. Caught here: a sentence of the server, of what a bot is told or of
//! a list it reads, that holds a shell command or a flag, or tells to open a terminal or to look at
//! the window of the program. The words of the screens are looked at by `noCommand.test.ts`.

use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};

/// What stands in a sentence that asks for something by hand.
const ASKS: [&str; 24] = [
    "npm install",
    "curl ",
    "sudo ",
    "apt install",
    "apt-get ",
    "winget ",
    "brew install",
    "docker run",
    "docker pull",
    "docker compose",
    "pass-cli ",
    "anarchy-bot code",
    "anarchy-bot update",
    "anarchy-bot restore",
    "anarchy-bot start",
    "anarchy-bot serve",
    "anarchy-bot account",
    "anarchy-bot invite",
    "in a terminal",
    "open a terminal",
    "num terminal",
    "janela do programa",
    "window of the program",
    "program's window",
];

/// Whole files whose sentences are read in a terminal, by whoever looks after the server.
const OF_THE_TERMINAL: [&str; 6] = [
    "server/src/cli/",
    "server/src/cli.rs",
    "server/src/main.rs",
    // What stops the start is printed where it was started.
    "server/src/lib.rs",
    "server/src/desktop.rs",
    "voice/src/",
];

/// One sentence that stays, and why.
const STAYS: [(&str, &str); 5] = [
    // The one exception of the rule: the first line that puts the program on a server without a screen.
    ("server/src/relocating/mod.rs", "/install-server.sh"),
    // What an order is judged by, not what is said.
    ("core/src/policy/", ""),
    // The format of a difference between files.
    ("core/src/changes/patch.rs", "diff --git "),
    // The terminal of the complete mode, which could not be opened.
    ("server/src/desk.rs", "could not open a terminal"),
    // A line of the log of the system.
    ("platform/src/unix/autostart.rs", "systemctl --user"),
];

/// The sentences of one line: what is quoted and has more than one word.
fn sentences(line: &str) -> impl Iterator<Item = &str> {
    let quoted = line.split('"').skip(1).step_by(2);
    quoted.filter(|text| text.contains(' '))
}

/// A flag of a program, as `--address`. One with a value glued to it is an argument, not a sentence.
fn names_a_flag(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        word.strip_prefix("--").is_some_and(|name| {
            name.starts_with(|first: char| first.is_ascii_lowercase()) && !name.contains('=')
        })
    })
}

fn look(folder: &Path, asked: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(folder).with_context(|| folder.display().to_string())? {
        let path = entry?.path();
        let name = path.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if !name.ends_with("/tests") {
                look(&path, asked)?;
            }
            continue;
        }
        let kind = path.extension().and_then(|kind| kind.to_str());
        if !matches!(kind, Some("rs" | "json"))
            || name.ends_with("tests.rs")
            || OF_THE_TERMINAL.iter().any(|part| name.contains(part))
        {
            continue;
        }
        let read = fs::read_to_string(&path)?;
        // The tests of a file stand at its end, and say what they like.
        let lines = read.lines().take_while(|line| *line != "#[cfg(test)]");
        for (at, line) in lines.enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for text in sentences(line) {
                let lower = text.to_lowercase();
                let asks = ASKS.iter().any(|one| lower.contains(one)) || names_a_flag(text);
                let stays = STAYS
                    .iter()
                    .any(|(part, holds)| name.contains(part) && text.contains(holds));
                if asks && !stays {
                    asked.push(format!("{name}:{}: {text}", at + 1));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn no_sentence_of_the_server_asks_for_a_command() -> Result<()> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("the folder of the crates")?;
    let mut asked = Vec::new();
    for entry in fs::read_dir(crates)? {
        let sources = entry?.path().join("src");
        // The lab is the tests themselves.
        if sources.is_dir() && !sources.starts_with(env!("CARGO_MANIFEST_DIR")) {
            look(&sources, &mut asked)?;
        }
    }
    ensure!(asked.is_empty(), "{}", asked.join("\n"));
    Ok(())
}
