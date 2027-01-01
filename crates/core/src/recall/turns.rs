//! Looking, for the turn of a person's message, for what goes with it, and noting what did.

use std::collections::HashSet;

use anarchy_store::{AgentId, AnswerSource, NoteId, Searcher, Sight, SourceKind, StartedTurn};
use jiff::civil::Date;

use super::{Brought, Fitting, Known, Look, fitting_skill, memories, told_with};
use crate::{CoreError, Event, Inner, items::schedule, log, now, sources};

/// What the session that is asked already has.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Holds<'a> {
    /// It begins now and holds nothing of before.
    pub(crate) anew: bool,
    /// The memory and the skills it was told of, when it began and since.
    pub(crate) told: &'a str,
}

/// The messages of the person the turn answers, the newest last.
fn asked(turn: &StartedTurn) -> Vec<&str> {
    let newest = turn.news.iter().rev().skip_while(|line| !line.by_person);
    let theirs = newest.take_while(|line| line.by_person);
    let mut asked: Vec<_> = theirs.map(|line| line.text.as_str()).collect();
    asked.reverse();
    asked
}

impl Inner {
    /// What goes with the message of a turn, empty when nothing does. Only for what a person
    /// asked: a bot that answers another is not asked by one.
    pub(crate) async fn go_with(&self, turn: &StartedTurn, holds: Holds<'_>) -> String {
        let not_asked = turn.errand.is_some()
            || turn.step.is_some()
            || turn.meeting.is_some()
            || turn.wake.is_some();
        if not_asked {
            return String::new();
        }
        let said = asked(turn);
        self.go_with_words(turn, &said, holds).await
    }

    /// The same for words that reach a turn already at work.
    pub(crate) async fn go_with_words(
        &self,
        turn: &StartedTurn,
        said: &[&str],
        holds: Holds<'_>,
    ) -> String {
        if said.is_empty() {
            return String::new();
        }
        match self.look_up(turn, said, holds).await {
            Ok(mut told) => {
                self.store.mask().hide(&mut told);
                told
            }
            Err(error) => {
                log("could not look for what goes with a message", &error);
                String::new()
            }
        }
    }

    async fn look_up(
        &self,
        turn: &StartedTurn,
        said: &[&str],
        holds: Holds<'_>,
    ) -> Result<String, CoreError> {
        let store = &self.store;
        let sight = store.turn_asker(turn.id).await?;
        let (zone, _) = self.zone_of(sight.clone()).await?;
        let Some(today) = schedule::local(&zone, now()).map(|here| here.date()) else {
            return Ok(String::new());
        };
        let conversation = turn.conversation_id.clone();
        let agent = turn.agent.id.clone();
        let given = if holds.anew {
            HashSet::new()
        } else {
            store.given(conversation.clone(), agent.clone()).await?
        };
        let known = Known {
            given: &given,
            told: holds.told,
        };
        let text = said.join("\n");
        // A conversation that keeps nothing is told nothing of what is kept.
        let memories = if self.unkept.has(&conversation) {
            Vec::new()
        } else {
            self.memories_for(turn, sight.clone(), today, said, &text, known)
                .await?
        };
        let skill = fitting_skill(store, agent.clone(), &text, today, known).await?;
        self.count_given(&memories, skill.as_ref(), turn.agent.id.clone())
            .await?;
        // Under the answer, the person sees what of the memory went with their message.
        let went = memories.iter().map(|one| {
            let kind = if one.page {
                SourceKind::Page
            } else {
                SourceKind::Note
            };
            AnswerSource {
                owner: sight.clone(),
                ..sources::piece(kind, &one.id, &one.name)
            }
        });
        self.note_sources(Some(turn.id), went.collect()).await;
        let keys: Vec<String> = memories
            .iter()
            .map(|one| one.key.clone())
            .chain(skill.iter().map(|one| Fitting::key(&one.id)))
            .collect();
        let mut told = told_with(&memories, skill.as_ref());
        // Only a skill whose text goes with the message is used now.
        if let Some(skill) = skill.as_ref().filter(|skill| skill.text.is_some()) {
            told += &self.skill_copies(&conversation, &skill.id).await?;
        }
        if holds.anew || !keys.is_empty() {
            store.note_given(conversation, agent, keys, holds.anew);
        }
        Ok(told)
    }

    async fn memories_for(
        &self,
        turn: &StartedTurn,
        sight: Sight,
        today: Date,
        said: &[&str],
        text: &str,
        known: Known<'_>,
    ) -> Result<Vec<Brought>, CoreError> {
        let store = &self.store;
        let conversation = turn.conversation_id.clone();
        let skip = u32::try_from(said.len()).unwrap_or(u32::MAX);
        // With more than one person in the answer, nobody's earlier words are looked with.
        let before = match sight.clone() {
            Some(person) => {
                store
                    .said_before(conversation.clone(), person, skip)
                    .await?
            }
            None => None,
        };
        let searcher = Searcher {
            project_id: store.conversation(conversation).await?.project_id,
            agent_id: turn.agent.id.clone(),
            sight,
            today: today.to_string(),
        };
        let look = Look {
            said: text,
            before: before.as_deref(),
            today,
        };
        Ok(memories(store, searcher, look, known).await?)
    }

    /// What goes with a message was used, as what a bot searches for or reads.
    async fn count_given(
        &self,
        memories: &[Brought],
        skill: Option<&Fitting>,
        agent: AgentId,
    ) -> Result<(), CoreError> {
        let notes: Vec<NoteId> = memories
            .iter()
            .filter(|one| !one.page)
            .filter_map(|one| one.id.parse().ok())
            .collect();
        if !notes.is_empty() {
            self.store.found_facts(notes, now());
        }
        if let Some(skill) = skill {
            self.store.count_skill_use(skill.id.clone(), agent).await?;
            self.tell(Event::Skills);
        }
        Ok(())
    }
}
