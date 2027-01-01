//! What is chosen for the installation as a whole: how many bots work at once and how they go
//! about it, and the clock of a person.

use std::sync::atomic::Ordering;

use anarchy_store::{
    AgentId, CareAlone, ErrorCount, Looking, MapNote, Pace, PersonId, PersonTime, Sight,
};
use jiff::tz::TimeZone;

use crate::{Core, CoreError, Event};

/// More than this and one computer only takes longer at each.
pub(crate) const MOST_AT_ONCE: u8 = 16;

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pace(&self) -> Result<Pace, CoreError> {
        Ok(self.inner.store.pace().await?)
    }

    /// The bots at work now, each with the name of its conversation. One that waits for the
    /// person is not.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn at_work(&self, sight: Sight) -> Result<Vec<(AgentId, String)>, CoreError> {
        Ok(self.inner.store.at_work(sight).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn looking(&self) -> Result<Looking, CoreError> {
        Ok(self.inner.store.looking().await?)
    }

    /// What the server does by itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn care_alone(&self) -> Result<CareAlone, CoreError> {
        Ok(self.inner.store.care_alone().await?)
    }

    /// Turned on whole, everything it names comes on with it: new versions only in the night,
    /// the tools kept in day and the freeing of room. Turned off, only what is of it stops.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_care_alone(&self, care: CareAlone) -> Result<(), CoreError> {
        let store = &self.inner.store;
        if care.on && !store.care_alone().await?.on {
            let looking = store.looking().await?;
            store
                .set_looking(Looking {
                    self_update: true,
                    at_night: true,
                    ..looking
                })
                .await?;
            store.set_tools_in_day(true).await?;
        }
        let space = care.on && care.space;
        Ok(store
            .set_care_alone(CareAlone { on: care.on, space })
            .await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_looking(&self, looking: Looking) -> Result<(), CoreError> {
        Ok(self.inner.store.set_looking(looking).await?)
    }

    /// Whether the person asked that the computer does not sleep while the server runs.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn keep_awake(&self) -> Result<bool, CoreError> {
        Ok(self.inner.store.keep_awake().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_keep_awake(&self, on: bool) -> Result<(), CoreError> {
        Ok(self.inner.store.set_keep_awake(on).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn usage_map(&self) -> Result<MapNote, CoreError> {
        Ok(self.inner.store.usage_map().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_usage_map(&self, on: bool) -> Result<(), CoreError> {
        Ok(self.inner.store.set_usage_map(on).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn usage_map_sent(&self, at: i64) -> Result<(), CoreError> {
        Ok(self.inner.store.usage_map_sent(at).await?)
    }

    /// Adds to how many errors of each code there were.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn count_errors(
        &self,
        today: i64,
        counted: Vec<ErrorCount>,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.count_errors(today, counted).await?)
    }

    /// Notes a start of the server, and says whether it is the first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn usage_map_start(&self, at: i64, off: bool) -> Result<bool, CoreError> {
        Ok(self.inner.store.usage_map_start(at, off).await?)
    }

    /// How many work at once when the person picked no number.
    #[must_use]
    pub fn automatic_at_once(&self) -> usize {
        self.inner.automatic_at_once
    }

    /// # Errors
    ///
    /// Fails when the number cannot be used, or the database cannot be written.
    pub async fn set_pace(&self, pace: Pace) -> Result<(), CoreError> {
        if pace
            .at_once
            .is_some_and(|most| !(1..=MOST_AT_ONCE).contains(&most))
        {
            return Err(CoreError::Invalid("this many cannot work at once"));
        }
        self.inner.store.set_pace(pace).await?;
        self.inner.keep_to(pace);
        // A place may be free now for one that waits.
        self.inner.wake.notify_one();
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn person_time(&self, person: PersonId) -> Result<PersonTime, CoreError> {
        Ok(self.inner.store.person_time(person).await?)
    }

    /// Picks the time zone of a person, over the one of their browser, and has their routines
    /// follow it. `None` goes back to the browser's.
    ///
    /// # Errors
    ///
    /// Fails when there is no such zone, or the database cannot be written.
    pub async fn set_time_zone(
        &self,
        person: PersonId,
        zone: Option<String>,
    ) -> Result<(), CoreError> {
        if zone
            .as_deref()
            .is_some_and(|zone| TimeZone::get(zone).is_err())
        {
            return Err(CoreError::Invalid("there is no such time zone"));
        }
        let store = &self.inner.store;
        store.set_fixed_zone(person.clone(), zone).await?;
        // Without any zone known, the routines keep the ones they have.
        if let Some(zone) = store.person_time(person.clone()).await?.zone {
            self.inner.move_routines(person.clone(), &zone).await?;
        }
        store.release_held(person, crate::now()).await?;
        self.inner.rescheduled.notify_one();
        self.inner.tell(Event::Routines);
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Core {
    /// The time zone of the house, which is that of the owner.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn house_zone(&self) -> Result<TimeZone, CoreError> {
        Ok(self.inner.zone_of(None).await?.0)
    }
}

impl crate::Inner {
    /// Takes up how many may work at once.
    pub(crate) fn keep_to(&self, pace: Pace) {
        let most = pace.at_once.map_or(self.automatic_at_once, usize::from);
        self.turns_at_once.store(most, Ordering::Relaxed);
    }

    /// How many may work at once.
    pub(crate) fn turns_at_once(&self) -> usize {
        self.turns_at_once.load(Ordering::Relaxed)
    }

    /// How many turns of one bot may run together: one place is always left for another bot.
    pub(crate) fn turns_of_one_bot(&self) -> u32 {
        let most = self.turns_at_once().saturating_sub(1).max(1);
        u32::try_from(most).unwrap_or(u32::MAX)
    }
}
