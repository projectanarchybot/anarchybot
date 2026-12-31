//! What a person asks a bot to try it: the questions, what they expect, and the last two answers.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, PersonId, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trial {
    pub ask: String,
    pub expect: String,
    /// What the bot answered in the last round.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// And in the one before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub former: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Trials {
    pub trials: Vec<Trial>,
    /// What the last round cost, in dollars, when the tool said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn trials(&self, agent_id: AgentId, person: PersonId) -> Result<Trials, StoreError> {
        let mask = self.mask();
        let mut kept = self
            .read(move |connection| {
                let sql = "SELECT cost FROM bot_trial_rounds
                    WHERE agent_id = ?1 AND person_id = ?2";
                let cost = connection
                    .query_row(sql, params![agent_id, person], |row| row.get(0))
                    .optional()?;
                Ok(Trials {
                    trials: read(connection, &agent_id, &person)?,
                    cost: cost.flatten(),
                })
            })
            .await?;
        for trial in &mut kept.trials {
            mask.hide(&mut trial.ask);
            mask.hide(&mut trial.expect);
            for answer in [&mut trial.answer, &mut trial.former].into_iter().flatten() {
                mask.hide(answer);
            }
        }
        Ok(kept)
    }

    /// Keeps these questions, each with what is expected. The answers of one that stays go on
    /// with it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn put_trials(
        &self,
        agent_id: AgentId,
        person: PersonId,
        trials: Vec<(String, String)>,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let before = read(connection, &agent_id, &person)?;
            // A hidden word sent back as it was shown is put back where it was.
            let originals: Vec<&str> = before
                .iter()
                .flat_map(|one| [one.ask.as_str(), one.expect.as_str()])
                .collect();
            let sql = "DELETE FROM bot_trials WHERE agent_id = ?1 AND person_id = ?2";
            connection.execute(sql, params![agent_id, person])?;
            let sql = "INSERT INTO bot_trials
                    (agent_id, person_id, position, ask, expect, answer, former)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            let mut insert = connection.prepare_cached(sql)?;
            for (position, (ask, expect)) in trials.into_iter().enumerate() {
                let ask = mask.unmask(&originals, ask)?;
                let expect = mask.unmask(&originals, expect)?;
                let same = before.iter().find(|one| one.ask == ask);
                insert.execute(params![
                    agent_id,
                    person,
                    position,
                    ask,
                    expect,
                    same.and_then(|one| one.answer.as_ref()),
                    same.and_then(|one| one.former.as_ref()),
                ])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps the answers of a round, in the order of the questions, and what it cost. Each
    /// question keeps the answer it had before, to compare.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_round(
        &self,
        agent_id: AgentId,
        person: PersonId,
        answers: Vec<(String, String)>,
        cost: Option<f64>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE bot_trials SET former = answer, answer = ?4
                WHERE agent_id = ?1 AND person_id = ?2 AND ask = ?3";
            let mut update = connection.prepare_cached(sql)?;
            for (ask, answer) in &answers {
                update.execute(params![agent_id, person, ask, answer])?;
            }
            let sql = "INSERT INTO bot_trial_rounds (agent_id, person_id, cost, at)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (agent_id, person_id) DO UPDATE SET cost = ?3, at = ?4";
            connection.execute(sql, params![agent_id, person, cost, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn read(
    connection: &Connection,
    agent_id: &AgentId,
    person: &PersonId,
) -> rusqlite::Result<Vec<Trial>> {
    let sql = "SELECT ask, expect, answer, former FROM bot_trials
        WHERE agent_id = ?1 AND person_id = ?2 ORDER BY position";
    connection
        .prepare_cached(sql)?
        .query_map(params![agent_id, person], |row| {
            Ok(Trial {
                ask: row.get(0)?,
                expect: row.get(1)?,
                answer: row.get(2)?,
                former: row.get(3)?,
            })
        })?
        .collect()
}
