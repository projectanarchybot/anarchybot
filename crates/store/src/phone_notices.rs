//! What the phone of a person announced, of the apps they picked, and what each notice became. A
//! burst of them is one write.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    Author, Happening, Item, ItemId, NOTICE_ARRIVED, PersonId, Store, StoreError, automations,
    items,
};

/// Two apps that tell of one amount this near in time tell of one purchase.
const SAME_PURCHASE: i64 = 10 * 60 * 1000;
/// The same app saying the very same this near in time says it again.
const SAME_TELLING: i64 = 2 * 60 * 1000;
/// How long a delivery without a code goes on being the one of its app.
const SAME_DELIVERY: i64 = 14 * 24 * 60 * 60 * 1000;

/// A notice as the phone sends it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneNotice {
    pub key: String,
    /// The name of the app, as the phone shows it.
    pub app: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    pub at: i64,
}

/// A notice as its person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptPhoneNotice {
    pub id: i64,
    pub app: String,
    pub title: String,
    pub text: String,
    pub at: i64,
    /// The kind of thing it became.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub became: Option<String>,
    /// The thing, while it is there to be undone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<ItemId>,
}

/// What the program understood of a notice.
#[derive(Debug, Clone)]
pub enum Understood {
    Purchase {
        /// The amount and its currency.
        mark: String,
    },
    Parcel {
        code: Option<String>,
        delivered: bool,
    },
}

#[derive(Debug, Clone)]
pub struct Noticed {
    pub notice: PhoneNotice,
    pub understood: Option<Understood>,
}

impl Store {
    /// Keeps what a phone announced, each notice once. `change` is given the number of one that is
    /// understood and the thing it is about, absent for a new one, and says what it is to be.
    /// Says whether any thing was written.
    ///
    /// # Errors
    ///
    /// Fails when `change` refuses or the database cannot be written.
    pub async fn take_phone_notices(
        &self,
        person: PersonId,
        noticed: Vec<Noticed>,
        author: Author,
        at: i64,
        mut change: impl FnMut(usize, Option<Item>) -> Result<Item, StoreError> + Send + 'static,
    ) -> Result<bool, StoreError> {
        let write = move |connection: &Connection| {
            let mut wrote = false;
            for (index, one) in noticed.iter().enumerate() {
                let Some(seq) = keep(connection, &person, &one.notice)? else {
                    continue;
                };
                if let Some(understood) = &one.understood {
                    let (became, mark, known) = match understood {
                        Understood::Purchase { mark } => {
                            let known = same_purchase(connection, &person, &one.notice, mark)?;
                            ("expense", Some(mark.as_str()), known)
                        }
                        Understood::Parcel { code, delivered } => {
                            let found = same_parcel(
                                connection,
                                &person,
                                &one.notice,
                                code.as_deref(),
                                *delivered,
                            )?;
                            ("parcel", None, found)
                        }
                    };
                    // A purchase that is known is written once; a delivery moves on.
                    let item_id = match known {
                        Some(id) if mark.is_some() => id,
                        known => {
                            let before = match &known {
                                Some(id) => items::seen(connection, Some(&person), id)?,
                                None => None,
                            };
                            let id = known.unwrap_or_else(ItemId::random);
                            let new = before.is_none();
                            let after = change(index, before.clone())?;
                            items::apply(connection, &id, before, Some(after), &author, at)?;
                            if new {
                                let sql = "UPDATE items SET author = ?2 WHERE id = ?1";
                                connection
                                    .prepare_cached(sql)?
                                    .execute(params![id, person])?;
                            }
                            wrote = true;
                            id
                        }
                    };
                    let sql = "UPDATE phone_notices SET became = ?2, mark = ?3, item_id = ?4
                        WHERE seq = ?1";
                    connection
                        .prepare_cached(sql)?
                        .execute(params![seq, became, mark, item_id])?;
                }
                arrived(connection, &person, &one.notice, at)?;
            }
            Ok(wrote)
        };
        self.writer.write(write).await
    }

    /// What the phones of a person announced since `since`, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn phone_notices(
        &self,
        person: PersonId,
        since: i64,
    ) -> Result<Vec<KeptPhoneNotice>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT n.seq, n.app, n.title, n.text, n.at, n.became, i.id
                FROM phone_notices n LEFT JOIN items i ON i.id = n.item_id
                WHERE n.person_id = ?1 AND n.at >= ?2 ORDER BY n.at DESC, n.seq DESC";
            let mut kept = connection
                .prepare_cached(sql)?
                .query_map(params![person, since], |row| {
                    Ok(KeptPhoneNotice {
                        id: row.get(0)?,
                        app: row.get(1)?,
                        title: row.get(2)?,
                        text: row.get(3)?,
                        at: row.get(4)?,
                        became: row.get(5)?,
                        item_id: row.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for one in &mut kept {
                mask.hide(&mut one.title);
                mask.hide(&mut one.text);
            }
            Ok(kept)
        })
        .await
    }

    /// Lets go of the notices older than `before`, with their text.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_phone_notices(&self, before: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM phone_notices WHERE at < ?1";
            connection.prepare_cached(sql)?.execute([before])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The number of a notice that was not here yet.
fn keep(
    connection: &Connection,
    person: &PersonId,
    notice: &PhoneNotice,
) -> rusqlite::Result<Option<i64>> {
    let sql = "INSERT INTO phone_notices (person_id, key, app, title, text, at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (person_id, key) DO NOTHING
        RETURNING seq";
    let values = params![
        person,
        notice.key,
        notice.app,
        notice.title,
        notice.text,
        notice.at
    ];
    connection
        .prepare_cached(sql)?
        .query_row(values, |row| row.get(0))
        .optional()
}

/// The expense another notice of the same purchase became: of the same amount, near in time, and
/// of which this app has not told yet.
fn same_purchase(
    connection: &Connection,
    person: &PersonId,
    notice: &PhoneNotice,
    mark: &str,
) -> rusqlite::Result<Option<ItemId>> {
    let sql = "SELECT n.item_id FROM phone_notices n
        WHERE n.person_id = ?1 AND n.at BETWEEN ?3 - ?5 AND ?3 + ?5 AND n.mark = ?2
            AND NOT EXISTS (SELECT 1 FROM phone_notices o
                WHERE o.person_id = ?1 AND o.item_id = n.item_id AND o.app = ?4
                    AND NOT (o.text = ?6 AND o.at BETWEEN ?3 - ?7 AND ?3 + ?7))
        ORDER BY abs(n.at - ?3) LIMIT 1";
    let values = params![
        person,
        mark,
        notice.at,
        notice.app,
        SAME_PURCHASE,
        notice.text,
        SAME_TELLING
    ];
    connection
        .prepare_cached(sql)?
        .query_row(values, |row| row.get(0))
        .optional()
}

/// The delivery a notice goes on telling of: the one of its code, or the latest of its app that
/// has none.
fn same_parcel(
    connection: &Connection,
    person: &PersonId,
    notice: &PhoneNotice,
    code: Option<&str>,
    delivered: bool,
) -> rusqlite::Result<Option<ItemId>> {
    let sql = "SELECT id FROM items
        WHERE owner = ?1 AND kind = 'parcel' AND data ->> 'from' = 'notice'
            AND (done_at IS NULL OR ?5)
            AND (data ->> 'code' = ?3
                OR title = ?2 AND changed_at > ?4 AND (?3 IS NULL OR data ->> 'code' IS NULL))
        ORDER BY data ->> 'code' IS ?3 DESC, changed_at DESC LIMIT 1";
    let recent = notice.at - SAME_DELIVERY;
    connection
        .prepare_cached(sql)?
        .query_row(
            params![person, notice.app, code, recent, delivered],
            |row| row.get(0),
        )
        .optional()
}

/// Tells the automations of the person that listen for it.
fn arrived(
    connection: &Connection,
    person: &PersonId,
    notice: &PhoneNotice,
    at: i64,
) -> Result<(), StoreError> {
    let happening = Happening {
        event: NOTICE_ARRIVED,
        owner: Some(person.as_str()),
        conversation: None,
        key: None,
    };
    automations::note(connection, &happening, at, |_| {
        Ok(Some(arrived_data(notice)))
    })
}

/// What an event of a notice carries.
pub(crate) fn arrived_data(notice: &PhoneNotice) -> Map<String, Value> {
    [
        ("app", &notice.app),
        ("title", &notice.title),
        ("text", &notice.text),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(name, value)| (name.to_owned(), Value::String(value.clone())))
    .collect()
}
