//! What the icon shows and its menu offers, for each thing the server may be doing.

use crate::words::Words;

/// What the server is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Stopped,
    On { working: usize, waiting: usize },
}

impl State {
    /// Whether stopping now would cut a bot in the middle of its work.
    pub(crate) fn busy(self) -> bool {
        matches!(self, Self::On { working, waiting } if working + waiting > 0)
    }
}

/// What a row of the menu asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    Open,
    Phone,
    Settings,
    Stop,
}

impl Pick {
    /// The rows, in the order they are shown.
    pub(crate) const ALL: [Self; 4] = [Self::Open, Self::Phone, Self::Settings, Self::Stop];

    /// The place of the web it shows.
    pub(crate) fn route(self) -> &'static str {
        match self {
            Self::Open => "",
            Self::Phone => "#/celular",
            Self::Settings => "#/configuracoes",
            Self::Stop => "#/parar",
        }
    }

    pub(crate) fn label(self, words: &Words) -> &'static str {
        match self {
            Self::Open => words.open,
            Self::Phone => words.phone,
            Self::Settings => words.settings,
            Self::Stop => words.stop,
        }
    }

    /// Whether it can be picked. Nothing is left to stop when it is stopped; the others start it.
    pub(crate) fn enabled(self, state: State) -> bool {
        self != Self::Stop || state != State::Stopped
    }
}

/// The line on top of the menu, and of the tip of the icon.
pub(crate) fn header(words: &Words, state: State) -> String {
    let counted =
        |forms: [&str; 2], n: usize| forms[usize::from(n > 1)].replace("{n}", &n.to_string());
    match state {
        State::Stopped => words.stopped.to_owned(),
        State::On {
            waiting: n @ 1.., ..
        } => counted(words.waiting, n),
        State::On { working: 0, .. } => words.on.to_owned(),
        State::On { working, .. } => format!("{}, {}", words.on, counted(words.working, working)),
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;
    use crate::words::PORTUGUESE;

    fn on(working: usize, waiting: usize) -> State {
        State::On { working, waiting }
    }

    /// Catches an icon that says something other than what the bots are doing.
    #[test]
    fn the_header_tells_the_truth() -> Result<()> {
        let said = |state| header(PORTUGUESE, state);
        ensure!(said(State::Stopped) == "Parado");
        ensure!(said(on(0, 0)) == "Ligado");
        ensure!(said(on(1, 0)) == "Ligado, 1 bot em atividade");
        ensure!(said(on(2, 0)) == "Ligado, 2 bots em atividade");
        ensure!(said(on(3, 1)) == "1 solicitação de aprovação");
        ensure!(said(on(0, 2)) == "2 solicitações de aprovação");
        Ok(())
    }

    /// Catches a stop offered with nothing to stop, and one that does not ask with a bot at work.
    #[test]
    fn stopping_asks_only_with_a_bot_at_work() -> Result<()> {
        ensure!(!Pick::Stop.enabled(State::Stopped) && Pick::Open.enabled(State::Stopped));
        ensure!(!on(0, 0).busy() && !State::Stopped.busy());
        ensure!(on(1, 0).busy() && on(0, 1).busy());
        Ok(())
    }
}
