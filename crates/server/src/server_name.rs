//! What the server is called: the name the person chose, or else the one its computer has, when
//! that one means something. It is told only to who entered, and never outside.

use anarchy_core::CoreError;
use anarchy_platform::machine;
use anarchy_tools::text::is_hidden;

use crate::App;

/// As long as a name may be.
const LONGEST: usize = 40;

/// The name of the computer as a person would read it. None in a container, whose name is made up
/// by whoever runs it.
pub(crate) fn of_computer(contained: bool) -> Option<String> {
    let name = machine::name()?;
    (!contained).then(|| meant(&name)).flatten()
}

/// What of a name of a system says something: not the domain after it, nor what every system calls
/// itself before anyone names it, nor the number a container is given.
fn meant(name: &str) -> Option<String> {
    let name = name.split('.').next().unwrap_or_default().trim();
    let numbered = name.len() == 12 && name.chars().all(|one| one.is_ascii_hexdigit());
    let nothing = name.is_empty() || name.eq_ignore_ascii_case("localhost") || numbered;
    let shown = name.chars().take(LONGEST).collect::<String>();
    (!nothing && !name.contains(is_hidden)).then_some(shown)
}

impl App {
    /// What to call the server: the chosen name, or the one of its computer.
    pub(crate) fn called(&self, chosen: Option<String>) -> Option<String> {
        chosen.or_else(|| self.computer_name.clone())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub(crate) async fn server_name(&self) -> Result<Option<String>, CoreError> {
        Ok(self.called(self.core.server_name().await?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_says_nothing_is_no_name() {
        for given in [
            "",
            "  ",
            "localhost",
            "localhost.localdomain",
            "0a1b2c3d4e5f",
        ] {
            assert_eq!(meant(given), None, "{given}");
        }
        assert_eq!(meant("casa"), Some("casa".to_owned()));
        assert_eq!(
            meant("Casa-da-Marina.local"),
            Some("Casa-da-Marina".to_owned())
        );
        // Twelve letters that are not all a number are a name.
        assert_eq!(meant("escritorio12"), Some("escritorio12".to_owned()));
        assert_eq!(meant(&"a".repeat(64)).map(|one| one.len()), Some(LONGEST));
    }
}
