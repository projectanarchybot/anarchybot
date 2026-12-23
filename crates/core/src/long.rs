//! A long conversation: where the person stopped, the places to jump to, and the offer to take a
//! message of another subject apart. No AI is asked for any of it.

use anarchy_store::{
    Agent, AgentId, Chosen, Conversation, ConversationId, LongView, MessageId, NewMessage,
    PersonId, SoFar, Topic,
};

use crate::{Core, CoreError, Event, Inner, answering, choose::word_set, mention, now, title};

/// Days away after which a person is told where they stopped.
const AWAY_MS: i64 = 3 * 24 * 60 * 60 * 1000;
/// What separates two subjects in the list: a pause this long.
const TOPIC_PAUSE_MS: i64 = 3 * 60 * 60 * 1000;
const TOPICS: u32 = 40;

/// Messages a conversation has before it can be of more than one subject, and how many of the
/// latest are compared.
const LONG: usize = 20;
const LOOKED_AT: u32 = 30;
/// A new subject comes after a pause.
const PAUSE_MS: i64 = 6 * 60 * 60 * 1000;
/// Words that say something a message needs to have, or there is too little to tell by.
const WORDS: usize = 4;
/// Words are compared by their beginning, so that "hotel" and "hoteis" are one.
const SHARED: usize = 4;
/// A message that begins with one of these goes on from what was said.
const GOES_ON: [&str; 17] = [
    "e", "mas", "entao", "tambem", "alem", "agora", "sobre", "ainda", "ok", "sim", "nao", "and",
    "but", "so", "also", "then", "yes",
];
/// One of these anywhere points back at what was said.
const POINTS_BACK: [&str; 22] = [
    "isso", "isto", "aquilo", "ele", "ela", "eles", "elas", "esse", "essa", "desse", "dessa",
    "nisso", "disso", "dele", "dela", "it", "that", "those", "them", "this", "these", "same",
];

/// How an offer stands now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// The message of this person waits for them to say.
    Open { by: Option<PersonId> },
    /// It is answered where it was written.
    Kept,
    /// It left, to be answered in a conversation of its own.
    Separated,
}

impl Core {
    /// What a person is shown of a conversation beside its messages.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn long_view(
        &self,
        id: ConversationId,
        person: PersonId,
    ) -> Result<LongView, CoreError> {
        let quiet_since = now() - AWAY_MS;
        Ok(self.inner.store.long_view(id, person, quiet_since).await?)
    }

    /// The places of a conversation one can jump to, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn topics(&self, id: ConversationId) -> Result<Vec<Topic>, CoreError> {
        let store = &self.inner.store;
        Ok(store.topics(id, TOPIC_PAUSE_MS, TOPICS).await?)
    }

    /// Answers where it was written the message that was offered apart. Nothing happens when it
    /// no longer waits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_here(
        &self,
        id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let store = &inner.store;
        let Some((message, _)) = store
            .held(id.clone(), message_id.clone(), person.clone())
            .await?
        else {
            return Ok(());
        };
        let (conversation, agents, last) = tokio::try_join!(
            store.conversation(id.clone()),
            store.agents(),
            store.last_asked(id.clone()),
        )?;
        let (answering, answered) = answering(
            &message.text,
            &agents,
            &conversation.agent_ids,
            last.as_ref(),
        );
        let order = inner.order.lock().await;
        let kept = store
            .keep_here(
                id.clone(),
                message_id.clone(),
                person,
                answered.clone(),
                answering,
            )
            .await?;
        if !kept {
            return Ok(());
        }
        inner.tell(Event::Marked {
            conversation_id: id.clone(),
            message_id: message_id.clone(),
            answered,
            read_by: None,
        });
        inner.tell_offer(&id, &message_id, Offer::Kept);
        drop(order);
        inner.follow_up(&id).await;
        Ok(())
    }

    /// Takes the offered message, with its files, to the conversation `to`, where it is answered
    /// and nowhere else. Nothing happens when it no longer waits.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be copied or the database cannot be written.
    pub async fn separate(
        &self,
        from: ConversationId,
        message_id: MessageId,
        to: ConversationId,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let store = &inner.store;
        let Some((message, files)) = store
            .held(from.clone(), message_id.clone(), person.clone())
            .await?
        else {
            return Ok(());
        };
        let (old, agents, last) = tokio::try_join!(
            store.conversation(from.clone()),
            store.agents(),
            store.last_asked(from.clone()),
        )?;
        let (answering, answered) =
            answering(&message.text, &agents, &old.agent_ids, last.as_ref());
        // In place before anyone is put to answer.
        for file in &files {
            inner.files.copy((&from, file), (&to, file)).await?;
        }
        let conversation = Conversation {
            id: to,
            project_id: old.project_id,
            title: title(&message.text),
            agent_ids: old.agent_ids,
        };
        let order = inner.order.lock().await;
        let separated = store
            .separate(
                from.clone(),
                conversation,
                message_id.clone(),
                person,
                answered,
                answering,
            )
            .await?;
        if !separated {
            return Ok(());
        }
        inner.tell_offer(&from, &message_id, Offer::Separated);
        inner.tell(Event::Workspace);
        drop(order);
        for file in &files {
            inner.files.remove(&from, file).await?;
        }
        inner.wake.notify_one();
        Ok(())
    }
}

impl Inner {
    /// Keeps the message without asking anybody yet, when it seems to be of another subject. The
    /// caller holds the order.
    pub(crate) async fn held_apart(
        &self,
        conversation: &Conversation,
        agents: &[Agent],
        message: &NewMessage,
    ) -> Result<bool, CoreError> {
        let id = &conversation.id;
        // Whoever is called by name is wanted here.
        if !mention::called(&message.text, agents).is_empty() {
            return Ok(false);
        }
        let Some(so_far) = self.store.so_far(id.clone(), LONG, LOOKED_AT).await? else {
            return Ok(false);
        };
        if !another_subject(&message.text, message.at, &so_far)
            || !self.store.hold(id.clone(), message.clone()).await?
        {
            return Ok(false);
        }
        self.tell_message(id, message.clone(), (None, None), None);
        let by = message.by.clone();
        self.tell_offer(id, &message.id, Offer::Open { by });
        Ok(true)
    }

    fn tell_offer(&self, conversation_id: &ConversationId, message_id: &MessageId, offer: Offer) {
        self.tell(Event::Offer {
            conversation_id: conversation_id.clone(),
            message_id: message_id.clone(),
            offer,
        });
    }
}

/// Whether a message written at `at` is clearly of something else. In any doubt it is not: a
/// short one, one that goes on or points back, one that may answer a question, one soon after the
/// last, or one that shares a word with what was said.
fn another_subject(text: &str, at: i64, so_far: &SoFar) -> bool {
    if so_far.asked || at - so_far.last_at < PAUSE_MS {
        return false;
    }
    let mut written = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.chars()
                .flat_map(char::to_lowercase)
                .map(anarchy_store::plain)
                .collect::<String>()
        })
        .peekable();
    if written
        .peek()
        .is_none_or(|first| GOES_ON.contains(&first.as_str()))
        || written.any(|word| POINTS_BACK.contains(&word.as_str()))
    {
        return false;
    }
    let words = word_set(text, usize::MAX);
    if words.len() < WORDS {
        return false;
    }
    let beginning = |word: &str| word.chars().take(SHARED).collect::<String>();
    let new: Vec<String> = words.iter().map(|word| beginning(word)).collect();
    !so_far.said.iter().any(|said| {
        word_set(said, usize::MAX)
            .iter()
            .any(|word| new.contains(&beginning(word)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATER: i64 = PAUSE_MS;

    fn so_far() -> SoFar {
        SoFar {
            last_at: 0,
            asked: false,
            said: vec![
                "Viagem para Recife".to_owned(),
                "Vocês escolheram o Hotel da Aurora. Falta o traslado.".to_owned(),
            ],
        }
    }

    #[test]
    fn another_subject_is_offered_only_when_it_is_clear() {
        let text = "Preciso renovar a carteira de motorista mês que vem";
        assert!(another_subject(text, LATER, &so_far()));
    }

    #[test]
    fn in_doubt_nothing_is_offered() {
        for text in [
            // Too short to tell.
            "Renovar a carteira",
            // Goes on from what was said.
            "E preciso renovar a carteira de motorista mês que vem",
            "Também quero marcar dentista na quinta à tarde",
            // Points back.
            "Quanto tempo leva para renovar isso na próxima semana",
            // Shares a word, in another form.
            "Procure hoteis baratos perto da praia para setembro",
            "Quanto custa o traslado saindo do aeroporto cedo",
        ] {
            assert!(!another_subject(text, LATER, &so_far()), "{text}");
        }
        let text = "Preciso renovar a carteira de motorista mês que vem";
        assert!(!another_subject(text, LATER - 1, &so_far()), "soon after");
        let asked = SoFar {
            asked: true,
            ..so_far()
        };
        assert!(!another_subject(text, LATER, &asked), "answers a question");
    }
}
