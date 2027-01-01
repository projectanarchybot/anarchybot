//! What shows that something a bot says is done was really seen. The bot writes the lines and
//! says which words it read; a line stays only when the program saw those words, and every number
//! in it, in what this answer read. The bot's word alone proves nothing.

use std::sync::Arc;

use anarchy_engine::Action;
use anarchy_store::{
    AttachmentId, ConversationId, MessageId, PersonId, Place, ProjectId, Proof, RoutineId,
    RoutinePlan, Rules, StartedTurn, When,
};
use anarchy_voice::Language;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::{Timestamp, ToSpan, tz::TimeZone};
use serde::Deserialize;

use crate::{
    Core, CoreError, Event, Inner, log,
    making::{
        Written,
        tools::{Delivered, Delivery},
    },
    prompt::cut_line,
    toolbox::{asker_of, only_reads},
};

/// The hour of the day after at which an unchecked answer is looked at again.
const NEXT_MORNING: &str = "09:00";
/// Characters of what was said that go with the request to look again.
const LONGEST_SAID: usize = 600;

/// Lines shown under one answer.
pub(crate) const MOST_CHECKS: usize = 4;
const LONGEST_LINE: usize = 100;
const LONGEST_SAW: usize = 120;
/// Shorter than this, the words would be found almost anywhere.
const SHORTEST_SAW: usize = 3;
/// What is kept of what one answer read: the latest of it, which is what it ends on.
const MOST_SEEN: usize = 256 * 1024;

/// One line as the bot offers it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Claimed {
    pub(crate) line: String,
    saw: String,
}

/// What proves it besides the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Shows {
    /// The file made in this answer.
    File,
    /// The page as the program pictured it last.
    Picture,
    /// The first and the last pictures of it: before and after.
    Change,
}

/// Whether what a tool of this kind gives back was read somewhere, and not written by the bot.
pub(crate) fn reads(tool: &str, action: &Action) -> bool {
    match action {
        Action::Read { .. }
        | Action::Search { .. }
        | Action::Fetch { .. }
        | Action::WebSearch { .. }
        | Action::Lookup { .. }
        | Action::Browser { .. }
        | Action::Connector { .. } => true,
        Action::Own { .. } | Action::Other => only_reads(tool),
        _ => false,
    }
}

/// The name and the request of looking again, in the language of the person.
fn looking_words(language: Language, said: &str) -> (&'static str, String) {
    let (name, ask) = match language {
        Language::Pt => (
            "Olhar de novo",
            "Olhe de novo e confira se isto foi feito. Você disse:",
        ),
        Language::Es => (
            "Mirar otra vez",
            "Mira otra vez y comprueba si esto se hizo. Dijiste:",
        ),
        Language::En => (
            "Look again",
            "Look again and check whether this was done. You said:",
        ),
    };
    (name, format!("{ask}\n{}", cut_line(said, LONGEST_SAID)))
}

/// What one answer read, and the pictures of the page the program took while it did.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    text: String,
    first: Option<String>,
    last: Option<String>,
}

impl Seen {
    pub(crate) fn read(&mut self, text: &str) {
        self.text.push_str(&normal(text));
        self.text.push('\n');
        let over = self.text.len().saturating_sub(MOST_SEEN);
        if over > 0 {
            let from = (over..=self.text.len()).find(|at| self.text.is_char_boundary(*at));
            self.text.drain(..from.unwrap_or_default());
        }
    }

    /// A JPEG in base64.
    pub(crate) fn pictured(&mut self, picture: &str) {
        if self.first.is_none() {
            self.first = Some(picture.to_owned());
        }
        self.last = Some(picture.to_owned());
    }

    /// The first and the last pictures, when the page looked different at the end.
    pub(crate) fn change(&self) -> Option<(&str, &str)> {
        let (first, last) = (self.first.as_deref()?, self.last.as_deref()?);
        (first != last).then_some((first, last))
    }

    pub(crate) fn picture(&self) -> Option<&str> {
        self.last.as_deref()
    }

    /// The lines that hold, each once.
    pub(crate) fn check(&self, claimed: &[Claimed]) -> Vec<String> {
        let mut held: Vec<String> = Vec::new();
        for one in claimed {
            let line = one.line.trim();
            let saw = normal(&one.saw);
            let fits = !line.is_empty()
                && line.chars().count() <= LONGEST_LINE
                && (SHORTEST_SAW..=LONGEST_SAW).contains(&saw.chars().count());
            let said = fits
                && self.text.contains(&saw)
                && numbers(line).all(|number| self.text.contains(number))
                && !held.iter().any(|kept| normal(kept) == normal(line));
            if said && held.len() < MOST_CHECKS {
                held.push(line.to_owned());
            }
        }
        held
    }
}

impl Core {
    /// Makes, once, the routine that looks tomorrow at what an answer could not check.
    ///
    /// # Errors
    ///
    /// Fails when there is no such answer to look at, or it was already asked.
    pub async fn look_again(
        &self,
        project_id: ProjectId,
        by: PersonId,
        conversation_id: ConversationId,
        message_id: MessageId,
    ) -> Result<(), CoreError> {
        self.reach(&by, &conversation_id).await?;
        let found = self
            .inner
            .store
            .look_again(conversation_id.clone(), message_id.clone())
            .await?
            .ok_or(CoreError::Invalid(
                "it is already set to be looked at again",
            ))?;
        let language = self.inner.language_of(by.clone()).await?;
        let (_, zone) = self.inner.zone_of(Some(by.clone())).await?;
        let day = TimeZone::get(&zone)
            .ok()
            .and_then(|zone| {
                Timestamp::now()
                    .to_zoned(zone)
                    .date()
                    .checked_add(1.day())
                    .ok()
            })
            .ok_or(CoreError::Invalid("the day of tomorrow cannot be told"))?;
        let (name, task) = looking_words(language, &found.said);
        let plan = RoutinePlan {
            id: RoutineId::random(),
            name: name.to_owned(),
            agent_id: found.agent_id,
            flow_id: None,
            task,
            on: true,
            // Its last day is the day it runs: it runs once.
            when: When::Clock {
                days: vec![day.weekday().to_monday_one_offset().unsigned_abs()],
                at: NEXT_MORNING.to_owned(),
                month_day: None,
                month: None,
                also: Vec::new(),
            },
            zone,
            place: Place::Same,
            rules: Rules {
                until: Some(day.to_string()),
                ..Rules::default()
            },
        };
        self.save_routine(project_id, plan, by).await?;
        self.inner.tell(Event::Carded {
            conversation_id,
            message_id,
            card: Box::new(found.card),
        });
        Ok(())
    }
}

impl Inner {
    /// Puts under the answer what proves what it says is done, or that nothing does. `unbacked`:
    /// it says something was done that no tool did.
    pub(crate) async fn prove(
        self: &Arc<Self>,
        turn: &StartedTurn,
        claimed: Option<(Vec<Claimed>, Option<Shows>)>,
        seen: &Seen,
        unbacked: bool,
    ) {
        let (claims, shows) = match claimed {
            Some(claimed) => claimed,
            None if unbacked => (Vec::new(), None),
            None => return,
        };
        if let Err(error) = self.put_proof(turn, &claims, shows, seen).await {
            log("could not put the proof under an answer", &error);
        }
    }

    async fn put_proof(
        self: &Arc<Self>,
        turn: &StartedTurn,
        claims: &[Claimed],
        shows: Option<Shows>,
        seen: &Seen,
    ) -> Result<(), CoreError> {
        let mut proof = Proof {
            checks: seen.check(claims),
            ..Proof::default()
        };
        let mask = self.store.mask();
        proof.checks.iter_mut().for_each(|line| mask.hide(line));
        match shows {
            Some(Shows::File) => proof.paper = self.made_in(turn).await?,
            Some(Shows::Picture) => {
                if let Some(picture) = seen.picture() {
                    proof.paper = Some(self.picture_under(turn, "page", picture).await?);
                }
            }
            Some(Shows::Change) => {
                if let Some((before, after)) = seen.change() {
                    proof.before = Some(self.picture_under(turn, "before", before).await?);
                    proof.after = Some(self.picture_under(turn, "after", after).await?);
                }
            }
            None => {}
        }
        proof.unchecked = proof.checks.is_empty() && proof.paper.is_none() && proof.after.is_none();
        let put = self.store.put_card_part(turn.id, "proof", &proof).await?;
        if let Some((conversation_id, message_id, card)) = put {
            self.tell(Event::Carded {
                conversation_id,
                message_id,
                card: Box::new(card),
            });
        }
        Ok(())
    }

    /// The last file the bot made in this answer.
    async fn made_in(&self, turn: &StartedTurn) -> Result<Option<AttachmentId>, CoreError> {
        let files = self.store.attachments(turn.conversation_id.clone()).await?;
        let made = files.into_iter().rfind(|file| {
            file.made
                .as_ref()
                .is_some_and(|made| made.message == turn.answer.id)
        });
        Ok(made.map(|file| file.id))
    }

    /// Keeps a picture the program took as a file of the answer.
    async fn picture_under(
        self: &Arc<Self>,
        turn: &StartedTurn,
        name: &str,
        picture: &str,
    ) -> Result<AttachmentId, CoreError> {
        let content = STANDARD
            .decode(picture)
            .map_err(|_| CoreError::Invalid("the picture could not be read"))?;
        let delivery = Delivery {
            inner: Arc::clone(self),
            turn: Some(turn.id),
            conversation_id: turn.conversation_id.clone(),
            answer: turn.answer.id.clone(),
        };
        let asker: PersonId =
            asker_of(self, Some(turn.id), "nobody is known to have asked").await?;
        let file = Delivered {
            name: format!("{name}.jpg"),
            extension: "jpg",
            written: Written {
                content,
                preview: None,
                left_out: 0,
            },
            detail: String::new(),
            sources: Vec::new(),
        };
        Ok(delivery.hold(asker, file).await?.0)
    }
}

/// Small letters and single spaces, so that how a page was laid out does not matter.
fn normal(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn numbers(line: &str) -> impl Iterator<Item = &str> {
    line.split(|letter: char| !letter.is_ascii_digit())
        .filter(|number| !number.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claimed(line: &str, saw: &str) -> Claimed {
        Claimed {
            line: line.to_owned(),
            saw: saw.to_owned(),
        }
    }

    fn seen(text: &str) -> Seen {
        let mut seen = Seen::default();
        seen.read(text);
        seen
    }

    #[test]
    fn a_claim_without_anything_read_does_not_hold() {
        let held = Seen::default().check(&[claimed("O site já mostra “Pago”", "Pago")]);

        assert!(held.is_empty(), "{held:?}");
    }

    #[test]
    fn a_line_holds_only_when_its_words_and_numbers_were_read() {
        let seen = seen("Conta de luz\n  R$ 184,30   PAGO em 31/12");

        let held = seen.check(&[
            claimed("R$ 184,30, o mesmo valor da conta", "r$ 184,30 pago"),
            claimed("O site já mostra “Pago”", "Pago"),
            claimed("R$ 999,00 pagos", "Pago"),
            claimed("A loja respondeu", "troca aceita"),
            claimed("Está tudo certo", "de"),
        ]);

        assert_eq!(
            held,
            [
                "R$ 184,30, o mesmo valor da conta",
                "O site já mostra “Pago”"
            ]
        );
    }

    #[test]
    fn the_same_check_twice_is_shown_once() {
        let seen = seen("Pago");

        let held = seen.check(&[
            claimed("O site mostra Pago", "Pago"),
            claimed("o site mostra  pago", "pago"),
        ]);

        assert_eq!(held, ["O site mostra Pago"]);
    }

    #[test]
    fn a_page_that_ends_as_it_began_has_no_before_and_after() {
        let mut seen = Seen::default();
        seen.pictured("one");
        assert_eq!(seen.change(), None);
        seen.pictured("one");
        assert_eq!(seen.change(), None);
        seen.pictured("two");
        assert_eq!(seen.change(), Some(("one", "two")));
    }

    #[test]
    fn what_the_bot_wrote_is_no_evidence() {
        let write = Action::Write {
            paths: vec!["a".to_owned()],
        };
        assert!(!reads("write_file", &write));
        assert!(!reads(
            "things_put",
            &Action::Own {
                about: String::new()
            }
        ));
    }
}
