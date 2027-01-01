//! What is a person's own of the server: the record of who entered, the file they take with them,
//! the account they ask to be erased, and the clock that erases it when its days are over.

use std::{pin::Pin, sync::Arc, time::Duration};

use anarchy_core::{CoreError, Who};
use anarchy_store::{BrowserId, EntryKind, NewEntry, PersonId, Role};
use axum::{
    Extension,
    extract::{Path, State, ws::close_code},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use tokio::time::sleep;

use crate::{
    App,
    desk::Refused,
    downloads, people, record,
    session::Session,
    wire::{Command, Payload},
};

pub(crate) const MY_DATA: &str = "/my-data";
/// How often the accounts whose days are over are looked for.
const LOOKED_EVERY: Duration = Duration::from_secs(60 * 60);

/// The answering of one of these commands.
type Answering<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// What the screen of a person is told of their own account.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OwnState {
    /// The day the account is erased, when it was asked.
    leaves_at: Option<i64>,
    /// After how many days their recordings go. Absent keeps them.
    audio_days: Option<u32>,
}

impl Session {
    /// On the heap, made here: the one function every command goes through would otherwise hold
    /// all of this on the stack, which the tests of the server do not have to spare.
    pub(crate) fn own_data(&mut self, request: u64, command: Command) -> Answering<'_> {
        Box::pin(self.answer_own_data(request, command))
    }

    async fn answer_own_data(&mut self, request: u64, command: Command) {
        let done = match command {
            Command::EraseAccount => return self.erase_account(request).await,
            Command::Stay => return self.stay(request).await,
            command => self.own(command).await,
        };
        self.answer(request, done.map_err(Refused::from));
    }

    async fn own(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        match command {
            Command::Entries => {}
            Command::DisownEntry { id } => self.disown(id).await?,
            Command::OwnData => return self.state().await,
            Command::SetAudioDays { days } => {
                core.set_audio_days(person, days).await?;
                return self.state().await;
            }
            Command::TakeOwnData => {
                let address =
                    self.app
                        .own_data
                        .address(MY_DATA, self.who.browser.clone(), person)?;
                return Ok(Some(Payload::Link(address)));
            }
            // The connection brings no other here.
            _ => return Ok(None),
        }
        let entries = core.entries(self.who.person.clone()).await?;
        Ok(Some(Payload::Entries(entries)))
    }

    async fn stay(&mut self, request: u64) {
        let person = self.who.person.clone();
        let stayed = match self.app.core.stay(person.clone()).await {
            Ok(stayed) => stayed,
            Err(error) => return self.answer(request, Err(error.into())),
        };
        let entry = NewEntry::of(person.clone(), EntryKind::Staying);
        self.app.core.note_entry(entry).await;
        self.start_again(request, stayed.role, &stayed.browsers)
            .await;
    }

    /// Answers how the account stands, and has every tab of the person come back with `role`.
    async fn start_again(&mut self, request: u64, role: Role, browsers: &[BrowserId]) {
        let state = self.state().await;
        self.answer(request, state.map_err(Refused::from));
        let person = &self.who.person;
        people::held_anew(&self.app, person, role, browsers, Some(&self.tab));
        self.close(None);
    }

    async fn state(&self) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        Ok(Some(Payload::OwnData(OwnState {
            leaves_at: core.leaves_at(person.clone()).await?,
            audio_days: core.audio_days(person).await?,
        })))
    }

    /// Sends away who a line of the record let in. For the server itself the link that lets
    /// in is changed too.
    async fn disown(&self, id: i64) -> Result<(), CoreError> {
        let by = self.who.person.clone();
        let Some((of, browser)) = self.app.core.disown_entry(id, by.clone()).await? else {
            return Ok(());
        };
        if of == PersonId::owner() {
            self.app.access.end_link().map_err(|error| {
                tracing::error!(%error, "could not make another link");
                CoreError::Crypto
            })?;
        }
        let entry = NewEntry {
            by: Some(by),
            place: record::place(&self.at),
            ..NewEntry::of(of, EntryKind::SentAway)
        };
        self.app.core.note_entry(entry).await;
        self.cut_off(&browser);
        // One who disowns the line that let this very browser in goes too, after the answer.
        if browser == self.who.browser {
            self.close(Some(close_code::POLICY));
        }
        Ok(())
    }

    /// A guest, who has one group and nothing else of the server, goes at once. Anyone else of
    /// the house has some days to come back. The owner is the server itself, and there is no
    /// taking them out of it.
    async fn erase_account(&mut self, request: u64) {
        let person = self.who.person.clone();
        if person == PersonId::owner() {
            let refused = CoreError::Invalid("the owner of the server cannot leave it");
            return self.answer(request, Err(refused.into()));
        }
        if self.who.role == Role::Guest {
            let browsers = match self.app.core.erase_now(person).await {
                Ok(browsers) => browsers,
                Err(error) => return self.answer(request, Err(error.into())),
            };
            for id in &browsers {
                self.cut_off(id);
            }
            // As with a session one ends oneself: the answer first.
            self.answer(request, Ok(None));
            return self.close(Some(close_code::POLICY));
        }
        let departure = match self.app.core.ask_to_leave(person.clone()).await {
            Ok(departure) => departure,
            Err(error) => return self.answer(request, Err(error.into())),
        };
        let entry = NewEntry::of(person, EntryKind::Leaving);
        self.app.core.note_entry(entry).await;
        self.start_again(request, Role::Viewer, &departure.browsers)
            .await;
    }
}

/// Erases the accounts whose days to come back are over, and shuts what they had open.
pub(crate) async fn watch(app: Arc<App>) {
    loop {
        match app.core.erase_the_due().await {
            Ok(ended) => expel(&app, &ended),
            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not erase an account"
            ),
        }
        sleep(LOOKED_EVERY).await;
    }
}

/// Shuts all that these browsers have open.
pub(crate) fn expel(app: &App, browsers: &[BrowserId]) {
    app.hub.expel(browsers);
    for browser in browsers {
        app.terminals.end_browser(browser);
        app.viewers.end_browser(browser);
        app.preview.end_browser(browser);
    }
}

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(secret): Path<String>,
) -> Response {
    let asked = app.own_data.spend(&secret, &who.browser);
    let Some(person) = asked.filter(|person| *person == who.person) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match app.core.own_data(person).await {
        Ok(data) => downloads::file("anarchy.zip", "application/zip", move |into| {
            data.write(into)
        }),
        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not make the file of a person"
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
