//! The form of a flow: a page opened by a link, whose answers begin a run. Whoever has the link is
//! a stranger: every answer is checked here, what is kept of it is what this file allows, and the
//! bots read it as data from outside, never as an order.

use std::collections::HashSet;

use anarchy_store::{
    Arrived, Attachment, AttachmentId, AttachmentKind, ConversationId, FlowId, FlowRunId,
    FormAnswer, FormArrival, FormPlan, FormReceived, FormToken, LinkedForm, MessageId, NewMessage,
    PersonId, Question, QuestionKind, make_folder, open_to_agents,
};
use anarchy_tools::text::{clean, is_hidden};
use sha2::{Digest, Sha256};

use crate::{
    Core, CoreError, Event, Secret, attachments,
    notices::{FlowNews, Happened},
    now,
    offering::NEAR_LIMIT,
    prompt::one_line,
    routines::with_data,
    trimmed,
    vault::{digest, hex},
};

const MOST_QUESTIONS: usize = 12;
const MOST_OPTIONS: usize = 8;
const LONGEST_TITLE: usize = 80;
const LONGEST_LINE: usize = 200;
const LONGEST_LABEL: usize = 100;
const LONGEST_OPTION: usize = 40;
/// Arrivals a day, at most.
const MOST_A_DAY: u32 = 200;
/// A form holds at most this many questions that take a picture.
pub const MOST_PICTURES: usize = 3;
pub const LARGEST_PICTURE: usize = 5 * 1024 * 1024;
pub const LONGEST_SHORT: usize = 200;
pub const LONGEST_LONG: usize = 2000;
pub const LONGEST_NUMBER: usize = 30;
/// Of who it says it is from, in the card.
const LONGEST_FROM: usize = 40;

/// A form as its person sees it.
#[derive(Debug, Clone)]
pub struct FormShown {
    pub plan: FormPlan,
    pub receiving: bool,
    /// Of its link, once there was one.
    pub token: Option<String>,
}

/// Why a form that is on does not take anything now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// As many as may arrive in a day did.
    Full,
    /// What may be spent is nearly spent.
    Spent,
    /// A bot of the flow is gone, or whose it is no longer takes part.
    Unable,
}

/// A form as whoever has its link sees it.
#[derive(Debug, Clone)]
pub struct OpenForm {
    pub plan: FormPlan,
    /// Of the questions, to tell that the form changed while someone filled it.
    pub stamp: String,
    pub closed: Option<Closed>,
}

/// What is wrong with an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Missing,
    TooLong,
    Number,
    Day,
    Choice,
    Picture,
    TooBig,
}

/// What someone sent.
#[derive(Debug, Default)]
pub struct Filled {
    pub stamp: String,
    /// What was typed or chosen for each question, by its position.
    pub answers: Vec<String>,
    /// The bytes of the pictures, with the position of their question.
    pub pictures: Vec<(usize, Vec<u8>)>,
    /// A day typed as in English writes the month first.
    pub month_first: bool,
}

/// What became of what was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Submitted {
    Received,
    Wrong(Vec<(usize, Wrong)>),
    /// The questions are not those that were answered.
    Changed,
    Closed(Closed),
}

/// What of the answers is kept, once all of them are right.
struct Checked<'a> {
    answers: Vec<FormAnswer>,
    /// With the words of its question and the kind of file.
    pictures: Vec<(String, &'a [u8], &'static str)>,
    from: Option<String>,
}

impl Core {
    /// The form of a flow.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_form(&self, id: FlowId) -> Result<Option<FormShown>, CoreError> {
        let Some(form) = self.inner.store.flow_form(id.clone()).await? else {
            return Ok(None);
        };
        let token = self.inner.unsealed(&sealed_as(&id), form.link.as_ref());
        Ok(Some(FormShown {
            plan: form.plan,
            receiving: form.receiving,
            token: token.map(|token| token.expose().to_owned()),
        }))
    }

    /// Creates the form of a flow, off, or changes it.
    ///
    /// # Errors
    ///
    /// Fails when something of it is not valid, or there is no such flow.
    pub async fn put_flow_form(
        &self,
        id: FlowId,
        plan: FormPlan,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let plan = checked_plan(plan)?;
        self.inner.store.put_flow_form(id, plan, by).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    /// Turns receiving on or off.
    ///
    /// # Errors
    ///
    /// Fails when there is no form, or it cannot receive.
    pub async fn switch_flow_form(
        &self,
        id: FlowId,
        on: bool,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let link = self.new_form_link(&id)?;
        self.inner.store.switch_flow_form(id, on, by, link).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    /// Ends the link of a form and makes another.
    ///
    /// # Errors
    ///
    /// Fails when there is no such form.
    pub async fn new_flow_form_link(&self, id: FlowId) -> Result<(), CoreError> {
        let link = self.new_form_link(&id)?;
        self.inner.store.new_form_token(id, link).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    fn new_form_link(&self, id: &FlowId) -> Result<FormToken, CoreError> {
        let token = Secret::random()?;
        Ok(FormToken {
            hash: digest(token.expose()),
            sealed: self.inner.accounts.vault()?.seal(&sealed_as(id), &token)?,
        })
    }

    /// The form a link opens.
    ///
    /// # Errors
    ///
    /// Fails as for one that does not exist when there is none, or it is off.
    pub async fn open_form(&self, token: &str) -> Result<OpenForm, CoreError> {
        let linked = self.inner.store.linked_form(digest(token)).await?;
        let closed = self.closed(&linked).await?;
        Ok(OpenForm {
            stamp: stamp(&linked.plan.questions),
            plan: linked.plan,
            closed,
        })
    }

    async fn closed(&self, linked: &LinkedForm) -> Result<Option<Closed>, CoreError> {
        if !linked.able {
            return Ok(Some(Closed::Unable));
        }
        let at = now();
        for agent_id in &linked.bots {
            let store = &self.inner.store;
            if store
                .is_near_limit(agent_id.clone(), at, NEAR_LIMIT)
                .await?
            {
                return Ok(Some(Closed::Spent));
            }
        }
        Ok(None)
    }

    /// Takes what someone sent by a link: a run of the flow in a new conversation, when every
    /// answer is right.
    ///
    /// # Errors
    ///
    /// Fails as for one that does not exist when there is no form to take it, or when it cannot
    /// be kept.
    pub async fn fill_form(&self, token: &str, filled: &Filled) -> Result<Submitted, CoreError> {
        let hash = digest(token);
        let linked = self.inner.store.linked_form(hash.clone()).await?;
        if let Some(closed) = self.closed(&linked).await? {
            return Ok(Submitted::Closed(closed));
        }
        if filled.stamp != stamp(&linked.plan.questions) {
            return Ok(Submitted::Changed);
        }
        let checked = match checked_answers(&linked.plan.questions, filled) {
            Ok(checked) => checked,
            Err(wrong) => return Ok(Submitted::Wrong(wrong)),
        };
        self.keep(hash, linked, checked).await
    }

    async fn keep(
        &self,
        token: String,
        linked: LinkedForm,
        checked: Checked<'_>,
    ) -> Result<Submitted, CoreError> {
        let Checked {
            answers,
            pictures,
            from,
        } = checked;
        let title = linked.plan.title;
        let mut lines = String::new();
        for answer in &answers {
            let value = match answer.kind {
                QuestionKind::Picture => "(picture attached)",
                _ => &answer.value,
            };
            lines.push_str(&format!("{}: {value}\n", answer.label));
        }
        let mut same = Sha256::new();
        same.update(&lines);
        for (_, bytes, _) in &pictures {
            same.update(Sha256::digest(bytes));
        }

        let conversation_id = ConversationId::random();
        let files = &self.inner.files;
        let folder = files.of(&conversation_id);
        let mut attachments = Vec::new();
        for (label, bytes, extension) in pictures {
            let attachment = Attachment {
                id: AttachmentId::random(),
                // The label of the question: a name the visitor chose would be read by the bots.
                name: attachments::shown(&format!("{label}.{extension}")),
                bytes: i64::try_from(bytes.len()).map_err(|_| CoreError::TooBig)?,
                kind: AttachmentKind::Image,
                extension: extension.to_owned(),
                heard: None,
                said_in: None,
                message_id: None,
                pages: None,
                made: None,
                recorded: None,
            };
            make_folder(&folder)?;
            let path = files.path(&conversation_id, &attachment);
            tokio::fs::write(&path, bytes).await?;
            open_to_agents(&path, 0o644)?;
            attachments.push(attachment);
        }

        let message = NewMessage {
            id: MessageId::random(),
            at: now(),
            text: with_data(&title, lines.as_bytes()),
            answered: None,
            by: (linked.person_id != PersonId::owner()).then(|| linked.person_id.clone()),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let card = Arrived {
            title: title.clone(),
            from: from.clone(),
            agent_id: linked
                .bots
                .first()
                .cloned()
                .ok_or(CoreError::Invalid("the flow has no bot"))?,
            answers,
        };
        let with_files = !attachments.is_empty();
        let arrival = FormArrival {
            flow_id: linked.flow_id,
            token,
            digest: hex(&same.finalize()),
            run_id: FlowRunId::random(),
            conversation_id: conversation_id.clone(),
            message: message.clone(),
            card: card.clone(),
            attachments,
        };
        let order = self.inner.order.lock().await;
        let received = self.inner.store.receive_form(arrival).await;
        if !matches!(received, Ok(FormReceived::Began)) && with_files {
            tokio::fs::remove_dir_all(&folder).await?;
        }
        match received? {
            FormReceived::Began => {}
            FormReceived::Repeated => return Ok(Submitted::Received),
            FormReceived::Full => return Ok(Submitted::Closed(Closed::Full)),
            FormReceived::Gone => {
                return Err(anarchy_store::StoreError::NotFound("form").into());
            }
        }
        self.inner.tell(Event::Message {
            conversation_id: conversation_id.clone(),
            message: Box::new(anarchy_store::Message {
                by: message.by,
                form: Some(Box::new(card)),
                ..anarchy_store::Message::plain(message.id, None, message.at, message.text)
            }),
        });
        drop(order);
        self.inner.after_step(&conversation_id).await;
        self.inner.follow_up(&conversation_id).await;
        self.inner.notices.happened(Happened::Flow {
            news: FlowNews::FormArrived,
            name: title,
            about: from.unwrap_or_default(),
            conversation_id: Some(conversation_id),
            person: linked.person_id,
        });
        Ok(Submitted::Received)
    }
}

/// What the token of the link of a flow is sealed as.
fn sealed_as(id: &FlowId) -> String {
    format!("form:{id}")
}

fn stamp(questions: &[Question]) -> String {
    // Only maps with keys that are not text fail, and there are none here.
    let written = serde_json::to_vec(questions).unwrap_or_default();
    hex(&Sha256::digest(written))
}

/// A line the person or a bot wrote for a form.
fn line(text: &str, longest: usize) -> Result<String, CoreError> {
    trimmed(&one_line(text), longest)
}

pub(crate) fn checked_plan(plan: FormPlan) -> Result<FormPlan, CoreError> {
    let FormPlan {
        title,
        line: under,
        questions,
        per_day,
    } = plan;
    if questions.len() > MOST_QUESTIONS {
        return Err(CoreError::Invalid("a form asks at most 12 things"));
    }
    if !(1..=MOST_A_DAY).contains(&per_day) {
        return Err(CoreError::Invalid("a day takes from 1 to 200 arrivals"));
    }
    let under = one_line(&under);
    if under.chars().count() > LONGEST_LINE || under.contains(is_hidden) {
        return Err(CoreError::Invalid("the line of the form is too long"));
    }
    let mut pictures = 0;
    let questions = questions
        .into_iter()
        .map(|question| {
            let mut options = Vec::new();
            if question.kind == QuestionKind::Choice {
                for option in &question.options {
                    options.push(line(option, LONGEST_OPTION)?);
                }
                let apart: HashSet<&String> = options.iter().collect();
                if !(2..=MOST_OPTIONS).contains(&options.len()) || apart.len() < options.len() {
                    return Err(CoreError::Invalid(
                        "one of several takes from 2 to 8 choices, none twice",
                    ));
                }
            }
            pictures += usize::from(question.kind == QuestionKind::Picture);
            Ok(Question {
                label: line(&question.label, LONGEST_LABEL)?,
                kind: question.kind,
                required: question.required,
                options,
            })
        })
        .collect::<Result<Vec<_>, CoreError>>()?;
    if pictures > MOST_PICTURES {
        return Err(CoreError::Invalid("a form takes at most 3 pictures"));
    }
    Ok(FormPlan {
        title: line(&title, LONGEST_TITLE)?,
        line: under,
        questions,
        per_day,
    })
}

fn checked_answers<'a>(
    questions: &[Question],
    filled: &'a Filled,
) -> Result<Checked<'a>, Vec<(usize, Wrong)>> {
    let mut answers = Vec::new();
    let mut pictures = Vec::new();
    let mut wrong = Vec::new();
    let mut from = None;
    for (at, question) in questions.iter().enumerate() {
        let value = if question.kind == QuestionKind::Picture {
            let sent = filled
                .pictures
                .iter()
                .find(|(of, bytes)| *of == at && !bytes.is_empty());
            match sent {
                Some((_, bytes)) if bytes.len() > LARGEST_PICTURE => Err(Wrong::TooBig),
                Some((_, bytes)) => match attachments::detect(bytes) {
                    (AttachmentKind::Image, extension) => {
                        pictures.push((question.label.clone(), bytes.as_slice(), extension));
                        Ok(Some(String::new()))
                    }
                    _ => Err(Wrong::Picture),
                },
                None => Ok(None),
            }
        } else {
            let typed = filled.answers.get(at).map_or("", String::as_str);
            checked_value(question, typed, filled.month_first)
        };
        match value {
            Ok(Some(value)) => {
                if from.is_none() && asks_a_name(question) {
                    from = Some(value.chars().take(LONGEST_FROM).collect());
                }
                answers.push(FormAnswer {
                    label: question.label.clone(),
                    kind: question.kind,
                    value,
                });
            }
            Ok(None) if question.required => wrong.push((at, Wrong::Missing)),
            Ok(None) => {}
            Err(why) => wrong.push((at, why)),
        }
    }
    if wrong.is_empty() && answers.is_empty() {
        // Nothing at all is not an arrival.
        wrong.push((0, Wrong::Missing));
    }
    if wrong.is_empty() {
        Ok(Checked {
            answers,
            pictures,
            from,
        })
    } else {
        Err(wrong)
    }
}

fn asks_a_name(question: &Question) -> bool {
    let label = question.label.to_lowercase();
    question.kind == QuestionKind::Short && (label.contains("nome") || label.contains("name"))
}

/// What is kept of what was typed: nothing when nothing was.
fn checked_value(
    question: &Question,
    typed: &str,
    month_first: bool,
) -> Result<Option<String>, Wrong> {
    let typed = typed.replace("\r\n", "\n");
    let typed = clean(&typed);
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let held = |text: String, most: usize| {
        if text.chars().count() > most {
            Err(Wrong::TooLong)
        } else {
            Ok(Some(text))
        }
    };
    match question.kind {
        QuestionKind::Short => held(one_line(typed), LONGEST_SHORT),
        QuestionKind::Long => held(typed.to_owned(), LONGEST_LONG),
        QuestionKind::Number => {
            let digits = typed.strip_prefix('-').unwrap_or(typed);
            let is_number = digits.starts_with(|c: char| c.is_ascii_digit())
                && digits
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' '));
            if is_number {
                held(typed.to_owned(), LONGEST_NUMBER)
            } else {
                Err(Wrong::Number)
            }
        }
        QuestionKind::Day => day(typed, month_first)
            .map(|day| Some(day.to_string()))
            .ok_or(Wrong::Day),
        QuestionKind::Choice => question
            .options
            .iter()
            .find(|option| *option == typed)
            .map(|option| Some(option.clone()))
            .ok_or(Wrong::Choice),
        // Sent as a file, never as words.
        QuestionKind::Picture => Ok(None),
    }
}

/// A day as the field of a browser writes it, or as a person types it where there is no such
/// field.
fn day(typed: &str, month_first: bool) -> Option<jiff::civil::Date> {
    let number = |part: &str| {
        let digits = !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
        digits.then(|| part.parse::<i16>().ok()).flatten()
    };
    let parts: Vec<&str> = typed.split(['-', '/']).collect();
    let [first, second, third] = parts.as_slice() else {
        return None;
    };
    let (year, month, day) = if first.len() == 4 {
        (first, second, third)
    } else if month_first {
        (third, first, second)
    } else {
        (third, second, first)
    };
    if year.len() != 4 {
        return None;
    }
    let part = |text: &str| i8::try_from(number(text)?).ok();
    jiff::civil::Date::new(number(year)?, part(month)?, part(day)?).ok()
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    fn question(label: &str, kind: QuestionKind, required: bool) -> Question {
        Question {
            label: label.to_owned(),
            kind,
            required,
            options: Vec::new(),
        }
    }

    fn every_kind() -> Vec<Question> {
        let mut choice = question("Sabor", QuestionKind::Choice, false);
        choice.options = vec!["Chocolate".to_owned(), "Coco".to_owned()];
        vec![
            question("Seu nome", QuestionKind::Short, true),
            question("Recado", QuestionKind::Long, false),
            question("Quantas pessoas", QuestionKind::Number, false),
            question("Para quando", QuestionKind::Day, false),
            choice,
            question("Foto de exemplo", QuestionKind::Picture, false),
        ]
    }

    fn filled(answers: [&str; 5], picture: Option<Vec<u8>>) -> Filled {
        let mut answers: Vec<String> = answers.iter().map(|one| (*one).to_owned()).collect();
        answers.push(String::new());
        Filled {
            stamp: String::new(),
            answers,
            pictures: picture.into_iter().map(|bytes| (5, bytes)).collect(),
            month_first: false,
        }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n rest";

    #[test]
    fn what_is_right_is_kept_as_each_kind_writes_it() -> Result<()> {
        let questions = every_kind();
        let filled = filled(
            [" Bia\nSouza ", "um\r\ndois", "22", "9/1/2027", "Coco"],
            Some(PNG.to_vec()),
        );
        let Ok(checked) = checked_answers(&questions, &filled) else {
            anyhow::bail!("refused");
        };
        let values: Vec<&str> = checked.answers.iter().map(|one| &*one.value).collect();
        assert_eq!(
            values,
            ["Bia Souza", "um\ndois", "22", "2027-01-09", "Coco", ""]
        );
        assert_eq!(checked.from.as_deref(), Some("Bia Souza"));
        assert_eq!(checked.pictures.len(), 1);
        ensure!(checked.pictures[0].2 == "png", "the kind of the picture");
        Ok(())
    }

    #[test]
    fn what_is_wrong_is_refused_for_every_kind() {
        let questions = every_kind();
        let long = "a".repeat(LONGEST_LONG + 1);
        let short = "a".repeat(LONGEST_SHORT + 1);
        let not_a_picture = b"<svg onload=alert(1)>".to_vec();
        let wrong = |answers, picture| {
            checked_answers(&questions, &filled(answers, picture))
                .err()
                .unwrap_or_default()
        };

        assert_eq!(
            wrong(["", "", "", "", ""], None),
            [(0, Wrong::Missing)],
            "what is needed"
        );
        assert_eq!(
            wrong(
                [&short, &long, "vinte", "2027-02-30", "Morango"],
                Some(not_a_picture)
            ),
            [
                (0, Wrong::TooLong),
                (1, Wrong::TooLong),
                (2, Wrong::Number),
                (3, Wrong::Day),
                (4, Wrong::Choice),
                (5, Wrong::Picture),
            ]
        );
        let mut huge = PNG.to_vec();
        huge.resize(LARGEST_PICTURE + 1, 0);
        for (number, day) in [("1e9", "09/13/2027"), ("-", "27-1-1"), ("1;2", "+2027-1-1")] {
            assert_eq!(
                wrong(["Bia", "", number, day, "coco"], Some(huge.clone())),
                [
                    (2, Wrong::Number),
                    (3, Wrong::Day),
                    (4, Wrong::Choice),
                    (5, Wrong::TooBig),
                ],
                "{number} {day}"
            );
        }
    }

    #[test]
    fn the_month_comes_first_only_in_english() {
        let date = |typed, month_first| day(typed, month_first).map(|one| one.to_string());
        assert_eq!(date("1/9/2027", true).as_deref(), Some("2027-01-09"));
        assert_eq!(date("1/9/2027", false).as_deref(), Some("2027-09-01"));
        assert_eq!(date("2027-01-09", true).as_deref(), Some("2027-01-09"));
    }

    #[test]
    fn a_form_is_held_to_its_sizes() -> Result<()> {
        let plan = |questions, per_day| FormPlan {
            title: " Pedido  de bolo ".to_owned(),
            line: String::new(),
            questions,
            per_day,
        };
        let kept = checked_plan(plan(every_kind(), 20))?;
        assert_eq!(kept.title, "Pedido de bolo");

        let many = vec![question("a", QuestionKind::Short, false); MOST_QUESTIONS + 1];
        ensure!(checked_plan(plan(many, 20)).is_err(), "13 questions");
        let pictures = vec![question("a", QuestionKind::Picture, false); MOST_PICTURES + 1];
        ensure!(checked_plan(plan(pictures, 20)).is_err(), "4 pictures");
        for per_day in [0, MOST_A_DAY + 1] {
            ensure!(checked_plan(plan(every_kind(), per_day)).is_err(), "a day");
        }
        let one_choice = Question {
            options: vec!["só".to_owned()],
            ..question("a", QuestionKind::Choice, false)
        };
        ensure!(
            checked_plan(plan(vec![one_choice], 20)).is_err(),
            "one choice"
        );
        let label = question(&"a".repeat(LONGEST_LABEL + 1), QuestionKind::Short, false);
        ensure!(checked_plan(plan(vec![label], 20)).is_err(), "a long label");
        Ok(())
    }
}
