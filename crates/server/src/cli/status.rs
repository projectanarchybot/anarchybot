//! `anarchy-bot status`, and with nothing where it is installed: whether it runs, where it is
//! opened and what can be asked of it. `welcome` says how to get in, and `logs` what happened.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anarchy_server::{Outside, Setup, check, link, look_outside, running_since, set_up};
use anyhow::{Context, Result};
use tokio::runtime::Builder;

use super::{
    installed::{self, Note, place},
    words::{self, Words},
};
use crate::desktop;

/// The last lines of the log that `logs` shows.
const LINES: usize = 200;
/// For the server to reach the service of accounts and answer.
const ANSWER_WITHIN: Duration = Duration::from_secs(60);

pub(super) fn show(note: Option<&Note>) -> Result<()> {
    let note = Some(note.context(words::here().not_installed)?);
    let place = place(note)?;
    let words = words::here();
    let answer = check(place.port);
    let running = answer.is_ok();
    match answer {
        Ok(certificate) => {
            let since = running_since(&place.data).and_then(|since| since.elapsed().ok());
            words::good(&on(words, since));
            println!("{}", place.address);
            if let Some(certificate) = certificate {
                println!("{}: {certificate}", words.certificate);
            }
        }
        Err(_) => words::bad(words.off),
    }
    let runtime = Builder::new_current_thread().enable_all().build()?;
    for problem in problems(words, &runtime.block_on(look_outside(&place.data, running))) {
        words::bad(problem);
    }
    println!();
    for (command, what) in words.commands {
        println!("  {command:<10} {what}");
    }
    Ok(())
}

/// What is wrong with it, of what can be told from outside.
fn problems(words: &Words, found: &Outside) -> impl Iterator<Item = &'static str> {
    [
        (found.disk_full == Some(true), words.disk_full),
        (found.database_damaged == Some(true), words.database_damaged),
        (found.offline, words.offline),
        (found.copy_late == Some(true), words.copy_late),
    ]
    .into_iter()
    .filter_map(|(wrong, said)| wrong.then_some(said))
}

fn on(words: &Words, since: Option<Duration>) -> String {
    let version = format!("{} {}", words.version, env!("CARGO_PKG_VERSION"));
    match since {
        Some(since) => format!("{} {}, {version}.", words.on_for, long(words, since)),
        None => format!("{}, {version}.", words.on),
    }
}

/// A time in the largest unit of which there is at least one.
fn long(words: &Words, time: Duration) -> String {
    let minutes = time.as_secs() / 60;
    let [days, hours, shortest] = words.units;
    let (count, [one, many]) = match minutes {
        0..60 => (minutes, shortest),
        60..1440 => (minutes / 60, hours),
        _ => (minutes / 1440, days),
    };
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Asks the server running on `data` how it joins an account, and says where to sign in. `false`,
/// with nothing said, for a server started without accounts.
pub(crate) async fn sign_in_page(data: &Path, invite: Option<&str>) -> Result<bool> {
    let words = words::here();
    let service = crate::account_service();
    match set_up(data, &service, invite, ANSWER_WITHIN).await? {
        Some(Setup::Join { url, code }) => println!(
            "{}\n  {url}\n{} {code}.",
            words.sign_in_at, words.shows_code
        ),
        Some(Setup::Joined { label, site }) => {
            println!("{} {label}: {site}", words.in_an_account);
        }
        Some(Setup::Refused) => println!("{}", words.word_refused),
        None => return Ok(false),
    }
    Ok(true)
}

/// `welcome [--data <folder>] [--address <address>]`: the one place that says how the person gets
/// in, for the installers to end with. That is the page where one signs in to the account, or,
/// without accounts or while their service is not reached, a link of the server itself.
pub(crate) async fn welcome(rest: &[OsString]) -> Result<()> {
    let [data, address, invite] =
        crate::options(["--data", "--address", "--invite"], rest.iter().cloned())?;
    let invite = invite.and_then(|word| word.into_string().ok());
    let (data, address) = match (data, address.and_then(|address| address.into_string().ok())) {
        (Some(data), Some(address)) => (PathBuf::from(data), address),
        _ => {
            let place = place(installed::note().as_ref())?;
            (place.data, place.address)
        }
    };
    let words = words::here();
    match sign_in_page(&data, invite.as_deref()).await {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        // Said, and not a failure: the server is installed and the link gets in.
        Err(error) => eprintln!("{} ({error:#})", words.not_joined),
    }
    println!("{}\n  {}", words.open_to_get_in, link(&data, &address)?);
    if address.starts_with("https:") {
        println!("{}", words.another_device);
    }
    Ok(())
}

pub(super) fn logs(note: Option<&Note>) -> Result<()> {
    let log = place(note)?.data.join(desktop::LOG);
    let text = fs::read(&log).with_context(|| format!("could not read {}", log.display()))?;
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<_> = text.lines().collect();
    for line in &lines[lines.len().saturating_sub(LINES)..] {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_said_in_one_unit() {
        let words = &words::EN;
        for (seconds, said) in [
            (59, "0 minutes"),
            (60, "1 minute"),
            (2 * 3600 + 5, "2 hours"),
            (12 * 86_400, "12 days"),
        ] {
            assert_eq!(long(words, Duration::from_secs(seconds)), said);
        }
        assert!(on(words, None).starts_with("On, version "));
    }

    #[test]
    fn only_what_is_wrong_is_said() {
        let words = &words::EN;
        assert_eq!(problems(words, &Outside::default()).count(), 0);
        let found = Outside {
            disk_full: Some(false),
            database_damaged: None,
            offline: true,
            copy_late: Some(true),
        };
        let said: Vec<_> = problems(words, &found).collect();
        assert_eq!(said, [words.offline, words.copy_late]);
    }
}
