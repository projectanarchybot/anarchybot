//! Where programs of the person's computer may be added, and where they may not: only the person
//! who sits at the computer the server runs on says yes to one.

use serde::Serialize;

/// How a place stands for adding a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ProgramsPlace {
    Here,
    /// The server is of the person's computer, and the request came from another device.
    Away,
    Docker,
    /// A server of its own, or reached from the web.
    Server,
}

impl ProgramsPlace {
    /// Where the server runs, whoever asks.
    pub(crate) fn of_the_server(contained: bool, kept_apart: bool) -> Self {
        match (contained, kept_apart) {
            (true, _) => Self::Docker,
            (false, true) => Self::Server,
            (false, false) => Self::Here,
        }
    }

    /// As it stands for who asks, `here` saying they do so from the computer of the server.
    pub(crate) fn asked(self, here: bool) -> Self {
        match self {
            Self::Here if !here => Self::Away,
            place => place,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_sits_at_the_computer_of_a_server_of_their_own_may_add_one() {
        let at =
            |contained, apart, here| ProgramsPlace::of_the_server(contained, apart).asked(here);
        assert_eq!(at(false, false, true), ProgramsPlace::Here);
        assert_eq!(at(false, false, false), ProgramsPlace::Away);
        assert_eq!(at(true, false, true), ProgramsPlace::Docker);
        assert_eq!(at(false, true, true), ProgramsPlace::Server);
    }
}
