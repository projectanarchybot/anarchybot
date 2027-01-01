//! Programs of a Windows server that only stand for others: a copy of this program in a folder of
//! its own, which asks the account of the bots to run the real one.

use std::path::Path;

/// The folder of those copies.
const FOLDER: &str = "agent";
/// Beside them: where the account of the bots listens and how each side proves who it is.
pub const SETTINGS: &str = "hands.env";
/// Said to one of them in place of the pipes of a browser, which are then its standard input and
/// output.
pub const PIPES_THROUGH: &str = "--remote-debugging-io-pipes=through";

/// Whether `program` is one of those copies.
#[must_use]
pub fn relayed(program: &Path) -> bool {
    program.parent().is_some_and(|folder| {
        folder.file_name().is_some_and(|name| name == FOLDER) && folder.join(SETTINGS).is_file()
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use anyhow::Result;

    use super::*;

    #[test]
    fn only_a_program_beside_the_settings_of_the_bots_stands_for_another() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let agent = temp.path().join(FOLDER);
        fs::create_dir(&agent)?;
        assert!(!relayed(&agent.join("claude")), "nothing was set up");

        fs::write(agent.join(SETTINGS), "")?;

        assert!(relayed(&agent.join("claude")));
        assert!(!relayed(&temp.path().join("claude")));
        Ok(())
    }
}
