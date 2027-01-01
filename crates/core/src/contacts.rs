//! What each person does with their own contacts: turning off the notices of a bot or a group,
//! and keeping bots in folders. Nothing of it changes what another person sees.

use anarchy_store::{About, AgentId, FolderId, MutedKind, NoticeChoice, PersonId};
use jiff::{Timestamp, tz::TimeZone};
use serde::Deserialize;

use crate::{Core, CoreError, now};

const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;

/// For how long notices are turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MuteSpan {
    Hour,
    /// Until the day ends where the person is, as they chose it.
    Today,
    Always,
}

impl MuteSpan {
    /// When the notices come back by themselves, chosen at `now` by who reads times in `zone`.
    fn until(self, now: i64, zone: TimeZone) -> Option<i64> {
        match self {
            Self::Hour => Some(now + HOUR),
            Self::Today => Some(end_of_day(now, zone).unwrap_or(now + DAY)),
            Self::Always => None,
        }
    }
}

fn end_of_day(now: i64, zone: TimeZone) -> Option<i64> {
    let here = Timestamp::from_millisecond(now)
        .ok()?
        .to_zoned_datetime(zone);
    let midnight = here.tomorrow().ok()?.start_of_day().ok()?;
    Some(midnight.timestamp().as_millisecond())
}

impl Core {
    /// Turns the notices of a bot or a group off for a person, or without a span back on. With
    /// `routines`, only what their routines tell. A request waiting for their yes goes on
    /// reaching them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mute(
        &self,
        person: PersonId,
        kind: MutedKind,
        id: String,
        span: Option<MuteSpan>,
        routines: bool,
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let off = match span {
            Some(span) => {
                let zone = self.inner.zone_of(Some(person.clone())).await?.0;
                Some(span.until(now(), zone))
            }
            None => None,
        };
        let store = &self.inner.store;
        let changed = match off {
            Some(until) if routines => store.mute_routines(person.clone(), kind, id, until).await?,
            off => store.mute(person.clone(), kind, id, off).await?,
        };
        self.tell_arranged(person, changed).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
    ) -> Result<About, CoreError> {
        let store = &self.inner.store;
        Ok(store.notice_choice(person, agent_id, now()).await?)
    }

    /// The bots a person is told of in their own way, whatever the channels say.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notice_choices(&self, person: PersonId) -> Result<Vec<NoticeChoice>, CoreError> {
        let store = &self.inner.store;
        Ok(store.notice_choices(person, now()).await?)
    }

    /// Chooses what a person is told of a bot. A request for permission is told whatever it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
        about: About,
        exception: bool,
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let store = &self.inner.store;
        let changed = store
            .set_notice_choice(person.clone(), agent_id, about, exception)
            .await?;
        self.tell_arranged(person, changed).await
    }

    /// Keeps a bot of a person in a folder, or without one out of every folder. A folder never
    /// changes who sees a bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn shelve(
        &self,
        person: PersonId,
        agent_id: AgentId,
        folder_id: Option<FolderId>,
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let store = &self.inner.store;
        let changed = store.shelve(person.clone(), agent_id, folder_id).await?;
        self.tell_arranged(person, changed).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn today_ends_where_the_person_is() -> Result<()> {
        // 23:30 of 22 December in São Paulo, which is already 23 December in Lisbon.
        let at = "2026-12-23T02:30:00Z"
            .parse::<Timestamp>()
            .context("a time")?
            .as_millisecond();
        for (zone, ends) in [
            ("America/Sao_Paulo", "2026-12-23T03:00:00Z"),
            ("Europe/Lisbon", "2026-12-24T00:00:00Z"),
        ] {
            let zone = TimeZone::get(zone).context("a zone")?;
            let ends = ends.parse::<Timestamp>().context("an end")?;

            assert_eq!(MuteSpan::Today.until(at, zone), Some(ends.as_millisecond()));
        }
        assert_eq!(MuteSpan::Hour.until(at, TimeZone::UTC), Some(at + HOUR));
        assert_eq!(MuteSpan::Always.until(at, TimeZone::UTC), None);
        Ok(())
    }
}
