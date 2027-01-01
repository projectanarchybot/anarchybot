//! What was chosen for the installation as a whole: the pace of the bots, the program itself and
//! what a bot has by default.

use rusqlite::params;

use crate::{AgentId, Sight, Store, StoreError, access::seen};

/// How the bots go about their work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    /// How many work at the same time. Absent: what the computer can take.
    #[serde(default)]
    pub at_once: Option<u8>,
    /// A long work is shown as a plan before it begins.
    pub plan_first: bool,
    /// The bots propose what to remember and new ways of working by themselves.
    pub learns: bool,
    /// Pictures and links from outside are opened only by a touch.
    pub outside_on_touch: bool,
    /// A sure form of asking is done by the program, without a bot.
    #[serde(default = "on")]
    pub shortcuts: bool,
}

fn on() -> bool {
    true
}

/// What is kept about looking for a new version of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looking {
    /// It changes to a new one by itself when nobody uses it.
    pub self_update: bool,
    pub looked_at: Option<i64>,
    /// By itself only between 2:00 and 5:00 of the house, instead of at any hour.
    pub at_night: bool,
    /// Versions still being tried, instead of only the stable ones.
    pub test: bool,
}

/// What the server does by itself beyond what each thing already says of itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CareAlone {
    pub on: bool,
    /// It frees what can be had again.
    pub space: bool,
}

/// What a bot has by default, and what the last change of it replaced, as the core writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptDefaults {
    pub current: Option<String>,
    pub undo: Option<String>,
}

impl Store {
    /// The bots running a turn that waits for nobody, each with the name of its conversation,
    /// empty when `sight` does not see it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn at_work(&self, sight: Sight) -> Result<Vec<(AgentId, String)>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 1);
            let sql = format!(
                "SELECT t.agent_id, iif({seen}, c.title, '') FROM turns t
                JOIN conversations c ON c.id = t.conversation_id
                WHERE t.state = 'running' AND NOT EXISTS (
                    SELECT 1 FROM approvals a WHERE a.turn = t.id AND a.answer IS NULL)
                ORDER BY t.id"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let bots = query.query_map([sight], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(bots.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pace(&self) -> Result<Pace, StoreError> {
        self.read(|connection| {
            let sql =
                "SELECT at_once, plan_first, learns, outside_on_touch, sure_forms FROM settings";
            let pace = connection.prepare_cached(sql)?.query_row([], |row| {
                Ok(Pace {
                    at_once: row.get(0)?,
                    plan_first: row.get(1)?,
                    learns: row.get(2)?,
                    outside_on_touch: row.get(3)?,
                    shortcuts: row.get(4)?,
                })
            })?;
            Ok(pace)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_pace(&self, pace: Pace) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                let sql = "UPDATE settings SET at_once = ?1, plan_first = ?2, learns = ?3,
                    outside_on_touch = ?4, sure_forms = ?5";
                let values = params![
                    pace.at_once,
                    pace.plan_first,
                    pace.learns,
                    pace.outside_on_touch,
                    pace.shortcuts
                ];
                connection.execute(sql, values)?;
                Ok(())
            })
            .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn care_alone(&self) -> Result<CareAlone, StoreError> {
        self.read(|connection| {
            let sql = "SELECT care_alone, care_space FROM settings";
            let care = connection.prepare_cached(sql)?.query_row([], |row| {
                Ok(CareAlone {
                    on: row.get(0)?,
                    space: row.get(1)?,
                })
            })?;
            Ok(care)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_care_alone(&self, care: CareAlone) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                let sql = "UPDATE settings SET care_alone = ?1, care_space = ?2";
                connection.execute(sql, [care.on, care.space])?;
                Ok(())
            })
            .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn looking(&self) -> Result<Looking, StoreError> {
        self.read(|connection| {
            let sql = "SELECT self_update, looked_at, update_at_night, test_versions
                FROM settings";
            let looking = connection.prepare_cached(sql)?.query_row([], |row| {
                Ok(Looking {
                    self_update: row.get(0)?,
                    looked_at: row.get(1)?,
                    at_night: row.get(2)?,
                    test: row.get(3)?,
                })
            })?;
            Ok(looking)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_looking(&self, looking: Looking) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                let sql = "UPDATE settings SET self_update = ?1, looked_at = ?2,
                    update_at_night = ?3, test_versions = ?4";
                let values = params![
                    looking.self_update,
                    looking.looked_at,
                    looking.at_night,
                    looking.test
                ];
                connection.execute(sql, values)?;
                Ok(())
            })
            .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn keep_awake(&self) -> Result<bool, StoreError> {
        self.read(|connection| {
            let sql = "SELECT keep_awake FROM settings";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_keep_awake(&self, on: bool) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                connection.execute("UPDATE settings SET keep_awake = ?1", [on])?;
                Ok(())
            })
            .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_defaults(&self) -> Result<KeptDefaults, StoreError> {
        self.read(|connection| {
            let sql = "SELECT bot_default, bot_default_undo FROM settings";
            let kept = connection.prepare_cached(sql)?.query_row([], |row| {
                Ok(KeptDefaults {
                    current: row.get(0)?,
                    undo: row.get(1)?,
                })
            })?;
            Ok(kept)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_bot_defaults(&self, kept: KeptDefaults) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                let sql = "UPDATE settings SET bot_default = ?1, bot_default_undo = ?2";
                connection.execute(sql, params![kept.current, kept.undo])?;
                Ok(())
            })
            .await
    }
}
