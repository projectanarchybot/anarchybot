//! `anarchy-bot account`: signs a tool of the bots in from a terminal, with no browser on the
//! machine. The tool says where to sign in, and that address is drawn for a camera too.

use std::{
    env,
    ffi::OsString,
    io::{self, IsTerminal as _, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    str,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

use anarchy_platform::{env::inherited, files, program, relayed};
use anyhow::{Context, Result, ensure};

use super::{
    installed::{Note, place},
    qr,
    words::{self, Words},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Claude,
    Codex,
}

impl Tool {
    fn named(name: &str) -> Option<Self> {
        match name.trim() {
            "claude" | "1" => Some(Self::Claude),
            "codex" | "chatgpt" | "2" => Some(Self::Codex),
            _ => None,
        }
    }

    /// Its program, and the words that sign in with no browser here.
    fn login(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Claude => ("claude", &["auth", "login"]),
            Self::Codex => ("codex", &["login", "--device-auth"]),
        }
    }
}

pub(super) fn sign_in(note: Option<&Note>, rest: &[OsString]) -> Result<()> {
    let words = words::here();
    let tool = match rest.first() {
        Some(name) => name.to_str().and_then(Tool::named),
        None => ask(words)?,
    };
    let tool = tool.context(words.say_which_account)?;
    let (name, login) = tool.login();
    let tools = note.and_then(|note| note.tools.as_deref());
    // Where the bots have an account of their own, the copy that stands for the tool signs in
    // there.
    let relay = relay_of(name);
    let wanted = relay.clone().unwrap_or_else(|| {
        tools.map_or_else(
            || PathBuf::from(name),
            |home| home.join(".local").join("bin").join(name),
        )
    });
    let (found, before) =
        program::resolve(&wanted).with_context(|| format!("{name} is not installed"))?;
    let mut command = Command::new(found);
    command.args(before).args(login);
    if relay.is_some() {
        // What is of who typed this stays theirs, and so does the folder it was typed in, which
        // the bots may not open.
        command.env_clear().envs(inherited());
        if let Some(home) = tools {
            command.current_dir(home);
        }
    } else if let Some(home) = tools {
        command.env("HOME", home).env("USERPROFILE", home);
    }
    // Where signing in is not shared, the server has a folder of its own for Codex.
    if tool == Tool::Codex && !files::SHARES_SIGN_INS && relay.is_none() {
        let folder = place(note)?.data.join("codex");
        files::create_private_folder(&folder)?;
        command.env("CODEX_HOME", folder);
    }
    let mut running = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("could not run {name}"))?;
    let (said, warned) = (running.stdout.take(), running.stderr.take());
    let drawn = AtomicBool::new(false);
    thread::scope(|scope| {
        let drawn = &drawn;
        if let Some(said) = said {
            scope.spawn(move || pass(said, io::stdout(), words, drawn));
        }
        if let Some(warned) = warned {
            scope.spawn(move || pass(warned, io::stderr(), words, drawn));
        }
    });
    ensure!(running.wait()?.success(), words.not_signed_in);
    Ok(())
}

/// The copy of this program that stands for the tool `name`, where there is one.
fn relay_of(name: &str) -> Option<PathBuf> {
    let here = env::current_exe().ok()?;
    let relay = here
        .with_file_name("agent")
        .join(format!("{name}{}", env::consts::EXE_SUFFIX));
    relayed(&relay).then_some(relay)
}

fn ask(words: &Words) -> Result<Option<Tool>> {
    if !io::stdin().is_terminal() {
        return Ok(None);
    }
    println!("{}", words.which_account);
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(Tool::named(&answer))
}

/// Passes on what a tool says as it says it, with the drawing of the first address after the line
/// that has it.
fn pass(
    mut from: impl Read,
    mut to: impl Write,
    words: &Words,
    drawn: &AtomicBool,
) -> io::Result<()> {
    let mut line = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let read = from.read(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        for part in chunk[..read].split_inclusive(|byte| *byte == b'\n') {
            to.write_all(part)?;
            line.extend_from_slice(part);
            if !line.ends_with(b"\n") {
                continue;
            }
            if let Some(address) = address_in(&line)
                && !drawn.swap(true, Ordering::Relaxed)
                && let Some(drawing) = qr::drawing(address, words::colour())
            {
                write!(to, "{}\n{drawing}", words.or_the_camera)?;
            }
            line.clear();
        }
        to.flush()?;
    }
}

/// The address of the web in a line, up to where a space or the paint of a terminal ends it.
fn address_in(line: &[u8]) -> Option<&str> {
    const START: &[u8] = b"https://";
    let at = line.windows(START.len()).position(|seen| seen == START)?;
    let rest = &line[at..];
    let end = rest.iter().position(|byte| !byte.is_ascii_graphic());
    str::from_utf8(&rest[..end.unwrap_or(rest.len())]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_drawn_once_after_its_line() -> Result<()> {
        // In pieces, as a program says it, and with the paint of a terminal around the address.
        let said = Read::chain(
            &b"Open \x1b[94mhttps://example.com/de"[..],
            &b"vice\x1b[0m now\nhttps://example.com/again\nPaste the code > "[..],
        );
        let mut shown = Vec::new();

        pass(said, &mut shown, &words::EN, &AtomicBool::new(false))?;

        let shown = String::from_utf8(shown)?;
        let (before, after) = shown
            .split_once(words::EN.or_the_camera)
            .context("nothing was drawn")?;
        assert!(before.ends_with("now\n"), "{before}");
        assert_eq!(after.matches(words::EN.or_the_camera).count(), 0);
        assert!(after.ends_with("Paste the code > "));
        Ok(())
    }

    #[test]
    fn an_address_ends_where_the_text_goes_on() {
        assert_eq!(
            address_in(b"go to https://a.b/c?d=e&f=g and"),
            Some("https://a.b/c?d=e&f=g")
        );
        assert_eq!(address_in(b"http://a.b"), None);
    }
}
