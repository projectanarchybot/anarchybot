//! What each person divides with the house. A thing of what they divide begins as everybody's;
//! what stops being divided goes back to whose it is.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{PersonId, Store, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Share {
    Shopping,
    Calendar,
    Bills,
    Spending,
}

impl Share {
    const ALL: [Self; 4] = [Self::Shopping, Self::Calendar, Self::Bills, Self::Spending];

    /// What a thing of this kind is divided as.
    #[must_use]
    pub fn of(kind: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|share| share.kinds().contains(&kind))
    }

    fn kinds(self) -> &'static [&'static str] {
        match self {
            Self::Shopping => &["entry"],
            Self::Calendar => &["appointment"],
            Self::Bills => &["bill", "subscription"],
            Self::Spending => &["expense"],
        }
    }

    fn bit(self) -> u8 {
        match self {
            Self::Shopping => 1,
            Self::Calendar => 2,
            Self::Bills => 4,
            Self::Spending => 8,
        }
    }
}

/// Gives back to them, in a database of an earlier moment, what is no longer there today of what a
/// person has stopped dividing since. The database of today is attached as `today`.
pub(crate) fn give_back_gone(connection: &Connection) -> rusqlite::Result<()> {
    let sql = "UPDATE main.items SET owner = author
        WHERE owner IS NULL AND kind = ?1 AND id NOT IN (SELECT id FROM today.items)
            AND EXISTS (SELECT 1 FROM main.people p JOIN today.people n ON n.id = p.id
                WHERE p.id = main.items.author AND p.shares & ?2 AND NOT n.shares & ?2)";
    let mut update = connection.prepare(sql)?;
    for share in Share::ALL {
        for kind in share.kinds() {
            update.execute(params![kind, share.bit()])?;
        }
    }
    Ok(())
}

impl Store {
    /// What a person divides.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn shares(&self, person: PersonId) -> Result<Vec<Share>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT shares FROM people WHERE id = ?1 AND removed_at IS NULL";
            let bits: u8 = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| row.get(0))
                .optional()?
                .unwrap_or_default();
            let divided = Share::ALL
                .into_iter()
                .filter(|share| bits & share.bit() != 0);
            Ok(divided.collect())
        })
        .await
    }

    /// Divides something or stops dividing it. What was of the house and the person's goes back to
    /// them alone as it stops; nothing of theirs is shown by beginning to.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person.
    pub async fn set_share(
        &self,
        person: PersonId,
        share: Share,
        on: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET shares = iif(?3, shares | ?2, shares & ~?2)
                WHERE id = ?1 AND removed_at IS NULL";
            if connection.execute(sql, params![person, share.bit(), on])? == 0 {
                return Err(StoreError::NotFound("person"));
            }
            if on {
                return Ok(());
            }
            let sql = "UPDATE items SET owner = author, version = version + 1, changed_at = ?3
                WHERE author = ?1 AND owner IS NULL AND kind = ?2";
            let mut update = connection.prepare_cached(sql)?;
            for kind in share.kinds() {
                update.execute(params![person, kind, at])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}
