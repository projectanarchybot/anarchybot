//! Places a person marked by name, and the side of each their phone last settled on.
//!
//! Where the phone says it is, is compared and forgotten: only the side of each place is kept, and
//! since when it looks to be on the other one.

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{Happening, PLACE_CROSSED, PersonId, PlaceId, Store, StoreError, automations};

/// Metres around a place that count as being there.
pub const NEAR_METRES: f64 = 150.0;
/// How long the other side has to hold before it counts, so that passing by does nothing.
const SETTLED_AFTER: i64 = 10 * 60 * 1000;
/// Places a person may mark.
const MOST: u32 = 20;
const EARTH_METRES: f64 = 6_371_000.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkedPlace {
    pub id: PlaceId,
    pub name: String,
}

impl Store {
    /// The places a person marked, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn places(&self, person: PersonId) -> Result<Vec<MarkedPlace>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name FROM places WHERE person_id = ?1 ORDER BY name";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([person], |row| {
                    Ok(MarkedPlace {
                        id: row.get(0)?,
                        name: row.get(1)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Marks a place, or moves the one of that name.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::NoRoom`] when too many are marked, or when the database cannot be
    /// written.
    pub async fn mark_place(
        &self,
        person: PersonId,
        name: String,
        latitude: f64,
        longitude: f64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT count(*) >= ?3 FROM places
                WHERE person_id = ?1 AND name <> ?2 COLLATE NOCASE";
            if connection.query_row(sql, params![person, name, MOST], |row| row.get(0))? {
                return Err(StoreError::NoRoom("places"));
            }
            let sql = "INSERT INTO places (id, person_id, name, latitude, longitude)
                VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT (person_id, name COLLATE NOCASE) DO UPDATE
                SET name = ?3, latitude = ?4, longitude = ?5, inside = NULL,
                    crossing_since = NULL";
            let values = params![PlaceId::random(), person, name, latitude, longitude];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_place(&self, person: PersonId, id: PlaceId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM places WHERE id = ?2 AND person_id = ?1";
            connection.execute(sql, params![person, id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes where the phone of a person says it is, and keeps none of it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn report_position(
        &self,
        person: PersonId,
        latitude: f64,
        longitude: f64,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT id, latitude, longitude, inside, crossing_since FROM places
                WHERE person_id = ?1";
            let places = connection
                .prepare_cached(sql)?
                .query_map([&person], |row| {
                    Ok((
                        row.get::<_, PlaceId>(0)?,
                        metres((row.get(1)?, row.get(2)?), (latitude, longitude)) <= NEAR_METRES,
                        row.get::<_, Option<bool>>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (id, here, inside, since) in places {
                let next = match inside {
                    // The first look only tells on which side it already is.
                    None => (Some(here), None),
                    Some(was) if was == here => (inside, None),
                    Some(_) => (inside, since.or(Some(at))),
                };
                if next != (inside, since) {
                    let sql = "UPDATE places SET inside = ?2, crossing_since = ?3 WHERE id = ?1";
                    connection.execute(sql, params![id, next.0, next.1])?;
                }
            }
            settle(connection, at)
        };
        self.writer.write(change).await
    }

    /// Counts the crossings that held for long enough.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn settle_places(&self, at: i64) -> Result<(), StoreError> {
        // Without one that is due, the writer is never bothered.
        if self.next_crossing().await?.is_none_or(|next| next > at) {
            return Ok(());
        }
        self.writer
            .write(move |connection: &Connection| settle(connection, at))
            .await
    }

    /// When the next crossing will have held for long enough.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_crossing(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(crossing_since) + ?1 FROM places
                WHERE crossing_since IS NOT NULL";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([SETTLED_AFTER], |row| row.get(0))?)
        })
        .await
    }
}

fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "UPDATE places SET inside = NOT inside, crossing_since = NULL
        WHERE crossing_since <= ?1 RETURNING person_id, name, inside";
    let crossed = connection
        .prepare_cached(sql)?
        .query_map([at - SETTLED_AFTER], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (person, name, inside) in crossed {
        let moved = if inside { "arrived" } else { "left" };
        let data: Map<String, Value> =
            [("place", name.as_str()), ("title", &name), ("moved", moved)]
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.into()))
                .collect();
        let happening = Happening {
            event: PLACE_CROSSED,
            owner: Some(&person),
            conversation: None,
            key: None,
        };
        automations::note(connection, &happening, at, |_| Ok(Some(data)))?;
    }
    Ok(())
}

/// The distance between two points of latitude and longitude.
fn metres(one: (f64, f64), other: (f64, f64)) -> f64 {
    let half = |a: f64, b: f64| ((b - a).to_radians() / 2.0).sin().powi(2);
    let between = half(one.0, other.0)
        + one.0.to_radians().cos() * other.0.to_radians().cos() * half(one.1, other.1);
    2.0 * EARTH_METRES * between.sqrt().asin()
}
