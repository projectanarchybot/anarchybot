//! What the main bot offered a person, what they said no to, how much it may look for them and
//! what makes a week a good one for them. Everything here is of one person alone: nothing is read
//! or answered without naming whose it is.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, OfferTopic, Often, PersonId, RoutineId, Store, StoreError, TurnId};

/// Offers older than this are forgotten.
const KEPT_MS: i64 = 90 * 24 * 60 * 60 * 1000;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Offers ignored in a row from which fewer are made.
const IGNORED_IN_A_ROW: u32 = 3;
/// How long what was refused stays quiet, the more the oftener.
const QUIET_DAYS: [i64; 4] = [2, 7, 30, 90];
/// A no also rests the whole topic: a day more each time, and never more than a week.
const TOPIC_QUIET_DAYS: [i64; 7] = [1, 2, 3, 4, 5, 6, 7];
/// The topics turned off before anyone chose, one bit each: ideas alone.
const OFF_AT_FIRST: u8 = 1 << OfferTopic::Ideas as u8;

/// The setting of one person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offering {
    pub pace: Often,
    /// The subjects the person accepts suggestions about.
    pub topics: Vec<OfferTopic>,
    pub routine_id: Option<RoutineId>,
    /// The routine is there and on.
    pub on: bool,
}

impl Default for Offering {
    fn default() -> Self {
        Self {
            pace: Often::default(),
            topics: topics_on(OFF_AT_FIRST),
            routine_id: None,
            on: false,
        }
    }
}

const TOPICS: [OfferTopic; 4] = [
    OfferTopic::Deadlines,
    OfferTopic::Replies,
    OfferTopic::Next,
    OfferTopic::Ideas,
];

fn topics_on(off: u8) -> Vec<OfferTopic> {
    TOPICS
        .into_iter()
        .filter(|topic| off & 1 << *topic as u8 == 0)
        .collect()
}

/// An offer as the screen shows it: one thing, one button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelpOffer {
    pub id: String,
    pub agent_id: AgentId,
    pub title: String,
    pub detail: String,
    pub button: String,
}

#[derive(Debug, Clone)]
pub struct NewHelpOffer {
    pub person_id: PersonId,
    pub agent_id: AgentId,
    /// What it is about, in a few words, the same for the same thing.
    pub subject: String,
    pub title: String,
    pub detail: String,
    pub button: String,
    pub shows_at: i64,
    pub ends_at: i64,
    /// The day of the person it is made on.
    pub day: String,
    pub at: i64,
    pub topic: OfferTopic,
}

/// Why an offer was not kept, or that it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpKept {
    Kept,
    /// They said no to it, not long ago.
    Refused,
    /// It was offered already.
    Again,
    /// The day holds no more.
    Full,
    /// They turned the topic off.
    Off,
}

/// One of the numbers that make a week good, as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekNumber {
    pub label: String,
    /// Absent when the program has nothing to count it by yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<i64>,
    pub of: i64,
    /// Of money, in cents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
}

/// A linked app that stopped and waits for the person to sign in again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopped {
    /// `mail` or `calendar`, and the id of the account or calendar.
    pub key: String,
    pub app: StoppedApp,
    pub name: String,
    /// When it stopped.
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StoppedApp {
    Mail,
    Calendar,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offering(&self, person: PersonId) -> Result<Offering, StoreError> {
        self.read(move |connection| {
            let sql =
                "SELECT o.pace, o.routine_id, ifnull(r.enabled, 0), o.topics_off FROM offering o
                LEFT JOIN routines r ON r.id = o.routine_id WHERE o.person_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([person], |row| {
                    Ok(Offering {
                        pace: row.get(0)?,
                        routine_id: row.get(1)?,
                        on: row.get(2)?,
                        topics: topics_on(row.get(3)?),
                    })
                })
                .optional()?;
            Ok(found.unwrap_or_default())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_offering(
        &self,
        person: PersonId,
        pace: Often,
        routine: Option<RoutineId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO offering (person_id, pace, routine_id) VALUES (?1, ?2, ?3)
                ON CONFLICT (person_id) DO UPDATE SET pace = ?2, routine_id = ?3";
            connection.execute(sql, params![person, pace, routine])?;
            // It looks at what is theirs, so nobody else sees it.
            let sql = "UPDATE routines SET owner = ?1 WHERE id = ?2";
            connection.execute(sql, params![person, routine])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps which subjects the person accepts suggestions about.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_offer_topics(
        &self,
        person: PersonId,
        on: Vec<OfferTopic>,
    ) -> Result<(), StoreError> {
        let off = TOPICS
            .into_iter()
            .filter(|topic| !on.contains(topic))
            .fold(0_u8, |off, topic| off | 1 << topic as u8);
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO offering (person_id, topics_off) VALUES (?1, ?2)
                ON CONFLICT (person_id) DO UPDATE SET topics_off = ?2";
            connection.execute(sql, params![person, off])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// How many offers show on that day of the person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offers_on(&self, person: PersonId, day: String) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT count(*) FROM offers WHERE person_id = ?1 AND day = ?2";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![person, day], |row| row.get(0))?)
        })
        .await
    }

    /// Whether a person let three offers in a row end without answering, and took none since.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offers_ignored(&self, person: PersonId, at: i64) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT state, ends_at > ?2 FROM offers WHERE person_id = ?1
                ORDER BY made_at DESC, shows_at DESC";
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query(params![person, at])?;
            let mut ignored = 0;
            while let Some(row) = rows.next()? {
                let state: String = row.get(0)?;
                let open: bool = row.get(1)?;
                match state.as_str() {
                    "taken" => break,
                    // One still showing says nothing yet.
                    "open" if open => {}
                    "open" => {
                        ignored += 1;
                        if ignored == IGNORED_IN_A_ROW {
                            return Ok(true);
                        }
                    }
                    _ => ignored = 0,
                }
            }
            Ok(false)
        })
        .await
    }

    /// Whose routine of offering this is, with their pace. `None` for any other routine.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offering_routine(
        &self,
        routine: RoutineId,
    ) -> Result<Option<(PersonId, Often)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT person_id, pace FROM offering WHERE routine_id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([routine], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        })
        .await
    }

    /// Whether a turn is of the routine that looks for what to offer.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_offering_turn(&self, turn: TurnId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM routine_runs r
                JOIN offering o ON o.routine_id = r.routine_id WHERE r.turn = ?1)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| row.get(0))?)
        })
        .await
    }

    /// Keeps one offer, unless the subject was refused or already offered, or the day holds no
    /// more than `most`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_offer(&self, offer: NewHelpOffer, most: u32) -> Result<HelpKept, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM offers WHERE made_at < ?1";
            connection.execute(sql, [offer.at - KEPT_MS])?;
            let off: Option<u8> = connection
                .query_row(
                    "SELECT topics_off FROM offering WHERE person_id = ?1",
                    [&offer.person_id],
                    |row| row.get(0),
                )
                .optional()?;
            if off.unwrap_or(OFF_AT_FIRST) & 1 << offer.topic as u8 != 0 {
                return Ok(HelpKept::Off);
            }
            let refused: bool = connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM offer_refusals
                    WHERE person_id = ?1 AND subject IN (?2, ?3) AND until > ?4)",
                params![
                    offer.person_id,
                    offer.subject,
                    topic_subject(offer.topic),
                    offer.at
                ],
                |row| row.get(0),
            )?;
            if refused {
                return Ok(HelpKept::Refused);
            }
            // One still open, or made in the last days, is not said twice.
            let again: bool = connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM offers WHERE person_id = ?1 AND subject = ?2
                    AND (state = 'open' AND ends_at > ?3 OR made_at > ?3 - ?4))",
                params![offer.person_id, offer.subject, offer.at, 2 * DAY_MS],
                |row| row.get(0),
            )?;
            if again {
                return Ok(HelpKept::Again);
            }
            let made: u32 = connection.query_row(
                "SELECT count(*) FROM offers WHERE person_id = ?1 AND day = ?2",
                params![offer.person_id, offer.day],
                |row| row.get(0),
            )?;
            if made >= most {
                return Ok(HelpKept::Full);
            }
            let sql = "INSERT INTO offers (id, person_id, agent_id, subject, title, detail,
                    button, shows_at, ends_at, day, made_at, announced, topic)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?8 <= ?11, ?12)";
            connection.execute(
                sql,
                params![
                    uuid::Uuid::new_v4().simple().to_string(),
                    offer.person_id,
                    offer.agent_id,
                    offer.subject,
                    offer.title,
                    offer.detail,
                    offer.button,
                    offer.shows_at,
                    offer.ends_at,
                    offer.day,
                    offer.at,
                    offer.topic,
                ],
            )?;
            Ok(HelpKept::Kept)
        };
        self.writer.write(change).await
    }

    /// The one offer a person sees at `at`: the latest still open.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn open_offer(
        &self,
        person: PersonId,
        at: i64,
    ) -> Result<Option<HelpOffer>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, agent_id, title, detail, button FROM offers
                WHERE person_id = ?1 AND state = 'open' AND shows_at <= ?2 AND ends_at > ?2
                ORDER BY shows_at DESC, made_at DESC LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![person, at], |row| {
                    Ok(HelpOffer {
                        id: row.get(0)?,
                        agent_id: row.get(1)?,
                        title: row.get(2)?,
                        detail: row.get(3)?,
                        button: row.get(4)?,
                    })
                })
                .optional()?)
        })
        .await
    }

    /// The titles of what a person has still open or refused, so that it is not offered again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offered_subjects(
        &self,
        person: PersonId,
        at: i64,
    ) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT subject FROM offer_refusals
                WHERE person_id = ?1 AND until > ?2 AND subject NOT LIKE 'topic:%'
                UNION SELECT subject FROM offers WHERE person_id = ?1 AND made_at > ?2 - ?3
                    AND subject NOT LIKE 'clash:%'";
            let mut query = connection.prepare_cached(sql)?;
            let subjects = query.query_map(params![person, at, 2 * DAY_MS], |row| row.get(0))?;
            Ok(subjects.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// What the person answered: they took it, or they do not want it, and then its subject stays
    /// quiet, longer each time.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such offer open.
    pub async fn answer_offer(
        &self,
        person: PersonId,
        id: String,
        yes: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE offers SET state = ?3 WHERE id = ?2 AND person_id = ?1
                AND state = 'open' RETURNING subject, topic";
            let state = if yes { "taken" } else { "refused" };
            let (subject, topic): (String, OfferTopic) = connection
                .query_row(sql, params![person, id, state], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?
                .ok_or(StoreError::NotFound("offer"))?;
            if !yes {
                refuse(connection, &person, &subject, &QUIET_DAYS, at)?;
                let topic = topic_subject(topic);
                refuse(connection, &person, &topic, &TOPIC_QUIET_DAYS, at)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Announces the offers whose time came, and says whether any did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn announce_offers(&self, at: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE offers SET announced = 1 WHERE announced = 0 AND shows_at <= ?1";
            Ok(connection.execute(sql, [at])? > 0)
        };
        self.writer.write(change).await
    }

    /// When the next offer left for later begins to show.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_offer_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(shows_at) FROM offers WHERE announced = 0";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// What the looks of a routine cost since `from`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn spent_looking(&self, routine: RoutineId, from: i64) -> Result<f64, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT ifnull(sum(cost_usd), 0.0) FROM quiet_runs
                WHERE routine_id = ?1 AND at >= ?2";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![routine, from], |row| row.get(0))?)
        })
        .await
    }

    /// The apps of a person that stopped because the account asks to sign in again, the latest
    /// first, without those they said no to since it stopped.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn stopped_apps(&self, person: PersonId) -> Result<Vec<Stopped>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT 'mail:' || id AS key, 1 AS mail, name, error_at FROM mail_accounts
                WHERE person_id = ?1 AND error = 'refused' AND error_at IS NOT NULL
                UNION ALL SELECT 'calendar:' || id, 0, name, error_at FROM calendar_sources
                WHERE person_id = ?1 AND error = 'refused' AND error_at IS NOT NULL
                ORDER BY error_at DESC";
            let refused = "SELECT EXISTS (SELECT 1 FROM offer_refusals
                WHERE person_id = ?1 AND subject = ?2 AND until >= ?3)";
            let found = connection
                .prepare_cached(sql)?
                .query_map([&person], |row| {
                    Ok(Stopped {
                        key: row.get(0)?,
                        app: if row.get(1)? {
                            StoppedApp::Mail
                        } else {
                            StoppedApp::Calendar
                        },
                        name: row.get(2)?,
                        at: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut query = connection.prepare_cached(refused)?;
            let mut shown = Vec::new();
            for one in found {
                let said_no: bool =
                    query.query_row(params![person, one.key, one.at], |row| row.get(0))?;
                if !said_no {
                    shown.push(one);
                }
            }
            Ok(shown)
        })
        .await
    }

    /// The person does not want to sign in again now; a stop that comes later is told.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn refuse_stopped(
        &self,
        person: PersonId,
        key: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO offer_refusals (person_id, subject, times, until)
                VALUES (?1, ?2, 1, ?3) ON CONFLICT (person_id, subject) DO UPDATE SET until = ?3";
            connection.execute(sql, params![person, key, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What makes a week good for a person, as the JSON the core writes. Empty when nothing was
    /// chosen.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn good_week(&self, person: PersonId) -> Result<String, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT good FROM offering WHERE person_id = ?1";
            let kept: Option<String> = connection
                .prepare_cached(sql)?
                .query_row([person], |row| row.get(0))
                .optional()?;
            Ok(kept.unwrap_or_else(|| "[]".to_owned()))
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_good_week(&self, person: PersonId, good: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO offering (person_id, good) VALUES (?1, ?2)
                ON CONFLICT (person_id) DO UPDATE SET good = ?2";
            connection.execute(sql, params![person, good])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// How a topic is kept among what was said no to.
fn topic_subject(topic: OfferTopic) -> String {
    format!("topic:{}", topic.as_str())
}

/// Rests `subject` for the days of `quiet` that match how many times it was refused.
fn refuse(
    connection: &Connection,
    person: &PersonId,
    subject: &str,
    quiet: &[i64],
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "SELECT times FROM offer_refusals WHERE person_id = ?1 AND subject = ?2";
    let times: u32 = connection
        .query_row(sql, params![person, subject], |row| row.get(0))
        .optional()?
        .unwrap_or(0);
    let step = usize::try_from(times).unwrap_or(usize::MAX);
    let days = quiet[step.min(quiet.len() - 1)];
    let sql = "INSERT INTO offer_refusals (person_id, subject, times, until)
        VALUES (?1, ?2, ?3, ?4) ON CONFLICT (person_id, subject)
        DO UPDATE SET times = ?3, until = ?4";
    connection.execute(sql, params![person, subject, times + 1, at + days * DAY_MS])?;
    Ok(())
}
