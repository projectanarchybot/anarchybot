//! "Estou fora": until when a person is away, whether their routines go on and who answers what
//! their bots ask meanwhile. Who answers sees those requests and nothing else, only once they
//! accept, and only while both are in and may.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{ApprovalId, Asked, Mask, PersonId, RoutineId, Store, StoreError, approvals::many};

/// Whether `p` may be asked to answer for `?1`.
const MAY_ANSWER: &str = "p.id <> ?1 AND p.removed_at IS NULL AND p.role NOT IN ('viewer', 'guest')
    AND p.answers";

/// Whether the row `s` holds: accepted, who answers is in, takes part and answers, and who is away
/// is still in and takes part.
const HOLDS: &str = "s.accepted
    AND EXISTS (SELECT 1 FROM people WHERE id = s.delegate_id AND removed_at IS NULL
        AND role NOT IN ('viewer', 'guest') AND answers)
    AND EXISTS (SELECT 1 FROM people WHERE id = s.person_id AND removed_at IS NULL
        AND role NOT IN ('viewer', 'guest'))";

/// One who is away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StandIn {
    pub person: PersonId,
    /// Who was asked to answer for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delegate: Option<PersonId>,
    pub accepted: bool,
    pub since: i64,
    pub until: i64,
    /// Whether their routines go on, telling only what is urgent.
    pub routines: bool,
}

/// Somebody this person answers for now, with what waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    #[serde(flatten)]
    pub of: StandIn,
    pub waiting: Vec<Asked>,
}

/// All of it that concerns one person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Absence {
    /// Their own, also once over, until they have seen what was answered for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<StandIn>,
    /// What was answered for them in it.
    pub answered: Vec<Asked>,
    /// Those who ask this person to answer for them, and wait for a yes.
    pub asking: Vec<StandIn>,
    pub standing: Vec<Standing>,
    /// Who could be asked to answer for this person.
    pub helpers: Vec<PersonId>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn away_of(&self, person: PersonId, at: i64) -> Result<Absence, StoreError> {
        let mask = self.mask();
        let mut away = self
            .read(move |connection| {
                let mine = one(connection, &person)?;
                let answered = match &mine {
                    Some(mine) => many(
                        connection,
                        "a.stood_for = ?1 AND a.answered_at >= ?2 ORDER BY a.answered_at",
                        params![person, mine.since],
                    )?,
                    None => Vec::new(),
                };
                let asking = rows(
                    connection,
                    "s.delegate_id = ?1 AND NOT s.accepted AND s.until > ?2",
                    params![person, at],
                )?;
                let held = rows(
                    connection,
                    &format!("s.delegate_id = ?1 AND s.until > ?2 AND {HOLDS}"),
                    params![person, at],
                )?;
                let mut standing = Vec::with_capacity(held.len());
                for one in held {
                    let mut waiting = many(
                        connection,
                        "a.answer IS NULL AND a.delegable AND a.expires_at > ?2
                            AND a.turn IN (SELECT id FROM turns WHERE asker = ?1)
                            ORDER BY a.asked_at",
                        params![one.person, at],
                    )?;
                    // The conversation is not theirs to see, not even its name.
                    for asked in &mut waiting {
                        asked.title.clear();
                    }
                    standing.push(Standing { of: one, waiting });
                }
                let sql = format!("SELECT id FROM people p WHERE {MAY_ANSWER} ORDER BY joined_at");
                let helpers = connection
                    .prepare_cached(&sql)?
                    .query_map([&person], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(Absence {
                    mine,
                    answered,
                    asking,
                    standing,
                    helpers,
                })
            })
            .await?;
        let waiting = away.standing.iter_mut().flat_map(|one| &mut one.waiting);
        for asked in waiting.chain(&mut away.answered) {
            hide(&mask, asked);
        }
        Ok(away)
    }

    /// Says this person is away, in place of whatever they said before. Who answers for them
    /// has to accept again.
    ///
    /// # Errors
    ///
    /// Fails when the time already passed, or who is to answer cannot.
    pub async fn go_away(&self, stand_in: StandIn) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if stand_in.until <= stand_in.since {
                return Err(StoreError::Refused("choose a day still to come".to_owned()));
            }
            if let Some(delegate) = &stand_in.delegate {
                let sql = format!(
                    "SELECT EXISTS (SELECT 1 FROM people p WHERE p.id = ?2 AND {MAY_ANSWER})"
                );
                let may: bool =
                    connection
                        .query_row(&sql, params![stand_in.person, delegate], |row| row.get(0))?;
                if !may {
                    return Err(StoreError::Refused(
                        "this person cannot answer requests".to_owned(),
                    ));
                }
            }
            let sql = "INSERT OR REPLACE INTO stand_ins
                    (person_id, delegate_id, accepted, since, until, routines)
                VALUES (?1, ?2, 0, ?3, ?4, ?5)";
            connection.execute(
                sql,
                params![
                    stand_in.person,
                    stand_in.delegate,
                    stand_in.since,
                    stand_in.until,
                    stand_in.routines
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ends what a person said. One that was running, with something answered for them, stays
    /// over until they end it again, having seen it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn come_back(&self, person: PersonId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE stand_ins SET until = ?2 WHERE person_id = ?1 AND until > ?2
                AND EXISTS (SELECT 1 FROM approvals WHERE stood_for = ?1
                    AND answered_at >= stand_ins.since)";
            if connection.execute(sql, params![person, at])? == 0 {
                let sql = "DELETE FROM stand_ins WHERE person_id = ?1";
                connection.execute(sql, [&person])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who was asked to answer for `person` accepts, or says no, which leaves nobody.
    ///
    /// # Errors
    ///
    /// Fails when they were not asked, or it is over.
    pub async fn answer_stand_in(
        &self,
        delegate: PersonId,
        person: PersonId,
        accept: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE stand_ins SET accepted = ?4,
                    delegate_id = CASE WHEN ?4 THEN delegate_id END
                WHERE person_id = ?1 AND delegate_id = ?2 AND NOT accepted AND until > ?3";
            match connection.execute(sql, params![person, delegate, at, accept])? {
                0 => Err(StoreError::NotFound("request to answer")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Who answers for another this request that waits, and for whom.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn stands_in_for(
        &self,
        id: ApprovalId,
        at: i64,
    ) -> Result<Option<(PersonId, PersonId)>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT s.delegate_id, s.person_id FROM approvals a
                    JOIN turns t ON t.id = a.turn
                    JOIN stand_ins s ON s.person_id = t.asker
                WHERE a.id = ?1 AND a.answer IS NULL AND a.delegable AND s.until > ?2 AND {HOLDS}"
            );
            Ok(connection
                .query_row(&sql, params![id, at], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        })
        .await
    }

    /// Checks that `delegate` may answer this request now, for whoever asked for it, and notes
    /// that the answer is for them. Returns who that is.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs to answer.
    pub async fn stand_for(
        &self,
        delegate: PersonId,
        id: ApprovalId,
        at: i64,
    ) -> Result<PersonId, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT s.person_id FROM approvals a
                    JOIN turns t ON t.id = a.turn
                    JOIN stand_ins s ON s.person_id = t.asker
                WHERE a.id = ?2 AND a.answer IS NULL AND a.delegable AND a.expires_at > ?3
                    AND s.delegate_id = ?1 AND s.until > ?3 AND {HOLDS}"
            );
            let person: PersonId = connection
                .query_row(&sql, params![delegate, id, at], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("request"))?;
            let sql = "UPDATE approvals SET stood_for = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, person])?;
            Ok(person)
        };
        self.writer.write(change).await
    }

    /// Whether this person is away.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_away(&self, person: PersonId, at: i64) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM stand_ins WHERE person_id = ?1 AND until > ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![person, at], |row| row.get(0))?)
        })
        .await
    }
}

/// What a request says, with the hidden words out of it.
fn hide(mask: &Mask, asked: &mut Asked) {
    let approval = &mut asked.approval;
    mask.hide(&mut approval.target);
    for text in [&mut approval.command, &mut approval.reason]
        .into_iter()
        .flatten()
    {
        mask.hide(text);
    }
}

/// Whether whose routine this is went away and said their routines stop meanwhile.
pub(crate) fn stops(
    connection: &Connection,
    routine: &RoutineId,
    at: i64,
) -> rusqlite::Result<bool> {
    let sql =
        "SELECT EXISTS (SELECT 1 FROM stand_ins s JOIN routines r ON r.person_id = s.person_id
        WHERE r.id = ?1 AND s.until > ?2 AND NOT s.routines)";
    connection
        .prepare_cached(sql)?
        .query_row(params![routine, at], |row| row.get(0))
}

fn read(row: &Row<'_>) -> rusqlite::Result<StandIn> {
    Ok(StandIn {
        person: row.get(0)?,
        delegate: row.get(1)?,
        accepted: row.get(2)?,
        since: row.get(3)?,
        until: row.get(4)?,
        routines: row.get(5)?,
    })
}

fn rows(
    connection: &Connection,
    which: &str,
    params: impl rusqlite::Params,
) -> rusqlite::Result<Vec<StandIn>> {
    let sql = format!(
        "SELECT s.person_id, s.delegate_id, s.accepted, s.since, s.until, s.routines
            FROM stand_ins s WHERE {which} ORDER BY s.since"
    );
    let mut query = connection.prepare_cached(&sql)?;
    let found = query.query_map(params, read)?;
    found.collect()
}

fn one(connection: &Connection, person: &PersonId) -> rusqlite::Result<Option<StandIn>> {
    Ok(rows(connection, "s.person_id = ?1", [person])?.pop())
}
