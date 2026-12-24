//! The routines that learned to run without their bot: what each does, as the core keeps it, and
//! what the page of the routine says of it.

use rusqlite::{
    Connection, OptionalExtension, Row, params,
    types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef},
};
use serde::{Deserialize, Serialize};

use crate::{AgentId, RoutineId, Store, StoreError, TurnId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LearnedState {
    /// Runs beside the bot, which still answers.
    #[default]
    Trial,
    /// Takes the place of the bot.
    Active,
    /// Gave the routine back to the bot, which may learn it again.
    Left,
    /// The person wants the bot to do it.
    Undone,
}

impl LearnedState {
    fn name(self) -> &'static str {
        match self {
            Self::Trial => "trial",
            Self::Active => "active",
            Self::Left => "left",
            Self::Undone => "undone",
        }
    }
}

impl ToSql for LearnedState {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(self.name().into())
    }
}

impl FromSql for LearnedState {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        [Self::Trial, Self::Active, Self::Left, Self::Undone]
            .into_iter()
            .find(|state| value.as_str().is_ok_and(|name| name == state.name()))
            .ok_or(FromSqlError::InvalidType)
    }
}

/// One run of the bot that was compared with the recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedCheck {
    pub at: i64,
    pub same: bool,
}

/// What the page of a routine says of what it learned.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Learned {
    pub state: LearnedState,
    /// The latest comparisons of the trial, the oldest first.
    pub checks: Vec<LearnedCheck>,
    /// Runs done without the bot, and runs the recipe gave to the bot.
    pub free: u32,
    pub called: u32,
    /// `YYYY-MM` of `month_free`.
    pub month: String,
    pub month_free: u32,
    /// What one run with the bot cost, on average, when it was told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// When the bot is compared with it again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check_at: Option<i64>,
    /// The person has not yet been told that it learned.
    pub notice: bool,
    /// What it reads is a page of the web.
    pub page: bool,
}

/// A recipe as it is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptRecipe {
    pub id: String,
    /// JSON the core alone reads.
    pub kept: String,
    pub learned: Learned,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn recipe(&self, routine: RoutineId) -> Result<Option<KeptRecipe>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, kept, state, shown FROM routine_recipes WHERE routine_id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&routine], |row| {
                    Ok(KeptRecipe {
                        id: row.get(0)?,
                        kept: row.get(1)?,
                        learned: shown(row, 2)?,
                    })
                })
                .optional()?)
        })
        .await
    }

    /// Keeps a new recipe, unless the routine already has one that was not left. Says whether it
    /// did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn propose_recipe(
        &self,
        routine: RoutineId,
        recipe: KeptRecipe,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO routine_recipes (routine_id, id, state, kept, shown)
                VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (routine_id) DO UPDATE
                SET id = ?2, state = ?3, kept = ?4, shown = ?5 WHERE state = 'left'";
            write(connection, sql, &routine, &recipe)
        };
        self.writer.write(change).await
    }

    /// Changes a recipe that is still tried or in use, and says whether it was: one the person
    /// undid or another took the place of stays as it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_recipe(
        &self,
        routine: RoutineId,
        recipe: KeptRecipe,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routine_recipes SET state = ?3, kept = ?4, shown = ?5
                WHERE routine_id = ?1 AND id = ?2 AND state IN ('trial', 'active')";
            write(connection, sql, &routine, &recipe)
        };
        self.writer.write(change).await
    }

    /// What the person said of it: that they saw it learned, or, without `keep`, that the bot is
    /// to do the routine again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_recipe(&self, routine: RoutineId, keep: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routine_recipes SET state = iif(?2, state, 'undone'),
                shown = json_set(shown, '$.notice', json('false')) WHERE routine_id = ?1";
            connection.execute(sql, params![routine, keep])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The routine a turn runs for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turn_routine(&self, turn: TurnId) -> Result<Option<RoutineId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT routine_id FROM routine_runs WHERE turn = ?1";
            Ok(connection
                .query_row(sql, [turn.0], |row| row.get(0))
                .optional()?)
        })
        .await
    }
}

fn write(
    connection: &Connection,
    sql: &str,
    routine: &RoutineId,
    recipe: &KeptRecipe,
) -> Result<bool, StoreError> {
    // Only strings and numbers, which always become JSON.
    let shown = serde_json::to_string(&recipe.learned).unwrap_or_default();
    let values = params![routine, recipe.id, recipe.learned.state, recipe.kept, shown];
    Ok(connection.execute(sql, values)? > 0)
}

/// Reads the state and, after it, what is shown.
fn shown(row: &Row<'_>, at: usize) -> rusqlite::Result<Learned> {
    let written: String = row.get(at + 1)?;
    let mut learned: Learned = serde_json::from_str(&written).unwrap_or_default();
    learned.state = row.get(at)?;
    Ok(learned)
}

/// Whether this recipe still takes the place of the bot.
pub(crate) fn in_use(
    connection: &Connection,
    routine: &RoutineId,
    id: &str,
) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM routine_recipes
        WHERE routine_id = ?1 AND id = ?2 AND state = 'active')";
    connection.query_row(sql, params![routine, id], |row| row.get(0))
}

pub(crate) fn learned(
    connection: &Connection,
    routine: &RoutineId,
) -> rusqlite::Result<Option<Learned>> {
    let sql = "SELECT state, shown FROM routine_recipes WHERE routine_id = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([routine], |row| shown(row, 0))
        .optional()
}

/// Gives back to a bot that was paused what its routines did without it.
pub(crate) fn leave_those_of(connection: &Connection, agent: &AgentId) -> rusqlite::Result<()> {
    let sql = "UPDATE routine_recipes SET state = 'left' WHERE state IN ('trial', 'active')
        AND routine_id IN (SELECT id FROM routines WHERE agent_id = ?1)";
    connection.execute(sql, [agent])?;
    Ok(())
}
