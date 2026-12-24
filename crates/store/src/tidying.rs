//! The look over what is known of each person, every week or every month: what fades goes to the
//! archive, and what says the same or the opposite is put to the person, who alone changes it.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    FactSubject, FindingId, FindingKind, Learned, NoteId, PersonId, Store, StoreError,
    facts::{self, archive_unused, keep_former},
};

const DAY: i64 = 24 * 60 * 60 * 1000;
const WEEK: i64 = 7 * DAY;
const MONTH: i64 = 30 * DAY;
/// What a comparison is about a note.
const NOTE: &str = "note:";

/// The people with memories who did not turn the tidying off, each with when the next look is
/// due.
const LOOKS: &str = "SELECT m.person,
        max(ifnull(t.at, 0), m.first) + iif(ifnull(t.monthly, 0), ?2, ?1) AS due
    FROM (SELECT ifnull(owner, 'owner') AS person, min(at) AS first FROM memory_notes GROUP BY 1) m
    LEFT JOIN memory_tidying t ON t.person = m.person
    WHERE NOT ifnull(t.off, 0)";

/// How often the memory of a person is tidied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TidyEvery {
    Never,
    #[default]
    Week,
    Month,
}

/// Two things found to say the same, or the opposite, about to be kept.
#[derive(Debug, Clone)]
pub struct NewFinding {
    pub kind: FindingKind,
    pub one: Matched,
    pub other: Matched,
    /// One sentence in the place of both, when they say the same.
    pub suggestion: String,
}

/// One side of a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Matched {
    Note(NoteId),
    /// A sentence of the instructions of a bot.
    Rule {
        agent_id: crate::AgentId,
        sentence: String,
    },
}

impl Matched {
    fn written(&self) -> String {
        match self {
            Self::Note(id) => format!("{NOTE}{id}"),
            Self::Rule { agent_id, sentence } => format!("rule:{agent_id}:{sentence}"),
        }
    }
}

/// A side of a finding as the person reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub text: String,
    /// Absent for a sentence of instructions, which only the person rewrites.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_id: Option<NoteId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<crate::AgentId>,
    /// Where a memory came from, and when, for the person to choose between two.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Learned>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: FindingId,
    pub kind: FindingKind,
    pub one: Side,
    pub other: Side,
    pub suggestion: String,
}

/// What the person answers to a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// The suggestion takes the place of both.
    Join,
    /// The first holds.
    One,
    /// The second holds.
    Other,
    /// Leave them as they are, and do not ask again.
    Neither,
}

/// A memory as the tidying compares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    pub id: NoteId,
    pub subject: FactSubject,
    pub text: String,
}

impl Store {
    /// How often a person's memory is tidied.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tidy_every(&self, person: PersonId) -> Result<TidyEvery, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT off, monthly FROM memory_tidying WHERE person = ?1";
            let chosen = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            Ok(match chosen {
                Some((true, _)) => TidyEvery::Never,
                Some((false, true)) => TidyEvery::Month,
                Some((false, false)) | None => TidyEvery::Week,
            })
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_tidy_every(
        &self,
        person: PersonId,
        every: TidyEvery,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO memory_tidying (person, off, monthly) VALUES (?1, ?2, ?3)
                ON CONFLICT (person) DO UPDATE SET off = excluded.off, monthly = excluded.monthly";
            let (off, monthly) = (every == TidyEvery::Never, every == TidyEvery::Month);
            connection.execute(sql, params![person, off, monthly])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// When the next look is due.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_tidying(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = format!("SELECT min(due) FROM ({LOOKS})");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([WEEK, MONTH], |row| row.get(0))?)
        })
        .await
    }

    /// Takes the looks due at `at`, so that none is taken twice in its time, and archives what of
    /// theirs was not used for too long. Returns whose they are.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_due_tidying(&self, at: i64) -> Result<Vec<PersonId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!("SELECT person FROM ({LOOKS}) WHERE due <= ?3");
            let due = connection
                .prepare_cached(&sql)?
                .query_map(params![WEEK, MONTH, at], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<PersonId>>>()?;
            let sql = "INSERT INTO memory_tidying (person, at) VALUES (?1, ?2)
                ON CONFLICT (person) DO UPDATE SET at = excluded.at";
            for person in &due {
                connection.execute(sql, params![person, at])?;
                archive_unused(connection, person, at)?;
            }
            Ok(due)
        };
        self.writer.write(change).await
    }

    /// The fingerprint of what was last compared for a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn compared(&self, person: PersonId) -> Result<Option<Vec<u8>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT compared FROM memory_tidying WHERE person = ?1";
            let compared = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| row.get(0))
                .optional()?;
            Ok(compared.flatten())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_compared(&self, person: PersonId, print: Vec<u8>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE memory_tidying SET compared = ?2 WHERE person = ?1";
            connection.execute(sql, params![person, print])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The memories of a person that a look compares.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn sentences(&self, person: PersonId) -> Result<Vec<Sentence>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, subject, text FROM memory_notes
                WHERE owner = ?1 AND archived_at IS NULL ORDER BY subject, at DESC";
            let sentences = connection
                .prepare_cached(sql)?
                .query_map([&person], |row| {
                    Ok(Sentence {
                        id: row.get(0)?,
                        subject: row.get(1)?,
                        text: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(sentences)
        })
        .await
    }

    /// Puts to the person what was found. One already there, or dismissed, stays as it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_findings(
        &self,
        person: PersonId,
        findings: Vec<NewFinding>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO memory_findings
                    (id, owner, kind, one, other, suggestion, at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            for finding in &findings {
                connection.execute(
                    sql,
                    params![
                        FindingId::random(),
                        person,
                        finding.kind,
                        finding.one.written(),
                        finding.other.written(),
                        finding.suggestion,
                        at
                    ],
                )?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What waits for the person to say, the oldest first. One whose memory is gone is not shown.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn findings(&self, person: PersonId) -> Result<Vec<Finding>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, kind, one, other, suggestion FROM memory_findings
                WHERE owner = ?1 AND NOT dismissed ORDER BY at, id";
            let mut statement = connection.prepare_cached(sql)?;
            let mut rows = statement.query([&person])?;
            let mut findings = Vec::new();
            while let Some(row) = rows.next()? {
                let one = side(connection, &person, &row.get::<_, String>(2)?)?;
                let other = side(connection, &person, &row.get::<_, String>(3)?)?;
                if let Some((one, other)) = one.zip(other) {
                    findings.push(Finding {
                        id: row.get(0)?,
                        kind: row.get(1)?,
                        one,
                        other,
                        suggestion: row.get(4)?,
                    });
                }
            }
            Ok(findings)
        })
        .await
    }

    /// Does what the person says about a finding.
    ///
    /// # Errors
    ///
    /// Fails when there is no such finding of theirs, or the verdict does not fit it: two
    /// sentences of instructions can only be left as they are.
    pub async fn answer_finding(
        &self,
        person: PersonId,
        id: FindingId,
        verdict: Verdict,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT one, other, suggestion FROM memory_findings
                WHERE id = ?1 AND owner = ?2 AND NOT dismissed";
            let found = connection
                .query_row(sql, params![id, person], |row| {
                    let both: (String, String) = (row.get(0)?, row.get(1)?);
                    Ok((both, row.get::<_, String>(2)?))
                })
                .optional()?;
            let Some(((one, other), suggestion)) = found else {
                return Err(StoreError::NotFound("finding"));
            };
            if verdict == Verdict::Neither {
                let sql = "UPDATE memory_findings SET dismissed = 1 WHERE id = ?1";
                connection.execute(sql, [&id])?;
                return Ok(());
            }
            let (stays, goes) = match verdict {
                Verdict::Other => (other, one),
                _ => (one, other),
            };
            let (Some(stays), Some(goes)) = (note_of(&stays), note_of(&goes)) else {
                return Err(StoreError::Refused(
                    "instructions are changed in the settings of the bot".to_owned(),
                ));
            };
            let kept = facts::seen(connection, Some(&person), &stays)?;
            let gone = facts::seen(connection, Some(&person), &goes)?;
            keep_former(connection, &stays, &gone.text, gone.since, at)?;
            if verdict == Verdict::Join && !suggestion.is_empty() {
                keep_former(connection, &stays, &kept.text, kept.since, at)?;
                // One sentence for both ends only when both ended the same day.
                let sql = "UPDATE memory_notes SET text = ?2, at = ?3, until = iif(
                        until IS (SELECT until FROM memory_notes WHERE id = ?4), until, NULL)
                    WHERE id = ?1";
                connection.execute(sql, params![stays, suggestion, at, goes])?;
                kept.told.forget(connection)?;
            }
            let sql = "UPDATE memory_notes SET confirmed = 1, used_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![stays, at])?;
            connection.execute("DELETE FROM memory_notes WHERE id = ?1", [&goes])?;
            gone.told.forget(connection)?;
            let sql = "DELETE FROM memory_findings WHERE id = ?1";
            connection.execute(sql, [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn note_of(written: &str) -> Option<NoteId> {
    written.strip_prefix(NOTE)?.parse().ok()
}

fn side(
    connection: &Connection,
    person: &PersonId,
    written: &str,
) -> rusqlite::Result<Option<Side>> {
    if let Some((agent_id, sentence)) = written
        .strip_prefix("rule:")
        .and_then(|rest| rest.split_once(':'))
    {
        return Ok(Some(Side {
            text: sentence.to_owned(),
            note_id: None,
            agent_id: agent_id.parse().ok(),
            origin: None,
            at: None,
        }));
    }
    let Some(id) = note_of(written) else {
        return Ok(None);
    };
    let sql = "SELECT text, agent_id, origin, at FROM memory_notes WHERE id = ?1 AND owner = ?2";
    let read = |row: &Row<'_>| {
        Ok(Side {
            text: row.get(0)?,
            note_id: Some(id.clone()),
            agent_id: row.get(1)?,
            origin: row.get(2)?,
            at: row.get(3)?,
        })
    };
    connection
        .prepare_cached(sql)?
        .query_row(params![id, person], read)
        .optional()
}
