//! What a tab asks of the terminals, of the preview and of the file of a move.

use std::{future::ready, path::Path, time::Instant};

use anarchy_core::CoreError;
use anarchy_store::{EntryKind, StoreError};
use anarchy_tools::listening;

use crate::{
    access::Attempt,
    anywhere::Sensitive,
    preview::Unshown,
    record,
    session::{Session, refused, reply},
    terminal::Unopened,
    wire::{Command, Payload, PreviewPorts, Reason, TerminalList},
};

/// What did not go through: a refusal the screen has words for, or a failure.
pub(crate) enum Refused {
    As(Reason, &'static str),
    Failed(CoreError),
}

impl From<CoreError> for Refused {
    fn from(error: CoreError) -> Self {
        Self::Failed(error)
    }
}

impl Session {
    pub(crate) async fn desk(&self, request: u64, command: Command) {
        let done = self.at_desk(command).await;
        self.answer(request, done);
    }

    /// Turning the terminal on from outside the computer of the server takes its code: a session
    /// alone, which could have been taken, does not give a shell.
    pub(crate) async fn set_terminal(&self, request: u64, on: bool, code: Option<String>) {
        match self.switch_terminal(on, code).await {
            Ok(()) => self.settings_later(request, false, ready(Ok(()))),
            Err(refused) => self.answer(request, Err(refused)),
        }
    }

    /// Turning on what opens the server more takes the code from anyone.
    pub(crate) fn allowed_to_turn(
        &self,
        on: bool,
        code: Option<String>,
        action: Sensitive,
    ) -> Result<(), Refused> {
        if on {
            self.proven(code, action)
        } else {
            self.prove(code, action)
        }
    }

    pub(crate) fn answer(&self, request: u64, done: Result<Option<Payload>, Refused>) {
        self.tab.send(match done {
            Ok(payload) => reply(request, Ok(payload)),
            Err(Refused::Failed(error)) => reply(request, Err(error)),
            Err(Refused::As(reason, error)) => refused(request, reason, error),
        });
    }

    async fn switch_terminal(&self, on: bool, code: Option<String>) -> Result<(), Refused> {
        let outside = self.needs_code();
        if on {
            self.prove(code, Sensitive::SetTerminal)?;
        }
        // On from its own computer is what there is without a choice, and says nothing of
        // whether it may be on from outside.
        let choice = (!on || outside).then_some(on);
        self.app.core.set_terminal_choice(choice).await?;
        self.app.terminals.switch(on, choice == Some(true));
        Ok(())
    }

    /// From outside the computer of the server, what is sensitive takes the code of its window:
    /// a session alone could have been taken.
    pub(crate) fn needs_code(&self) -> bool {
        self.app.access.is_public() || !self.at.here
    }

    pub(crate) fn prove(&self, code: Option<String>, action: Sensitive) -> Result<(), Refused> {
        if !self.needs_code() {
            return Ok(());
        }
        self.proven(code, action)
    }

    /// Takes from anyone the code of the window, or what the site of the account confirmed for
    /// this page and `action`.
    fn proven(&self, code: Option<String>, action: Sensitive) -> Result<(), Refused> {
        // A confirmation of the site has a dot, which no code of the window has.
        if let Some(confirmation) = code.as_deref().filter(|code| code.contains('.')) {
            let anywhere = &self.app.anywhere;
            let good = anywhere.confirmed(&self.who.browser, action, confirmation);
            return good
                .then_some(())
                .ok_or(Refused::As(Reason::WrongCode, "not confirmed"));
        }
        self.window_code(code)
    }

    /// Takes the code of the window, and nothing else.
    pub(crate) fn window_code(&self, code: Option<String>) -> Result<(), Refused> {
        let code = code.unwrap_or_default();
        let (reason, why) = match self.app.access.prove(&code, Instant::now()) {
            Attempt::Accepted => return Ok(()),
            Attempt::Wrong => (Reason::WrongCode, "wrong code"),
            Attempt::Shown => (Reason::CodeShown, "the code was shown to a browser"),
            Attempt::Locked(_) => (Reason::TooManyTries, "too many tries"),
        };
        let place = record::place(&self.at);
        record::turned_away_later(&self.app, EntryKind::WrongCode, String::new(), place);
        Err(Refused::As(reason, why))
    }

    async fn at_desk(&self, command: Command) -> Result<Option<Payload>, Refused> {
        let terminals = &self.app.terminals;
        match command {
            Command::Terminals => Ok(Some(self.terminal_list(None)?)),
            Command::OpenTerminal { cols, rows } => {
                let project = self.project()?;
                let folder = self.project_folder().await?;
                let opened = terminals.open(
                    &self.who.browser,
                    &project,
                    Path::new(&folder),
                    (cols, rows),
                    self.at.here,
                );
                let opened = opened.map_err(|unopened| match unopened {
                    Unopened::Off => Refused::As(Reason::TerminalOff, "the terminal is off"),
                    Unopened::Full => {
                        Refused::As(Reason::ManyTerminals, "too many terminals are open")
                    }
                    Unopened::Failed(error) => {
                        tracing::error!(
                            error = &error as &dyn std::error::Error,
                            "could not open a terminal"
                        );
                        Refused::As(Reason::Server, "could not open a terminal")
                    }
                })?;
                Ok(Some(self.terminal_list(Some(opened))?))
            }
            Command::ResizeTerminal { id, cols, rows } => {
                let terminal = terminals
                    .find(&self.who.browser, &id)
                    .ok_or(CoreError::Store(StoreError::NotFound("terminal")))?;
                terminal.resize(cols, rows);
                Ok(None)
            }
            Command::CloseTerminal { id } => {
                terminals.close(&self.who.browser, &id);
                Ok(Some(self.terminal_list(None)?))
            }
            Command::PreviewPorts => {
                let preview = &self.app.preview;
                let mut ports = Vec::new();
                if preview.is_on() {
                    let folder = self.project_folder().await?;
                    ports = listening(&self.app.find, Path::new(&folder)).await;
                    ports.retain(|port| !preview.own_ports().contains(port));
                }
                Ok(Some(Payload::Preview(PreviewPorts {
                    on: preview.is_on(),
                    ports,
                })))
            }
            Command::OpenPreview { port, path } => {
                let opened = self
                    .app
                    .preview
                    .open(&self.who.browser, &self.at.origin, port, &path)
                    .await
                    .map_err(|error| {
                        tracing::error!(%error, "could not open the preview");
                        Refused::As(Reason::Server, "could not open the preview")
                    })?;
                let url = opened.map_err(|unshown| match unshown {
                    Unshown::Off => Refused::As(Reason::PreviewOff, "the preview is off"),
                    Unshown::OwnPort => Refused::As(Reason::OwnPort, "a port of the server"),
                    Unshown::NotListening => {
                        Refused::As(Reason::NotListening, "nothing listens on this port")
                    }
                    Unshown::BadPath => Refused::As(Reason::Invalid, "not a path"),
                })?;
                Ok(Some(Payload::PreviewUrl(url)))
            }
            Command::ExportPlan => {
                let mut plan = self.app.moving.plan(&self.app.home).await?;
                plan.needs_code = self.needs_code();
                Ok(Some(Payload::ExportPlan(plan)))
            }
            Command::Export { code } => {
                self.prove(code, Sensitive::Export)?;
                let address = self.app.moving.address(self.who.browser.clone())?;
                Ok(Some(Payload::Link(address)))
            }
            // The connection brings no other here.
            _ => Ok(None),
        }
    }

    fn terminal_list(&self, opened: Option<String>) -> Result<Payload, CoreError> {
        Ok(Payload::Terminals(TerminalList {
            on: self.app.terminals.is_on(self.at.here),
            list: self.app.terminals.list(&self.who.browser, &self.project()?),
            opened,
        }))
    }

    /// The folder of the project of the tab.
    async fn project_folder(&self) -> Result<String, CoreError> {
        let id = self.project()?;
        let projects = self.app.core.projects().await?;
        let found = projects.into_iter().find(|project| project.id == id);
        Ok(found.ok_or(StoreError::NotFound("project"))?.path)
    }
}
