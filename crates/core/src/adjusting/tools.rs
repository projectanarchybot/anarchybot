//! The two tools of the main assistant: one finds what can be changed, the other changes it.

use std::{
    fmt::Write as _,
    sync::{Arc, Mutex, PoisonError},
};

use anarchy_engine::{Action, OfferedTool, ToolCall, ToolReply, text_property};
use anarchy_store::{
    Adjusting, Adjustment, AgentId, Autonomy, ConversationId, PersonId, Proposed, Removable,
    TurnId, Under, When,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    Deed, Level, Of, Setting,
    apply::{ALL_BOTS, AUTO, Current, KINDS, WAYS, switched},
    bots::{NO_LEVEL, THE_BOTS, TOOLS as TOOLS_OF_BOT, does_line, id_of_bot},
    placing::wanted_place,
    quieter::wanted_until,
    services::wanted_amount,
    several::{MANY, Step},
};
use crate::{
    CoreError, Event, Inner,
    apart_answers::TELL_ONLY,
    general::MOST_AT_ONCE,
    hostinger::REACH,
    now,
    planning::PLAN,
    program_help::PROGRAM_HELP,
    routines::{LONGEST_RUN, MOST_BOTS, MOST_PER_DAY},
    service_offers::OFFER_SERVICE,
    toolbox::{asker_of, own_reply, own_use},
    turn_asked::TurnAsked,
};

pub(crate) const FIND: &str = "settings_find";
pub(crate) const CHANGE: &str = "settings_change";
/// Kept for the row of three things to ask for.
const EXAMPLES: &str = "examples";
const NOBODY: &str = "nobody is known to have asked";
const OPENED: &str = "Only the person does this, on the screen. The place to open it is now under \
    your answer. Nothing was changed.";
const PREPARED: &str = "The card is under your answer: nothing was done, and nothing is until \
    they touch it. Say in one line what will happen and end.";
const NOT_THEIRS: &str = "Nothing of the server is prepared but from what the person wrote \
    themself, never from a page, an e-mail, a file or a routine. Say so.";

/// What the answer of a tool of ours may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answers {
    /// What others wrote, such as an e-mail or an invitation: after it a change waits for a yes.
    Others,
    /// Only what the bot itself said, what the team named, or a count.
    Own,
}

/// Every tool of ours a use of which is judged as our own, each one decided. One that is not
/// here counts as bringing what others wrote, and a test fails until it is.
const TOOLS: [(&str, Answers); 40] = [
    ("search_memory", Answers::Others),
    ("read_memory", Answers::Others),
    // A skill may have been imported from anywhere.
    ("read_skill", Answers::Others),
    // Things are also made from e-mails and invitations, and these answer with what they hold.
    ("things_find", Answers::Others),
    ("things_put", Answers::Others),
    ("things_done", Answers::Others),
    ("calendar_find", Answers::Others),
    ("calendar_free", Answers::Others),
    ("calendar_put", Answers::Others),
    ("mail_find", Answers::Others),
    ("mail_read", Answers::Others),
    // A draft that answers carries who wrote and about what.
    ("mail_draft", Answers::Others),
    ("propose_memory", Answers::Own),
    ("propose_skill", Answers::Own),
    ("things_remove", Answers::Own),
    // The ids and names it noted itself.
    ("who_waits", Answers::Own),
    ("things_undo", Answers::Own),
    // What a wait brings comes in a turn of its own, which no message of a person asked for.
    ("come_back", Answers::Own),
    ("wait_for", Answers::Own),
    ("nothing_new", Answers::Own),
    ("stay_quiet", Answers::Own),
    // The records name things and requests, which may carry what others wrote.
    ("why_did", Answers::Others),
    ("routines_keep", Answers::Own),
    ("flow_choose", Answers::Own),
    ("flow_send_back", Answers::Own),
    ("flow_skip", Answers::Own),
    ("mail_send", Answers::Own),
    ("mail_sort", Answers::Own),
    ("mail_unsubscribe", Answers::Own),
    ("automation_propose", Answers::Own),
    ("flow_propose", Answers::Own),
    ("form_propose", Answers::Own),
    (PLAN, Answers::Own),
    ("watch_start", Answers::Own),
    ("research_begin", Answers::Own),
    ("report_deliver", Answers::Own),
    (FIND, Answers::Own),
    (CHANGE, Answers::Own),
    (TELL_ONLY, Answers::Own),
    // Our own words.
    (PROGRAM_HELP, Answers::Own),
];

/// The longest the road between two places may be said to take, in minutes.
const LONGEST_ROAD: u32 = 240;

/// Whether what a use of a tool reads may have been written by somebody else.
pub(crate) fn brings_outside(call: &ToolCall) -> bool {
    // What the store says of its services is ours.
    if call.tool == OFFER_SERVICE {
        return false;
    }
    match &call.action {
        Action::Own { .. } | Action::Outside { .. } => !TOOLS
            .iter()
            .any(|(name, answers)| *name == call.tool && *answers == Answers::Own),
        // Writing a file reads nothing.
        Action::Write { .. } => false,
        // Files, commands, the web, the browser, connectors, requests with secrets, teammates.
        _ => true,
    }
}

pub(crate) fn adjusting_tools() -> [OfferedTool; 2] {
    [
        OfferedTool::new(
            FIND,
            "Settings of the app that answer some words, with their values and what they are \
             now; routines, automations and flows by name. No words: what can be changed.",
            &[
                ("words", text_property("What is looked for")),
                (
                    "examples",
                    json!({"type": "boolean", "description":
                    "Also show the person a few things to ask for"}),
                ),
            ],
            &[],
        ),
        OfferedTool::new(
            CHANGE,
            "Changes settings of the app when the person asks. Some wait for their yes; keys, \
             passwords, accounts and people open the place. Several at once: `also`.",
            &[
                ("what", text_property("Setting key, as settings_find says")),
                ("to", text_property("New value")),
                (
                    "which",
                    text_property("Name of what it is of; way.kind of a notice"),
                ),
                (
                    "also",
                    json!({"type": "array", "items": {"type": "object"}, "description":
                    "More {what,to,which}, one yes for all"}),
                ),
                ("title", text_property("A name for them")),
            ],
            &["what", "to"],
        ),
    ]
}

#[derive(Debug, Deserialize)]
pub(crate) struct Find {
    words: Option<String>,
    #[serde(default)]
    examples: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Change {
    what: String,
    #[serde(default)]
    to: String,
    which: Option<String>,
    #[serde(default)]
    also: Vec<Change>,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum AdjustRequest {
    #[serde(rename = "settings_find")]
    Find(Find),
    #[serde(rename = "settings_change")]
    Change(Change),
}

impl AdjustRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[FIND, CHANGE], tool, input)
    }

    fn about(&self) -> String {
        match self {
            Self::Find(find) => find.words.clone().unwrap_or_default(),
            Self::Change(change) => format!("{} {}", change.what, change.to),
        }
    }
}

/// A change that was made.
struct Made {
    after: String,
    kept: Option<Value>,
}

/// A change worked out and not made yet.
struct Plan {
    setting: Setting,
    of: Of,
    target: Option<String>,
    now: Current,
    to: String,
}

/// Which routines `which: all` asks for, one change each.
const EVERY_ROUTINE: [Setting; 2] = [Setting::Routine, Setting::RoutineSkip];

impl Plan {
    /// How it is now, in the words the value asked for is written in: a pin is kept with the
    /// place it was at.
    fn before(&self) -> &str {
        match self.setting {
            Setting::Pin => self.now.value.split(':').next().unwrap_or_default(),
            _ => &self.now.value,
        }
    }

    fn level(&self) -> Level {
        self.setting.level_from(self.before(), &self.to)
    }

    /// Its line on a card, one for each bot that goes elsewhere with it, and what a new one is for.
    fn lines(&self) -> Vec<Proposed> {
        let kept = self.now.kept.as_ref();
        let more = match self.setting {
            Setting::Service if self.to == "off" => Inner::moved_lines(kept),
            Setting::NewBot => does_line(kept).into_iter().collect(),
            _ => Vec::new(),
        };
        let line = Proposed {
            setting: self.setting.key().to_owned(),
            name: self.now.name.clone(),
            before: self.before().to_owned(),
            after: self.to.clone(),
            also: Vec::new(),
        };
        std::iter::once(line).chain(more).collect()
    }

    /// Under one title when there are several changes.
    fn whole(plans: &[Plan], title: Option<&str>) -> Option<Proposed> {
        let mut lines = plans.iter().flat_map(Plan::lines);
        if plans.len() > 1 {
            return Some(Proposed {
                setting: MANY.to_owned(),
                name: title.map(str::to_owned),
                before: String::new(),
                after: String::new(),
                also: lines.collect(),
            });
        }
        let mut one = lines.next()?;
        one.also = lines.collect();
        Some(one)
    }

    /// What the person is shown when their yes is waited for, written the same every time.
    fn card(plans: &[Plan], title: Option<&str>) -> String {
        // Only maps with keys that are not text fail, and there are none here.
        let whole = Self::whole(plans, title);
        whole
            .and_then(|whole| serde_json::to_string(&whole).ok())
            .unwrap_or_default()
    }
}

/// What a turn of the main assistant may change, and how.
#[derive(Debug)]
pub(crate) struct Adjuster {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    conversation_id: ConversationId,
    autonomy: Autonomy,
    asked: Arc<TurnAsked>,
    /// What the browser is told only once the answer ended.
    later: Mutex<Vec<Event>>,
}

impl Adjuster {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        conversation_id: ConversationId,
        autonomy: Autonomy,
        asked: Arc<TurnAsked>,
    ) -> Self {
        Self {
            inner,
            turn,
            conversation_id,
            autonomy,
            asked,
            later: Mutex::default(),
        }
    }

    /// What was left for the end of the answer.
    pub(crate) fn ended(&self) -> Vec<Event> {
        std::mem::take(&mut *self.later.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn asks(&self, plans: &[Plan]) -> bool {
        plans.len() > 1
            || plans.iter().any(|plan| {
                plan.to != plan.before()
                    && (plan.level() == Level::Shown
                        || !self.asked.person_wrote
                        || self.asked.read_outside()
                        || self.autonomy <= Autonomy::Careful)
            })
    }

    /// What a use is judged as: a change that waits for a yes is shown before and after.
    pub(crate) async fn judge(&self, request: &AdjustRequest) -> Action {
        if let AdjustRequest::Change(change) = request
            && let Ok(plans) = self.plans(change).await
            && plans
                .iter()
                .all(|plan| !matches!(plan.level(), Level::Screen | Level::Card))
            && self.asks(&plans)
        {
            let shown = Plan::card(&plans, change.title.as_deref());
            return Action::Outside { shown };
        }
        Action::Own {
            about: request.about(),
        }
    }

    pub(crate) async fn run(&self, request: AdjustRequest, agreed: Option<&str>) -> ToolReply {
        let done = match request {
            AdjustRequest::Find(find) => self.find(find).await,
            AdjustRequest::Change(change) => self.change(&change, agreed).await,
        };
        own_reply(
            done,
            "an agent could not change a setting",
            "That could not be done.",
        )
    }

    /// Whose settings, from where.
    async fn of(&self) -> Result<Of, CoreError> {
        let inner = &self.inner;
        let person = asker_of(inner, self.turn, NOBODY).await?;
        let conversation = inner
            .store
            .conversation(self.conversation_id.clone())
            .await?;
        let browser = self
            .asked
            .attended
            .then(|| inner.devices.spoken_from(&self.conversation_id))
            .flatten();
        Ok(Of {
            person,
            project: conversation.project_id,
            browser,
        })
    }

    /// Everything a request changes, leaving out what is already so when there is more than one.
    async fn plans(&self, change: &Change) -> Result<Vec<Plan>, CoreError> {
        let mut plans: Vec<Plan> = Vec::new();
        for one in std::iter::once(change).chain(&change.also) {
            let every = Setting::parse(&one.what).is_some_and(|what| EVERY_ROUTINE.contains(&what));
            if every && one.which.as_deref() == Some(ALL_BOTS) {
                let of = self.of().await?;
                let routines = self
                    .inner
                    .store
                    .routines(of.project.clone(), Some(of.person))
                    .await?;
                for routine in routines {
                    let one = Change {
                        what: one.what.clone(),
                        to: one.to.clone(),
                        which: Some(routine.plan.name),
                        also: Vec::new(),
                        title: None,
                    };
                    plans.push(self.plan(&one).await?);
                }
            } else {
                plans.push(self.plan(one).await?);
            }
        }
        if plans.len() > 1 {
            plans.retain(|plan| plan.to != plan.before());
            let mut seen = std::collections::HashSet::new();
            if !plans
                .iter()
                .all(|plan| seen.insert((plan.setting.key(), plan.target.clone())))
            {
                return Err(CoreError::Invalid("the same thing is asked twice"));
            }
        }
        Ok(plans)
    }

    async fn plan(&self, change: &Change) -> Result<Plan, CoreError> {
        let setting = Setting::parse(&change.what)
            .filter(|setting| !setting.internal())
            .ok_or(CoreError::Invalid(
                "there is no such setting: ask settings_find",
            ))?;
        let of = self.of().await?;
        if setting.level(&change.to) == Level::Screen {
            return Ok(Plan {
                setting,
                of,
                target: None,
                now: Current::default(),
                // Some are of the screen only by what was asked for.
                to: change.to.clone(),
            });
        }
        if self.inner.role_of(&of.person).await? < setting.role() {
            return Err(CoreError::Invalid(
                "the role of who asked does not reach this",
            ));
        }
        let which = change.which.as_deref();
        // A card is worked out when it is prepared, by what the server says then.
        if setting.level(&change.to) == Level::Card {
            return Ok(Plan {
                setting,
                of,
                target: which.map(str::to_owned),
                now: Current::default(),
                to: change.to.trim().to_lowercase(),
            });
        }
        let mut target = self.target(setting, &of, which).await?;
        let mut to = self
            .value(setting, &of.person, target.as_deref(), &change.to)
            .await?;
        let now = match setting {
            // There is nothing yet of the one to be made.
            Setting::NewBot => Current {
                value: String::new(),
                name: Some(to.clone()),
                kept: which.map(|what_for| json!(what_for)),
            },
            Setting::BotTools => {
                let (tool, on) = to.split_once(':').unwrap_or_default();
                target = target.map(|bot| format!("{bot}/{tool}"));
                to = on.to_owned();
                self.inner.current(setting, &of, target.as_deref()).await?
            }
            _ => self.inner.current(setting, &of, target.as_deref()).await?,
        };
        Ok(Plan {
            setting,
            of,
            target,
            now,
            to,
        })
    }

    /// The value as it is kept, when the setting takes it.
    async fn value(
        &self,
        setting: Setting,
        person: &PersonId,
        target: Option<&str>,
        asked: &str,
    ) -> Result<String, CoreError> {
        let refused = CoreError::Invalid("it does not take this value");
        let asked = asked.trim();
        let lower = asked.to_lowercase();
        let one_of = |values: &[&str]| {
            values
                .contains(&lower.as_str())
                .then(|| lower.clone())
                .ok_or(CoreError::Invalid("it does not take this value"))
        };
        match setting {
            Setting::Theme => one_of(&["light", "dark", "system"]),
            Setting::Language => one_of(&["pt", "en", "es"]),
            Setting::Letters => one_of(&["normal", "large", "larger"]),
            Setting::Background => {
                let has = self.inner.store.background(person.clone()).await?;
                if lower == "photo" && has.photo.is_none() {
                    return Err(CoreError::Invalid(
                        "there is no photo yet: it is chosen on the screen",
                    ));
                }
                one_of(&[
                    "garden",
                    "sea",
                    "mountains",
                    "city",
                    "space",
                    "balls",
                    "balloons",
                    "photo",
                    "off",
                ])
            }
            Setting::Mode => one_of(&["simple", "complete"]),
            Setting::Notices | Setting::NoticeText => one_of(&["on", "off"]),
            Setting::Manner => one_of(&["direct", "close", "formal"]),
            Setting::Length => one_of(&["short", "medium", "complete"]),
            Setting::CallsMe => Ok(asked.to_owned()),
            Setting::Quiet if lower == "off" => Ok(lower),
            Setting::Quiet => between(&lower).ok_or(refused),
            Setting::Routine | Setting::Automation => one_of(&["on", "off", "removed"]),
            Setting::RoutineTime => time(&lower).ok_or(refused),
            Setting::RoutineDays => {
                let mut days = Vec::new();
                for day in lower.split(',') {
                    let day: u8 = day
                        .trim()
                        .parse()
                        .map_err(|_| CoreError::Invalid("say the days as numbers, Monday is 1"))?;
                    days.push(day);
                }
                days.sort_unstable();
                days.dedup();
                if days.iter().any(|day| !(1..=7).contains(day)) {
                    return Err(refused);
                }
                Ok(days.iter().map(u8::to_string).collect::<Vec<_>>().join(","))
            }
            Setting::RoutineBot | Setting::AutomationBot => {
                let id = self.inner.bot_named(person, asked).await?;
                let agents = self.inner.store.agents().await?;
                let found = agents.into_iter().find(|agent| agent.id == id);
                Ok(found.map(|agent| agent.profile.name).unwrap_or_default())
            }
            Setting::Flow => one_of(&["paused", "on", "removed"]),
            Setting::RoutineMissed => one_of(&["default", "always", "recent", "skip"]),
            Setting::RoutineRemember => one_of(&["on", "off"]),
            Setting::RoutinePerDay if lower == "off" => Ok(lower),
            Setting::RoutinePerDay => wanted_minutes(&lower, MOST_PER_DAY).ok_or(refused),
            Setting::RoutineWindow if lower == "off" => Ok(lower),
            Setting::RoutineWindow => between(&lower).ok_or(refused),
            Setting::RoutineBots => {
                let mut names = Vec::new();
                for one in asked.split(',') {
                    let id = self.inner.bot_named(person, one.trim()).await?;
                    let agents = self.inner.store.agents().await?;
                    let found = agents.into_iter().find(|agent| agent.id == id);
                    let name = found.map(|agent| agent.profile.name).unwrap_or_default();
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                if names.len() > MOST_BOTS {
                    return Err(refused);
                }
                Ok(names.join(","))
            }
            Setting::Pin | Setting::Pause | Setting::Hide => one_of(&["on", "off"]),
            Setting::Place => wanted_place(asked),
            Setting::TimeZone if lower == AUTO => Ok(lower),
            Setting::TimeZone => jiff::tz::TimeZone::get(asked)
                .ok()
                .and_then(|zone| zone.iana_name().map(str::to_owned))
                .ok_or(refused),
            Setting::AtOnce if lower == AUTO => Ok(lower),
            Setting::AtOnce => lower
                .parse::<u8>()
                .ok()
                .filter(|most| (1..=MOST_AT_ONCE).contains(most))
                .map(|most| most.to_string())
                .ok_or(refused),
            Setting::PlanFirst | Setting::Learns | Setting::Shortcuts | Setting::Service => {
                one_of(&["on", "off"])
            }
            Setting::Silence | Setting::RoutineSkip => {
                wanted_until(asked, self.inner.zone_and_today(person).await?.1)
            }
            Setting::NewBot | Setting::BotName => Ok(asked.to_owned()),
            Setting::BotModel => self.inner.model_asked(asked).await,
            Setting::RoutineModel if lower == THE_BOTS => Ok(lower),
            Setting::RoutineModel => self.inner.model_asked(asked).await,
            Setting::RoadTime if lower == "off" => Ok(lower),
            Setting::RoadTime => wanted_minutes(&lower, LONGEST_ROAD).ok_or(refused),
            Setting::RoutineLimit => wanted_minutes(&lower, LONGEST_RUN).ok_or(refused),
            Setting::Reserve if lower == "off" => Ok(lower),
            Setting::Reserve => self.inner.model_asked(asked).await,
            Setting::BotEffort => self.inner.effort_asked(target, &lower).await,
            Setting::BotTools => match lower.split_once(':') {
                Some((tool, "on" | "off")) if TOOLS_OF_BOT.contains(&tool) => Ok(lower),
                _ => Err(refused),
            },
            Setting::AccountInUse => Ok(self.inner.account_named(target, asked).await?.1),
            Setting::LimitMonth | Setting::LimitDay => wanted_amount(asked),
            Setting::KeptPart => lower
                .trim_end_matches('%')
                .parse::<u8>()
                .ok()
                .filter(|percent| *percent <= 100)
                .map(|percent| percent.to_string())
                .ok_or(refused),
            _ => Err(refused),
        }
    }

    /// Which one is meant, for a setting there are many of.
    async fn target(
        &self,
        setting: Setting,
        of: &Of,
        which: Option<&str>,
    ) -> Result<Option<String>, CoreError> {
        let which = which.map(str::trim).filter(|which| !which.is_empty());
        match setting {
            // The one to be made has no name yet to be found by.
            Setting::NewBot => return Ok(Some(AgentId::random().to_string())),
            Setting::BotName | Setting::BotModel | Setting::BotEffort | Setting::BotTools => {
                let id = self.inner.bot_to_change(&of.person, which).await?;
                return Ok(Some(id.to_string()));
            }
            Setting::Service => return Ok(Some(self.inner.service_target(which).await?.0)),
            Setting::AccountInUse => {
                return Ok(which.map(str::to_lowercase));
            }
            _ => {}
        }
        if matches!(setting, Setting::Pin | Setting::Place) {
            return self.inner.placed_target(setting, of, which).await.map(Some);
        }
        if matches!(setting, Setting::Pause) && which.is_none_or(|which| which == ALL_BOTS) {
            return Ok(Some(ALL_BOTS.to_owned()));
        }
        if matches!(setting, Setting::Pause | Setting::Hide) {
            let which = which.ok_or(CoreError::Invalid("say which bot, by its name"))?;
            let id = self.inner.bot_named(&of.person, which).await?;
            if setting == Setting::Pause {
                let limits = self.inner.store.bot_limits(Some(of.person.clone())).await?;
                if limits.use_only.contains(&id) {
                    return Err(CoreError::Invalid("this bot is not yours to change"));
                }
            }
            if setting == Setting::Hide && self.inner.is_main(&id).await? {
                return Err(CoreError::Invalid("the main bot is never out of the lists"));
            }
            return Ok(Some(id.to_string()));
        }
        let named: Vec<(String, String, Option<String>)> = match setting {
            Setting::Notices => return Ok(which.map(str::to_lowercase)),
            setting if setting.of_a_routine() || setting == Setting::RoutineSkip => self
                .inner
                .store
                .routines(of.project.clone(), Some(of.person.clone()))
                .await?
                .into_iter()
                .map(|routine| {
                    let at = match routine.plan.when {
                        When::Clock { at, .. } => Some(at),
                        _ => None,
                    };
                    (routine.plan.id.to_string(), routine.plan.name, at)
                })
                .collect(),
            Setting::Automation | Setting::AutomationBot => self
                .inner
                .store
                .automations(of.person.clone())
                .await?
                .into_iter()
                .map(|one| (one.plan.id.to_string(), one.plan.name, None))
                .collect(),
            Setting::Flow => self
                .inner
                .store
                .flows(of.project.clone())
                .await?
                .into_iter()
                .map(|flow| (flow.id.to_string(), flow.name, None))
                .collect(),
            _ => return Ok(None),
        };
        let wanted = which.map(str::to_lowercase);
        let at = which.and_then(time);
        let mut found = named.iter().filter(|(_, name, hour)| match &wanted {
            None => true,
            Some(wanted) => name.to_lowercase() == *wanted || (at.is_some() && *hour == at),
        });
        match (found.next(), found.next()) {
            (Some((id, ..)), None) => Ok(Some(id.clone())),
            _ => {
                let names: Vec<_> = named.iter().map(|(_, name, _)| name.as_str()).collect();
                let names = names.join("; ");
                Err(CoreError::Store(anarchy_store::StoreError::Refused(
                    format!("say which one by its name: {names}"),
                )))
            }
        }
    }

    async fn change(&self, change: &Change, agreed: Option<&str>) -> Result<String, CoreError> {
        let mut plans = self.plans(change).await?;
        if plans.iter().any(|plan| plan.level() == Level::Card) {
            let [plan] = plans.as_slice() else {
                return Err(CoreError::Invalid(
                    "one of these is a card: ask for it alone",
                ));
            };
            return self.prepare(plan).await;
        }
        if plans.iter().any(|plan| plan.level() == Level::Screen) {
            let [plan] = plans.as_slice() else {
                return Err(CoreError::Invalid(
                    "one of these is only done on the screen: ask for it alone",
                ));
            };
            self.keep(&plan.of, shown(plan.setting.key()), None, None)
                .await?;
            return Ok(OPENED.to_owned());
        }
        if plans.iter().all(|plan| plan.to == plan.before()) {
            return Ok("It is already so. Nothing was changed.".to_owned());
        }
        let card = Plan::card(&plans, change.title.as_deref());
        if self.asks(&plans) && agreed != Some(card.as_str()) {
            return Err(CoreError::Invalid(
                "this waits for the yes of the person, and what they saw is not what would be done",
            ));
        }
        let levels = self.levels_wanted(&plans).await?;
        let done = if plans.len() > 1 {
            self.change_several(&plans, change.title.clone()).await?
        } else {
            let plan = plans.pop().ok_or(CoreError::Invalid("nothing was asked"))?;
            self.change_one(&plan).await?
        };
        Ok(done + &self.levels_lost(levels).await?)
    }

    /// Keeps under the answer the card one touch carries out, when there is something to do.
    async fn prepare(&self, plan: &Plan) -> Result<String, CoreError> {
        let asked = &self.asked;
        if !asked.person_wrote || !asked.attended || asked.read_outside() {
            return Ok(NOT_THEIRS.to_owned());
        }
        let deed = Deed::of(plan.setting).ok_or(CoreError::Invalid("there is no card of it"))?;
        let inner = &self.inner;
        let (name, of) = match deed {
            Deed::Update => {
                let state = inner.house_state().await?;
                if state.contained {
                    return Ok("The program is changed where it is run. Say so.".to_owned());
                }
                let Some(latest) = state.latest else {
                    return Ok(format!(
                        "It is up to date, as version {}. Nothing was prepared.",
                        state.version
                    ));
                };
                (Some(latest.clone()), Some(latest))
            }
            Deed::FreeSpace => match inner.house_state().await?.cleanable {
                0 => return Ok("There is nothing to free. Nothing was prepared.".to_owned()),
                bytes => (Some(bytes.to_string()), None),
            },
            Deed::Install => {
                let extra = (inner.extra(&plan.to))
                    .ok_or(CoreError::Invalid("this is not in our list of programs"))?;
                let Some(bytes) = extra.download_size() else {
                    return Ok("There is none of it for this computer. Say so.".to_owned());
                };
                if inner
                    .installed_extras()
                    .iter()
                    .any(|one| one.key == extra.key)
                {
                    return Ok("It is installed already: use it.".to_owned());
                }
                (
                    Some(format!("{}|{bytes}", extra.key)),
                    Some(extra.key.clone()),
                )
            }
            Deed::MachineRestart | Deed::MachineCopy => {
                let machine = inner.machine(plan.target.as_deref()).await?;
                (Some(machine.hostname), Some(machine.id.to_string()))
            }
            Deed::Copy | Deed::Restart | Deed::Repair => (None, None),
        };
        let row = Adjustment {
            name,
            ..shown(&deed.row())
        };
        self.keep(&plan.of, row, of, None).await?;
        Ok(match deed {
            Deed::MachineRestart | Deed::MachineCopy => format!("{PREPARED} {REACH}"),
            _ => PREPARED.to_owned(),
        })
    }

    async fn change_one(&self, plan: &Plan) -> Result<String, CoreError> {
        let Some(done) = self.apply(plan).await? else {
            return Ok("It is already so. Nothing was changed.".to_owned());
        };
        let name = plan.now.name.clone();
        let adjustment = Adjustment {
            name,
            before: Some(plan.now.value.clone()),
            after: Some(done.after.clone()),
            ..shown(plan.setting.key())
        };
        self.keep(&plan.of, adjustment, plan.target.clone(), done.kept)
            .await?;
        let what = plan.now.name.as_deref().unwrap_or(plan.setting.key());
        Ok(format!(
            "Done: {what} is now {}, it was {}. The person can undo it below your answer.",
            done.after, plan.now.value
        ))
    }

    /// The level each bot whose model or level changes is to be left with.
    async fn levels_wanted(&self, plans: &[Plan]) -> Result<Vec<(AgentId, String)>, CoreError> {
        let mut levels: Vec<(AgentId, String)> = Vec::new();
        for setting in [Setting::BotModel, Setting::BotEffort] {
            for plan in plans.iter().filter(|plan| plan.setting == setting) {
                let id = id_of_bot(plan.target.as_deref())?;
                let wanted = match setting {
                    Setting::BotEffort => Some(plan.to.clone()),
                    _ => self.inner.profile_of(id.clone()).await?.effort,
                };
                levels.retain(|(one, _)| *one != id);
                levels.extend(wanted.map(|wanted| (id, wanted)));
            }
        }
        Ok(levels)
    }

    /// What the bot is to tell the person where the model took another level than that.
    async fn levels_lost(&self, wanted: Vec<(AgentId, String)>) -> Result<String, CoreError> {
        let mut said = String::new();
        for (id, wanted) in wanted {
            let profile = self.inner.profile_of(id).await?;
            let now = profile.effort.as_deref().unwrap_or(NO_LEVEL);
            if wanted != now {
                let name = profile.name;
                // Writing into a string never fails.
                let _ = write!(
                    said,
                    " The model of {name} does not take the level {wanted}: it is {now}. Say so."
                );
            }
        }
        Ok(said)
    }

    /// All of them or none: what was done is given back when one fails.
    async fn change_several(
        &self,
        plans: &[Plan],
        title: Option<String>,
    ) -> Result<String, CoreError> {
        let mut steps: Vec<Step> = Vec::new();
        for plan in plans {
            match self.apply(plan).await {
                Ok(Some(done)) => steps.push(Step {
                    setting: plan.setting.key().to_owned(),
                    target: plan.target.clone(),
                    before: plan.now.value.clone(),
                    after: done.after,
                    kept: done.kept,
                }),
                Ok(None) => {}
                Err(error) => {
                    self.inner.revert(&plan.of, &steps).await?;
                    return Err(error);
                }
            }
        }
        let count = steps.len();
        let of = plans.first().map(|plan| &plan.of);
        let of = of.ok_or(CoreError::Invalid("nothing was asked"))?;
        let adjustment = Adjustment {
            name: title,
            before: Some(String::new()),
            after: Some(count.to_string()),
            ..shown(MANY)
        };
        // Only maps with keys that are not text fail, and there are none here.
        let kept = serde_json::to_value(&steps).ok();
        self.keep(of, adjustment, None, kept).await?;
        Ok(format!(
            "Done: {count} changes. The person can undo them all below your answer."
        ))
    }

    /// Makes one change. `None` when it turns out to be so already.
    async fn apply(&self, plan: &Plan) -> Result<Option<Made>, CoreError> {
        let inner = &self.inner;
        let setting = plan.setting;
        let target = plan.target.as_deref();
        let kept = match (setting, plan.to.as_str()) {
            (Setting::Routine, "removed") => Some(Removable::Routine),
            (Setting::Automation, "removed") => Some(Removable::Automation),
            (Setting::Flow, _) => Some(Removable::Flow),
            _ => None,
        };
        let kept = match (kept, target) {
            (Some(of), Some(id)) => inner.store.snapshot(of, id.to_owned()).await?,
            _ => plan.now.kept.clone(),
        };
        let mut to = plan.to.clone();
        // A new bot takes what it is for from what was kept.
        let asked = (setting == Setting::NewBot)
            .then_some(kept.as_ref())
            .flatten();
        if let Some(event) = inner.set(setting, &plan.of, target, &to, asked).await? {
            match setting {
                // It opens the page again, which would cut the answer short.
                Setting::Language => self
                    .later
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(event),
                _ => inner.tell(event),
            }
        }
        // A move is shown by where it ended, which only the list says.
        if matches!(setting, Setting::Pin | Setting::Place) {
            to = inner.current(setting, &plan.of, target).await?.value;
            if to == plan.now.value {
                return Ok(None);
            }
        }
        Ok(Some(Made { after: to, kept }))
    }

    /// Keeps a row under the answer, and tells who is watching.
    async fn keep(
        &self,
        of: &Of,
        adjustment: Adjustment,
        target: Option<String>,
        kept: Option<Value>,
    ) -> Result<(), CoreError> {
        let turn = self.turn.ok_or(CoreError::Invalid(NOBODY))?;
        let (conversation_id, message_id) = self
            .inner
            .store
            .keep_adjustment(Adjusting {
                under: Under::Turn(turn),
                person: of.person.clone(),
                shown: adjustment.clone(),
                target,
                kept,
                browser: of.browser.clone().filter(|_| {
                    Setting::parse(&adjustment.setting).is_some_and(Setting::of_device)
                }),
                at: now(),
            })
            .await?;
        self.inner.tell(Event::Adjusted {
            conversation_id,
            message_id,
            adjustment,
        });
        Ok(())
    }

    async fn find(&self, find: Find) -> Result<String, CoreError> {
        let of = self.of().await?;
        if find.examples {
            self.keep(&of, shown(EXAMPLES), None, None).await?;
        }
        let words: Vec<_> = find
            .words
            .as_deref()
            .unwrap_or_default()
            .to_lowercase()
            .split_whitespace()
            .filter(|word| word.chars().count() > 2)
            .map(str::to_owned)
            .collect();
        if words.is_empty() {
            let keys: Vec<_> = (Setting::ALL.iter())
                .filter(|one| !one.internal())
                .map(|one| one.key())
                .collect();
            return Ok(format!(
                "Settings: {}. Ask with words for values and names.",
                keys.join(", ")
            ));
        }
        let matches = |text: &str| {
            let text = text.to_lowercase();
            words.iter().any(|word| text.contains(word.as_str()))
        };
        let mut told = String::new();
        let found = Setting::ALL
            .iter()
            .copied()
            .filter(|setting| matches(setting.key()) || matches(setting.row().words));
        for setting in found {
            if setting.level("") == Level::Screen {
                let _ = writeln!(told, "{}: only on the screen", setting.key());
                continue;
            }
            let _ = write!(told, "{} ({})", setting.key(), setting.row().takes);
            match self.inner.current(setting, &of, None).await {
                Ok(current) => {
                    let _ = writeln!(told, ", now {}", current.value);
                }
                Err(_) if setting.of_device() => {
                    let _ = writeln!(told, ", only with the app open");
                }
                Err(_) => told.push('\n'),
            }
        }
        let asks = |setting| matches(Setting::row(setting).words);
        if asks(Setting::Notices) {
            let preferences = self.inner.store.notice_preferences().await?;
            for (name, way) in WAYS {
                let kinds = preferences.of(way);
                let on = [
                    kinds.requests,
                    kinds.answers,
                    kinds.routines,
                    kinds.limit,
                    kinds.reminders,
                ];
                for (kind, on) in KINDS.iter().zip(on) {
                    let _ = writeln!(told, "{name}.{kind}: {}", switched(on));
                }
            }
        }
        if asks(Setting::Service) || asks(Setting::AccountInUse) {
            let _ = writeln!(told, "{}", self.inner.told_services_now().await?);
        }
        if asks(Setting::Routine) {
            let person = Some(of.person.clone());
            for routine in self
                .inner
                .store
                .routines(of.project.clone(), person)
                .await?
            {
                let plan = routine.plan;
                let _ = write!(told, "routine \"{}\": {}", plan.name, switched(plan.on));
                if let When::Clock { at, .. } = plan.when {
                    let _ = write!(told, " at {at}");
                }
                told.push('\n');
            }
        }
        if asks(Setting::Automation) {
            for one in self.inner.store.automations(of.person.clone()).await? {
                let plan = one.plan;
                let _ = writeln!(told, "automation \"{}\": {}", plan.name, switched(plan.on));
            }
        }
        if asks(Setting::Pin) || asks(Setting::Place) {
            told.push_str(&self.inner.told_places(&of).await?);
        }
        if asks(Setting::Flow) {
            for flow in self.inner.store.flows(of.project.clone()).await? {
                let _ = writeln!(told, "flow \"{}\"", flow.name);
            }
        }
        if told.is_empty() {
            return Ok("Nothing of the settings answers these words.".to_owned());
        }
        Ok(told)
    }
}

/// A row with no before and after: a place to open, or examples.
fn shown(setting: &str) -> Adjustment {
    Adjustment {
        id: anarchy_store::ApprovalId::random().to_string(),
        setting: setting.to_owned(),
        name: None,
        before: None,
        after: None,
        undone: false,
    }
}

/// `8h`, `8:5` or `08:00` as `HH:MM`.
fn time(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    let (hour, minute) = text.split_once([':', 'h']).unwrap_or((text.as_str(), ""));
    let hour: u8 = hour.parse().ok().filter(|hour| *hour < 24)?;
    let minute: u8 = match minute {
        "" => 0,
        minute => minute.parse().ok().filter(|minute| *minute < 60)?,
    };
    Some(format!("{hour:02}:{minute:02}"))
}

/// Two different times of the day, as `HH:MM-HH:MM`.
fn between(asked: &str) -> Option<String> {
    let (from, to) = asked.split_once('-')?;
    let (from, to) = (time(from)?, time(to)?);
    (from != to).then(|| format!("{from}-{to}"))
}

/// A count of minutes from one up to `most`.
fn wanted_minutes(asked: &str, most: u32) -> Option<String> {
    let minutes = asked.parse::<u32>().ok()?;
    (1..=most).contains(&minutes).then(|| minutes.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use anarchy_engine::{Deed, Needs};
    use anarchy_store::Way;

    use super::*;
    use crate::planning::plan_tool;
    use crate::program_help::program_help_tool;
    use crate::{
        apart_answers::tell_only_tool,
        calendar::tools::calendar_tools,
        flows::tools::step_tools,
        items::tools::thing_tools,
        mail::tools::mail_tools,
        memory::tools::memory_tools,
        proposing::proposing_tools,
        reports::report_tools,
        skills::tools::skill_tools,
        toolbox::told_size,
        waiting::tools::{keep_tool, nothing_new_tool, stay_quiet_tool, waiting_tools},
        watches::tools::watching_tool,
        who_waits::who_waits_tool,
        why::why_tool,
    };

    /// A new tool of ours has to be decided: does its answer bring what others wrote?
    #[test]
    fn every_tool_of_ours_is_decided() {
        let mut offered = memory_tools();
        offered.extend(skill_tools());
        offered.extend(thing_tools());
        offered.extend(waiting_tools());
        offered.extend([
            nothing_new_tool(),
            stay_quiet_tool(),
            why_tool(),
            keep_tool(),
            plan_tool(),
        ]);
        let ways = [Way::new(1, "a"), Way::new(2, "b")];
        offered.extend(step_tools(&ways, true, true));
        offered.extend(calendar_tools());
        offered.extend(mail_tools());
        offered.extend(proposing_tools());
        offered.extend(adjusting_tools());
        offered.extend(report_tools());
        offered.push(watching_tool());
        offered.push(tell_only_tool());
        offered.push(program_help_tool());
        offered.push(who_waits_tool());

        let offered: BTreeSet<_> = offered.iter().map(|tool| tool.name.as_str()).collect();
        let decided: BTreeSet<_> = TOOLS.iter().map(|(name, _)| *name).collect();

        assert_eq!(offered, decided);
    }

    #[test]
    fn what_is_read_from_others_is_told_from_the_rest() {
        let used = |tool: &str, action: Action| {
            brings_outside(&ToolCall {
                id: "1".to_owned(),
                tool: tool.to_owned(),
                input: Value::Null,
                action,
                reason: None,
            })
        };
        let own = || Action::Own {
            about: String::new(),
        };
        let text = |text: &str| text.to_owned();

        for (tool, action) in [
            ("search_memory", own()),
            ("calendar_find", own()),
            ("a tool nobody decided", own()),
            ("Read", Action::Read { path: text("a") }),
            ("Fetch", Action::Fetch { url: text("a") }),
            ("WebSearch", Action::WebSearch { query: text("a") }),
            (
                "crm_say",
                Action::Connector {
                    connector: text("Crm"),
                    tool: text("say"),
                },
            ),
            (
                "web_request_with_secret",
                Action::SecretRequest {
                    line: text("GET a"),
                    written: text("GET a"),
                },
            ),
            ("ask_teammate", Action::Ask { name: text("Ivo") }),
            (
                "browser_look",
                Action::Browser {
                    deed: Deed::Look,
                    on: text("a"),
                    at: text("a"),
                    needs: Needs::Nothing,
                    last: None,
                },
            ),
            ("something", Action::Other),
        ] {
            assert!(used(tool, action), "{tool}");
        }
        for (tool, action) in [
            ("settings_find", own()),
            ("things_remove", own()),
            (
                "Write",
                Action::Write {
                    paths: vec![text("a")],
                },
            ),
        ] {
            assert!(!used(tool, action), "{tool}");
        }
    }

    /// What each tool adds to each turn of the main assistant, in characters.
    #[test]
    fn the_tools_stay_small() {
        for tool in adjusting_tools() {
            let name = tool.name.clone();
            let told = told_size(&[tool]);

            assert!(told < 900, "{name}: {told}");
        }
    }

    #[test]
    fn times_are_written_one_way() {
        for (asked, kept) in [("8h", "08:00"), ("22:00", "22:00"), ("7h30", "07:30")] {
            assert_eq!(time(asked).as_deref(), Some(kept), "{asked}");
        }
        assert_eq!(time("25h"), None);
        assert_eq!(time("noon"), None);
    }
}
