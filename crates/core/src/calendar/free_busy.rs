//! Telling a person of the house whether another is free, and never what takes their time. Only
//! whom that person chose is told, and nobody is until they do.

use anarchy_store::{ItemFilter, PersonId, StoreError};
use jiff::tz::TimeZone;
use serde::Serialize;

use super::{MARGIN, MOST_THINGS, days, events_of, leaves_free};
use crate::{Core, CoreError, Inner};

const HOUR: i64 = 60 * 60 * 1000;

/// A stretch of time taken, and nothing of by what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Busy {
    pub from: i64,
    pub to: i64,
}

/// Who a person tells, and who tells them.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeBusyChoices {
    pub viewers: Vec<PersonId>,
    pub open: Vec<PersonId>,
}

/// The stretches of these, joined where they meet and cut to the two instants.
fn joined(mut all: Vec<Busy>, from: i64, to: i64) -> Vec<Busy> {
    all.sort_by_key(|one| (one.from, one.to));
    let mut found: Vec<Busy> = Vec::new();
    for one in all {
        let one = Busy {
            from: one.from.max(from),
            to: one.to.min(to),
        };
        if one.to <= one.from {
            continue;
        }
        match found.last_mut() {
            Some(last) if one.from <= last.to => last.to = last.to.max(one.to),
            _ => found.push(one),
        }
    }
    found
}

impl Inner {
    /// What takes the time of `owner` between two instants, when they let `viewer` know. One who
    /// does not is a person there is not.
    pub(super) async fn busy_of(
        &self,
        viewer: PersonId,
        owner: PersonId,
        (from, to): (i64, i64),
    ) -> Result<Vec<Busy>, CoreError> {
        let open = self.store.free_busy_owners(viewer).await?;
        if !open.contains(&owner) {
            return Err(StoreError::NotFound("person").into());
        }
        let (zone, _) = self.zone_of(Some(owner.clone())).await?;
        let sources = self.store.calendars(Some(owner.clone())).await?;
        let kept = self
            .store
            .calendar_objects(owner.clone(), from - MARGIN, to + MARGIN)
            .await?;
        let mut taken: Vec<_> = kept
            .iter()
            .filter(|one| {
                let user = sources.iter().find(|source| source.id == one.source_id);
                !leaves_free(one, user.map_or("", |source| &source.user))
            })
            .flat_map(|one| events_of(one, &zone, from, to))
            .map(|one| Busy {
                from: one.start_at,
                to: one.end_at,
            })
            .collect();
        taken.extend(self.appointments_of(owner, &zone, from, to).await?);
        Ok(joined(taken, from, to))
    }

    /// The things of the person that are an appointment at an hour.
    async fn appointments_of(
        &self,
        owner: PersonId,
        zone: &TimeZone,
        from: i64,
        to: i64,
    ) -> Result<Vec<Busy>, CoreError> {
        let day = |at: i64| {
            let local = crate::items::schedule::local(zone, at);
            local.map(|local| local.date().to_string())
        };
        let filter = ItemFilter {
            kind: Some("appointment".to_owned()),
            from: day(from),
            to: day(to),
            limit: MOST_THINGS,
            ..ItemFilter::default()
        };
        let items = self.store.items(Some(owner.clone()), filter).await?;
        Ok(items
            .into_iter()
            .filter(|item| item.owner.as_ref() == Some(&owner))
            .filter_map(|item| item.due_at)
            .map(|at| Busy {
                from: at,
                to: at + HOUR,
            })
            .collect())
    }
}

impl Core {
    /// Who a person lets know whether they are free, and who lets them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn free_busy_choices(&self, person: PersonId) -> Result<FreeBusyChoices, CoreError> {
        let store = &self.inner.store;
        Ok(FreeBusyChoices {
            viewers: store.free_busy_viewers(person.clone()).await?,
            open: store.free_busy_owners(person).await?,
        })
    }

    /// Lets one person know whether this one is free, or stops.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_free_busy(
        &self,
        person: PersonId,
        viewer: PersonId,
        on: bool,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.set_free_busy(person, viewer, on).await?)
    }

    /// The stretches of a day, as `YYYY-MM-DD` in the zone of who asks, that another person has
    /// taken.
    ///
    /// # Errors
    ///
    /// Fails when the person did not let the asker know, or the day cannot be shown.
    pub async fn free_busy(
        &self,
        viewer: PersonId,
        owner: PersonId,
        day: &str,
    ) -> Result<Vec<Busy>, CoreError> {
        let (zone, _) = self.inner.zone_of(Some(viewer.clone())).await?;
        let span = days(&zone, day, day)?;
        self.inner.busy_of(viewer, owner, span).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_meets_is_one_stretch_and_stays_within_the_day() {
        let one = |from, to| Busy { from, to };

        let found = joined(vec![one(5, 9), one(1, 3), one(2, 4), one(20, 30)], 2, 25);

        assert_eq!(found, [one(2, 4), one(5, 9), one(20, 25)]);
    }
}
