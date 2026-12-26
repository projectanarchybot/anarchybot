//! A recipe beside its bot, which tries it, and in its place, once three runs came to the same.
//! It is compared with the bot again after 7, 14 and 28 days, and gives the routine back when it
//! fails three times, comes to something else, or could no longer be what the bot would do.

use std::{collections::HashMap, path::Path, sync::Arc};

use anarchy_engine::{Action, Deed, Needs};
use anarchy_store::{
    AgentId, Fired, KeptRecipe, LearnedCheck, LearnedState, Message, MessageId, PersonId, Routine,
    RoutineId, RoutineLearned, TurnId,
};
use anarchy_tools::unseen::{brought, in_page};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::timeout;

use super::{MOST_READ, OPEN, Outcome, PATIENCE, Recipe, Source, TABLES, Used};
use crate::{
    CoreError, Event, Inner, log,
    notices::Happened,
    now,
    policy::{AppTool, Doing, Verdict, judge, trusted_by_all},
    routines,
    tables::tools::{TableDesk, TablesRequest},
    watches::Shown,
};

/// Equal results in a row that let a recipe take the place of its bot.
const EQUAL_TO_LEARN: usize = 3;
/// Failures in a row that give the routine back.
const FAILURES: u8 = 3;
/// Days from one comparison with the bot to the next.
const CHECK_DAYS: [i64; 3] = [7, 14, 28];
const DAY: i64 = 24 * 60 * 60 * 1000;

/// What is kept of a recipe beyond what the page shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    recipe: Recipe,
    agent: AgentId,
    /// The turn that proposed it, which is not compared with it.
    made: TurnId,
    /// The values of the last run.
    last: Option<Vec<String>>,
    failures: u8,
    checks_done: usize,
    cost_sum: f64,
    cost_runs: u32,
}

/// A recipe in hand, to be changed and written back.
struct Held {
    routine: Routine,
    id: String,
    kept: Kept,
    learned: RoutineLearned,
}

impl Inner {
    /// The routine a turn runs for, when it may still learn to run without its bot.
    pub(crate) async fn may_learn(&self, turn: TurnId) -> Option<Routine> {
        let routine = self.store.turn_routine(turn).await.ok()??;
        let routine = self.store.routine(routine).await.ok()?;
        let plan = &routine.plan;
        let free = routine
            .learned
            .as_ref()
            .is_none_or(|learned| learned.state == LearnedState::Left);
        (plan.flow_id.is_none() && plan.rules.watch.is_none() && free).then_some(routine)
    }

    /// Keeps the recipe a bot proposed, once it is checked and ran. What goes wrong with it is
    /// told to the bot.
    pub(super) async fn propose_recipe(
        self: &Arc<Self>,
        turn: TurnId,
        proposal: &Value,
        used: &[Used],
    ) -> Result<(), String> {
        let routine = self.may_learn(turn).await;
        let routine = routine.ok_or("This run cannot be left as steps.")?;
        let today = today(&routine).ok_or("The zone of the routine is not known here.")?;
        let recipe = Recipe::accept(proposal, used, today, routine.plan.rules.only_news)
            .map_err(|why| format!("Nothing was kept: {why}."))?;
        if !self.permitted(&routine, &recipe, today).await {
            return Err("Nothing was kept: the person would have to allow these readings.".into());
        }
        let read = self.read_all(&routine, &recipe, today).await;
        let read = read.ok_or("Nothing was kept: the readings did not all answer.")?;
        let Some((_, now)) = recipe.outcome(&read, None) else {
            let seen: String = read
                .values()
                .flat_map(|one| one.chars().take(600))
                .collect();
            return Err(format!(
                "Nothing was kept: a value is not where you said. The steps read this:\n{}",
                crate::prompt::marked(&seen)
            ));
        };
        let learned = RoutineLearned {
            page: recipe
                .reads
                .iter()
                .any(|(_, source)| matches!(source, Source::Page(_))),
            ..RoutineLearned::default()
        };
        let kept = Kept {
            recipe,
            agent: routine.plan.agent_id.clone(),
            made: turn,
            last: Some(now),
            failures: 0,
            checks_done: 0,
            cost_sum: 0.0,
            cost_runs: 0,
        };
        let kept = written(MessageId::random().to_string(), &kept, learned);
        match self.store.propose_recipe(routine.plan.id, kept).await {
            Ok(true) => {
                self.tell(Event::Routines);
                Ok(())
            }
            Ok(false) => Err("This routine already has steps.".into()),
            Err(error) => {
                log("could not keep a recipe", &error);
                Err("It could not be kept.".into())
            }
        }
    }

    /// Does a run of a routine that learned without its bot. `None` when the bot is to do it.
    pub(crate) async fn run_alone(
        self: &Arc<Self>,
        routine: &Routine,
        next: Option<Option<i64>>,
        runner: Option<PersonId>,
    ) -> Result<Option<Fired>, CoreError> {
        let active = |learned: &RoutineLearned| learned.state == LearnedState::Active;
        // One still at work is not run again, and a try that comes to nothing teaches nothing.
        if routine.is_busy() || !routine.learned.as_ref().is_some_and(active) {
            return Ok(None);
        }
        let Some(mut held) = self.recipe_held(routine.plan.id.clone()).await? else {
            return Ok(None);
        };
        let at = now();
        if held.learned.check_at.is_some_and(|check| check <= at) {
            return Ok(None);
        }
        let Some(today) = today(routine) else {
            return Ok(None);
        };
        if !self.permitted(routine, &held.kept.recipe, today).await {
            self.leave_recipe(held).await?;
            return Ok(None);
        }
        let run = self.run_recipe(&held, today).await;
        let Some((outcome, values)) = run else {
            held.learned.called += 1;
            self.failed(held).await?;
            return Ok(None);
        };
        if outcome == Outcome::Call {
            held.learned.called += 1;
            held.kept.last = Some(values);
            held.kept.failures = 0;
            self.keep_held_recipe(held).await?;
            return Ok(None);
        }
        let answer = match outcome {
            Outcome::Tell { text, .. } => Some((MessageId::random(), text)),
            Outcome::Nothing | Outcome::Call => None,
        };
        let task = routine.plan.task.clone();
        let firing = routines::firing(routine, task, next, None, runner, None, at);
        let message = firing.message.clone();
        let order = self.order.lock().await;
        let done = self
            .store
            .fire_recipe(firing, held.id.clone(), answer.clone())
            .await?;
        // The person undid it while it read.
        let Some(done) = done else {
            return Ok(None);
        };
        let Fired::Started {
            conversation_id,
            team,
        } = &done.fired
        else {
            return Ok(Some(done.fired));
        };
        let agent_id = routine.plan.agent_id.clone();
        if let Some((id, text)) = &answer {
            let name = routine.plan.name.clone();
            self.tell_message(conversation_id, message, (Some(name), None), team.clone());
            self.tell(Event::Message {
                conversation_id: conversation_id.clone(),
                message: Box::new(Message::plain(
                    id.clone(),
                    Some(agent_id.clone()),
                    at,
                    text.clone(),
                )),
            });
        }
        drop(order);
        // With nothing told, its conversation may have nothing else.
        if answer.is_none() {
            self.take_away(conversation_id, Vec::new()).await;
        }
        let month = month(today);
        if held.learned.month != month {
            held.learned.month = month;
            held.learned.month_free = 0;
        }
        held.learned.month_free += 1;
        held.learned.free += 1;
        held.kept.last = Some(values);
        held.kept.failures = 0;
        self.keep_held_recipe(held).await?;
        self.tell(Event::Workspace);
        if let Some((_, text)) = answer {
            let happened = Happened::Ended {
                conversation_id: conversation_id.clone(),
                agent_id,
                failed: false,
                routine: true,
                text,
                made: Vec::new(),
            };
            if routine.plan.rules.ring {
                self.ring_or_tell(done.turn, happened).await;
            } else {
                self.notices.happened(happened);
            }
        }
        Ok(Some(done.fired))
    }

    /// Runs the recipe of the routine of a turn that the bot just answered, and compares the two.
    pub(crate) async fn compare_recipe(
        self: &Arc<Self>,
        routine: RoutineId,
        turn: TurnId,
        began: i64,
        quiet: bool,
        answer: String,
        cost: f64,
    ) -> Result<(), CoreError> {
        let Some(mut held) = self.recipe_held(routine).await? else {
            return Ok(());
        };
        let due = match held.learned.state {
            LearnedState::Trial => true,
            LearnedState::Active => held.learned.check_at.is_some_and(|check| check <= began),
            LearnedState::Left | LearnedState::Undone => false,
        };
        if !due || held.kept.made == turn {
            return Ok(());
        }
        let Some(today) = today(&held.routine) else {
            return Ok(());
        };
        if !self
            .permitted(&held.routine, &held.kept.recipe, today)
            .await
        {
            return self.leave_recipe(held).await;
        }
        let Some((outcome, values)) = self.run_recipe(&held, today).await else {
            return self.failed(held).await;
        };
        held.kept.last = Some(values);
        let at = now();
        match outcome.agrees(quiet, &answer) {
            None => {}
            Some(false) => return self.leave_recipe(held).await,
            Some(true) => {
                held.kept.failures = 0;
                if cost > 0.0 {
                    held.kept.cost_sum += cost;
                    held.kept.cost_runs += 1;
                    let average = held.kept.cost_sum / f64::from(held.kept.cost_runs);
                    held.learned.cost_usd = Some(average);
                }
                if held.learned.state == LearnedState::Trial {
                    held.learned.checks.push(LearnedCheck { at, same: true });
                    if held.learned.checks.len() >= EQUAL_TO_LEARN {
                        held.learned.state = LearnedState::Active;
                        held.learned.notice = true;
                        held.learned.check_at = Some(at + CHECK_DAYS[0] * DAY);
                    }
                } else {
                    held.kept.checks_done += 1;
                    held.learned.check_at = CHECK_DAYS
                        .get(held.kept.checks_done)
                        .map(|days| at + days * DAY);
                }
            }
        }
        self.keep_held_recipe(held).await
    }

    async fn recipe_held(&self, routine: RoutineId) -> Result<Option<Held>, CoreError> {
        let Some(recipe) = self.store.recipe(routine.clone()).await? else {
            return Ok(None);
        };
        let routine = self.store.routine(routine).await?;
        let kept: Option<Kept> = serde_json::from_str(&recipe.kept).ok();
        // One kept for another bot, or that cannot be read, is not followed.
        let Some(kept) = kept.filter(|kept| kept.agent == routine.plan.agent_id) else {
            return Ok(None);
        };
        Ok(Some(Held {
            routine,
            id: recipe.id,
            kept,
            learned: recipe.learned,
        }))
    }

    async fn keep_held_recipe(&self, held: Held) -> Result<(), CoreError> {
        let recipe = written(held.id, &held.kept, held.learned);
        if self.store.keep_recipe(held.routine.plan.id, recipe).await? {
            self.tell(Event::Routines);
        }
        Ok(())
    }

    async fn leave_recipe(&self, mut held: Held) -> Result<(), CoreError> {
        held.learned.state = LearnedState::Left;
        held.learned.notice = false;
        self.keep_held_recipe(held).await
    }

    async fn failed(&self, mut held: Held) -> Result<(), CoreError> {
        held.kept.failures += 1;
        held.learned.checks.clear();
        if held.kept.failures >= FAILURES {
            return self.leave_recipe(held).await;
        }
        self.keep_held_recipe(held).await
    }

    /// Whether the bot could still make each of these readings by itself at this very moment.
    async fn permitted(&self, routine: &Routine, recipe: &Recipe, today: Date) -> bool {
        let id = routine.plan.agent_id.clone();
        let (Ok(agent), Ok(trust), Ok(owner)) = tokio::join!(
            self.store.agent(id.clone()),
            self.store.trust(id.clone()),
            self.store.routine_owner(routine.plan.id.clone())
        ) else {
            return false;
        };
        let Ok(apps) = self.store.bot_apps(id.clone(), Some(owner)).await else {
            return false;
        };
        let paused = agent.paused_until.is_some_and(|until| until > now());
        if agent.removed || agent.retired || paused {
            return false;
        }
        let Ok(folder) = self.folder_for(&id, &routine.project_id).await else {
            return false;
        };
        let folder = folder.unwrap_or_default();
        let folder = Path::new(&folder);
        let profile = &agent.profile;
        let trusts = [trust];
        recipe.reads.iter().all(|(_, source)| {
            let (tool, action, app) = match source.on(today) {
                // As a first visit, the strictest: the server has no window of the bot to say
                // the person already let it there.
                Source::Page(url) => {
                    let action = Action::Browser {
                        deed: Deed::Open,
                        on: String::new(),
                        at: url,
                        needs: Needs::NewSite,
                        last: None,
                    };
                    (OPEN, action, None)
                }
                Source::App { app, tool, .. } => {
                    let action = self.connectors.action_of(&app, &tool);
                    ("", action, Some((app, tool)))
                }
                Source::Table(_) => {
                    let action = Action::Own {
                        about: String::new(),
                    };
                    (TABLES, action, None)
                }
            };
            let charges = app
                .as_ref()
                .and_then(|(app, tool)| self.connectors.charges_of(app, tool));
            let had = app
                .as_ref()
                .is_none_or(|(app, _)| apps.iter().any(|one| one.id == *app));
            let doing = Doing {
                tool,
                action: &action,
                // Only what is read by its name is ever a reading, and that never pays.
                app: app.as_ref().map(|(app, tool)| AppTool {
                    id: app,
                    app: "",
                    tool,
                    reads: self.connectors.marked_reading(app, tool),
                    pays: false,
                }),
                charges: charges.as_deref(),
                folder,
                watched: None,
            };
            let verdict = judge(profile.autonomy, &profile.tools, folder, folder, &action);
            let verdict = trusted_by_all(verdict, profile.autonomy, &trusts, &doing);
            had && verdict == Verdict::Allow
        })
    }

    async fn run_recipe(
        self: &Arc<Self>,
        held: &Held,
        today: Date,
    ) -> Option<(Outcome, Vec<String>)> {
        let read = self
            .read_all(&held.routine, &held.kept.recipe, today)
            .await?;
        held.kept.recipe.outcome(&read, held.kept.last.as_deref())
    }

    /// What every reading answered, by its name. `None` when one did not, or it was too much or
    /// too slow.
    async fn read_all(
        self: &Arc<Self>,
        routine: &Routine,
        recipe: &Recipe,
        today: Date,
    ) -> Option<HashMap<String, String>> {
        let all = async {
            let (mut read, mut size) = (HashMap::new(), 0_usize);
            for (name, source) in &recipe.reads {
                let text = self.read_one(routine, source.on(today)).await?;
                size = size.saturating_add(text.len());
                if size > MOST_READ {
                    return None;
                }
                read.insert(name.clone(), text);
            }
            Some(read)
        };
        timeout(PATIENCE, all).await.ok().flatten()
    }

    async fn read_one(self: &Arc<Self>, routine: &Routine, source: Source) -> Option<String> {
        match source {
            Source::Page(url) => {
                let (status, body) = self.fetch_page(&url).await?;
                if !(200..300).contains(&status) {
                    return None;
                }
                let body = String::from_utf8_lossy(&body);
                if body.trim_start().starts_with(['{', '[']) {
                    return Some(brought(&body).text.into_owned());
                }
                Some(Shown::of(&in_page(&body).text).text())
            }
            Source::App {
                app,
                tool,
                arguments,
            } => {
                let (link, tools) = self.tools_of(&app, true).await?;
                if !tools.iter().any(|one| one.name == tool) {
                    return None;
                }
                let reply = self.use_tool(&link, &tool, &arguments).await;
                reply.ok.then_some(reply.text)
            }
            Source::Table(arguments) => {
                let request = TablesRequest::parse(TABLES, &arguments)?.ok()?;
                let desk = TableDesk::new(Arc::clone(self), routine.plan.agent_id.clone());
                let reply = desk.run(request).await;
                reply.ok.then_some(reply.text)
            }
        }
    }
}

fn written(id: String, kept: &Kept, learned: RoutineLearned) -> KeptRecipe {
    KeptRecipe {
        id,
        // Only strings and numbers, which always become JSON.
        kept: serde_json::to_string(kept).unwrap_or_default(),
        learned,
    }
}

/// The day it is where the times of the routine are read.
fn today(routine: &Routine) -> Option<Date> {
    let zone = TimeZone::get(&routine.plan.zone).ok()?;
    let at = Timestamp::from_millisecond(now()).ok()?;
    Some(at.to_zoned_datetime(zone).date())
}

fn month(day: Date) -> String {
    format!("{:04}-{:02}", day.year(), day.month())
}
