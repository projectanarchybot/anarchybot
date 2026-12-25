//! What a person lets a bot pay for without asking, and what was counted before each press.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, ApprovalId, PersonId, Sealed, Store, StoreError, TurnId, ceilings, items};

/// Up to where one bot pays alone for one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PayAlone {
    pub currency: String,
    /// In cents of the currency, as the day is.
    pub each_limit: i64,
    pub day_limit: i64,
    /// The only sites. Empty: any.
    pub sites: Vec<String>,
}

/// What becomes of the code on the back of the card when a choice is written.
#[derive(Debug)]
pub enum CardCode {
    /// The card is not used, so no code is kept.
    None,
    /// The one kept stays, if one is.
    Same,
    New(Sealed),
}

/// A payment about to be pressed.
#[derive(Debug, Clone)]
pub struct Paying {
    /// What it is counted under, with the card too.
    pub id: ApprovalId,
    pub agent_id: AgentId,
    pub person: PersonId,
    pub turn: TurnId,
    /// The date where the person is, as YYYY-MM-DD.
    pub day: String,
    pub currency: String,
    pub cents: i64,
    pub site: String,
}

fn choice(
    connection: &Connection,
    agent_id: &AgentId,
    person: &PersonId,
) -> rusqlite::Result<Option<(PayAlone, Option<Sealed>)>> {
    let sql = "SELECT currency, each_limit, day_limit, sites, nonce, value FROM pay_alone
        WHERE agent_id = ?1 AND person = ?2";
    let mut query = connection.prepare_cached(sql)?;
    query
        .query_row(params![agent_id, person], |row| {
            let choice = PayAlone {
                currency: row.get(0)?,
                each_limit: row.get(1)?,
                day_limit: row.get(2)?,
                // Unreadable, the list would read as any site: the choice is then as none.
                sites: items::json(row, 3)?.ok_or(rusqlite::Error::InvalidQuery)?,
            };
            let code: Option<(Vec<u8>, Vec<u8>)> = row.get::<_, Option<_>>(4)?.zip(row.get(5)?);
            let code = code.map(|(nonce, value)| Sealed {
                nonce,
                value,
                tail: String::new(),
            });
            Ok((choice, code))
        })
        .optional()
}

/// What is left of the day after one more payment, or nothing when it passes a ceiling: of the
/// bot, or of the card the person keeps. Counted where it is looked at, in the same write.
fn reserve(
    connection: &Connection,
    paying: &Paying,
    allows: impl FnOnce(&PayAlone) -> bool,
) -> Result<Option<i64>, StoreError> {
    let Some((chosen, _)) = choice(connection, &paying.agent_id, &paying.person)? else {
        return Ok(None);
    };
    if chosen.currency != paying.currency
        || paying.cents <= 0
        || paying.cents > chosen.each_limit
        || !allows(&chosen)
    {
        return Ok(None);
    }
    let of_the_day = params![paying.agent_id, paying.person, paying.day];
    let sql = "SELECT ifnull(sum(cents), 0) FROM pay_alone_spending
        WHERE agent_id = ?1 AND person = ?2 AND day = ?3";
    let spent: i64 = connection.query_row(sql, of_the_day, |row| row.get(0))?;
    let mut left = chosen.day_limit.saturating_sub(spent) - paying.cents;
    if left < 0 {
        return Ok(None);
    }
    // The same sum at the same site twice in one answer may be one purchase pressed again.
    let sql = "SELECT EXISTS (SELECT 1 FROM pay_alone_spending
        WHERE turn_id = ?1 AND site = ?2 AND cents = ?3)";
    let again = params![paying.turn.0, paying.site, paying.cents];
    if connection.query_row(sql, again, |row| row.get(0))? {
        return Ok(None);
    }
    if let Some(card) = ceilings::of(connection, &paying.person)? {
        if card.currency == paying.currency {
            let spent = ceilings::spent(connection, &paying.person, &paying.day)?;
            let counted = ceilings::count(
                connection,
                &card,
                &paying.person,
                &paying.id,
                &paying.day,
                Some(paying.cents),
            )?;
            if counted.is_some() {
                return Ok(None);
            }
            if let Some(most) = card.day_limit {
                left = left.min(most.saturating_sub(spent) - paying.cents);
            }
        } else if card.each_limit.is_some() || card.day_limit.is_some() {
            // A ceiling in another currency cannot be looked at, so the person is.
            return Ok(None);
        }
    }
    let sql = "DELETE FROM pay_alone_spending WHERE agent_id = ?1 AND person = ?2 AND day < ?3";
    connection.execute(sql, of_the_day)?;
    let sql = "INSERT INTO pay_alone_spending (id, agent_id, person, day, cents, site, turn_id)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
    let row = params![
        paying.id,
        paying.agent_id,
        paying.person,
        paying.day,
        paying.cents,
        paying.site,
        paying.turn.0
    ];
    connection.execute(sql, row)?;
    Ok(Some(left))
}

impl Store {
    /// Whether what a turn answers, and everything said to it since, a person wrote themselves:
    /// none of it by a routine, an automation, a form, an app, or sent on from elsewhere.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn asked_by_hand(&self, turn: TurnId) -> Result<bool, StoreError> {
        const BY_HAND: &str = "(m.routine IS NULL AND m.automation IS NULL AND m.form IS NULL
            AND m.app IS NULL AND m.origin IS NULL)";
        self.read(move |connection| {
            let sql = format!(
                "SELECT {BY_HAND} AND NOT EXISTS (SELECT 1 FROM steers s
                        JOIN messages m ON m.seq = s.message
                        WHERE s.turn = t.id AND NOT {BY_HAND})
                    FROM turns t JOIN messages m ON m.conversation_id = t.conversation_id
                        AND m.agent_id IS NULL AND m.seq <= t.seen
                    WHERE t.id = ?1 ORDER BY m.seq DESC LIMIT 1"
            );
            let found = connection
                .prepare_cached(&sql)?
                .query_row([turn.0], |row| row.get(0))
                .optional()?;
            Ok(found.unwrap_or(false))
        })
        .await
    }

    /// What `person` chose for a bot, with the sealed code of their card when the bot may use it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pay_alone(
        &self,
        agent_id: AgentId,
        person: PersonId,
    ) -> Result<Option<(PayAlone, Option<Sealed>)>, StoreError> {
        self.read(move |connection| Ok(choice(connection, &agent_id, &person)?))
            .await
    }

    /// Writes what `person` chose for a bot, or takes it off.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent, or the database cannot be written.
    pub async fn set_pay_alone(
        &self,
        agent_id: AgentId,
        person: PersonId,
        chosen: Option<(PayAlone, CardCode)>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some((chosen, code)) = chosen else {
                let sql = "DELETE FROM pay_alone WHERE agent_id = ?1 AND person = ?2";
                connection.execute(sql, params![agent_id, person])?;
                return Ok(());
            };
            let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL)";
            if !connection.query_row(sql, [&agent_id], |row| row.get(0))? {
                return Err(StoreError::NotFound("agent"));
            }
            let (same, new) = match code {
                CardCode::None => (false, None),
                CardCode::Same => (true, None),
                CardCode::New(sealed) => (false, Some(sealed)),
            };
            let sql = "INSERT INTO pay_alone
                (agent_id, person, currency, each_limit, day_limit, sites, nonce, value)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT (agent_id, person) DO UPDATE SET currency = ?3, each_limit = ?4,
                    day_limit = ?5, sites = ?6, nonce = iif(?9, nonce, ?7),
                    value = iif(?9, value, ?8)";
            let (nonce, value) = new.map(|sealed| (sealed.nonce, sealed.value)).unzip();
            let row = params![
                agent_id,
                person,
                chosen.currency,
                chosen.each_limit,
                chosen.day_limit,
                items::written(&chosen.sites),
                nonce,
                value,
                same
            ];
            connection.execute(sql, row)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Counts a payment before it is pressed, unless it passes what is allowed: then nothing is
    /// counted and nothing comes back. Two at the same time never pass together.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn reserve_payment(
        &self,
        paying: Paying,
        allows: impl FnOnce(&PayAlone) -> bool + Send + 'static,
    ) -> Result<Option<i64>, StoreError> {
        let change = move |connection: &Connection| reserve(connection, &paying, allows);
        self.writer.write(change).await
    }

    /// Gives back what was counted of a payment that was certainly never pressed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn release_payment(&self, id: ApprovalId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM pay_alone_spending WHERE id = ?1", [&id])?;
            connection.execute("DELETE FROM card_spending WHERE approval_id = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
