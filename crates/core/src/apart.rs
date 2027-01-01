//! A question asked apart: the bot answers having read the conversation, on a copy that is thrown
//! away, reading only, also while it works. Nothing of it is stored unless the person puts it in
//! the conversation; only what it cost is counted.

use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, MutexGuard, PoisonError},
};

use anarchy_engine::{
    Action, Conversation, Decision, EngineError, EngineEvent, FailureKind, OfferedTool, ToolReply,
    TurnOutcome, TurnStatus,
};
use anarchy_store::{
    AgentId, Apart, Autonomy, Briefing, ConversationId, Engine, MessageId, Named, NewMessage,
    PersonId,
};
use tokio::{sync::OnceCell, time::timeout};

use crate::{
    Core, CoreError, Event, Inner,
    engines::Access,
    log, now,
    policy::{Verdict, judge, within_seen},
    prompt,
    turn::usage_of,
};

const LONGEST_QUESTION: usize = 4_000;
/// Questions of one person that may be answered at once.
const AT_ONCE: usize = 2;
/// Answers that wait to be put in their conversation, the oldest let go first.
const HELD: usize = 20;

const ASKED: &str = "The person asks this apart from the conversation: answer only them, briefly. \
    Change and send nothing; if that is needed, say they should ask in the conversation.";
const NO_TOOL: &str = "This is a question apart: nothing is changed or sent. Answer with what you \
    know and can read.";

/// What was answered to a question apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aside {
    pub agent_id: AgentId,
    pub text: String,
}

#[derive(Debug, Default)]
pub(crate) struct Held {
    /// The questions being answered, each once.
    asking: Vec<Pending>,
    answered: VecDeque<Answered>,
}

#[derive(Debug)]
struct Pending {
    person: PersonId,
    id: String,
    aside: Arc<OnceCell<Aside>>,
}

#[derive(Debug, Clone)]
struct Answered {
    person: PersonId,
    id: String,
    conversation_id: ConversationId,
    question: String,
    aside: Aside,
}

impl Core {
    /// Answers a question of this person about a conversation, without putting anything in it.
    /// `id` is what the person's screen knows it by.
    ///
    /// # Errors
    ///
    /// Fails when the question cannot be asked, the limit was reached, or nothing was answered.
    pub async fn ask_apart(
        &self,
        person: PersonId,
        id: String,
        conversation_id: ConversationId,
        question: &str,
    ) -> Result<Aside, CoreError> {
        let question = question.trim().to_owned();
        if question.is_empty() || question.chars().count() > LONGEST_QUESTION || id.len() > 100 {
            return Err(CoreError::Invalid("write a shorter question"));
        }
        let inner = &self.inner;
        // It would be a bot at work.
        if inner.pause.on() {
            return Err(CoreError::Paused);
        }
        // Sent again after a connection that fell, a question is not asked anew: it takes the
        // answer already given, or waits for the one on its way.
        let held = inner.apart().answer(&person, &id);
        if let Some(aside) = held {
            return Ok(aside);
        }
        let asking = inner.asking(&person, &id)?;
        let answer = || async {
            let aside = inner
                .answer_apart(person.clone(), &conversation_id, &question)
                .await?;
            let mut held = inner.apart();
            if held.answered.len() >= HELD {
                held.answered.pop_front();
            }
            held.answered.push_back(Answered {
                person: person.clone(),
                id: id.clone(),
                conversation_id: conversation_id.clone(),
                question: question.clone(),
                aside: aside.clone(),
            });
            Ok::<_, CoreError>(aside)
        };
        Ok(asking.aside.get_or_try_init(answer).await?.clone())
    }

    /// Puts a question asked apart, and its answer, in the conversation, as written by who they
    /// are. The words are the ones kept here, not what a screen sends back.
    ///
    /// # Errors
    ///
    /// Fails when the answer is no longer held, or the conversation is gone.
    pub async fn keep_apart(&self, person: PersonId, id: &str) -> Result<(), CoreError> {
        let inner = &self.inner;
        let answered = {
            let mut held = inner.apart();
            let at = held
                .answered
                .iter()
                .position(|one| one.person == person && one.id == id);
            at.and_then(|at| held.answered.remove(at))
        };
        const GONE: CoreError = CoreError::Invalid("this answer is no longer here");
        let answered = answered.ok_or(GONE)?;
        // Who lost sight of the conversation meanwhile puts nothing in it.
        let thing = Named::Conversation(answered.conversation_id.clone());
        if inner
            .store
            .seeing(thing, vec![person.clone()])
            .await?
            .is_empty()
        {
            return Err(GONE);
        }
        let by = (person != PersonId::owner()).then_some(person);
        let question = NewMessage {
            id: MessageId::random(),
            text: answered.question,
            at: now(),
            answered: None,
            by,
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let order = inner.order.lock().await;
        let conversation_id = answered.conversation_id;
        let store = &inner.store;
        store
            .put_apart(
                conversation_id.clone(),
                question,
                answered.aside.agent_id,
                MessageId::random(),
                answered.aside.text,
            )
            .await?;
        let page = store
            .messages(conversation_id.clone(), None, None, 2)
            .await?;
        for message in page.messages {
            inner.tell(Event::Message {
                conversation_id: conversation_id.clone(),
                message: Box::new(message),
            });
        }
        drop(order);
        inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Held {
    fn answer(&self, person: &PersonId, id: &str) -> Option<Aside> {
        let mut all = self.answered.iter();
        all.find(|one| one.person == *person && one.id == id)
            .map(|one| one.aside.clone())
    }
}

/// One question being answered, for as long as it is held.
struct Asking<'a> {
    inner: &'a Inner,
    aside: Arc<OnceCell<Aside>>,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        let mut held = self.inner.apart();
        held.asking
            .retain(|one| !Arc::ptr_eq(&one.aside, &self.aside));
    }
}

impl Inner {
    fn apart(&self) -> MutexGuard<'_, Held> {
        // Nothing done under this lock can panic.
        self.apart.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where the answer to this question comes, which is one already on its way for the same.
    fn asking(&self, person: &PersonId, id: &str) -> Result<Asking<'_>, CoreError> {
        let mut held = self.apart();
        let same = held
            .asking
            .iter()
            .find(|one| one.person == *person && one.id == id);
        let aside = if let Some(one) = same {
            Arc::clone(&one.aside)
        } else {
            let of_theirs = held.asking.iter().filter(|one| one.person == *person);
            if of_theirs.count() >= AT_ONCE {
                return Err(CoreError::Busy);
            }
            let aside = Arc::default();
            held.asking.push(Pending {
                person: person.clone(),
                id: id.to_owned(),
                aside: Arc::clone(&aside),
            });
            aside
        };
        drop(held);
        Ok(Asking { inner: self, aside })
    }

    /// Makes the copy, asks it and hears it to the end.
    async fn hear_copy(
        &self,
        access: &Access,
        briefing: &Briefing,
        offered: Arc<[OfferedTool]>,
        told: &str,
        reads: &Reads<'_>,
    ) -> Result<Option<(String, TurnOutcome)>, EngineError> {
        let Reads {
            apart,
            attached,
            seen,
        } = *reads;
        match apart.agent.profile.engine {
            Engine::Claude => {
                let mut copy = self
                    .engines
                    .claude_apart(access, apart, briefing, attached, offered)?;
                hear(&mut copy, told, reads).await
            }
            Engine::Codex => {
                let mut copy = self
                    .engines
                    .codex_apart(access, apart, briefing, attached, seen)
                    .await?;
                hear(&mut copy, told, reads).await
            }
            // Another tool reads and changes by itself, without asking.
            Engine::Acp => Ok(None),
        }
    }

    async fn answer_apart(
        self: &Arc<Self>,
        person: PersonId,
        conversation_id: &ConversationId,
        question: &str,
    ) -> Result<Aside, CoreError> {
        let store = &self.store;
        let (conversation, page, team) = tokio::try_join!(
            store.conversation(conversation_id.clone()),
            store.messages(conversation_id.clone(), None, None, 20),
            self.team_of(Some(person.clone())),
        )?;
        // Who answered last, among those there that the person uses.
        let answers = |id: &AgentId| {
            conversation.agent_ids.contains(id)
                && team.iter().any(|agent| agent.id == *id && !agent.removed)
        };
        let latest = page
            .messages
            .iter()
            .rev()
            .filter_map(|message| message.agent_id.clone())
            .find(|id| answers(id));
        let agent_id = latest
            .or_else(|| {
                conversation
                    .agent_ids
                    .iter()
                    .find(|id| answers(id))
                    .cloned()
            })
            .ok_or(CoreError::Invalid("there is no bot here"))?;
        if store.is_spent_by(agent_id.clone(), now()).await? {
            return Err(CoreError::OverLimit);
        }
        let apart = store
            .apart(
                conversation_id.clone(),
                agent_id.clone(),
                person.clone(),
                now(),
            )
            .await?;
        let access = self
            .access_of(&apart.via)
            .ok_or(CoreError::Invalid("that service of models was removed"))?;
        let toolbox = self
            .toolbox(&apart.agent, conversation_id, false, None, Some(person))
            .await;
        let briefing = apart.session.as_ref().map_or_else(
            || prompt::briefing(&apart.agent, toolbox.brief()),
            |session| session.briefing.began.clone(),
        );
        let told = told(&apart, question);
        let files = self.files.of(conversation_id);
        let seen = store.seen_folders(agent_id.clone()).await?;
        let reads = Reads {
            apart: &apart,
            attached: &files,
            seen: &seen,
        };
        let engine = apart.agent.profile.engine;
        let heard = self.hear_copy(&access, &briefing, toolbox.offered(), &told, &reads);
        let answered = timeout(self.patience.summary, heard).await;
        let (text, outcome) = match answered {
            Ok(Ok(Some(answered))) => answered,
            Ok(Ok(None)) => return Err(CoreError::Unanswered),
            Ok(Err(error)) => {
                log("could not answer a question apart", &error);
                return Err(match error {
                    EngineError::Spawn { .. } => CoreError::NotInstalled,
                    _ => CoreError::Unanswered,
                });
            }
            Err(_) => return Err(CoreError::Unanswered),
        };
        let model = &apart.agent.profile.model;
        let listed = self.engines.catalog.of_service(model);
        let usage = usage_of(engine, model, &apart.via, &outcome, listed.as_ref());
        store
            .count_outside_turns(
                now(),
                Some(agent_id.clone()),
                usage.cost_usd,
                usage.estimated,
            )
            .await?;
        self.spent(usage.cost_usd);
        match outcome.status {
            TurnStatus::Failed(failure) if failure.kind == FailureKind::SignedOut => {
                Err(CoreError::NotSignedIn)
            }
            TurnStatus::Completed if !text.trim().is_empty() => Ok(Aside {
                agent_id,
                text: text.trim().to_owned(),
            }),
            _ => Err(CoreError::Unanswered),
        }
    }
}

/// What the copy is told: what it has not heard, or the whole conversation, and the question.
fn told(apart: &Apart, question: &str) -> String {
    let mut told = prompt::prompt(&apart.news);
    if let Some(recalled) = &apart.recalled {
        told = prompt::recalled(recalled, &told);
    }
    format!("{told}\n\n{ASKED}\n\n{question}")
}

/// What a copy may look at: what a bot that only reads may, inside its folders.
#[derive(Clone, Copy)]
struct Reads<'a> {
    apart: &'a Apart,
    attached: &'a Path,
    seen: &'a [String],
}

impl Reads<'_> {
    fn allows(&self, action: &Action) -> bool {
        if !matches!(action, Action::Read { .. } | Action::Search { .. }) {
            return false;
        }
        let folder = Path::new(&self.apart.folder);
        let tools = &self.apart.agent.profile.tools;
        let verdict = judge(Autonomy::Read, tools, folder, self.attached, action);
        within_seen(self.seen, folder, self.attached, action, verdict) == Verdict::Allow
    }
}

/// Asks a copy and hears it to the end. `None` when it acted without asking.
async fn hear(
    copy: &mut impl Conversation,
    told: &str,
    reads: &Reads<'_>,
) -> Result<Option<(String, TurnOutcome)>, EngineError> {
    copy.send(told).await?;
    let mut text = String::new();
    loop {
        match copy.next_event().await? {
            EngineEvent::Text(piece) => text.push_str(&piece),
            EngineEvent::ToolRequest { request, .. } => {
                copy.reply(&request, ToolReply::failed(NO_TOOL)).await?;
            }
            EngineEvent::Permission { request, call } => {
                let decision = if reads.allows(&call.action) {
                    Decision::Allow
                } else {
                    Decision::Deny(NO_TOOL.to_owned())
                };
                copy.answer(&request, decision).await?;
            }
            EngineEvent::Unasked(_) => return Ok(None),
            EngineEvent::Done(outcome) => return Ok(Some((text, outcome))),
            _ => {}
        }
    }
}
