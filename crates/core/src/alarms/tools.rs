//! The tools by which a bot sets, lists and takes away the alarms of the phone of whoever asked.
//! A new alarm goes to the phone used last, and to the next when that one says nothing. Which there
//! are, and taking one away, is asked of every phone at once.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{BrowserId, PersonId, TurnId};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::JoinSet;

use super::{Alarm, AlarmAnswer, AlarmAsk, AlarmProblem, LONGEST_LABEL};
use crate::{
    CoreError, Inner,
    toolbox::{asker_of, own_reply, own_use},
};

const SET: &str = "alarm_set";
pub(crate) const LIST: &str = "alarm_list";
const REMOVE: &str = "alarm_remove";
const NAMES: [&str; 3] = [SET, LIST, REMOVE];
/// Phones asked for a new alarm, one after the other.
const MOST_TRIED: usize = 3;
const MOST_MINUTES: u32 = 7 * 24 * 60;

const NO_PHONE: &str = "The person has no phone with the app linked. Nothing was done: offer a \
    reminder with things_put instead.";
const SILENT: &str = "No phone of the person answered: it may be off, without network, or the app \
    closed with its notices off. Say so, and offer a reminder with things_put instead. Do not try \
    again unless they ask. If it was set and only the answer was lost, alarm_list shows it.";

pub(crate) fn alarm_tools() -> [OfferedTool; 3] {
    [
        OfferedTool::new(
            SET,
            "Sets an alarm or a timer that rings on the phone of the person, also with the app \
             closed. Give `at` or `minutes`. For something that only has to be told, use a \
             reminder (things_put).",
            &[
                (
                    "at",
                    text_property("HH:MM (the next one) or YYYY-MM-DDTHH:MM, the phone's time"),
                ),
                (
                    "minutes",
                    json!({"type": "integer", "description": "A timer of so long"}),
                ),
                ("label", text_property("What it is for, in few words")),
            ],
            &[],
        ),
        OfferedTool::new(
            LIST,
            "The alarms and timers that were set this way on the phones of the person, with ids.",
            &[],
            &[],
        ),
        OfferedTool::new(
            REMOVE,
            "Takes one of those alarms or timers off the phone.",
            &[("id", text_property("As alarm_list gives it"))],
            &["id"],
        ),
    ]
}

#[derive(Debug, Deserialize)]
#[serde(tag = "name", content = "arguments")]
pub(crate) enum AlarmRequest {
    #[serde(rename = "alarm_set")]
    Set {
        at: Option<String>,
        minutes: Option<u32>,
        #[serde(default)]
        label: String,
    },
    #[serde(rename = "alarm_list")]
    List {},
    #[serde(rename = "alarm_remove")]
    Remove { id: String },
}

impl AlarmRequest {
    /// `None` when the tool is not one of these.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        let request = own_use::<Self>(&NAMES, tool, input)?;
        Some(request.and_then(Self::checked))
    }

    fn checked(self) -> Result<Self, String> {
        if let Self::Set { at, minutes, .. } = &self {
            match (at, minutes) {
                (Some(at), None) if is_time(at) => {}
                (None, Some(1..=MOST_MINUTES)) => {}
                (Some(_), None) => {
                    return Err("`at` is HH:MM or YYYY-MM-DDTHH:MM".to_owned());
                }
                (None, Some(_)) => {
                    return Err(format!("`minutes` is from 1 to {MOST_MINUTES}"));
                }
                _ => return Err("give one of `at` and `minutes`".to_owned()),
            }
        }
        Ok(self)
    }

    /// What it is about, for the policy and the history.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Set {
                at: Some(at),
                label,
                ..
            } => format!("{label} {at}").trim().to_owned(),
            Self::Set { label, minutes, .. } => {
                format!("{label} {} min", minutes.unwrap_or_default())
                    .trim()
                    .to_owned()
            }
            Self::List {} | Self::Remove { .. } => String::new(),
        }
    }
}

/// `HH:MM` or `YYYY-MM-DDTHH:MM`.
fn is_time(text: &str) -> bool {
    match text.split_once('T') {
        Some((day, time)) => day.parse::<jiff::civil::Date>().is_ok() && is_clock(time),
        None => is_clock(text),
    }
}

fn is_clock(text: &str) -> bool {
    text.len() == 5 && text.parse::<jiff::civil::Time>().is_ok()
}

/// What the tools of one turn reach the phones with.
#[derive(Debug)]
pub(crate) struct Clocks {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
}

impl Clocks {
    pub(crate) fn new(inner: Arc<Inner>, turn: Option<TurnId>) -> Self {
        Self { inner, turn }
    }

    pub(crate) async fn run(&self, request: AlarmRequest) -> ToolReply {
        let done = self.done(request).await;
        own_reply(
            done,
            "a use of the alarms",
            "The phone could not be reached.",
        )
    }

    async fn done(&self, request: AlarmRequest) -> Result<String, CoreError> {
        let nobody = "an alarm is only set for who asked";
        let person = asker_of(&self.inner, self.turn, nobody).await?;
        let phones = self.inner.phones_of(&person).await?;
        if phones.is_empty() {
            return Ok(NO_PHONE.to_owned());
        }
        Ok(match request {
            AlarmRequest::Set { at, minutes, label } => {
                let label = label.chars().take(LONGEST_LABEL).collect();
                let ask = AlarmAsk::Set { at, minutes, label };
                self.set(&person, phones, ask).await
            }
            AlarmRequest::List {} => listed(self.every(&person, phones, &AlarmAsk::List).await),
            AlarmRequest::Remove { id } => {
                let ask = AlarmAsk::Remove { alarm: id };
                removed(self.every(&person, phones, &ask).await)
            }
        })
    }

    async fn set(&self, person: &PersonId, phones: Vec<BrowserId>, ask: AlarmAsk) -> String {
        for (tried, phone) in phones.into_iter().take(MOST_TRIED).enumerate() {
            let Some(answer) = self.inner.ask_phone(person, phone, ask.clone()).await else {
                continue;
            };
            if let Some(problem) = answer.problem {
                return refusal(problem).to_owned();
            }
            let Some(alarm) = answer.alarms.first() else {
                return "The phone says it was done.".to_owned();
            };
            let other = match tried {
                0 => "",
                _ => " The phone used last did not answer, so it is on another of theirs: say so.",
            };
            return format!(
                "Set on the phone for {}: {}. It rings even with the app closed.{other}",
                alarm.when,
                line(alarm)
            );
        }
        SILENT.to_owned()
    }

    /// The same asked of each phone at once. Those that said nothing are left out.
    async fn every(
        &self,
        person: &PersonId,
        phones: Vec<BrowserId>,
        ask: &AlarmAsk,
    ) -> (usize, Vec<AlarmAnswer>) {
        let asked = phones.len();
        let mut waits = JoinSet::new();
        for phone in phones {
            let (inner, person, ask) = (Arc::clone(&self.inner), person.clone(), ask.clone());
            waits.spawn(async move { inner.ask_phone(&person, phone, ask).await });
        }
        let mut answers = Vec::new();
        while let Some(done) = waits.join_next().await {
            if let Ok(Some(answer)) = done {
                answers.push(answer);
            }
        }
        (asked - answers.len(), answers)
    }
}

fn line(alarm: &Alarm) -> String {
    let label = match alarm.label.as_str() {
        "" => "no label",
        label => label,
    };
    format!("{label} (id {})", alarm.id)
}

fn listed((silent, answers): (usize, Vec<AlarmAnswer>)) -> String {
    if answers.is_empty() {
        return SILENT.to_owned();
    }
    let mut told: String = answers
        .iter()
        .flat_map(|answer| &answer.alarms)
        .map(|alarm| format!("{} {}\n", alarm.when, line(alarm)))
        .collect();
    if told.is_empty() {
        told = "No alarm set this way is on the phone.\n".to_owned();
    }
    if silent > 0 {
        told.push_str("Another phone of theirs did not answer, so there may be more: say so.");
    }
    told
}

fn removed((silent, answers): (usize, Vec<AlarmAnswer>)) -> String {
    if let Some(alarm) = answers
        .iter()
        .filter(|answer| answer.problem.is_none())
        .find_map(|answer| answer.alarms.first())
    {
        return format!("Taken away: {} {}.", alarm.when, line(alarm));
    }
    match silent {
        0 => refusal(AlarmProblem::Missing).to_owned(),
        _ => SILENT.to_owned(),
    }
}

fn refusal(problem: AlarmProblem) -> &'static str {
    match problem {
        AlarmProblem::Permission => {
            "Nothing was set: the phone does not let the app set alarms yet. A notice on the phone \
             leads to where it is allowed; after that it can be tried again. Say so."
        }
        AlarmProblem::Notices => {
            "Nothing was set: the notices of the app are off on the phone, so it could not ring. \
             The person turns them on in the settings of the app. Say so."
        }
        AlarmProblem::Past => {
            "Nothing was set: that time already passed. Ask which time they mean."
        }
        AlarmProblem::Missing => "There is no alarm with that id. Ask alarm_list which there are.",
        AlarmProblem::Full => {
            "Nothing was set: the phone keeps as many alarms as it takes. Take one away first."
        }
        AlarmProblem::Invalid => "Nothing was set: the phone did not understand the time.",
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use serde_json::json;

    use super::{AlarmRequest, alarm_tools};
    use crate::toolbox::told_size;

    #[test]
    fn a_time_is_one_of_two_shapes_and_only_one_way_of_saying_it_is_taken() -> Result<()> {
        let parse = |input| AlarmRequest::parse("alarm_set", &input).is_some_and(|one| one.is_ok());
        for good in [
            json!({"at": "07:30"}),
            json!({"at": "2026-12-25T07:30", "label": "x"}),
            json!({"minutes": 1}),
        ] {
            ensure!(parse(good.clone()), "{good}");
        }
        for bad in [
            json!({}),
            json!({"at": "7:30"}),
            json!({"at": "25:00"}),
            json!({"at": "07:30", "minutes": 3}),
            json!({"minutes": 0}),
            json!({"minutes": 100_000}),
        ] {
            ensure!(!parse(bad.clone()), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn the_tools_add_little_to_a_turn() -> Result<()> {
        let size = told_size(&alarm_tools());
        ensure!(size <= 1_200, "{size}");
        Ok(())
    }
}
