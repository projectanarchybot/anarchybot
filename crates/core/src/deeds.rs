//! What the bots did for a person: kept as it is done outside their folders, listed from every
//! record and taken back where it really can be.

use anarchy_store::{
    AgentId, CalendarId, Cause, Deed, DeedDone, ItemId, MailAccountId, MailMove, NoteId, PersonId,
    TurnId,
};
use serde::{Deserialize, Serialize};

use crate::{Core, CoreError, log, now};

const NOTHING: &str = "there is nothing to undo here";

/// What takes back something done outside.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum TakeBack {
    Event {
        source: CalendarId,
        href: String,
        /// As it was written before. Absent when it was added.
        before: Option<String>,
        /// The mark of what was left there, so that one changed since stays. Absent when it was
        /// removed.
        after: Option<String>,
    },
    Sort {
        moves: Vec<(MailAccountId, MailMove)>,
    },
}

impl crate::Inner {
    /// Keeps what was done, for the person whose request the turn answers. A record that cannot
    /// be kept is told in the log: what was done is done.
    pub(crate) async fn keep_deed(
        &self,
        turn: Option<TurnId>,
        agent_id: AgentId,
        kind: &'static str,
        title: String,
        cause: Cause,
        back: Option<TakeBack>,
    ) {
        let kept = async {
            let person = match turn {
                Some(turn) => self.store.turn_asker(turn).await?,
                None => None,
            };
            // Writing what takes it back fails only with keys that are not text, and none are.
            let back = back.and_then(|back| serde_json::to_string(&back).ok());
            let done = DeedDone {
                person: person.unwrap_or_else(PersonId::owner),
                agent_id,
                kind,
                title,
                cause,
                back,
                turn,
                at: now(),
            };
            self.store.keep_deed(done).await
        };
        if let Err(error) = kept.await {
            log("could not keep what a bot did", &error);
        }
    }
}

impl Core {
    /// What was done for a person, the newest first, by one bot or by all.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn deeds(
        &self,
        person: PersonId,
        agent_id: Option<AgentId>,
    ) -> Result<Vec<Deed>, CoreError> {
        Ok(self.inner.store.deeds(person, agent_id).await?)
    }

    /// Notes in the history what somebody helping with the server did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_help(&self, kind: &'static str) -> Result<(), CoreError> {
        Ok(self.inner.store.keep_help(kind, now()).await?)
    }

    /// Takes back one of the things of [`Core::deeds`], or forgets one that was learned.
    ///
    /// # Errors
    ///
    /// Fails when it does not come back, is of someone else or changed since.
    pub async fn undo_deed(&self, person: PersonId, id: &str) -> Result<(), CoreError> {
        self.undo_record(person, id, true).await
    }

    /// [`Core::undo_deed`]. With `tell`, the automations hear of what comes back.
    pub(crate) async fn undo_record(
        &self,
        person: PersonId,
        id: &str,
        tell: bool,
    ) -> Result<(), CoreError> {
        let nothing = || CoreError::Invalid(NOTHING);
        let (record, name) = id.split_once(':').ok_or_else(nothing)?;
        match record {
            "deed" => {
                let seq = name.parse().map_err(|_| nothing())?;
                self.take_back(person, seq, tell).await
            }
            "item" => {
                let (item, version) = name.split_once(':').ok_or_else(nothing)?;
                let item: ItemId = item.parse().map_err(|_| nothing())?;
                let version: u32 = version.parse().map_err(|_| nothing())?;
                let sight = self.inner.writing_of(person.clone()).await?.sight;
                let latest = self.item_history(sight, item.clone()).await?;
                if latest.first().is_none_or(|one| one.version != version) {
                    return Err(CoreError::Invalid("it changed since"));
                }
                self.undo_item(person, item).await
            }
            "adjust" => match self.undo_adjustment(person, name.to_owned()).await? {
                None => Ok(()),
                Some(_) => Err(CoreError::Invalid("it changed since")),
            },
            "note" => {
                let note: NoteId = name.parse().map_err(|_| nothing())?;
                self.remove_memory_note(Some(person.clone()), note, person)
                    .await
            }
            _ => Err(nothing()),
        }
    }

    async fn take_back(&self, person: PersonId, seq: i64, tell: bool) -> Result<(), CoreError> {
        let taken = self
            .inner
            .store
            .take_back(person.clone(), seq, now())
            .await?;
        let back = taken.ok_or(CoreError::Invalid(NOTHING))?;
        let done = match serde_json::from_str(&back) {
            Ok(TakeBack::Event {
                source,
                href,
                before,
                after,
            }) => {
                self.inner
                    .take_back_event(person, source, href, before, after, tell)
                    .await
            }
            Ok(TakeBack::Sort { moves }) => self.inner.move_back(person, moves).await.map(drop),
            Err(_) => Err(CoreError::Invalid(NOTHING)),
        };
        if done.is_err() {
            self.inner.store.not_taken_back(seq).await?;
        }
        done
    }
}
