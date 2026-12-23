//! What a turn is told of the day, read in one go: whom it answers, where that person is, the
//! things with a date around now and the events of their calendars.

use rusqlite::{OptionalExtension, params};

use crate::{Item, KeptObject, PersonId, Sight, Store, StoreError, TurnId, asker, calendar, items};

/// The dated things told of at most, before the few that matter are picked.
const MOST: u32 = 40;

/// The days, as `YYYY-MM-DD`, and the instants to look between.
#[derive(Debug, Clone)]
pub struct Around {
    pub first_day: String,
    pub last_day: String,
    pub from: i64,
    pub to: i64,
}

#[derive(Debug)]
pub struct DayKept {
    pub asker: Sight,
    /// The zone of the person, when they said one.
    pub zone: Option<String>,
    /// Appointments, tasks, reminders and bills not done, the nearest first.
    pub items: Vec<Item>,
    /// What the calendars of the person hold, when they were asked for.
    pub events: Vec<KeptObject>,
}

impl Store {
    /// What is around now for whoever a turn answers. Only what that person may see, and their
    /// calendar only when `calendar` says the bot may reach it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn day(
        &self,
        turn: TurnId,
        around: Around,
        calendar: bool,
    ) -> Result<DayKept, StoreError> {
        self.read(move |connection| {
            let asker = asker::now(connection, turn)?.parse::<PersonId>().ok();
            let zone = connection
                .prepare_cached("SELECT coalesce(fixed_zone, zone) FROM people WHERE id = ?1 AND removed_at IS NULL")?
                .query_row([asker.clone().unwrap_or_else(PersonId::owner)], |row| {
                    row.get(0)
                })
                .optional()?
                .flatten();
            let items = items::open_between(
                connection,
                asker.as_ref(),
                &around.first_day,
                &around.last_day,
                MOST,
            )?;
            let events = match asker.clone().filter(|_| calendar) {
                Some(person) => connection
                    .prepare_cached(calendar::BETWEEN)?
                    .query_map(params![person, around.from, around.to], calendar::kept_of)?
                    .collect::<Result<_, _>>()?,
                None => Vec::new(),
            };
            Ok(DayKept {
                asker,
                zone,
                items,
                events,
            })
        })
        .await
    }
}
