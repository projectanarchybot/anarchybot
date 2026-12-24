//! A routine that learned to run without its bot. It reads a table of the bot, which the test
//! changes under it.

use std::{collections::BTreeMap, time::Duration};

use anarchy_store::{
    BotTableId, Column, ColumnKind, LearnedState, PersonId, Routine, RoutinePlan, RowChange, When,
};
use anyhow::{Context, ensure};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::{
    items::tool,
    routines::{kept, plan, save},
    waits::until_routine,
    *,
};

/// A run that reads, proposes to be left as steps and has nothing to tell.
fn task(reading: &str) -> String {
    let steps = json!({
        "reads": [{"name": "voos", "tool": reading, "arguments": {"table": "Voos"}}],
        "fields": [{"name": "preco", "from": "voos", "after": "Preco="}],
        "changed": {"tell": "Agora {preco}."},
        "same": "nothing",
    });
    format!(
        "all {} && {} && {}",
        tool(reading, &json!({"table": "Voos"})),
        tool("routine_recipe", &steps),
        tool("nothing_new", &json!({}))
    )
}

struct Flight {
    team: Team,
    nina: AgentId,
    plan: RoutinePlan,
    table: BotTableId,
}

impl Flight {
    async fn start(reading: &str) -> Result<Self> {
        let (team, nina) = team_of_one(Engine::Claude, 4).await?;
        let table = BotTableId::random();
        let column = Column {
            name: "Preco".to_owned(),
            kind: ColumnKind::Text,
            currency: None,
        };
        team.core
            .put_table(nina.clone(), table.clone(), "Voos", vec![column])
            .await?;
        let mut plan = plan(&nina, &task(reading), When::Call);
        plan.rules.only_news = true;
        let flight = Self {
            team,
            nina,
            plan,
            table,
        };
        flight.price(None, "10").await?;
        save(&flight.team, &flight.plan).await?;
        Ok(flight)
    }

    async fn price(&self, row: Option<u32>, value: &str) -> Result<()> {
        let change = RowChange {
            id: row,
            cells: BTreeMap::from([(0, Value::from(value))]),
        };
        Ok(self
            .team
            .core
            .put_rows(self.table.clone(), vec![change])
            .await?)
    }

    async fn change_price(&self, value: &str) -> Result<()> {
        let (_, rows) = self.team.core.table(self.table.clone()).await?;
        let row = rows.first().context("no row")?.id;
        self.price(Some(row), value).await
    }

    /// Runs the routine by hand and waits until it is as expected.
    async fn run_until(&self, wanted: impl Fn(&Routine) -> bool) -> Result<Routine> {
        let mut events = self.team.core.watch();
        let id = self.plan.id.clone();
        // The run before may still be ending.
        timeout(Duration::from_secs(30), async {
            loop {
                match self
                    .team
                    .core
                    .run_routine(id.clone(), PersonId::owner())
                    .await
                {
                    Err(CoreError::Busy) => tokio::task::yield_now().await,
                    done => return done,
                }
            }
        })
        .await??;
        until_routine(&self.team, &mut events, wanted).await
    }

    /// Runs it with its bot, which has nothing to tell, and only looks once the conversation of
    /// the run is gone: a run begun before that would go with it.
    async fn bot_runs_until(&self, wanted: impl Fn(&Routine) -> bool) -> Result<Routine> {
        let mut events = self.team.core.watch();
        self.run_until(|_| true).await?;
        events_until(&mut events, |event| matches!(event, Event::Gone { .. })).await?;
        events_until(&mut events, |event| matches!(event, Event::Workspace)).await?;
        until_routine(&self.team, &mut events, wanted).await
    }

    /// Runs it until the recipe took the place of the bot: the run that proposes and three that
    /// come to the same.
    async fn learn(&self) -> Result<()> {
        self.bot_runs_until(|routine| routine.learned.is_some())
            .await?;
        for equal in 1..=3 {
            self.bot_runs_until(|routine| checks(routine) == equal)
                .await?;
        }
        let state = kept(&self.team).await?.learned.map(|one| one.state);
        ensure!(state == Some(LearnedState::Active), "{state:?}");
        Ok(())
    }
}

fn checks(routine: &Routine) -> usize {
    routine
        .learned
        .as_ref()
        .map_or(0, |learned| learned.checks.len())
}

fn is(routine: &Routine, state: LearnedState) -> bool {
    routine
        .learned
        .as_ref()
        .is_some_and(|learned| learned.state == state)
}

#[tokio::test]
async fn three_equal_runs_take_the_place_of_the_bot() -> Result<()> {
    let flight = Flight::start("tables_find").await?;
    flight.learn().await?;

    // Nothing changed: it is a quiet run, and no bot was put to work.
    let routine = flight.run_until(|routine| free(routine) == 1).await?;
    assert!(routine.runs.first().is_some_and(|run| run.quiet));
    assert!(routine.learned.is_some_and(|learned| learned.notice));
    let team = &flight.team;
    let listed = team
        .core
        .conversations(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    assert!(listed.is_empty(), "{listed:?}");

    flight.change_price("20").await?;
    flight.run_until(|routine| free(routine) == 2).await?;
    let id = kept(&flight.team)
        .await?
        .conversation_id
        .context("no conversation")?;
    assert_eq!(last_text(&flight.team, &id).await?, "Agora 20.");

    // Seen, and then given back to the bot.
    let core = &flight.team.core;
    core.answer_recipe(flight.plan.id.clone(), true).await?;
    let learned = kept(&flight.team).await?.learned.context("gone")?;
    assert!(!learned.notice && learned.state == LearnedState::Active);
    core.answer_recipe(flight.plan.id.clone(), false).await?;
    flight
        .run_until(|routine| is(routine, LearnedState::Undone) && !routine.is_busy())
        .await?;
    assert_eq!(free(&kept(&flight.team).await?), 2);
    Ok(())
}

fn free(routine: &Routine) -> u32 {
    routine.learned.as_ref().map_or(0, |learned| learned.free)
}

#[tokio::test]
async fn equal_equal_different_gives_it_back() -> Result<()> {
    let flight = Flight::start("tables_find").await?;
    flight
        .bot_runs_until(|routine| routine.learned.is_some())
        .await?;
    for equal in 1..=2 {
        flight
            .bot_runs_until(|routine| checks(routine) == equal)
            .await?;
    }

    // The steps would tell the new price, and the bot says nothing.
    flight.change_price("30").await?;

    flight
        .bot_runs_until(|routine| is(routine, LearnedState::Left))
        .await?;
    Ok(())
}

#[tokio::test]
async fn three_failures_a_pause_or_a_change_give_it_back() -> Result<()> {
    let flight = Flight::start("tables_find").await?;
    flight.learn().await?;
    flight.team.core.remove_table(flight.table.clone()).await?;
    for called in 1..3 {
        flight
            .bot_runs_until(|routine| {
                routine
                    .learned
                    .as_ref()
                    .is_some_and(|learned| learned.called == called)
            })
            .await?;
    }
    flight
        .bot_runs_until(|routine| is(routine, LearnedState::Left))
        .await?;

    let flight = Flight::start("tables_find").await?;
    flight.learn().await?;
    let later = jiff::Timestamp::now().as_millisecond() + 60 * 60 * 1000;
    flight
        .team
        .core
        .pause(vec![flight.nina.clone()], Some(later))
        .await?;
    assert!(is(&kept(&flight.team).await?, LearnedState::Left));

    let mut changed = flight.plan.clone();
    changed.task = "echo outra".to_owned();
    save(&flight.team, &changed).await?;
    assert_eq!(kept(&flight.team).await?.learned, None);
    Ok(())
}

#[tokio::test]
async fn what_was_tried_is_kept_across_a_restart() -> Result<()> {
    let mut flight = Flight::start("tables_find").await?;
    flight
        .bot_runs_until(|routine| routine.learned.is_some())
        .await?;
    flight
        .bot_runs_until(|routine| checks(routine) == 1)
        .await?;

    flight.team = flight.team.restart().await?;

    assert_eq!(checks(&kept(&flight.team).await?), 1);
    flight
        .bot_runs_until(|routine| checks(routine) == 2)
        .await?;
    Ok(())
}

#[tokio::test]
async fn steps_that_would_write_are_refused() -> Result<()> {
    let flight = Flight::start("tables_put").await?;

    flight
        .run_until(|routine| routine.runs.iter().any(|run| run.quiet))
        .await?;

    assert_eq!(kept(&flight.team).await?.learned, None);
    Ok(())
}
