//! A program that the server may not write, on a server installed for all: the server leaves an
//! empty file asking, and the system, who may, changes it. The file says nothing the system goes
//! by, so a server or a bot taken over can at most ask for a version that who makes the program
//! published and signed, newer than the one installed. The system answers in a file of its own,
//! which the server only reads.

use std::{
    fs, io,
    path::Path,
    time::{Duration, SystemTime},
};

use anarchy_platform::files::create_private_folder;

use super::Problem;

/// The request, and the one of who also takes the versions still being tried.
const WANTED: &str = "wanted";
const WANTED_TEST: &str = "wanted-test";
/// Left once no bot is at work: the program may be changed now.
const GO: &str = "go";
/// Left by a server removed on the screen, once what it kept is erased: the program goes too.
const REMOVE: &str = "remove";
/// What the system says, in its folder.
const ANSWER: &str = "result";

/// How long each part of it may take before the server stops waiting.
pub(super) const TO_ANSWER: Duration = Duration::from_secs(90);
pub(super) const TO_FETCH: Duration = Duration::from_secs(35 * 60);
pub(super) const TO_CHANGE: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    Working,
    /// The newer program is here and checked.
    Ready,
    /// There is nothing newer.
    Current,
    Done,
    /// The new one did not get well and the one before is back.
    Back,
    Failed(Problem),
}

fn answer_of(line: &str) -> Option<Answer> {
    let mut words = line.split_whitespace();
    match (words.next()?, words.next()) {
        ("working", _) => Some(Answer::Working),
        ("ready", _) => Some(Answer::Ready),
        ("current", _) => Some(Answer::Current),
        ("done", _) => Some(Answer::Done),
        ("back", _) => Some(Answer::Back),
        ("failed", why) => Some(Answer::Failed(why.and_then(Problem::named)?)),
        _ => None,
    }
}

/// What the system said, and when, when it said anything.
fn said(folder: &Path) -> Option<(Answer, SystemTime)> {
    let file = folder.join(ANSWER);
    let when = fs::metadata(&file).ok()?.modified().ok()?;
    let answer = answer_of(&fs::read_to_string(file).ok()?)?;
    Some((answer, when))
}

/// What the system said since `asked`: what it said before was of another time.
pub(super) fn answered_since(folder: &Path, asked: SystemTime) -> Option<Answer> {
    said(folder)
        .filter(|(_, when)| *when >= asked)
        .map(|(answer, _)| answer)
}

/// Whether the system put the program of before back, the last time it was asked.
pub(super) fn went_back(folder: &Path) -> bool {
    matches!(said(folder), Some((Answer::Back, _)))
}

/// Leaves the request in `folder`, the only thing this server writes of it, and says when.
pub(super) fn ask(folder: &Path, test: bool) -> io::Result<SystemTime> {
    create_private_folder(folder)?;
    remove(folder)?;
    let file = folder.join(if test { WANTED_TEST } else { WANTED });
    fs::File::create(&file)?;
    // By the clock the system of files stamps with, which the answer is stamped with too.
    let asked = fs::metadata(&file)?.modified()?;
    wake();
    Ok(asked)
}

/// Asks, by an empty file as for a newer program, that the program be taken away.
pub(super) fn ask_removal(folder: &Path) -> io::Result<()> {
    create_private_folder(folder)?;
    fs::File::create(folder.join(REMOVE))?;
    wake();
    Ok(())
}

pub(super) fn go(folder: &Path) -> io::Result<()> {
    fs::File::create(folder.join(GO)).map(drop)
}

/// Removes what a time before left.
fn remove(folder: &Path) -> io::Result<()> {
    for name in [WANTED, WANTED_TEST, GO, REMOVE] {
        match fs::remove_file(folder.join(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// Linux watches the folder by itself.
#[cfg(unix)]
fn wake() {}

/// Windows is asked to run the task, which the account of the service may do and nothing else.
#[cfg(windows)]
fn wake() {
    let ran = std::process::Command::new("schtasks.exe")
        .args(["/Run", "/TN", "anarchy-bot-update"])
        .stdin(std::process::Stdio::null())
        .output();
    match ran {
        Ok(ran) if ran.status.success() => {}
        Ok(ran) => tracing::error!(
            why = %String::from_utf8_lossy(&ran.stderr),
            "Windows did not run the task that updates"
        ),
        Err(error) => tracing::error!(%error, "could not ask Windows to update"),
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn what_the_system_says_is_read_and_nothing_else_is() {
        for (line, answer) in [
            ("working", Some(Answer::Working)),
            ("ready 1.2.0\n", Some(Answer::Ready)),
            ("current", Some(Answer::Current)),
            ("done", Some(Answer::Done)),
            ("back 1.2.0", Some(Answer::Back)),
            ("failed checksum", Some(Answer::Failed(Problem::Checksum))),
            ("failed write", Some(Answer::Failed(Problem::Write))),
            ("failed something", None),
            ("", None),
        ] {
            assert_eq!(answer_of(line), answer, "{line:?}");
        }
    }

    #[test]
    fn a_request_is_an_empty_file_and_clears_the_ones_before() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("update");
        ask(&folder, false)?;
        go(&folder)?;

        ask(&folder, true)?;

        assert!(!folder.join(WANTED).exists() && !folder.join(GO).exists());
        assert_eq!(fs::metadata(folder.join(WANTED_TEST))?.len(), 0);
        Ok(())
    }

    /// Catches a removal asked of the system saying something it could go by, and one left from a
    /// time before being done at the next update.
    #[test]
    fn a_removal_is_an_empty_file_that_the_next_request_clears() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("update");

        ask_removal(&folder)?;

        assert_eq!(fs::metadata(folder.join(REMOVE))?.len(), 0);
        ask(&folder, false)?;
        assert!(!folder.join(REMOVE).exists());
        Ok(())
    }

    #[test]
    fn what_was_answered_before_asking_is_not_the_answer() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let answer = temp.path().join(ANSWER);
        fs::write(&answer, "done")?;
        let earlier = fs::metadata(&answer)?.modified()?;
        let asked = earlier
            .checked_add(Duration::from_secs(1))
            .context("no such time")?;

        assert_eq!(answered_since(temp.path(), asked), None);
        assert_eq!(answered_since(temp.path(), earlier), Some(Answer::Done));
        assert!(!went_back(temp.path()));
        Ok(())
    }
}
