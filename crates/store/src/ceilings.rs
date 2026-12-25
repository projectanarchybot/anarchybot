//! The ceilings of the card a person keeps, and what was paid with it. They only hold back: they
//! never let a payment pass that would have been asked.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{ApprovalId, PersonId, Store, StoreError};

/// The currencies a card may be in.
pub const CARD_CURRENCIES: [&str; 4] = ["BRL", "USD", "EUR", "GBP"];

/// In cents of the currency; a ceiling absent is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ceilings {
    pub currency: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub each_limit: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day_limit: Option<i64>,
}

impl Default for Ceilings {
    fn default() -> Self {
        Self {
            currency: CARD_CURRENCIES[0].to_owned(),
            each_limit: None,
            day_limit: None,
        }
    }
}

/// The ceiling a purchase would pass, in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PastCeiling {
    Each(i64),
    Day(i64),
}

impl Ceilings {
    /// Whether one more purchase passes, with `spent` already paid that day. `cents` is absent when
    /// the amount is not known in the currency of the card: then only a day with no room left
    /// holds it back, as it is counted as the most a purchase may be.
    #[must_use]
    pub fn holds(&self, spent: i64, cents: Option<i64>) -> Option<PastCeiling> {
        if let Some(most) = self.each_limit
            && cents.is_some_and(|cents| cents > most)
        {
            return Some(PastCeiling::Each(most));
        }
        let most = self.day_limit?;
        let over = match cents {
            Some(cents) => spent.saturating_add(cents) > most,
            None => spent >= most,
        };
        over.then_some(PastCeiling::Day(most))
    }
}

pub(crate) fn of(connection: &Connection, owner: &PersonId) -> rusqlite::Result<Option<Ceilings>> {
    let sql = "SELECT currency, each_limit, day_limit FROM cards WHERE owner = ?1";
    let mut query = connection.prepare_cached(sql)?;
    query
        .query_row([owner], |row| {
            Ok(Ceilings {
                currency: row.get(0)?,
                each_limit: row.get(1)?,
                day_limit: row.get(2)?,
            })
        })
        .optional()
}

/// What was paid on a day. One whose amount was not read counts as the most it may have been, and
/// never as nothing.
pub(crate) fn spent(connection: &Connection, owner: &PersonId, day: &str) -> rusqlite::Result<i64> {
    let sql = "SELECT ifnull(sum(ifnull(s.cents, ifnull(c.each_limit, ifnull(c.day_limit, 0)))), 0)
        FROM card_spending s JOIN cards c ON c.owner = s.owner WHERE s.owner = ?1 AND s.day = ?2";
    connection
        .prepare_cached(sql)?
        .query_row(params![owner, day], |row| row.get(0))
}

/// Counts a purchase with the card of a person, unless it would pass a ceiling of it. Within the
/// write that calls it, it is looked at and counted at once.
pub(crate) fn count(
    connection: &Connection,
    ceilings: &Ceilings,
    owner: &PersonId,
    request: &ApprovalId,
    day: &str,
    cents: Option<i64>,
) -> Result<Option<PastCeiling>, StoreError> {
    if let Some(over) = ceilings.holds(spent(connection, owner, day)?, cents) {
        return Ok(Some(over));
    }
    // What was paid on days gone by holds nothing back any more.
    let sql = "DELETE FROM card_spending WHERE owner = ?1 AND day < ?2";
    connection.execute(sql, params![owner, day])?;
    let sql = "INSERT OR IGNORE INTO card_spending (approval_id, owner, day, cents)
        VALUES (?1, ?2, ?3, ?4)";
    match connection.execute(sql, params![request, owner, day, cents])? {
        0 => Err(StoreError::Changed),
        _ => Ok(None),
    }
}

impl Store {
    /// The ceilings of the card a person keeps, and what they paid on `day`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn card_ceilings(
        &self,
        owner: PersonId,
        day: String,
    ) -> Result<Option<(Ceilings, i64)>, StoreError> {
        self.read(move |connection| {
            let Some(ceilings) = of(connection, &owner)? else {
                return Ok(None);
            };
            Ok(Some((ceilings, spent(connection, &owner, &day)?)))
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person keeps no card, or the database cannot be written.
    pub async fn set_card_ceilings(
        &self,
        owner: PersonId,
        ceilings: Ceilings,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE cards SET currency = ?2, each_limit = ?3, day_limit = ?4
                WHERE owner = ?1";
            let row = params![
                owner,
                ceilings.currency,
                ceilings.each_limit,
                ceilings.day_limit
            ];
            match connection.execute(sql, row)? {
                0 => Err(StoreError::NotFound("card")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Counts a purchase the person said yes to, unless it would pass a ceiling. It is looked at
    /// and counted in one write, so that two at the same time never pass together.
    ///
    /// # Errors
    ///
    /// Fails when this request is being paid already, the person keeps no card, or the database
    /// cannot be written.
    pub async fn count_payment(
        &self,
        owner: PersonId,
        request: ApprovalId,
        day: String,
        cents: Option<i64>,
    ) -> Result<Option<PastCeiling>, StoreError> {
        let change = move |connection: &Connection| {
            let ceilings = of(connection, &owner)?.ok_or(StoreError::NotFound("card"))?;
            count(connection, &ceilings, &owner, &request, &day, cents)
        };
        self.writer.write(change).await
    }

    /// Gives back what was counted of a purchase that failed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn uncount_payment(&self, request: ApprovalId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM card_spending WHERE approval_id = ?1";
            connection.execute(sql, [&request])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ceiling_holds_back_what_passes_it_and_nothing_else() {
        let ceilings = |each, day| Ceilings {
            each_limit: each,
            day_limit: day,
            ..Ceilings::default()
        };
        let cases = [
            ((None, None), 0, Some(900), None),
            ((Some(500), None), 0, Some(500), None),
            (
                (Some(500), None),
                0,
                Some(501),
                Some(PastCeiling::Each(500)),
            ),
            ((None, Some(1_000)), 400, Some(600), None),
            (
                (None, Some(1_000)),
                400,
                Some(601),
                Some(PastCeiling::Day(1_000)),
            ),
            // An amount not read is asked while there is room, and never passes a full day.
            ((Some(500), None), 0, None, None),
            ((None, Some(1_000)), 999, None, None),
            (
                (None, Some(1_000)),
                1_000,
                None,
                Some(PastCeiling::Day(1_000)),
            ),
        ];
        for ((each, day), spent, cents, held) in cases {
            assert_eq!(
                ceilings(each, day).holds(spent, cents),
                held,
                "{spent} {cents:?}"
            );
        }
    }
}
