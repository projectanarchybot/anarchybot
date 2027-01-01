//! A system the program shows no icon on.

use tokio::sync::mpsc::UnboundedSender;

use crate::{menu::State, run::Said, words::Words};

pub(crate) struct Tray {
    said: UnboundedSender<Said>,
}

impl Tray {
    pub(crate) fn new(_words: &'static Words, said: UnboundedSender<Said>) -> Self {
        Self { said }
    }

    // Async as on Linux, where it waits for the desktop.
    #[allow(clippy::unused_async)]
    pub(crate) async fn show(&mut self, state: Option<State>) {
        if state.is_some() {
            // Failing means the program is ending.
            let _ = self.said.send(Said::Shown(false));
        }
    }
}
