//! What the pages of the apps ask of the things as a whole: the money of a month, how many each
//! list holds and what changed lately. The database does the sums and the counting, so that no
//! page ever adds up pages of items.

use std::collections::HashMap;

use rusqlite::{Connection, params};
use serde::Serialize;

use super::{COLUMNS, Item, Sight, item_of, json, seen};
use crate::access::SEEN;
use crate::{ItemId, Store, StoreError};

/// The expenses of a month shown with its total.
const LAST_EXPENSES: u32 = 2;
/// Changes looked at for what changed lately.
const CHANGES_SHOWN: u32 = 20;

/// What was spent in one currency: currencies are never added together.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyMonth {
    pub currency: String,
    /// In cents.
    pub total: i64,
    /// The same of the month before.
    pub before: i64,
    /// By category, the largest first; '' is the ones without.
    pub categories: Vec<(String, i64)>,
}

/// The subscriptions paid in one currency.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscriptions {
    pub currency: String,
    /// In cents, a yearly one counted by twelfths.
    pub monthly: i64,
    pub count: u32,
    /// Those last used long ago.
    pub unused: u32,
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Money {
    pub months: Vec<MoneyMonth>,
    /// The latest expenses of the month.
    pub last: Vec<Item>,
    pub subscriptions: Vec<Subscriptions>,
}

/// How many things of one kind a list holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindCount {
    pub kind: String,
    pub list: String,
    /// Not done yet.
    pub open: u32,
    pub total: u32,
    /// Whether everybody sees some of them.
    pub everybody: bool,
}

/// One change, told by what it did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListChange {
    pub id: ItemId,
    pub title: String,
    pub what: &'static str,
    pub at: i64,
    pub by: String,
    /// Only the latest change of a thing can be undone.
    pub latest: bool,
}

impl Store {
    /// The money of the months that start with `month` and `previous` (`YYYY-MM`); a
    /// subscription not used since `unused_before` counts as unused.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn money(
        &self,
        sight: Sight,
        month: String,
        previous: String,
        unused_before: String,
    ) -> Result<Money, StoreError> {
        self.read(move |connection| {
            Ok(Money {
                months: months(connection, sight.as_ref(), &month, &previous)?,
                last: last_expenses(connection, sight.as_ref(), &month)?,
                subscriptions: subscriptions(connection, sight.as_ref(), &unused_before)?,
            })
        })
        .await
    }

    /// The things of these kinds, counted by list.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn item_counts(
        &self,
        sight: Sight,
        kinds: &'static [&'static str],
    ) -> Result<Vec<KindCount>, StoreError> {
        self.read(move |connection| {
            let marks = (2..kinds.len() + 2)
                .map(|at| format!("?{at}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "SELECT kind, list, count(*) FILTER (WHERE done_at IS NULL), count(*),
                    max(owner IS NULL)
                FROM items WHERE {SEEN} AND kind IN ({marks}) GROUP BY kind, list ORDER BY min(seq)"
            );
            let person = sight.as_ref().map(ToString::to_string);
            let values = std::iter::once(person).chain(kinds.iter().map(|k| Some((*k).to_owned())));
            let counts = connection
                .prepare(&sql)?
                .query_map(rusqlite::params_from_iter(values), |row| {
                    Ok(KindCount {
                        kind: row.get(0)?,
                        list: row.get(1)?,
                        open: row.get(2)?,
                        total: row.get(3)?,
                        everybody: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(counts)
        })
        .await
    }

    /// What changed lately among the things of a kind and list, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn list_changes(
        &self,
        sight: Sight,
        kind: String,
        list: String,
    ) -> Result<Vec<ListChange>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT item, before, at, author FROM item_changes
                WHERE {SEEN} AND (
                    item IN (SELECT id FROM items WHERE kind = ?2 AND list = ?3 COLLATE NOCASE)
                    OR (json_extract(before, '$.kind') = ?2
                        AND json_extract(before, '$.list') = ?3 COLLATE NOCASE))
                ORDER BY seq DESC LIMIT ?4"
            );
            let rows = connection
                .prepare_cached(&sql)?
                .query_map(params![sight, kind, list, CHANGES_SHOWN], |row| {
                    Ok((
                        row.get::<_, ItemId>(0)?,
                        json::<Item>(row, 1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // Walking from the newest, what a change left is what the newer one found before.
            let mut left: HashMap<ItemId, Option<Item>> = HashMap::new();
            let mut changes = Vec::with_capacity(rows.len());
            for (id, before, at, by) in rows {
                let latest = !left.contains_key(&id);
                let after = match left.remove(&id) {
                    Some(after) => after,
                    None => seen(connection, sight.as_ref(), &id)?,
                };
                let Some(title) = after.as_ref().or(before.as_ref()).map(|i| i.title.clone())
                else {
                    continue;
                };
                changes.push(ListChange {
                    id: id.clone(),
                    title,
                    what: what_changed(before.as_ref(), after.as_ref()),
                    at,
                    by,
                    latest,
                });
                left.insert(id, before);
            }
            Ok(changes)
        })
        .await
    }
}

fn what_changed(before: Option<&Item>, after: Option<&Item>) -> &'static str {
    let (Some(before), Some(after)) = (before, after) else {
        return if before.is_none() { "added" } else { "removed" };
    };
    let marks = |item: &Item| {
        item.data
            .get("marks")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len)
    };
    if before.done_at.is_none() && after.done_at.is_some() || marks(after) > marks(before) {
        "done"
    } else if before.done_at.is_some() && after.done_at.is_none() || marks(after) < marks(before) {
        "undone"
    } else {
        "changed"
    }
}

fn months(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    month: &str,
    previous: &str,
) -> rusqlite::Result<Vec<MoneyMonth>> {
    let sql = format!(
        "SELECT json_extract(data, '$.amount.currency'), substr(day, 1, 7),
            ifnull(json_extract(data, '$.category'), ''),
            sum(json_extract(data, '$.amount.cents'))
        FROM items WHERE {SEEN} AND kind = 'expense' AND day BETWEEN ?3 || '-01' AND ?2 || '-31'
        GROUP BY 1, 2, 3 ORDER BY 4 DESC"
    );
    let mut months: Vec<MoneyMonth> = Vec::new();
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query(params![sight, month, previous])?;
    while let Some(row) = rows.next()? {
        let (currency, of, category, cents) = (
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
        );
        let index = match months.iter().position(|one| one.currency == currency) {
            Some(index) => index,
            None => {
                months.push(MoneyMonth {
                    currency,
                    ..MoneyMonth::default()
                });
                months.len() - 1
            }
        };
        if of == month {
            months[index].total += cents;
            months[index].categories.push((category, cents));
        } else {
            months[index].before += cents;
        }
    }
    months.sort_by_key(|one| -one.total);
    Ok(months)
}

fn last_expenses(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    month: &str,
) -> rusqlite::Result<Vec<Item>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM items
        WHERE {SEEN} AND kind = 'expense' AND day BETWEEN ?2 || '-01' AND ?2 || '-31'
        ORDER BY day DESC, seq DESC LIMIT ?3"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![sight, month, LAST_EXPENSES], item_of)?
        .collect()
}

fn subscriptions(
    connection: &Connection,
    sight: Option<&crate::PersonId>,
    unused_before: &str,
) -> rusqlite::Result<Vec<Subscriptions>> {
    let sql = format!(
        "SELECT json_extract(data, '$.amount.currency'),
            sum(CASE json_extract(data, '$.every')
                WHEN 'year' THEN json_extract(data, '$.amount.cents') / 12
                ELSE json_extract(data, '$.amount.cents') END),
            count(*),
            count(*) FILTER (WHERE json_extract(data, '$.used') < ?2)
        FROM items WHERE {SEEN} AND kind = 'subscription' AND done_at IS NULL
        GROUP BY 1 ORDER BY 2 DESC"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![sight, unused_before], |row| {
            Ok(Subscriptions {
                currency: row.get(0)?,
                monthly: row.get(1)?,
                count: row.get(2)?,
                unused: row.get(3)?,
            })
        })?
        .collect()
}
