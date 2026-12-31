//! A bot that calls the person, about a thing or a routine they marked for it: it rings on the
//! screens they have open, never in their quiet hours. Unanswered, it is told as it would have
//! been without ringing, and it does not ring again for the same thing.

use std::sync::Arc;

use anarchy_store::{
    AgentId, CallId, ConversationId, Item, May, MessageId, Named, PersonId, TurnId,
};
use anarchy_voice::{Language, PartKind};
use tokio::{sync::mpsc, time::sleep};

use super::{CallNews, Caller, Order, lock, split::Splitter};
use crate::{Core, CoreError, Event, Inner, items::stamp_of, log, notices::Happened, now};

/// Sentences of an answer said when a call about it is taken: the rest is in the conversation.
const SAID_AT_MOST: usize = 6;

/// What a call is made about.
enum Of {
    /// A thing whose time came, and the time it was to be told.
    Thing { item: Box<Item>, time: i64 },
    /// A routine that ran, and the notice its end would have been.
    Run {
        name: String,
        happened: Box<Happened>,
    },
}

pub(super) struct Ring {
    pub(super) id: CallId,
    pub(super) agent_id: AgentId,
    pub(super) conversation_id: ConversationId,
    of: Of,
}

impl Ring {
    /// What the bot says when the call is taken.
    fn opening(&self, language: Language) -> Vec<String> {
        match &self.of {
            Of::Thing { item, .. } => vec![match language {
                Language::Pt => format!("Estou ligando para lembrar: {}.", item.title),
                Language::Es => format!("Te llamo para recordarte: {}.", item.title),
                Language::En => format!("I am calling to remind you: {}.", item.title),
            }],
            Of::Run { name, happened } => {
                let mut sentences = vec![match language {
                    Language::Pt => format!("{name} terminou."),
                    Language::Es => format!("{name} terminó."),
                    Language::En => format!("{name} is done."),
                }];
                if let Happened::Ended { text, .. } = happened.as_ref() {
                    let mut splitter = Splitter::default();
                    sentences.extend(splitter.push(text));
                    sentences.extend(splitter.end());
                    sentences.truncate(SAID_AT_MOST);
                }
                sentences
            }
        }
    }

    /// What is written of it in the conversation, when what it is about is not there yet.
    fn written(&self, language: anarchy_store::Language) -> Option<String> {
        let Of::Thing { item, .. } = &self.of else {
            return None;
        };
        Some(match language {
            anarchy_store::Language::Pt => format!("Liguei para lembrar: {}", item.title),
            anarchy_store::Language::Es => format!("Te llamé para recordarte: {}", item.title),
            anarchy_store::Language::En => format!("I called to remind you: {}", item.title),
        })
    }
}

impl Core {
    /// Takes the call that rings for the person.
    ///
    /// # Errors
    ///
    /// Fails when it is not ringing any more, or the call cannot be made.
    pub async fn answer_ring(
        &self,
        id: &CallId,
        caller: Caller,
    ) -> Result<(CallId, mpsc::Receiver<CallNews>), CoreError> {
        let inner = &self.inner;
        let ring = inner.take_ring(&caller.person, id)?;
        let language = match caller.language {
            Language::Pt => anarchy_store::Language::Pt,
            Language::Es => anarchy_store::Language::Es,
            Language::En => anarchy_store::Language::En,
        };
        // Ahead of the call, so that the call does not take it for an answer to say.
        inner.write_ring(&ring, language).await;
        let conversation_id = ring.conversation_id.clone();
        match self.start_call(conversation_id, caller.clone()).await {
            Ok((call_id, news)) => {
                let orders = inner.calls.orders(&call_id, &caller.holder)?;
                // Failing means it has just ended.
                let _ = orders.send(Order::Say(ring.opening(caller.language))).await;
                Ok((call_id, news))
            }
            Err(error) => {
                // The other screens of the person stop ringing too.
                inner.tell_phone(&caller.person);
                inner.tell_of_missed(ring).await;
                Err(error)
            }
        }
    }

    /// Not now: what the call was about is told without it.
    ///
    /// # Errors
    ///
    /// Fails when it is not ringing any more.
    pub async fn decline_ring(&self, id: &CallId, person: &PersonId) -> Result<(), CoreError> {
        let ring = self.inner.take_ring(person, id)?;
        self.inner.miss(person, ring).await;
        Ok(())
    }
}

impl Inner {
    /// Calls about a thing whose time came, when its person marked it for that and can be called
    /// now. `false` when it is to be told as always.
    pub(crate) async fn ring_for_thing(
        self: &Arc<Self>,
        item: &Item,
        time: i64,
    ) -> Result<bool, CoreError> {
        let Some(person) = item.ring.clone() else {
            return Ok(false);
        };
        if item.owner.as_ref().is_some_and(|owner| *owner != person) {
            return Ok(false);
        }
        let beside = match &item.conversation_id {
            Some(id) => self.store.conversation(id.clone()).await.ok(),
            None => None,
        };
        let beside = beside.filter(|conversation| conversation.agent_ids.len() == 1);
        let own = self.own_bot(&person).await?;
        let wanted = [
            item.agent_id.clone(),
            beside.as_ref().map(|beside| beside.agent_ids[0].clone()),
            own,
        ];
        let mut chosen = None;
        for agent_id in wanted.into_iter().flatten() {
            let about = beside.as_ref().map(|beside| beside.id.clone());
            if self.can_be_called_by(&person, &agent_id, about).await? {
                chosen = Some(agent_id);
                break;
            }
        }
        let Some(agent_id) = chosen else {
            return Ok(false);
        };
        let kept = match &beside {
            Some(beside) if beside.agent_ids[0] == agent_id => {
                let thing = vec![Named::Conversation(beside.id.clone())];
                let may = self.store.may(person.clone(), thing).await?;
                (may.first() != Some(&May::Nothing)).then(|| beside.id.clone())
            }
            _ => None,
        };
        // Marked before it rings, so that a server stopped now does not ring twice.
        if !self
            .store
            .item_rung(item.id.clone(), stamp_of(item))
            .await?
        {
            return Ok(false);
        }
        let conversation_id = match kept {
            Some(id) => id,
            None => {
                let projects = self.store.projects().await?;
                let Some(project) = projects.into_iter().next() else {
                    return Ok(false);
                };
                let title = item.title.clone();
                let (id, new) = self
                    .store
                    .conversation_with(person.clone(), agent_id.clone(), project.id, title, now())
                    .await?;
                if new {
                    self.tell(Event::Workspace);
                }
                id
            }
        };
        let item = Box::new(item.clone());
        let ring = Ring {
            id: CallId::random(),
            agent_id,
            conversation_id,
            of: Of::Thing { item, time },
        };
        self.ring(person, ring).await;
        Ok(true)
    }

    /// Calls about a routine that ended, when its person marked it for that and can be called
    /// now; tells of it as always otherwise.
    pub(crate) async fn ring_or_tell(self: &Arc<Self>, turn: TurnId, happened: Happened) {
        match self.run_to_ring(turn, &happened).await {
            Ok(Some((person, name, agent_id, conversation_id))) => {
                let ring = Ring {
                    id: CallId::random(),
                    agent_id,
                    conversation_id,
                    of: Of::Run {
                        name,
                        happened: Box::new(happened),
                    },
                };
                self.ring(person, ring).await;
            }
            Ok(None) => self.notices.happened(happened),
            Err(error) => {
                log("could not call about a routine", &error);
                self.notices.happened(happened);
            }
        }
    }

    /// Who is to be called of a run, about what and by whom, when they can be now.
    async fn run_to_ring(
        &self,
        turn: TurnId,
        happened: &Happened,
    ) -> Result<Option<(PersonId, String, AgentId, ConversationId)>, CoreError> {
        let Happened::Ended {
            conversation_id,
            agent_id,
            failed: false,
            routine: true,
            ..
        } = happened
        else {
            return Ok(None);
        };
        let Some((name, person)) = self.store.routine_to_ring(turn).await? else {
            return Ok(None);
        };
        // A call of a group is a meeting, which a routine does not call.
        let conversation = self.store.conversation(conversation_id.clone()).await?;
        if conversation.agent_ids.len() != 1
            || !self
                .can_be_called_by(&person, agent_id, Some(conversation_id.clone()))
                .await?
        {
            return Ok(None);
        }
        let id = conversation_id.clone();
        let behind = self.store.routine_behind(id.clone(), None).await?;
        let muted = self.store.is_routine_muted(
            person.clone(),
            behind,
            Some(agent_id.clone()),
            Some(id),
            now(),
        );
        if muted.await? {
            return Ok(None);
        }
        Ok(Some((
            person,
            name,
            agent_id.clone(),
            conversation_id.clone(),
        )))
    }

    /// Whether the bot may ring for the person now: they have the app open, are on no call, keep
    /// no quiet hours nor the bot muted, the bots are not all paused, and the voice is on.
    async fn can_be_called_by(
        &self,
        person: &PersonId,
        agent_id: &AgentId,
        conversation_id: Option<ConversationId>,
    ) -> Result<bool, CoreError> {
        let at = now();
        if self.pause.on()
            || !self.devices.present(person)
            || self.calls.taken(person)
            || self.quiet_of_until(person, at).await?.is_some()
        {
            return Ok(false);
        }
        // What was marked to ring tells more than that a bot answered.
        let muted = self.store.is_muted(
            person.clone(),
            Some(agent_id.clone()),
            conversation_id,
            false,
            at,
        );
        if muted.await? {
            return Ok(false);
        }
        let agents = self.team_of(Some(person.clone())).await?;
        let free = agents.iter().any(|agent| {
            agent.id == *agent_id
                && !agent.removed
                && agent.paused_until.is_none_or(|until| until <= at)
        });
        if !free {
            return Ok(false);
        }
        let Ok(client) = self.voice_client() else {
            return Ok(false);
        };
        let Ok(status) = client.status().await else {
            return Ok(false);
        };
        let live = status
            .parts
            .iter()
            .any(|part| part.kind == PartKind::Live && part.there);
        Ok(status.ready && live)
    }

    async fn ring(self: &Arc<Self>, person: PersonId, ring: Ring) {
        let (id, agent_id) = (ring.id.clone(), ring.agent_id.clone());
        // Another began to ring meanwhile.
        if let Some(ring) = self.calls.begin_ring(&person, ring) {
            self.tell_of_missed(ring).await;
            return;
        }
        self.tell_phone(&person);
        if let Err(error) = self.push_calling(person.clone(), &agent_id).await {
            log("could not tell of a call", &error);
        }
        let inner = Arc::clone(self);
        self.spawn(async move {
            sleep(inner.call_times.ring_for).await;
            if let Ok(ring) = inner.take_ring(&person, &id) {
                inner.miss(&person, ring).await;
            }
        });
    }

    fn take_ring(&self, person: &PersonId, id: &CallId) -> Result<Ring, CoreError> {
        let mut ringing = lock(&self.calls.ringing);
        match ringing.get(person) {
            Some(ring) if ring.id == *id => ringing.remove(person),
            _ => None,
        }
        .ok_or(CoreError::Invalid("there is no such call"))
    }

    /// Nobody took it: it becomes a message and the notice it would have been.
    async fn miss(self: &Arc<Self>, person: &PersonId, ring: Ring) {
        self.tell_phone(person);
        match self.language_of(person.clone()).await {
            Ok(language) => self.write_ring(&ring, language).await,
            Err(error) => log("could not read a language", &error),
        }
        self.tell_of_missed(ring).await;
    }

    async fn write_ring(&self, ring: &Ring, language: anarchy_store::Language) {
        let Some(text) = ring.written(language) else {
            return;
        };
        let (message_id, at) = (MessageId::random(), now());
        let said = self.store.bot_says(
            ring.conversation_id.clone(),
            ring.agent_id.clone(),
            message_id.clone(),
            text.clone(),
            at,
        );
        match said.await {
            Ok(()) => self.tell_said(
                ring.conversation_id.clone(),
                ring.agent_id.clone(),
                message_id,
                at,
                text,
            ),
            Err(error) => log("could not write what a call was about", &error),
        }
    }

    async fn tell_of_missed(self: &Arc<Self>, ring: Ring) {
        match ring.of {
            Of::Thing { item, time } => {
                if let Err(error) = self.remind(&item, time, now()).await {
                    log("could not send a reminder", &error);
                }
            }
            Of::Run { happened, .. } => self.notices.happened(*happened),
        }
    }
}
