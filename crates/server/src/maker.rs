//! Where who makes anarchy is told things, and how a server calls itself there.

use std::{env, time::Duration};

use anarchy_tools::Address;
use anyhow::{Context, Result};

/// The place of who makes anarchy. While there is none, nothing is sent and nothing of it is
/// shown.
const ADDRESS: Option<&str> = None;
pub(crate) const AGENT: &str = "anarchy-bot";
/// How long an answer is waited for.
pub(crate) const PATIENCE: Duration = Duration::from_secs(10);

/// The address that counts: never of a build of who writes the program, nor of its tests.
pub(crate) fn counted() -> Option<&'static str> {
    ADDRESS.filter(|_| !cfg!(debug_assertions) && env::var_os("CI").is_none())
}

/// Where `path` is there, when there is such a place. `other` is one of this machine, to test with.
///
/// # Errors
///
/// Fails when another place is given that is not of this machine.
pub(crate) fn place(other: Option<&str>, path: &str) -> Result<Option<Address>> {
    let base = match other {
        None => counted(),
        Some(other) => {
            other
                .strip_prefix("http://127.0.0.1:")
                .context("who makes the program is only imitated on this machine")?;
            Some(other)
        }
    };
    let address = base.map(|base| Address::parse(&format!("{base}{path}")));
    Ok(address.transpose()?)
}

pub(crate) fn system(contained: bool) -> &'static str {
    match contained {
        true => "docker",
        false => env::consts::OS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_place_of_this_machine_takes_the_place_of_ours() {
        assert!(place(Some("https://example.com"), "/map").is_err());
        assert!(place(Some("http://127.0.0.1:1"), "/map").is_ok_and(|found| found.is_some()));
    }
}
