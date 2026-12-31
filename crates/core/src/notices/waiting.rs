//! What depends on a person and is still open, told as one: one notice on the phone, changed in
//! its place as requests come and go, without a new sound, and taken down once nothing waits.

use std::sync::{Arc, MutexGuard, PoisonError};

use anarchy_store::{ApprovalId, Asked, ConversationId, PersonId, PushSubscription, StepKind};
use anarchy_tools::VapidKey;
use serde_json::{Value, json};

use super::{LASTING, PROGRAM, showing, topic, words, words::Words};
use crate::{CoreError, Event, Inner, browsers::IDLE_END, now};

/// The tag of the notice that stands for several requests.
const WAITING: &str = "waiting";
/// Where the requests are all seen together.
const HOME: &str = "#/";

/// What is up on the devices of a person for the requests that wait for them.
#[derive(Debug)]
pub(super) struct Up {
    of: Vec<ApprovalId>,
    tag: String,
}

/// How the notice of the requests of a person goes now.
pub(super) struct Lifted {
    pub(super) waiting: Vec<Asked>,
    pub(super) quiet: bool,
    /// The tags of what it takes down.
    pub(super) close: Vec<String>,
}

/// What a browser or a phone shows, with the tag it takes the place of and where a touch leads.
pub(super) fn told(title: &str, body: &str, tag: &str, url: &str) -> Value {
    json!({"title": title, "body": body, "tag": tag, "url": url})
}

/// The same, changed without a sound when `quiet`, and taking down the notices of `close`.
pub(super) fn changed(mut told: Value, quiet: bool, close: &[String]) -> String {
    if quiet {
        told["quiet"] = Value::Bool(true);
    }
    if !close.is_empty() {
        told["close"] = json!(close);
    }
    told.to_string()
}

/// What sort of thing is asked, as the words that name the sorts are ordered.
pub(super) fn sort_of(asked: &Asked) -> usize {
    match asked.approval.kind {
        _ if asked.approval.proof => 0,
        StepKind::Handover => 1,
        StepKind::SignIn => 2,
        StepKind::Pay => 3,
        StepKind::Location => 4,
        _ => 5,
    }
}

/// Ending sooner than this, a request is not held for who is at a computer.
const SOON_MS: i64 = 10 * 60 * 1000;

/// Whether it expires before it could be held for someone to see it.
pub(super) fn ends_soon(asked: &Asked, now: i64) -> bool {
    asked.approval.expires_at.saturating_sub(now) < SOON_MS
}

/// Whether it cannot wait for the person to look: a code of a bank ends in minutes.
pub(super) fn rings(asked: &Asked) -> bool {
    matches!(sort_of(asked), 1..=3)
}

/// The several requests of one person as one notice, which says the sorts and nothing of what
/// was asked.
fn grouped(waiting: &[Asked], words: &Words) -> Value {
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for sort in waiting.iter().map(sort_of) {
        match counts.iter_mut().find(|(one, _)| *one == sort) {
            Some((_, count)) => *count += 1,
            None => counts.push((sort, 1)),
        }
    }
    let mut parts: Vec<String> = counts
        .into_iter()
        .map(|(sort, count)| {
            let [one, many] = words.sorts[sort];
            match count {
                1 => one.to_owned(),
                _ => many.replace("{n}", &count.to_string()),
            }
        })
        .collect();
    let last = parts.pop().unwrap_or_default();
    let said = match parts.as_slice() {
        [] => last,
        before => format!("{} {} {last}", before.join(", "), words.and),
    };
    let mut letters = said.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let body: String = first.chain(letters).collect();
    let title = format!("{} {}", waiting.len(), words.wait_for_you);
    told(&title, &body, WAITING, HOME)
}

impl Lifted {
    /// The notice of a request as it goes to a person: alone, `single`, or with the others.
    pub(super) fn payload(&self, single: Value, words: &Words) -> (String, Option<&'static str>) {
        let (told, tag) = match self.waiting.len() {
            0 | 1 => (single, None),
            _ => (grouped(&self.waiting, words), Some(WAITING)),
        };
        let mut told = told;
        told["waits"] = self.waiting.len().max(1).into();
        (changed(told, self.quiet, &self.close), tag)
    }
}

impl Inner {
    fn up(&self) -> MutexGuard<'_, std::collections::HashMap<PersonId, Up>> {
        // Nothing done under this lock can panic.
        self.notices
            .up
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The requests still open that a person is told of.
    async fn waiting_of(&self, person: &PersonId) -> Result<Vec<Asked>, CoreError> {
        let seen = self.store.seen_requests(Some(person.clone())).await?;
        let mut waiting = Vec::with_capacity(seen.len());
        for asked in seen {
            if self.unkept.has(&asked.conversation_id) {
                continue;
            }
            // A call to sign in is told to its person alone.
            if asked.approval.kind == StepKind::Handover {
                let id = asked.approval.id.clone();
                let called = self.store.called_to_sign_in(id).await?;
                if called.is_some_and(|called| called != *person) {
                    continue;
                }
            }
            waiting.push(asked);
        }
        Ok(waiting)
    }

    /// Notes what is up for a person once it is sent, and returns the tag that was up before
    /// when the new notice does not take its place.
    fn put_up(&self, person: &PersonId, waiting: &[Asked]) -> Vec<String> {
        let tag = match waiting {
            [] => None,
            [one] => Some(one.conversation_id.to_string()),
            _ => Some(WAITING.to_owned()),
        };
        let mut up = self.up();
        let before = match &tag {
            Some(tag) => {
                let of = waiting.iter().map(|one| one.approval.id.clone()).collect();
                let tag = tag.clone();
                up.insert(person.clone(), Up { of, tag })
            }
            None => up.remove(person),
        };
        before
            .map(|before| before.tag)
            .filter(|before| Some(before) != tag.as_ref())
            .into_iter()
            .collect()
    }

    /// How a new request goes to a person: with the others that wait, when there are any.
    pub(super) async fn lift(&self, person: &PersonId, rings: bool) -> Result<Lifted, CoreError> {
        let waiting = self.waiting_of(person).await?;
        let close = self.put_up(person, &waiting);
        Ok(Lifted {
            quiet: waiting.len() > 1 && !rings,
            waiting,
            close,
        })
    }

    /// Takes as up what the people of the browsers that are told were last told of, as after a
    /// restart.
    pub(super) async fn recall_up(&self) -> Result<(), CoreError> {
        for (person, _) in self.store.subscriptions(now() - IDLE_END, None).await? {
            let waiting = self.waiting_of(&person).await?;
            self.put_up(&person, &waiting);
        }
        Ok(())
    }

    /// Once a request is settled, by whatever way, its notice goes down or away, without a sound.
    pub(super) async fn lower(self: &Arc<Self>, settled: &Asked) -> Result<(), CoreError> {
        let id = &settled.approval.id;
        let people: Vec<PersonId> = self
            .up()
            .iter()
            .filter(|(_, up)| up.of.contains(id))
            .map(|(person, _)| person.clone())
            .collect();
        if people.is_empty() {
            return Ok(());
        }
        let preferences = self.store.notice_preferences().await?;
        let subscriptions = self.store.subscriptions(now() - IDLE_END, None).await?;
        let key = Arc::new(self.push_identity().await?);
        for person in people {
            let waiting = self.waiting_of(&person).await?;
            let close = self.put_up(&person, &waiting);
            let single = match waiting.as_slice() {
                [one] => Some(self.request_notice(one.clone()).await?),
                _ => None,
            };
            for (_, subscription) in subscriptions.iter().filter(|(one, _)| *one == person) {
                let words = words::of(subscription.language);
                let (mut told, tag) = match (&single, waiting.as_slice(), close.first()) {
                    (Some(notice), ..) => (
                        showing(notice, preferences.with_text, subscription.language),
                        notice.place().0,
                    ),
                    (None, [], Some(gone)) => {
                        (told(PROGRAM, words.nothing_waits, gone, HOME), gone.clone())
                    }
                    (None, [], None) => continue,
                    (None, waiting, _) => (grouped(waiting, words), WAITING.to_owned()),
                };
                if !waiting.is_empty() {
                    told["waits"] = waiting.len().into();
                }
                let payload = changed(told, true, &close);
                self.send_push(
                    &key,
                    subscription.clone(),
                    payload,
                    &tag,
                    self.approval_lifetime,
                );
            }
        }
        Ok(())
    }

    /// Takes down, on every device of a person, what is up of a conversation they looked at.
    /// What still waits for their answer stays.
    pub(super) async fn take_down(
        self: &Arc<Self>,
        person: &PersonId,
        conversation_id: &ConversationId,
    ) -> Result<(), CoreError> {
        let missed = self
            .store
            .read_by(person.clone(), conversation_id.clone(), now())
            .await?;
        if let Some(missed) = missed {
            self.tell(Event::Missed {
                person: person.clone(),
                conversation_id: conversation_id.clone(),
                missed,
            });
        }
        if !self.notices.presence().take_told(person, conversation_id) {
            return Ok(());
        }
        let tag = conversation_id.to_string();
        if self.up().get(person).is_some_and(|up| up.tag == tag) {
            return Ok(());
        }
        let of = Some(person.clone());
        let subscriptions = self.store.subscriptions(now() - IDLE_END, of).await?;
        let key = Arc::new(self.push_identity().await?);
        for (_, subscription) in subscriptions {
            let nothing = told(PROGRAM, "", &tag, HOME);
            let payload = changed(nothing, true, std::slice::from_ref(&tag));
            self.send_push(&key, subscription, payload, &tag, LASTING);
        }
        Ok(())
    }

    /// Sends one push message without waiting for its service.
    pub(super) fn send_push(
        self: &Arc<Self>,
        key: &Arc<VapidKey>,
        subscription: PushSubscription,
        payload: String,
        tag: &str,
        lasting: std::time::Duration,
    ) {
        let inner = Arc::clone(self);
        let key = Arc::clone(key);
        let topic = topic(tag);
        self.spawn(async move {
            inner
                .push_one(&key, subscription, &payload, &topic, lasting)
                .await;
        });
    }
}

#[cfg(test)]
mod tests {
    use anarchy_store::{AgentId, Approval, ConversationId, Language, MessageId, ProjectId};

    use super::*;

    fn asked(kind: StepKind, proof: bool) -> Asked {
        Asked {
            project_id: ProjectId::random(),
            title: String::new(),
            conversation_id: ConversationId::random(),
            message_id: MessageId::random(),
            agent_id: AgentId::random(),
            at: 0,
            approval: Approval {
                id: ApprovalId::random(),
                kind,
                target: "a secret".to_owned(),
                command: None,
                reason: None,
                expires_at: 0,
                change: None,
                answer: None,
                by: None,
                each_time: false,
                cost: None,
                proof,
                weight: Default::default(),
                why: None,
                worked: None,
                origin: None,
                coded: false,
                explained: Vec::new(),
            },
            answered_at: None,
        }
    }

    #[test]
    fn several_requests_are_one_notice_that_says_the_sorts_alone() {
        let waiting = [
            asked(StepKind::Handover, true),
            asked(StepKind::Handover, false),
            asked(StepKind::Command, false),
            asked(StepKind::Command, false),
        ];

        let said = grouped(&waiting, words::of(Language::Pt));

        assert_eq!(
            said,
            told(
                "4 coisas esperam você",
                "Marcar uma caixinha, um passo no navegador e 2 respostas",
                WAITING,
                HOME,
            )
        );
        assert!(!said.to_string().contains("secret"));
    }

    #[test]
    fn what_ends_in_minutes_still_rings() {
        assert!(rings(&asked(StepKind::Handover, false)));
        assert!(!rings(&asked(StepKind::Handover, true)));
        assert!(!rings(&asked(StepKind::Command, false)));
    }

    #[test]
    fn a_change_says_nothing_it_does_not_have() {
        let alone = told("Nina", "ls", "one", HOME);

        assert_eq!(changed(alone.clone(), false, &[]), alone.to_string());
        let quiet = changed(alone, true, &["two".to_owned()]);
        assert!(
            quiet.contains("\"quiet\":true") && quiet.contains("\"close\":[\"two\"]"),
            "{quiet}"
        );
    }
}
