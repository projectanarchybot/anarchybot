//! Reads and changes each setting. Every change goes through the function the screen's command
//! calls: there is no second way of changing the same thing.

use std::sync::Arc;

use anarchy_store::{
    Agent, AgentId, AnswerLength, AutomationId, FlowId, ItemId, MOST_MINUTES, Manner, Missed,
    NoticeKinds, NoticeWay, PersonId, Persona, Quiet, Removable, Routine, RoutineId, RoutineModel,
    Scene, StoreError, When,
};
use jiff::Timestamp;
use serde_json::{Value, json};

use super::{
    Of, Setting,
    bots::{THE_BOTS, read_model, written},
};
use crate::{Core, CoreError, Event, Inner, items::schedule::instant, now};

/// A value and the name of what it is of, when there are many.
#[derive(Debug, Clone, Default)]
pub(crate) struct Current {
    pub(crate) value: String,
    pub(crate) name: Option<String>,
    /// What giving the value back needs, besides the value.
    pub(crate) kept: Option<Value>,
}

impl Current {
    fn of(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            ..Self::default()
        }
    }
}

const REMOVED: &str = "removed";
pub(super) const ALL_BOTS: &str = "all";
const PAUSED: &str = "paused";
const OFF: &str = "off";
/// What the computer or the browser says, rather than a choice.
pub(super) const AUTO: &str = "auto";
const APP_CLOSED: CoreError =
    CoreError::Invalid("this is of the device: it only changes with the app open on it");
const EVERY_DAY: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
/// The ways and the kinds of notice, as `which` writes them.
pub(super) const WAYS: [(&str, NoticeWay); 5] = [
    ("push", NoticeWay::Push),
    ("telegram", NoticeWay::Telegram),
    ("whatsapp", NoticeWay::Whatsapp),
    ("slack", NoticeWay::Slack),
    ("discord", NoticeWay::Discord),
];
pub(super) const KINDS: [&str; 5] = ["requests", "answers", "routines", "spending", "reminders"];

pub(super) fn switched(on: bool) -> &'static str {
    if on { "on" } else { OFF }
}

fn kind_in<'a>(kinds: &'a mut NoticeKinds, kind: &str) -> Option<&'a mut bool> {
    match kind {
        "requests" => Some(&mut kinds.requests),
        "answers" => Some(&mut kinds.answers),
        "routines" => Some(&mut kinds.routines),
        "spending" => Some(&mut kinds.limit),
        "reminders" => Some(&mut kinds.reminders),
        _ => None,
    }
}

/// `push.answers`: the way and the kind of a notice.
fn notice(target: Option<&str>) -> Result<(NoticeWay, &str), CoreError> {
    let found = target.and_then(|target| {
        let (way, kind) = target.split_once('.')?;
        let (_, way) = WAYS.iter().find(|(name, _)| *name == way)?;
        KINDS.contains(&kind).then_some((*way, kind))
    });
    found.ok_or(CoreError::Invalid(
        "say which notice: push, telegram, whatsapp, slack or discord, then a dot and requests, \
         answers, routines, spending or reminders",
    ))
}

fn id_of<T: std::str::FromStr>(target: Option<&str>) -> Result<T, CoreError> {
    target
        .and_then(|target| target.parse().ok())
        .ok_or(CoreError::Invalid("say which one"))
}

/// The quiet hours as one text: `22:00-07:00`, or `off`.
fn hours(quiet: Option<&Quiet>) -> String {
    quiet.map_or_else(
        || OFF.to_owned(),
        |quiet| format!("{}-{}", quiet.from, quiet.to),
    )
}

fn days_of(text: &str) -> Vec<u8> {
    text.split(',')
        .filter_map(|day| day.trim().parse().ok())
        .collect()
}

/// The choice of what is done with a lost run, as it is asked for.
fn missed_as_text(missed: Option<Missed>) -> Result<String, CoreError> {
    let Some(missed) = missed else {
        return Ok("default".to_owned());
    };
    let text = serde_json::to_value(missed).ok();
    text.and_then(|text| text.as_str().map(str::to_owned))
        .ok_or(CoreError::Invalid("this choice cannot be read"))
}

fn read_missed(value: &str) -> Result<Option<Missed>, CoreError> {
    match value {
        "default" => Ok(None),
        _ => read::<Missed>(value).map(Some),
    }
}

fn days_as_text(days: &[u8]) -> String {
    let days: Vec<_> = days.iter().map(ToString::to_string).collect();
    days.join(",")
}

impl Inner {
    /// A handle on the whole team, for the functions the screen calls.
    pub(crate) fn as_core(self: &Arc<Self>) -> Core {
        Core {
            inner: Arc::clone(self),
            stop: None,
            scheduler: None,
        }
    }

    pub(crate) async fn routine_of(
        &self,
        of: &Of,
        target: Option<&str>,
    ) -> Result<Option<Routine>, CoreError> {
        let id: RoutineId = id_of(target)?;
        let routines = self
            .store
            .routines(of.project.clone(), Some(of.person.clone()))
            .await?;
        Ok(routines.into_iter().find(|routine| routine.plan.id == id))
    }

    async fn bot_name(&self, id: &AgentId) -> Result<String, CoreError> {
        let agents: Vec<Agent> = self.store.agents().await?;
        let found = agents.into_iter().find(|agent| agent.id == *id);
        Ok(found.map(|agent| agent.profile.name).unwrap_or_default())
    }

    /// The notice `target` names, with every kind of its way as it stands.
    async fn notice_kinds<'a>(
        &self,
        target: Option<&'a str>,
    ) -> Result<(NoticeWay, &'a str, NoticeKinds), CoreError> {
        let (way, kind) = notice(target)?;
        let preferences = self.store.notice_preferences().await?;
        Ok((way, kind, preferences.of(way)))
    }

    /// What a setting is now.
    pub(crate) async fn current(
        self: &Arc<Self>,
        setting: Setting,
        of: &Of,
        target: Option<&str>,
    ) -> Result<Current, CoreError> {
        let device = || {
            let browser = of.browser.as_ref().ok_or(APP_CLOSED)?;
            self.devices.look(browser).ok_or(APP_CLOSED)
        };
        let gone = || CoreError::Invalid("there is no such one");
        Ok(match setting {
            Setting::Theme => Current::of(device()?.theme),
            Setting::Language => Current::of(device()?.language),
            Setting::Letters => Current::of(device()?.letters),
            Setting::Background => {
                let choice = self.store.background(of.person.clone()).await?.choice;
                let shown = if choice.plain {
                    "off"
                } else {
                    choice.scene.as_str()
                };
                Current {
                    kept: serde_json::to_value(choice).ok(),
                    ..Current::of(shown)
                }
            }
            Setting::Mode => {
                let modes = self.store.modes().await?;
                let advanced = modes
                    .iter()
                    .any(|mode| mode.person_id == of.person && mode.advanced);
                Current::of(if advanced { "complete" } else { "simple" })
            }
            Setting::Notices => {
                let (_, kind, mut kinds) = self.notice_kinds(target).await?;
                let on = kind_in(&mut kinds, kind).is_some_and(|on| *on);
                Current {
                    name: target.map(str::to_owned),
                    ..Current::of(switched(on))
                }
            }
            Setting::NoticeText => {
                Current::of(switched(self.store.notice_preferences().await?.with_text))
            }
            Setting::Quiet => {
                let quiet = self.store.person_time(of.person.clone()).await?.quiet;
                Current {
                    value: hours(quiet.as_ref()),
                    name: None,
                    kept: quiet.map(|quiet| json!(quiet)),
                }
            }
            Setting::Manner | Setting::Length | Setting::CallsMe => {
                let persona = self.store.persona(of.person.clone()).await?;
                Current::of(match setting {
                    Setting::Manner => persona.manner.as_str().to_owned(),
                    Setting::Length => persona.length.as_str().to_owned(),
                    _ => persona.calls_me,
                })
            }
            setting if setting.of_a_routine() => {
                let Some(routine) = self.routine_of(of, target).await? else {
                    return match setting {
                        Setting::Routine => Ok(Current::of(REMOVED)),
                        _ => Err(gone()),
                    };
                };
                let plan = routine.plan;
                let value = match (setting, &plan.when) {
                    (Setting::Routine, _) => switched(plan.on).to_owned(),
                    (Setting::RoutineBot, _) => self.bot_name(&plan.agent_id).await?,
                    (Setting::RoutineLimit, _) => {
                        plan.rules.max_minutes.unwrap_or(MOST_MINUTES).to_string()
                    }
                    (Setting::RoutineModel, _) => plan.rules.model.map_or_else(
                        || THE_BOTS.to_owned(),
                        |own| written(own.engine, &own.model),
                    ),
                    (Setting::RoutineTime, When::Clock { at, .. }) => at.clone(),
                    (Setting::RoutineDays, When::Clock { days, .. }) => days_as_text(days),
                    (Setting::RoutineDays, When::Every { from, days, .. }) if from.is_some() => {
                        match days.is_empty() {
                            true => days_as_text(&[1, 2, 3, 4, 5, 6, 7]),
                            false => days_as_text(days),
                        }
                    }
                    (Setting::RoutineWindow, When::Every { from, to, .. }) => match (from, to) {
                        (Some(from), Some(to)) => format!("{from}-{to}"),
                        _ => OFF.to_owned(),
                    },
                    (Setting::RoutineMissed, _) => missed_as_text(plan.rules.missed)?,
                    (Setting::RoutinePerDay, _) => plan
                        .rules
                        .per_day
                        .map_or_else(|| OFF.to_owned(), |most| most.to_string()),
                    (Setting::RoutineRemember, _) => switched(plan.rules.remember).to_owned(),
                    (Setting::RoutineBots, _) => {
                        let mut names = Vec::new();
                        for bot in std::iter::once(&plan.agent_id).chain(&plan.rules.also) {
                            names.push(self.bot_name(bot).await?);
                        }
                        names.join(",")
                    }
                    _ => return Err(CoreError::Invalid("this routine does not run at an hour")),
                };
                Current {
                    name: Some(plan.name),
                    ..Current::of(value)
                }
            }
            Setting::Automation | Setting::AutomationBot => {
                let id: AutomationId = id_of(target)?;
                let all = self.store.automations(of.person.clone()).await?;
                let Some(automation) = all.into_iter().find(|one| one.plan.id == id) else {
                    return match setting {
                        Setting::Automation => Ok(Current::of(REMOVED)),
                        _ => Err(gone()),
                    };
                };
                let plan = automation.plan;
                let value = if setting == Setting::Automation {
                    switched(plan.on).to_owned()
                } else {
                    let mut bots = plan.steps.iter().map(|step| &step.agent_id);
                    let first = bots.next().ok_or_else(gone)?;
                    if bots.any(|bot| bot != first) {
                        return Err(CoreError::Invalid(
                            "several bots act in it: it is changed on the screen",
                        ));
                    }
                    self.bot_name(first).await?
                };
                Current {
                    name: Some(plan.name),
                    ..Current::of(value)
                }
            }
            Setting::Flow => {
                let id: FlowId = id_of(target)?;
                let flows = self.store.flows(of.project.clone()).await?;
                match flows.into_iter().find(|flow| flow.id == id) {
                    Some(flow) => Current {
                        name: Some(flow.name),
                        ..Current::of(if flow.paused { PAUSED } else { "on" })
                    },
                    None => Current::of(REMOVED),
                }
            }
            Setting::Pin | Setting::Place => self.placed_now(setting, of, target).await?,
            Setting::TimeZone => {
                let fixed = self.store.person_time(of.person.clone()).await?.fixed;
                Current::of(fixed.unwrap_or_else(|| AUTO.to_owned()))
            }
            Setting::AtOnce => {
                let most = self.store.pace().await?.at_once;
                Current::of(most.map_or_else(|| AUTO.to_owned(), |most| most.to_string()))
            }
            Setting::PlanFirst => Current::of(switched(self.store.pace().await?.plan_first)),
            Setting::Learns => Current::of(switched(self.store.pace().await?.learns)),
            Setting::Pause => self.paused_now(&of.person, target).await?,
            Setting::Hide => {
                let id: AgentId = id_of(target)?;
                let hidden = self.store.arrangement(of.person.clone()).await?.hidden;
                Current {
                    name: Some(self.bot_name(&id).await?),
                    ..Current::of(switched(hidden.contains(&id.to_string())))
                }
            }
            Setting::Silence | Setting::RoutineSkip => self.quiet_now(setting, of, target).await?,
            Setting::NewBot
            | Setting::BotName
            | Setting::BotModel
            | Setting::BotEffort
            | Setting::BotTools => self.bot_now(setting, target).await?,
            Setting::Service => {
                let name = match target {
                    Some(target) => Some(self.service_name(target).await?),
                    None => None,
                };
                self.service_now(target, name).await?
            }
            Setting::AccountInUse => self.account_in_use(target).await?,
            Setting::LimitMonth | Setting::LimitDay | Setting::KeptPart | Setting::Reserve => {
                self.spending_now(setting).await?
            }
            Setting::Shortcuts => Current::of(switched(self.store.pace().await?.shortcuts)),
            Setting::RoadTime => {
                let minutes = self.store.road_minutes(of.person.clone()).await?;
                Current::of(minutes.map_or_else(|| "off".to_owned(), |one| one.to_string()))
            }
            Setting::Listed | Setting::Ticked | Setting::Reminded => {
                let id: ItemId = id_of(target)?;
                let item = self.store.item(Some(of.person.clone()), id).await;
                match item {
                    Ok(item) => Current {
                        name: Some(item.title),
                        ..Current::of(item.version.to_string())
                    },
                    Err(StoreError::NotFound(_)) => Current::of(REMOVED),
                    Err(error) => return Err(error.into()),
                }
            }
            Setting::Server => Current::of(self.told_server(&of.person).await?),
            Setting::Vps => {
                self.of_the_owner(&of.person).await?;
                Current::of(self.told_machines().await?)
            }
            _ => return Err(CoreError::Invalid("only the person does this")),
        })
    }

    /// Changes a setting to `value`, by the function of the screen. What a removal took away
    /// comes back from `kept`. Returns what to tell the browser, for what is of the device.
    pub(crate) async fn set(
        self: &Arc<Self>,
        setting: Setting,
        of: &Of,
        target: Option<&str>,
        value: &str,
        kept: Option<&Value>,
    ) -> Result<Option<Event>, CoreError> {
        let core = self.as_core();
        let person = of.person.clone();
        match setting {
            Setting::Theme | Setting::Language | Setting::Letters => {
                let browser = of.browser.clone().ok_or(APP_CLOSED)?;
                self.devices.look(&browser).ok_or(APP_CLOSED)?;
                let value = value.to_owned();
                self.devices.change(&browser, |look| match setting {
                    Setting::Theme => look.theme.clone_from(&value),
                    Setting::Language => look.language.clone_from(&value),
                    _ => look.letters.clone_from(&value),
                });
                return Ok(Some(Event::Appearance {
                    browser,
                    setting: setting.key(),
                    value,
                }));
            }
            // Undone, the whole choice comes back as it was; asked for, a scene is what stays.
            Setting::Background => {
                let choice = match kept {
                    Some(kept) => serde_json::from_value(kept.clone())
                        .map_err(|_| CoreError::Invalid("it cannot be given back"))?,
                    None => {
                        let mut choice = self.store.background(person.clone()).await?.choice;
                        choice.plain = value == "off";
                        if !choice.plain {
                            choice.scene = read::<Scene>(value)?;
                            choice.daily = false;
                        }
                        choice
                    }
                };
                core.set_background(person, choice).await?;
            }
            Setting::Mode => core.set_advanced(person, value == "complete").await?,
            Setting::Notices => {
                let (way, kind, mut kinds) = self.notice_kinds(target).await?;
                if let Some(on) = kind_in(&mut kinds, kind) {
                    *on = value == "on";
                }
                core.set_notice_kinds(way, kinds).await?;
            }
            Setting::NoticeText => core.set_notice_text(value == "on").await?,
            Setting::Quiet => {
                let quiet = self.quiet_of(&person, value, kept).await?;
                core.set_quiet(person, quiet).await?;
            }
            Setting::Manner | Setting::Length | Setting::CallsMe => {
                let mut persona: Persona = self.store.persona(person.clone()).await?;
                match setting {
                    Setting::Manner => persona.manner = read::<Manner>(value)?,
                    Setting::Length => persona.length = read::<AnswerLength>(value)?,
                    _ => value.clone_into(&mut persona.calls_me),
                }
                core.set_persona(person, persona).await?;
            }
            setting if setting.of_a_routine() => {
                let Some(routine) = self.routine_of(of, target).await? else {
                    return self.put_back(Removable::Routine, kept).await.map(|()| None);
                };
                let mut plan = routine.plan;
                match setting {
                    Setting::Routine if value == REMOVED => {
                        core.remove_routine(plan.id, person).await?;
                        return Ok(None);
                    }
                    Setting::Routine => plan.on = value == "on",
                    Setting::RoutineBot => plan.agent_id = self.bot_named(&person, value).await?,
                    Setting::RoutineLimit => plan.rules.max_minutes = value.parse().ok(),
                    Setting::RoutineModel if value == THE_BOTS => plan.rules.model = None,
                    Setting::RoutineModel => {
                        if plan.flow_id.is_some() {
                            return Err(CoreError::Invalid(
                                "a flow runs by the bots of its steps, each on its own model",
                            ));
                        }
                        let (engine, model) = read_model(value)?;
                        // It goes on as hard as it was: the routine's level, or else the bot's.
                        let effort = match plan.rules.model.take() {
                            Some(own) => own.effort,
                            None => self.profile_of(plan.agent_id.clone()).await?.effort,
                        };
                        plan.rules.model = Some(RoutineModel {
                            engine,
                            model,
                            effort,
                        });
                    }
                    Setting::RoutineMissed => plan.rules.missed = read_missed(value)?,
                    Setting::RoutinePerDay => plan.rules.per_day = value.parse().ok(),
                    Setting::RoutineRemember => {
                        plan.rules.remember = value == "on";
                        plan.rules.only_news |= plan.rules.remember;
                    }
                    Setting::RoutineBots => {
                        let mut bots = Vec::new();
                        for name in value.split(',') {
                            bots.push(self.bot_named(&person, name).await?);
                        }
                        if !bots.is_empty() {
                            plan.agent_id = bots.remove(0);
                            plan.rules.also = bots;
                        }
                    }
                    _ => match (setting, &mut plan.when) {
                        (Setting::RoutineTime, When::Clock { at, .. }) => value.clone_into(at),
                        (Setting::RoutineDays, When::Clock { days, .. }) => *days = days_of(value),
                        (Setting::RoutineDays, When::Every { from, days, .. })
                            if from.is_some() =>
                        {
                            *days = days_of(value);
                        }
                        (Setting::RoutineWindow, When::Every { from, to, days, .. }) => {
                            match value.split_once('-') {
                                Some((start, end)) => {
                                    *from = Some(start.to_owned());
                                    *to = Some(end.to_owned());
                                }
                                None => {
                                    *from = None;
                                    *to = None;
                                    days.clear();
                                }
                            }
                        }
                        _ => {
                            return Err(CoreError::Invalid("this routine does not run at an hour"));
                        }
                    },
                }
                core.save_routine(of.project.clone(), plan, person).await?;
            }
            Setting::Automation | Setting::AutomationBot => {
                let id: AutomationId = id_of(target)?;
                let all = self.store.automations(person.clone()).await?;
                let Some(automation) = all.into_iter().find(|one| one.plan.id == id) else {
                    return self
                        .put_back(Removable::Automation, kept)
                        .await
                        .map(|()| None);
                };
                if setting == Setting::AutomationBot {
                    let bot = self.bot_named(&person, value).await?;
                    let mut plan = automation.plan;
                    for step in &mut plan.steps {
                        step.agent_id = bot.clone();
                    }
                    core.save_automation(automation.project_id, plan, person)
                        .await?;
                } else if value == REMOVED {
                    core.remove_automation(person, id).await?;
                } else {
                    core.set_automation(person, id, value == "on").await?;
                }
            }
            Setting::Flow => {
                let id: FlowId = id_of(target)?;
                if value == REMOVED {
                    core.remove_flow(id, person).await?;
                } else {
                    // One that was removed comes back first.
                    let flows = self.store.flows(of.project.clone()).await?;
                    if !flows.iter().any(|flow| flow.id == id) {
                        self.put_back(Removable::Flow, kept).await?;
                    }
                    core.pause_flow(id, value == PAUSED).await?;
                }
            }
            Setting::Pause => self.set_paused(of, target, value, kept).await?,
            Setting::Hide => {
                core.hide(person, vec![id_of(target)?], value == "on")
                    .await?;
            }
            Setting::Pin | Setting::Place => {
                self.move_placed(setting, of, target, value, kept).await?;
            }
            Setting::TimeZone => {
                let zone = (value != AUTO).then(|| value.to_owned());
                core.set_time_zone(person, zone).await?;
            }
            Setting::AtOnce | Setting::PlanFirst | Setting::Learns | Setting::Shortcuts => {
                let mut pace = self.store.pace().await?;
                match setting {
                    Setting::AtOnce => pace.at_once = value.parse().ok(),
                    Setting::PlanFirst => pace.plan_first = value == "on",
                    Setting::Shortcuts => pace.shortcuts = value == "on",
                    _ => pace.learns = value == "on",
                }
                core.set_pace(pace).await?;
            }
            Setting::Silence | Setting::RoutineSkip => {
                self.set_quiet_until(setting, of, target, value).await?;
            }
            Setting::NewBot
            | Setting::BotName
            | Setting::BotModel
            | Setting::BotEffort
            | Setting::BotTools => self.set_bot(of, setting, target, value, kept).await?,
            Setting::Service => self.set_service(target, value, kept).await?,
            Setting::RoadTime => {
                self.store
                    .set_road_minutes(person, value.parse().ok())
                    .await?;
            }
            Setting::AccountInUse => {
                let (id, _) = self.account_named(target, value).await?;
                core.use_account(id).await?;
            }
            Setting::LimitMonth | Setting::LimitDay | Setting::KeptPart | Setting::Reserve => {
                self.set_spending(setting, value).await?;
            }
            Setting::Listed | Setting::Ticked | Setting::Reminded => {
                core.undo_item(person, id_of(target)?).await?;
            }
            _ => return Err(CoreError::Invalid("only the person does this")),
        }
        Ok(None)
    }

    /// The bots a pause is asked of: the one named, or everyone at work that `person` changes.
    async fn pausable(
        &self,
        person: &PersonId,
        target: Option<&str>,
    ) -> Result<Vec<Agent>, CoreError> {
        let one: Option<AgentId> = target
            .filter(|target| *target != ALL_BOTS)
            .and_then(|target| target.parse().ok());
        let (agents, limits) = tokio::try_join!(
            self.store.agents(),
            self.store.bot_limits(Some(person.clone()))
        )?;
        Ok(agents
            .into_iter()
            .filter(|agent| !agent.removed && one.as_ref().is_none_or(|one| agent.id == *one))
            .filter(|agent| {
                !limits.unused.contains(&agent.id) && !limits.use_only.contains(&agent.id)
            })
            .collect())
    }

    /// On when all of them are paused. What is kept are the hours of those which were.
    async fn paused_now(
        &self,
        person: &PersonId,
        target: Option<&str>,
    ) -> Result<Current, CoreError> {
        let bots = self.pausable(person, target).await?;
        let held: Vec<_> = bots
            .iter()
            .filter_map(|bot| Some((bot.id.clone(), bot.paused_until.filter(|at| *at > now())?)))
            .collect();
        let name = match bots.as_slice() {
            [bot] if target != Some(ALL_BOTS) => Some(bot.profile.name.clone()),
            _ => None,
        };
        Ok(Current {
            value: switched(!bots.is_empty() && held.len() == bots.len()).to_owned(),
            name,
            kept: Some(json!(held)),
        })
    }

    /// Pauses until tomorrow morning or lets go on. Giving a change back, `kept` says until when
    /// each one was paused.
    async fn set_paused(
        self: &Arc<Self>,
        of: &Of,
        target: Option<&str>,
        value: &str,
        kept: Option<&Value>,
    ) -> Result<(), CoreError> {
        let core = self.as_core();
        let held: Option<Vec<(AgentId, i64)>> =
            kept.and_then(|kept| serde_json::from_value(kept.clone()).ok());
        let bots = self.pausable(&of.person, target).await?;
        let ids = bots.into_iter().map(|bot| bot.id);
        if value == "on" && held.is_none() {
            let until = self.tomorrow_morning(&of.person).await?;
            return core.pause(ids.collect(), Some(until)).await;
        }
        let held = held.unwrap_or_default();
        let free = ids.filter(|id| held.iter().all(|(kept, _)| kept != id));
        core.pause(free.collect(), None).await?;
        for (id, until) in held {
            if until > now() {
                core.pause(vec![id], Some(until)).await?;
            }
        }
        Ok(())
    }

    /// Seven in the morning of the next day where the person is.
    async fn tomorrow_morning(&self, person: &PersonId) -> Result<i64, CoreError> {
        let zone = self.zone_of(Some(person.clone())).await?.0;
        let today = Timestamp::now().to_zoned_datetime(zone.clone()).date();
        let morning = today.tomorrow().ok().map(|day| day.at(7, 0, 0, 0));
        morning
            .and_then(|morning| instant(&zone, morning))
            .ok_or(CoreError::Invalid("that hour does not exist there"))
    }

    /// The quiet hours `value` asks for, keeping the days there were.
    async fn quiet_of(
        &self,
        person: &PersonId,
        value: &str,
        kept: Option<&Value>,
    ) -> Result<Quiet, CoreError> {
        let before: Option<Quiet> = kept.and_then(|kept| serde_json::from_value(kept.clone()).ok());
        // Giving back what there was takes it whole.
        if let Some(before) = before
            .as_ref()
            .filter(|before| hours(Some(before)) == value)
        {
            return Ok(before.clone());
        }
        let now = self.store.person_time(person.clone()).await?.quiet;
        let zone = self.zone_of(Some(person.clone())).await?.1;
        let (from, to, days) = match value.split_once('-') {
            Some((from, to)) => {
                let days = now
                    .or(before)
                    .map_or(EVERY_DAY.to_vec(), |quiet| quiet.days);
                (from.to_owned(), to.to_owned(), days)
            }
            // No day left ends them.
            None => {
                let (from, to) = now.map_or_else(
                    || ("22:00".to_owned(), "07:00".to_owned()),
                    |quiet| (quiet.from, quiet.to),
                );
                (from, to, Vec::new())
            }
        };
        Ok(Quiet {
            from,
            to,
            zone,
            days,
        })
    }

    pub(crate) async fn bot_named(
        &self,
        person: &PersonId,
        name: &str,
    ) -> Result<AgentId, CoreError> {
        let name = name.trim().to_lowercase();
        let agents = self.team_of(Some(person.clone())).await?;
        agents
            .into_iter()
            .find(|agent| !agent.removed && agent.profile.name.to_lowercase() == name)
            .map(|agent| agent.id)
            .ok_or(CoreError::Invalid(
                "there is no bot by that name: use the names of the team",
            ))
    }

    async fn put_back(&self, of: Removable, kept: Option<&Value>) -> Result<(), CoreError> {
        let kept = kept.ok_or(CoreError::Invalid("what was removed was not kept"))?;
        self.store.put_back(of, kept.clone()).await?;
        self.rescheduled.notify_one();
        self.tell(match of {
            Removable::Routine => Event::Routines,
            Removable::Automation => Event::Automations,
            Removable::Flow => Event::Flows,
        });
        Ok(())
    }
}

fn read<T: serde::de::DeserializeOwned>(value: &str) -> Result<T, CoreError> {
    serde_json::from_value(value.into())
        .map_err(|_| CoreError::Invalid("it does not take this value"))
}
