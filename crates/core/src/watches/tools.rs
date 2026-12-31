//! The tool by which a bot proposes to watch something. The person is shown what it would do, on
//! the card of every request, and it begins only after their yes.

use std::{fmt::Write as _, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    AgentId, Check, ConversationId, Language, Place, Price, RoutineId, RoutinePlan, Rules, TurnId,
    Watch, WatchKind, When,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::money_of;
use crate::{
    CoreError, Inner,
    toolbox::{asker_of, own_reply},
};

const NAME: &str = "watch_start";
const NOBODY: &str = "nobody is known to have asked";

pub(crate) fn watching_tool() -> OfferedTool {
    OfferedTool::new(
        NAME,
        "Proposes to watch something and tell the person only when it changes: a price or a part \
         of a page, or news of what they like. The person is asked first. Code reads the page, so \
         looking costs nothing.",
        &[
            ("name", json!({"type": "string"})),
            (
                "kind",
                json!({"type": "string", "enum": ["price", "page", "news"]}),
            ),
            (
                "task",
                text_property("What to tell them when it changes, or what news to bring"),
            ),
            ("address", text_property("The page; not for news")),
            (
                "look_for",
                text_property("Words on the page near what matters"),
            ),
            (
                "below",
                json!({"type": "number", "description": "Tell only under this price"}),
            ),
            ("currency", text_property("Of `below`, as BRL")),
            (
                "subject",
                text_property("How a sentence about it begins: The ticket"),
            ),
            (
                "detail",
                text_property("What tells it apart, in a few words"),
            ),
            ("every_hours", json!({"type": "integer"})),
            ("at", text_property("Or once a day, at HH:MM")),
        ],
        &["name", "kind", "task"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct WatchRequest {
    name: String,
    kind: WatchKind,
    task: String,
    address: Option<String>,
    look_for: Option<String>,
    below: Option<f64>,
    currency: Option<String>,
    subject: Option<String>,
    detail: Option<String>,
    every_hours: Option<u32>,
    at: Option<String>,
}

impl WatchRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        // One tool and one shape: nothing to tell apart by its name.
        let parsed = || Self::deserialize(input).map_err(|error| error.to_string());
        (tool == NAME).then(parsed)
    }

    pub(crate) fn about(&self) -> String {
        self.name.clone()
    }

    /// The page looked at by code. News are searched by the bot.
    pub(crate) fn address(&self) -> Option<&str> {
        self.address
            .as_deref()
            .filter(|_| self.kind != WatchKind::News)
    }

    fn below(&self) -> Option<Price> {
        let cents = (self.below? * 100.0).round();
        // A price no page asks is refused with the rest of what cannot be kept.
        let cents = format!("{cents:.0}").parse().unwrap_or(0);
        let currency = self.currency.as_deref().unwrap_or("BRL");
        Some(Price {
            cents,
            currency: currency.to_ascii_uppercase(),
        })
    }

    fn when(&self) -> When {
        match self.every_hours {
            Some(hours) => When::every(hours.saturating_mul(60)),
            None => When::Clock {
                days: (1..=7).collect(),
                at: self.at.clone().unwrap_or_else(|| "09:00".to_owned()),
                month_day: None,
                month: None,
                also: Vec::new(),
            },
        }
    }

    /// What the person is shown when their yes is waited for, written the same every time.
    fn card(&self, language: Language) -> String {
        let words = match language {
            Language::Pt => [
                "Vigiar",
                "Página",
                "Procurar",
                "Avisar abaixo de",
                "A cada",
                "Todo dia às",
            ],
            Language::Es => [
                "Vigilar",
                "Página",
                "Buscar",
                "Avisar por debajo de",
                "Cada",
                "Todos los días a las",
            ],
            Language::En => [
                "Watch",
                "Page",
                "Look for",
                "Tell below",
                "Every",
                "Every day at",
            ],
        };
        let [watch, page, look_for, below, every, daily] = words;
        let mut card = format!("{watch}: {}\n{}", self.name, self.task);
        // Writing to a string never fails.
        if let Some(address) = &self.address {
            let _ = write!(card, "\n{page}: {address}");
        }
        if let Some(words) = &self.look_for {
            let _ = write!(card, "\n{look_for}: {words}");
        }
        if let Some(price) = self.below() {
            let _ = write!(card, "\n{below} {}", money_of(&price, language));
        }
        let _ = match self.when() {
            When::Every { minutes, .. } => write!(card, "\n{every} {} h", minutes / 60),
            When::Clock { at, .. } => write!(card, "\n{daily} {at}"),
            When::Call => Ok(()),
        };
        card
    }

    fn plan(&self, agent_id: AgentId, zone: String) -> RoutinePlan {
        let check = self.address().map(str::to_owned);
        RoutinePlan {
            id: RoutineId::random(),
            name: self.name.clone(),
            agent_id,
            flow_id: None,
            task: self.task.clone(),
            on: true,
            when: self.when(),
            zone,
            place: Place::Same,
            rules: Rules {
                model: None,
                max_minutes: None,
                until: None,
                only_news: true,
                check: check.map(|of| Check {
                    when: "page_changed".to_owned(),
                    of,
                }),
                watch: Some(Watch {
                    kind: self.kind,
                    look_for: self.look_for.clone(),
                    below: self.below(),
                    subject: self.subject.clone(),
                    detail: self.detail.clone(),
                }),
                ring: false,
                ..Rules::default()
            },
        }
    }
}

/// Where one turn proposes a watch from.
#[derive(Debug)]
pub(crate) struct Watcher {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    agent_id: AgentId,
    conversation_id: ConversationId,
}

impl Watcher {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        agent_id: AgentId,
        conversation_id: ConversationId,
    ) -> Self {
        Self {
            inner,
            turn,
            agent_id,
            conversation_id,
        }
    }

    /// What the person is shown. `None` when nobody is there to show it to.
    pub(crate) async fn would_start(&self, request: &WatchRequest) -> Option<String> {
        let person = asker_of(&self.inner, self.turn, NOBODY).await.ok()?;
        let language = self.inner.language_of(person).await.ok()?;
        Some(request.card(language))
    }

    /// `agreed` is what the person was shown and said yes to, without which nothing is watched.
    pub(crate) async fn run(&self, request: WatchRequest, agreed: Option<&str>) -> ToolReply {
        own_reply(
            self.start(request, agreed).await,
            "an agent could not start a watch",
            "It could not be watched.",
        )
    }

    async fn start(
        &self,
        request: WatchRequest,
        agreed: Option<&str>,
    ) -> Result<String, CoreError> {
        let inner = &self.inner;
        let person = asker_of(inner, self.turn, NOBODY).await?;
        let language = inner.language_of(person.clone()).await?;
        if agreed != Some(request.card(language).as_str()) {
            return Err(CoreError::Invalid("the person was not asked about this"));
        }
        let (_, zone) = inner.zone_of(Some(person.clone())).await?;
        let conversation = inner
            .store
            .conversation(self.conversation_id.clone())
            .await?;
        let plan = request.plan(self.agent_id.clone(), zone);
        inner
            .as_core()
            .save_routine(conversation.project_id, plan, person)
            .await?;
        Ok("It is being watched. You will be woken only when it changes.".to_owned())
    }
}
