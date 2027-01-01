//! Votes of a conversation, opened by a person here or by a bot through its tool.

use anarchy_store::{
    Card, ConversationId, Message, MessageId, NewMessage, PersonId, VoteId, VoteRules, VoteTally,
};

use crate::{Core, CoreError, Event, now};

const LONGEST_QUESTION: usize = 200;
const MOST_OPTIONS: usize = 10;
const LONGEST_OPTION: usize = 80;
const HOUR_MS: i64 = 60 * 60 * 1000;
/// The furthest end a vote may have.
pub(crate) const LONGEST_HOURS: i64 = 31 * 24;

/// The rules of a vote as they are kept, without what could not be seen in its words.
pub(crate) fn accepted(rules: VoteRules, at: i64) -> Result<VoteRules, &'static str> {
    let fits = |text: &str, longest: usize| !text.is_empty() && text.chars().count() <= longest;
    let question = rules.question.trim().to_owned();
    if !fits(&question, LONGEST_QUESTION) {
        return Err("a vote asks one short question");
    }
    let mut options: Vec<String> = Vec::new();
    for option in &rules.options {
        let option = option.trim();
        if !option.is_empty() && !options.iter().any(|one| one == option) {
            options.push(option.to_owned());
        }
    }
    let each_fits = options.iter().all(|one| fits(one, LONGEST_OPTION));
    if !(2..=MOST_OPTIONS).contains(&options.len()) || !each_fits {
        return Err("a vote has two to ten short options");
    }
    if rules.ends_at <= at || rules.ends_at > at + LONGEST_HOURS * HOUR_MS {
        return Err("a vote ends within a month");
    }
    Ok(VoteRules {
        question,
        options,
        ..rules
    })
}

/// When a vote that lasts this many hours ends.
pub(crate) fn in_hours(hours: i64, at: i64) -> i64 {
    at.saturating_add(hours.saturating_mul(HOUR_MS))
}

impl Core {
    /// Opens a vote of a person, as a message of theirs that no bot is asked to answer.
    ///
    /// # Errors
    ///
    /// Fails when the vote is not valid, or the person may not write there.
    pub async fn open_vote(
        &self,
        conversation_id: ConversationId,
        (message_id, id): (MessageId, VoteId),
        by: Option<PersonId>,
        rules: VoteRules,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let at = now();
        let rules = accepted(rules, at).map_err(CoreError::Invalid)?;
        let message = NewMessage {
            id: message_id,
            at,
            text: rules.question.clone(),
            answered: None,
            by,
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let _order = inner.order.lock().await;
        let new = inner
            .store
            .open_vote(conversation_id.clone(), message.clone(), id.clone(), rules)
            .await?;
        if new {
            let card = Card {
                vote: Some(id),
                ..Card::default()
            };
            inner.tell(Event::Message {
                conversation_id,
                message: Box::new(Message {
                    by: message.by,
                    card: Some(Box::new(card)),
                    ..Message::plain(message.id, None, message.at, message.text)
                }),
            });
        }
        Ok(())
    }

    /// A vote as this person sees it.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such vote.
    pub async fn vote(
        &self,
        conversation_id: ConversationId,
        id: VoteId,
        person: PersonId,
    ) -> Result<VoteTally, CoreError> {
        let store = &self.inner.store;
        Ok(store.vote(conversation_id, id, Some(person), now()).await?)
    }

    /// What a person votes for now, in the place of what they had.
    ///
    /// # Errors
    ///
    /// Fails when the vote ended or does not take these choices.
    pub async fn cast_vote(
        &self,
        conversation_id: ConversationId,
        id: VoteId,
        person: PersonId,
        choices: Vec<u32>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner
            .store
            .cast_vote(conversation_id.clone(), id.clone(), person, choices, now())
            .await?;
        // Only that it changed: each tab asks for what its person may see.
        inner.tell(Event::Voted {
            conversation_id,
            vote_id: id,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vote_keeps_two_to_ten_different_options_and_an_end_ahead() {
        let rules = |options: &[&str], ends_at| VoteRules {
            question: " Que horas? ".to_owned(),
            options: options.iter().map(|one| (*one).to_owned()).collect(),
            several: false,
            secret: false,
            ends_at,
        };
        let kept = accepted(rules(&[" 7:00", "9:00", "7:00", ""], 10), 0);
        let kept = kept.map(|one| (one.question, one.options));
        let expected = (
            "Que horas?".to_owned(),
            vec!["7:00".to_owned(), "9:00".to_owned()],
        );
        assert_eq!(kept, Ok(expected));
        for wrong in [
            rules(&["7:00", "7:00"], 10),
            rules(&["1", "2"], 0),
            rules(&["1", "2"], in_hours(LONGEST_HOURS + 1, 0)),
        ] {
            assert!(accepted(wrong, 0).is_err());
        }
    }
}
