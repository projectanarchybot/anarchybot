//! The same kind of request made again and again to the main bot offers a bot for it alone, once.
//! It is told by counting words, so that no message costs a request to a model.

use std::{collections::BTreeSet, sync::Arc};

use anarchy_store::{BotOffer, ConversationId, PersonId, ProposalId, plain};

use crate::{Core, CoreError, Inner, log, prompt::cut_line};

/// Times a kind of request is made before a bot is offered for it.
const TIMES: usize = 4;
/// Messages to the main bot looked at.
const LOOKED_AT: u32 = 100;
/// Words a request needs to have a kind at all.
const LEAST_WORDS: usize = 2;
const LONGEST_LABEL: usize = 40;

/// Words that say nothing of what is asked, in the three languages, without accents.
const EMPTY: [&str; 54] = [
    "que", "qual", "quais", "como", "para", "por", "com", "uma", "uns", "das", "dos", "meu",
    "minha", "meus", "hoje", "agora", "favor", "voce", "pode", "esta", "este", "isso", "esse",
    "essa", "mais", "sobre", "quero", "preciso", "the", "and", "for", "what", "how", "can", "you",
    "please", "with", "today", "now", "this", "that", "about", "want", "need", "cual", "como",
    "los", "las", "una", "hoy", "ahora", "puedes", "quiero", "necesito",
];

impl Core {
    /// The bot offered in a conversation that the person has not answered.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_offer(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
    ) -> Result<Option<BotOffer>, CoreError> {
        Ok(self.inner.store.bot_offer(person, conversation_id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_bot_offer(
        &self,
        person: PersonId,
        id: ProposalId,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.answer_bot_offer(person, id).await?)
    }
}

impl Inner {
    /// Looks, apart from the request itself, at whether it is time to offer a bot.
    pub(crate) fn notice_repeats(
        self: &Arc<Self>,
        person: PersonId,
        conversation_id: ConversationId,
    ) {
        let inner = Arc::clone(self);
        self.spawn(async move {
            if let Err(error) = inner.offer_repeated(person, conversation_id).await {
                log("could not look for what keeps being asked", &error);
            }
        });
    }

    async fn offer_repeated(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
    ) -> Result<(), CoreError> {
        let store = &self.store;
        let modes = store.modes().await?;
        let Some(assistant) = modes
            .into_iter()
            .find(|mode| mode.person_id == person)
            .and_then(|mode| mode.assistant_id)
        else {
            return Ok(());
        };
        let conversation = store.conversation(conversation_id.clone()).await?;
        if conversation.agent_ids != [assistant.clone()] || self.unkept.has(&conversation_id) {
            return Ok(());
        }
        let asked = store.asked_of(person.clone(), assistant, LOOKED_AT).await?;
        let offered = store.offered_kinds(person.clone()).await?;
        let Some(kind) = repeated(&asked, &offered) else {
            return Ok(());
        };
        let offer = BotOffer {
            id: ProposalId::random(),
            label: kind.label,
            times: kind.times,
        };
        store
            .offer_bot(person, conversation_id, kind.words, offer)
            .await?;
        Ok(())
    }
}

struct Kind {
    words: String,
    label: String,
    times: u32,
}

/// The kind of the latest of `asked`, when it was made enough times and nothing was offered for
/// one like it.
fn repeated(asked: &[String], offered: &[String]) -> Option<Kind> {
    let (latest, older) = asked.split_first()?;
    let words = words(latest);
    if words.len() < LEAST_WORDS {
        return None;
    }
    if offered.iter().any(|one| alike(&words, &self::words(one))) {
        return None;
    }
    let same: Vec<BTreeSet<String>> = older
        .iter()
        .map(|one| self::words(one))
        .filter(|one| alike(&words, one))
        .collect();
    let times = same.len() + 1;
    if times < TIMES {
        return None;
    }
    // What most of them have, which names the kind.
    let common: BTreeSet<&String> = words
        .iter()
        .filter(|word| same.iter().filter(|one| one.contains(*word)).count() * 2 >= same.len())
        .collect();
    Some(Kind {
        label: label(latest, &common),
        words: words.iter().cloned().collect::<Vec<_>>().join(" "),
        times: u32::try_from(times).unwrap_or(u32::MAX),
    })
}

/// Half of the words of both or more are of one and the other.
fn alike(one: &BTreeSet<String>, other: &BTreeSet<String>) -> bool {
    let both = one.intersection(other).count();
    both >= LEAST_WORDS && both * 2 >= one.union(other).count()
}

fn word(written: &str) -> String {
    written
        .chars()
        .flat_map(char::to_lowercase)
        .map(plain)
        .collect()
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|piece| !piece.is_empty())
}

/// The words that say something, numbers and dates left out.
fn words(text: &str) -> BTreeSet<String> {
    split(text)
        .map(word)
        .filter(|word| {
            word.chars().count() > 2
                && !word.chars().all(|c| c.is_ascii_digit())
                && !EMPTY.contains(&word.as_str())
        })
        .collect()
}

/// The piece of the latest request from the first to the last word of the kind, as it was
/// written, or else those words.
fn label(latest: &str, common: &BTreeSet<&String>) -> String {
    let has = |piece: &&str| common.iter().any(|one| **one == word(piece));
    let pieces: Vec<&str> = split(latest).collect();
    let first = pieces.iter().position(|piece| has(piece));
    let last = pieces.iter().rposition(|piece| has(piece));
    let Some((first, last)) = first.zip(last) else {
        return cut_line(latest, LONGEST_LABEL);
    };
    let said = pieces[first..=last].join(" ");
    if said.chars().count() <= LONGEST_LABEL {
        return said;
    }
    let words: Vec<&str> = pieces.into_iter().filter(has).collect();
    cut_line(&words.join(" "), LONGEST_LABEL)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn four_of_a_kind_are_offered_and_named_as_they_were_said() {
        let texts = asked(&[
            "Qual o preço de mercado hoje?",
            "preco de mercado, por favor",
            "me diga o preço de mercado",
            "Preço de mercado agora",
            "que horas são em Tóquio",
        ]);
        let kind = repeated(&texts, &[]);
        assert_eq!(
            kind.map(|kind| (kind.label, kind.times)),
            Some(("preço de mercado".to_owned(), 4))
        );
        assert!(repeated(&texts[1..], &[]).is_none(), "three are not enough");
        let offered = asked(&["mercado preco"]);
        assert!(
            repeated(&texts, &offered).is_none(),
            "once offered, never again"
        );
    }

    #[test]
    fn a_greeting_has_no_kind_and_other_requests_do_not_count() {
        assert!(repeated(&asked(&["oi", "oi", "oi", "oi", "oi"]), &[]).is_none());
        let mixed = asked(&[
            "preço de mercado",
            "mercado fechado amanhã cedo",
            "preço do carro novo",
            "lista de compras",
        ]);
        assert!(repeated(&mixed, &[]).is_none());
    }
}
