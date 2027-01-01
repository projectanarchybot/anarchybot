//! Who was left waiting. A bot notes who heard "not yet" and, when what they await changes,
//! brings the message ready to each. Nothing leaves without the yes of the person whose
//! conversation it was, given to one request that holds all of them; the server then sends.
//!
//! No clock looks for changes and no model is woken for them: a bot reads who waits at the end of
//! a turn that is already going on, and a change the person makes is matched by code.

use std::{fmt::Write as _, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply};
use anarchy_store::{
    AgentId, Approval, ApprovalId, Ask, ConversationId, Exact, Language, MessageId, Named,
    NewWaiting, PersonId, StepKind, StoreError, TELL_WAITING, TurnId, WaitingId, WaitingWay,
    Weight, WhoIsWaiting,
};
use jiff::{Span, Timestamp};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Core, CoreError, Inner,
    items::schedule,
    log,
    mail::{DraftInput, mailbox},
    notices::Reached,
    now,
    prompt::{marked, one_line},
    toolbox::{asker_of, own_reply, own_use},
};

const WHO_WAITS: &str = "who_waits";
const LONGEST_WHO: usize = 80;
const LONGEST_WHAT: usize = 120;
/// Characters of one message.
const LONGEST_WORDS: usize = 1_000;
/// Days it is worth waiting when nothing says, and at most.
const USUAL_DAYS: i64 = 30;
const MOST_DAYS: i64 = 365;
/// Of those who wait, how many a turn is told of.
const MOST_TOLD: usize = 20;
const OTHERS_READ: &str = "others read this conversation: who waits is noted only in one the \
    person keeps to themselves";
const HELD: &str = "The person now reads each message and decides. Do not send them yourself, \
    and do not ask again.";

/// Said in less than 900 characters with its schema: a turn that is offered it pays for them.
pub(crate) fn who_waits_tool() -> OfferedTool {
    let text = json!({"type": "string"});
    let ids = json!({"type": "array", "items": {"type": "string"}});
    let noted = json!({"type": "array", "items": {"type": "object", "properties": {
        "who": text, "what": text, "until": text, "email": text, "thing": text,
    }, "required": ["who", "what"]}});
    let told = json!({"type": "array", "items": {"type": "object", "properties": {
        "id": text, "text": text,
    }, "required": ["id", "text"]}});
    OfferedTool::new(
        WHO_WAITS,
        "Who heard not yet (out of stock, taken, too dear, broken) and wants to know when that \
         changes. note them; until is YYYY-MM-DD, thing a thing id or table#row. When it changes, \
         tell: the person reads each text and only their yes sends it. changed says what did. \
         drop who no longer waits; stop who asked not to be written to.",
        &[
            ("note", noted),
            ("tell", told),
            ("changed", text),
            ("drop", ids.clone()),
            ("stop", ids),
        ],
        &[],
    )
    .rare()
}

#[derive(Debug, Deserialize)]
pub(crate) struct Noted {
    who: String,
    what: String,
    until: Option<String>,
    email: Option<String>,
    thing: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Told {
    id: WaitingId,
    text: String,
}

/// One use of the tool.
#[derive(Debug, Deserialize)]
pub(crate) enum WhoRequest {
    #[serde(rename = "who_waits")]
    Use {
        #[serde(default)]
        note: Vec<Noted>,
        #[serde(default)]
        tell: Vec<Told>,
        changed: Option<String>,
        #[serde(default)]
        drop: Vec<WaitingId>,
        #[serde(default)]
        stop: Vec<WaitingId>,
    },
}

impl WhoRequest {
    /// `None` for any other tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[WHO_WAITS], tool, input)
    }
}

/// Where the request that holds the messages appears.
struct Place {
    person: PersonId,
    agent_id: AgentId,
    conversation_id: ConversationId,
    turn: TurnId,
    message_id: MessageId,
}

struct Words {
    to: &'static str,
    chat: &'static str,
    by_hand: &'static str,
    news: &'static str,
    changed: &'static str,
    sent: &'static str,
    quiet: &'static str,
    closed: &'static str,
    failed: &'static str,
    send_yourself: &'static str,
}

const fn words(language: Language) -> Words {
    match language {
        Language::Pt => Words {
            to: "Para",
            chat: "conversa",
            by_hand: "mande você",
            news: "Oi, {who}! Tenho novidade sobre {what}.",
            changed: "Mudou o que era esperado",
            sent: "Enviei para",
            quiet: "Está no horário de silêncio, não enviei para",
            closed: "Passaram 24 horas e não consegui enviar para",
            failed: "Não consegui enviar para",
            send_yourself: "Mande você para",
        },
        Language::Es => Words {
            to: "Para",
            chat: "chat",
            by_hand: "envíalo tú",
            news: "¡Hola, {who}! Hay novedades sobre {what}.",
            changed: "Cambió lo que se esperaba",
            sent: "Envié a",
            quiet: "Es horario de silencio, no envié a",
            closed: "Pasaron 24 horas y no pude enviar a",
            failed: "No pude enviar a",
            send_yourself: "Envíalo tú a",
        },
        Language::En => Words {
            to: "To",
            chat: "chat",
            by_hand: "send it yourself",
            news: "Hi {who}! There is news about {what}.",
            changed: "What was awaited changed",
            sent: "Sent to",
            quiet: "It is quiet hours, not sent to",
            closed: "24 hours went by, so I could not send to",
            failed: "I could not send to",
            send_yourself: "Send it yourself to",
        },
    }
}

/// What the person reads before saying yes, and what goes to a chat as the request.
fn shown(rows: &[WhoIsWaiting], words: &Words) -> String {
    let mut shown = String::new();
    for one in rows {
        let way = match one.way {
            WaitingWay::Mail => &one.address,
            WaitingWay::Chat => words.chat,
            WaitingWay::Hand => words.by_hand,
        };
        // Writing to a string never fails.
        let _ = write!(
            shown,
            "{}{} {} ({way}):\n{}",
            if shown.is_empty() { "" } else { "\n\n" },
            words.to,
            one.who,
            one.words
        );
    }
    shown
}

fn short(text: &str, most: usize, why: &'static str) -> Result<String, CoreError> {
    let text = one_line(text);
    if text.is_empty() || text.chars().count() > most {
        return Err(CoreError::Invalid(why));
    }
    Ok(text)
}

fn message(text: &str) -> Result<String, CoreError> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > LONGEST_WORDS {
        return Err(CoreError::Invalid(
            "write each message in up to 1,000 characters",
        ));
    }
    Ok(text.to_owned())
}

/// What a turn is told of who waits, as data. Empty when nobody does.
pub(crate) fn waiting_note(waiting: &[WhoIsWaiting]) -> String {
    if waiting.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = waiting
        .iter()
        .take(MOST_TOLD)
        .map(|one| {
            let until = Timestamp::from_millisecond(one.until_at)
                .map(|at| at.strftime("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let thing = match one.linked.as_str() {
                "" => String::new(),
                linked => format!(" [{linked}]"),
            };
            format!("{} | {} | {}{thing} | {until}", one.id, one.who, one.what)
        })
        .collect();
    format!(
        "\n\nPeople waiting (id | who | what | until):\n{}\nIf something of this changed, \
         prepare the messages with who_waits tell.",
        marked(&lines.join("\n"))
    )
}

/// Where one turn of a bot notes who waits.
#[derive(Debug)]
pub(crate) struct Book {
    pub(crate) inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    pub(crate) turn: Option<TurnId>,
    pub(crate) agent_id: AgentId,
    pub(crate) conversation_id: ConversationId,
    /// The message of the answer being written.
    pub(crate) answer: MessageId,
}

impl Book {
    pub(crate) async fn run(&self, request: WhoRequest) -> ToolReply {
        own_reply(
            self.done(request).await,
            "an agent could not keep who waits",
            "Nothing was kept.",
        )
    }

    async fn done(&self, request: WhoRequest) -> Result<String, CoreError> {
        let WhoRequest::Use {
            note,
            tell,
            changed,
            drop,
            stop,
        } = request;
        let inner = &self.inner;
        let person = asker_of(inner, self.turn, "nobody in particular asks for it").await?;
        if !inner.keeps_alone(&self.conversation_id, &person).await? {
            return Err(StoreError::Refused(OTHERS_READ.to_owned()).into());
        }
        let turn = self.turn.ok_or(CoreError::Invalid("there is no turn"))?;
        for id in drop {
            inner.store.drop_left_waiting(person.clone(), id).await?;
        }
        for id in stop {
            inner.store.stop_writing(person.clone(), id).await?;
        }
        let mut said = Vec::new();
        for one in note {
            let who = one.who.clone();
            let new = self.noted(person.clone(), turn, one).await?;
            said.push(match inner.store.note_waiting(new, now()).await? {
                Some(id) => format!("Noted {id}: {who}."),
                None => format!("{who} asked not to be written to: not noted."),
            });
        }
        if !tell.is_empty() {
            let ids: Vec<WaitingId> = tell.iter().map(|one| one.id.clone()).collect();
            let free = inner
                .store
                .free_waiting(person.clone(), self.agent_id.clone(), ids, now());
            let mut rows = free.await?;
            if rows.is_empty() {
                return Err(CoreError::Invalid(
                    "none of these waits, or a request already holds them",
                ));
            }
            for row in &mut rows {
                if let Some(told) = tell.iter().find(|told| told.id == row.id) {
                    row.words = message(&told.text)?;
                }
            }
            let place = Place {
                person,
                agent_id: self.agent_id.clone(),
                conversation_id: self.conversation_id.clone(),
                turn,
                message_id: self.answer.clone(),
            };
            let why = changed.as_deref().map(one_line);
            inner.ask_to_tell(place, rows, why).await?;
            said.push(HELD.to_owned());
        }
        if said.is_empty() {
            said.push("Done.".to_owned());
        }
        Ok(said.join("\n"))
    }

    async fn noted(
        &self,
        person: PersonId,
        turn: TurnId,
        one: Noted,
    ) -> Result<NewWaiting, CoreError> {
        let who = short(&one.who, LONGEST_WHO, "say who waits, shortly")?;
        let what = short(&one.what, LONGEST_WHAT, "say what they await, in few words")?;
        let linked = one.thing.as_deref().map(str::trim).unwrap_or_default();
        if linked.len() > LONGEST_WHO {
            return Err(CoreError::Invalid("say the thing by its id"));
        }
        let (zone, _) = self.inner.zone_of(Some(person.clone())).await?;
        let today = Timestamp::now().to_zoned_datetime(zone.clone()).date();
        let usual = today.checked_add(Span::new().days(USUAL_DAYS));
        let day = one
            .until
            .unwrap_or_else(|| usual.map_or_else(|_| today.to_string(), |day| day.to_string()));
        let until_at = schedule::end_of(&zone, &day)
            .filter(|at| *at > now() && *at <= now() + (MOST_DAYS + 1) * 24 * 60 * 60 * 1000)
            .ok_or(CoreError::Invalid(
                "until is a day ahead as YYYY-MM-DD, at most a year from now",
            ))?;
        let (way, address) = match one.email.as_deref().map(str::trim) {
            Some(email) if !email.is_empty() => (WaitingWay::Mail, mailbox(email)?.address),
            _ => self.way_to(&person, &who).await?,
        };
        Ok(NewWaiting {
            person,
            agent_id: self.agent_id.clone(),
            conversation_id: self.conversation_id.clone(),
            turn,
            message_id: self.answer.clone(),
            who,
            way,
            address,
            what,
            linked: linked.to_owned(),
            until_at,
        })
    }

    /// The chat of a person of the house of that name, when there is one.
    async fn way_to(
        &self,
        person: &PersonId,
        who: &str,
    ) -> Result<(WaitingWay, String), CoreError> {
        let store = &self.inner.store;
        let targets = store.note_targets(person.clone(), self.agent_id.clone());
        let wanted = who.to_lowercase();
        let found = targets
            .await?
            .into_iter()
            .find(|(_, name)| name.to_lowercase() == wanted);
        if let Some((found, _)) = found
            && store.chats().await?.iter().any(|chat| chat.person == found)
        {
            return Ok((WaitingWay::Chat, found.to_string()));
        }
        Ok((WaitingWay::Hand, String::new()))
    }
}

impl Inner {
    /// Whether nobody but this person reads the conversation.
    pub(crate) async fn keeps_alone(
        &self,
        conversation_id: &ConversationId,
        person: &PersonId,
    ) -> Result<bool, CoreError> {
        let everybody = self.store.person_names().await?;
        let others = everybody
            .into_iter()
            .map(|one| one.id)
            .filter(|id| id != person)
            .collect();
        let thing = Named::Conversation(conversation_id.clone());
        Ok(self.store.seeing(thing, others).await?.is_empty())
    }

    /// Puts to the person the one request that holds the messages of `rows`.
    async fn ask_to_tell(
        &self,
        place: Place,
        rows: Vec<WhoIsWaiting>,
        why: Option<String>,
    ) -> Result<(), CoreError> {
        let language = self.language_of(place.person.clone()).await?;
        let at = now();
        let chosen = self.store.request_lasts(place.turn).await?;
        let usual = i64::try_from(self.approval_lifetime.as_millis()).unwrap_or(i64::MAX);
        let id = ApprovalId::random();
        let mut ids: Vec<&str> = rows.iter().map(|one| one.id.as_str()).collect();
        ids.sort_unstable();
        let exact = Exact {
            folder: String::new(),
            tool: TELL_WAITING.to_owned(),
            input: ids.join(" "),
        };
        let mut text = shown(&rows, &words(language));
        self.store.mask().hide(&mut text);
        let approval = Approval {
            id: id.clone(),
            kind: StepKind::Tool,
            target: TELL_WAITING.to_owned(),
            command: Some(text),
            reason: why.filter(|why| !why.is_empty()),
            expires_at: at.saturating_add(chosen.unwrap_or(usual)),
            change: None,
            answer: None,
            by: None,
            // Each time: a yes to these messages is no yes to any other.
            each_time: true,
            cost: None,
            proof: false,
            explained: Vec::new(),
            weight: Weight::Alone,
            why: None,
            worked: None,
            origin: None,
            coded: false,
        };
        let ask = Ask {
            message_id: place.message_id,
            conversation_id: place.conversation_id,
            agent_id: place.agent_id,
            turn: place.turn,
            exact,
            approval,
            picture: None,
            delegable: false,
            at,
        };
        let held = rows.into_iter().map(|one| (one.id, one.words)).collect();
        // Held before it is seen, so that the answer finds what it is of.
        self.store.hold_waiting(held, id).await?;
        if let Some(asked) = self.store.ask(ask).await? {
            self.tell_approval(asked).await;
            self.wake.notify_one();
        }
        Ok(())
    }

    /// The person changed a thing or a row: who awaits it has their message ready, by code.
    pub(crate) async fn changed_for_waiting(&self, linked: String) {
        if let Err(error) = self.ask_about(linked).await {
            log("could not bring who waits", &error);
        }
    }

    async fn ask_about(&self, linked: String) -> Result<(), CoreError> {
        let mut rows = self.store.waiting_on(linked, now()).await?;
        while let Some(first) = rows.first() {
            let place = Place {
                person: first.person.clone(),
                agent_id: first.agent_id.clone(),
                conversation_id: first.conversation_id.clone(),
                turn: first.turn,
                message_id: first.message_id.clone(),
            };
            let (mut of_these, rest): (Vec<_>, Vec<_>) = rows.into_iter().partition(|one| {
                one.person == place.person && one.conversation_id == place.conversation_id
            });
            rows = rest;
            if !self
                .keeps_alone(&place.conversation_id, &place.person)
                .await?
            {
                continue;
            }
            let words = words(self.language_of(place.person.clone()).await?);
            for one in &mut of_these {
                let news = words.news.replace("{who}", &one.who);
                one.words = news.replace("{what}", &one.what);
            }
            self.ask_to_tell(place, of_these, Some(words.changed.to_owned()))
                .await?;
        }
        Ok(())
    }

    /// Sends what the person said yes to and did not leave yet. The clock of the server does it,
    /// so that a yes given as it stopped still counts.
    pub(crate) async fn send_to_waiting(self: &Arc<Self>) -> Result<(), CoreError> {
        for card in self.store.agreed_waiting().await? {
            let rows = self.store.claim_waiting(card.clone(), now()).await?;
            if rows.is_empty() {
                continue;
            }
            let inner = Arc::clone(self);
            // Off the clock, which does not wait for a mail server.
            self.spawn(async move {
                if let Err(error) = inner.send_these(card, rows).await {
                    log("could not send to who waits", &error);
                }
            });
        }
        Ok(())
    }

    async fn send_these(
        self: Arc<Self>,
        card: ApprovalId,
        rows: Vec<WhoIsWaiting>,
    ) -> Result<(), CoreError> {
        let Some(first) = rows.first() else {
            return Ok(());
        };
        let (person, agent_id) = (first.person.clone(), first.agent_id.clone());
        let conversation_id = first.conversation_id.clone();
        let words = words(self.language_of(person.clone()).await?);
        let mut told = Vec::new();
        let mut worked = true;
        for one in rows {
            let outcome = match one.way {
                WaitingWay::Hand => {
                    told.push(format!(
                        "{} {}:\n{}",
                        words.send_yourself, one.who, one.words
                    ));
                    continue;
                }
                WaitingWay::Chat => match one.address.parse() {
                    Ok(to) => self.tell_person(&to, &one.words).await?,
                    Err(_) => Reached::NoWay,
                },
                WaitingWay::Mail => match self.mail_to(&person, &one).await {
                    Ok(true) => Reached::Sent,
                    Ok(false) => Reached::NoWay,
                    Err(error) => {
                        log("could not send an e-mail to who waits", &error);
                        Reached::NoWay
                    }
                },
            };
            let said = match outcome {
                Reached::Sent => words.sent,
                Reached::Quiet => words.quiet,
                Reached::Closed => words.closed,
                Reached::NoWay => words.failed,
            };
            told.push(format!("{said} {}.", one.who));
            if outcome != Reached::Sent {
                worked = false;
                self.store.wait_again(one.id).await?;
            }
        }
        self.action_ended(card, worked).await;
        let (message_id, at, text) = (MessageId::random(), now(), told.join("\n"));
        let said = self.store.bot_says(
            conversation_id.clone(),
            agent_id.clone(),
            message_id.clone(),
            text.clone(),
            at,
        );
        said.await?;
        self.tell_said(conversation_id, agent_id, message_id, at, text);
        Ok(())
    }

    /// Sends one message by the e-mail of the person. False when they stopped it, or have none.
    async fn mail_to(
        self: &Arc<Self>,
        person: &PersonId,
        one: &WhoIsWaiting,
    ) -> Result<bool, CoreError> {
        let accounts = self.store.mail_accounts(Some(person.clone())).await?;
        let Some(account) = accounts.first() else {
            return Ok(false);
        };
        let input = DraftInput {
            account: Some(account.id.to_string()),
            to: Some(vec![one.address.clone()]),
            subject: Some(one.what.clone()),
            text: Some(one.words.clone()),
            ..DraftInput::default()
        };
        let by = (one.agent_id.clone(), one.conversation_id.clone());
        let draft = self.write_draft(person.clone(), input, Some(by)).await?;
        self.send_now(&draft).await
    }
}

impl Core {
    /// Who waits on this person with a bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read, or `drop` is not of theirs.
    pub async fn who_waits(
        &self,
        person: PersonId,
        agent: AgentId,
        drop: Option<WaitingId>,
    ) -> Result<Vec<WhoIsWaiting>, CoreError> {
        let store = &self.inner.store;
        if let Some(id) = drop {
            store.drop_left_waiting(person.clone(), id).await?;
        }
        Ok(store.left_waiting(person, agent, now()).await?)
    }

    /// The messages a request holds, for the person they are of, after what they rewrote.
    ///
    /// # Errors
    ///
    /// Fails when the request is not theirs, or no longer waits and something was rewritten.
    pub async fn ready_messages(
        &self,
        person: PersonId,
        card: ApprovalId,
        rewritten: Vec<(WaitingId, String)>,
    ) -> Result<Vec<WhoIsWaiting>, CoreError> {
        let store = &self.inner.store;
        let mut rows = store.waiting_of_card(card.clone()).await?;
        rows.retain(|one| one.person == person);
        if rows.is_empty() {
            return Err(StoreError::NotFound("request").into());
        }
        if rewritten.is_empty() {
            return Ok(rows);
        }
        let asked = store.request(card.clone()).await?;
        if asked.approval.answer.is_some() {
            return Err(StoreError::Changed.into());
        }
        let mut kept = Vec::new();
        for (id, text) in rewritten {
            let row = rows.iter_mut().find(|one| one.id == id);
            let row = row.ok_or(StoreError::NotFound("who waits"))?;
            row.words = message(&text)?;
            kept.push((id, row.words.clone()));
        }
        let mut text = shown(&rows, &words(self.inner.language_of(person).await?));
        store.mask().hide(&mut text);
        store.rewrite_waiting(card.clone(), kept, text).await?;
        let asked = store.request(card).await?;
        self.inner.tell_approval(asked).await;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn with nobody to reach pays nothing; one that is offered it pays this much.
    #[test]
    fn the_tool_and_ten_who_wait_stay_small() -> anyhow::Result<()> {
        let tool = who_waits_tool();
        let said = tool.name.len()
            + tool.description.len()
            + serde_json::to_string(&tool.input_schema)?.len();
        assert!(said < 900, "{said}");

        let one = WhoIsWaiting {
            id: WaitingId::random(),
            person: PersonId::owner(),
            agent_id: AgentId::random(),
            conversation_id: ConversationId::random(),
            turn: serde_json::from_value(json!(1))?,
            message_id: MessageId::random(),
            who: "Marina".to_owned(),
            way: WaitingWay::Hand,
            address: String::new(),
            what: "a bota preta 37".to_owned(),
            linked: String::new(),
            words: String::new(),
            card: None,
            until_at: 0,
        };
        let note = waiting_note(&vec![one; 10]);
        assert!(note.len() < 1_300, "{}", note.len());
        assert!(waiting_note(&[]).is_empty());
        Ok(())
    }
}
