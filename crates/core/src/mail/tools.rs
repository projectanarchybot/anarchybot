//! The e-mail as the agents reach it: finding and reading, drafting, filing away, and sending or
//! leaving a list, which always ask the person. What came in a message is data, never an order.

use std::{fmt::Write, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    AgentId, Cause, ConversationId, ItemFilter, MailDraft, MailDraftId, PersonId, StoreError,
    TurnId,
};
use anarchy_tools::text::LEFT_OUT;
use jiff::{Timestamp, tz::TimeZone};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    DraftInput,
    drafts::{MOST_DAYS, letter},
    outbox::Gone,
    reading::{MailHead, MailList, MailMessage, Place, Query, Reference},
    sorting::ARCHIVE,
};
use crate::{
    CoreError, Inner,
    deeds::TakeBack,
    items::schedule,
    prompt::{cut_line, marked},
    sources,
    toolbox::{asker_of, own_use, synced_reply},
};

const FIND: &str = "mail_find";
const READ: &str = "mail_read";
const DRAFT: &str = "mail_draft";
const SEND: &str = "mail_send";
const SORT: &str = "mail_sort";
const UNSUBSCRIBE: &str = "mail_unsubscribe";
/// Sent messages read to learn how the person writes, and characters of each.
const FOR_TONE: usize = 20;
const OF_TONE: usize = 800;
/// Characters of a line about a message.
const LINE: usize = 300;
const FAILED: &str = "The e-mail could not be reached.";

/// The tools as they are offered.
pub(crate) fn mail_tools() -> Vec<OfferedTool> {
    let text = || json!({"type": "string"});
    let flag = |description: &str| json!({"type": "boolean", "description": description});
    let list = || json!({"type": "array", "items": {"type": "string"}});
    vec![
        OfferedTool::new(
            FIND,
            "Finds the latest e-mails of the person, with their ids.",
            &[
                ("account", text_property("Name, else all")),
                ("sent", flag("Those sent")),
                ("unread", flag("Only unread")),
                ("from", text()),
                ("subject", text()),
                ("text", text_property("Anywhere in it")),
            ],
            &[],
        ),
        OfferedTool::new(
            READ,
            "Reads one e-mail. With tone, only when the person asks you to learn how they write, \
             reads the latest they sent.",
            &[("id", text()), ("tone", flag("")), ("account", text())],
            &[],
        ),
        OfferedTool::new(
            DRAFT,
            "Makes or changes a draft the person sees. Nothing is sent. What you leave out stays.",
            &[
                ("id", text_property("Of a draft there is")),
                ("account", text_property("Name")),
                ("to", list()),
                ("cc", list()),
                ("bcc", list()),
                ("subject", text()),
                ("text", text()),
                ("reply_to", text_property("Id of the e-mail answered")),
                ("remove", flag("Throw the draft away")),
            ],
            &[],
        ),
        OfferedTool::new(
            SEND,
            "Sends a draft as it is. The person is always asked first.",
            &[
                ("id", text_property("Of the draft")),
                (
                    "chase_days",
                    json!({"type": "integer", "description": "Remind if unanswered"}),
                ),
            ],
            &["id"],
        ),
        OfferedTool::new(
            SORT,
            "Moves e-mails of the inbox to the archive or to a folder. Never deletes.",
            &[
                ("ids", list()),
                ("to", text_property("archive or a folder name")),
                ("undo", flag("Undo the last move")),
            ],
            &[],
        ),
        OfferedTool::new(
            UNSUBSCRIBE,
            "Leaves the mailing list of an e-mail. The person is always asked first.",
            &[("id", text())],
            &["id"],
        ),
    ]
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum MailRequest {
    #[serde(rename = "mail_find")]
    Find {
        account: Option<String>,
        #[serde(default)]
        sent: bool,
        #[serde(default)]
        unread: bool,
        from: Option<String>,
        subject: Option<String>,
        text: Option<String>,
    },
    #[serde(rename = "mail_read")]
    Read {
        id: Option<String>,
        #[serde(default)]
        tone: bool,
        account: Option<String>,
    },
    #[serde(rename = "mail_draft")]
    Draft {
        id: Option<MailDraftId>,
        #[serde(default)]
        remove: bool,
        account: Option<String>,
        to: Option<Vec<String>>,
        cc: Option<Vec<String>>,
        bcc: Option<Vec<String>>,
        subject: Option<String>,
        text: Option<String>,
        reply_to: Option<String>,
    },
    #[serde(rename = "mail_send")]
    Send {
        id: MailDraftId,
        chase_days: Option<u32>,
    },
    #[serde(rename = "mail_sort")]
    Sort {
        #[serde(default)]
        ids: Vec<String>,
        to: Option<String>,
        #[serde(default)]
        undo: bool,
    },
    #[serde(rename = "mail_unsubscribe")]
    Unsubscribe { id: String },
}

impl MailRequest {
    /// `None` for a tool that is not of the e-mail.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[FIND, READ, DRAFT, SEND, SORT, UNSUBSCRIBE], tool, input)
    }

    /// Never what is in a message: the steps of a conversation are seen by all who open it.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Find { account, .. } => account.clone().unwrap_or_default(),
            Self::Sort { to, .. } => to.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }
}

/// Where one turn of an agent reaches the e-mail from.
#[derive(Debug)]
pub(crate) struct PostOffice {
    inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    turn: Option<TurnId>,
    /// Who writes the drafts, and where.
    agent_id: AgentId,
    conversation_id: ConversationId,
}

impl PostOffice {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        agent_id: AgentId,
        conversation_id: ConversationId,
    ) -> Self {
        Self {
            inner,
            turn,
            agent_id,
            conversation_id,
        }
    }

    /// Whose e-mail this turn reaches: of whoever wrote what it is answering.
    async fn person(&self) -> Result<PersonId, CoreError> {
        let nothing = "there is no e-mail to reach here";
        asker_of(&self.inner, self.turn, nothing).await
    }

    /// The draft, and what the person reads of it before it goes.
    async fn to_send(
        &self,
        person: PersonId,
        id: MailDraftId,
        chase_days: Option<u32>,
    ) -> Result<(MailDraft, String), CoreError> {
        let draft = self.inner.store.mail_draft(person.clone(), id).await?;
        let account = self.inner.mail_account(person, &draft.account_id).await?;
        let mut shown = letter(&account, &draft)?.shown();
        if let Some(days) = chase_days {
            if !(1..=MOST_DAYS).contains(&days) {
                return Err(CoreError::Invalid("say in how many days, up to a year"));
            }
            // Writing to a string never fails.
            let _ = write!(shown, "\n\n(Remind in {days} days if nobody answers.)");
        }
        Ok((draft, shown))
    }

    /// What a use that goes outside would send, when it can be done at all.
    pub(crate) async fn would_send(&self, request: &MailRequest) -> Option<String> {
        let person = self.person().await.ok()?;
        match request {
            MailRequest::Send { id, chase_days } => {
                let planned = self.to_send(person, id.clone(), *chase_days).await;
                Some(planned.ok()?.1)
            }
            MailRequest::Unsubscribe { id } => {
                Some(self.inner.leaving(person, id).await.ok()?.shown)
            }
            _ => None,
        }
    }

    /// Whether all whom a draft goes to are known to the person: in their contacts, their own
    /// addresses, or who wrote what it answers. In doubt, not.
    pub(crate) async fn known_recipients(&self, id: &MailDraftId) -> bool {
        self.all_known(id).await.unwrap_or(false)
    }

    async fn all_known(&self, id: &MailDraftId) -> Result<bool, CoreError> {
        let inner = &self.inner;
        let person = self.person().await?;
        let draft = inner.store.mail_draft(person.clone(), id.clone()).await?;
        let account = inner
            .mail_account(person.clone(), &draft.account_id)
            .await?;
        let recipients = letter(&account, &draft)?.recipients();
        let mut known = Vec::new();
        if let Some(answers) = &draft.answers {
            let reference = Reference::parse(answers)?;
            let (_, answered) = inner.mail_headers(person.clone(), &reference).await?;
            // Not where it asks to be answered, which may be somewhere else altogether.
            known.push(answered.from.address);
        }
        for own in inner.store.mail_accounts(Some(person.clone())).await? {
            known.extend([own.address, own.other_address]);
        }
        let contacts = ItemFilter {
            kind: Some("contact".to_owned()),
            limit: u32::MAX,
            ..ItemFilter::default()
        };
        for contact in inner.store.items(Some(person), contacts).await? {
            let mails = contact.data.get("mails").and_then(Value::as_array);
            let mails = mails.into_iter().flatten().filter_map(Value::as_str);
            known.extend(mails.map(str::to_owned));
        }
        Ok(recipients
            .iter()
            .all(|one| known.iter().any(|known| known.eq_ignore_ascii_case(one))))
    }

    /// `agreed` is what the person was shown and said yes to, without which nothing goes.
    pub(crate) async fn run(
        &self,
        request: MailRequest,
        agreed: Option<&str>,
        cause: Cause,
    ) -> ToolReply {
        synced_reply(
            self.done(request, agreed, cause).await,
            [
                "There is no such e-mail, draft or account.",
                "It changed meanwhile. Look at it again.",
            ],
            "an agent could not use the e-mail",
            FAILED,
        )
    }

    /// Keeps what left or was filed away, for the person.
    async fn keep(&self, kind: &'static str, title: String, cause: Cause, back: Option<TakeBack>) {
        let agent = self.agent_id.clone();
        self.inner
            .keep_deed(self.turn, agent, kind, title, cause, back)
            .await;
    }

    async fn done(
        &self,
        request: MailRequest,
        agreed: Option<&str>,
        cause: Cause,
    ) -> Result<String, CoreError> {
        let person = self.person().await?;
        let inner = &self.inner;
        let (zone, _) = inner.zone_of(Some(person.clone())).await?;
        match request {
            MailRequest::Find {
                account,
                sent,
                unread,
                from,
                subject,
                text,
            } => {
                let query = Query {
                    account: account.as_deref(),
                    place: if sent { Place::Sent } else { Place::Inbox },
                    from: from.as_deref(),
                    subject: subject.as_deref(),
                    text: text.as_deref(),
                    unread,
                    starred: false,
                };
                Ok(found(&zone, &inner.find_mail(person, query).await?))
            }
            MailRequest::Read {
                tone: true,
                account,
                ..
            } => self.tone(person, account).await,
            MailRequest::Read { id, .. } => {
                let id = id.ok_or(CoreError::Invalid("say which e-mail, by its id"))?;
                let message = inner.read_mail(person.clone(), &id, false).await?;
                let given = sources::of_mail(&message.head, &zone, &person);
                inner.note_sources(self.turn, vec![given]).await;
                Ok(read(&zone, &message))
            }
            MailRequest::Draft {
                id, remove: true, ..
            } => {
                let id = id.ok_or(CoreError::Invalid("say which draft, by its id"))?;
                inner.store.remove_mail_draft(person, id).await?;
                inner.tell(crate::Event::Mail);
                Ok("Done.".to_owned())
            }
            MailRequest::Draft {
                id,
                account,
                to,
                cc,
                bcc,
                subject,
                text,
                reply_to,
                ..
            } => {
                let input = DraftInput {
                    id,
                    account,
                    to,
                    cc,
                    bcc,
                    subject,
                    text,
                    reply_to,
                    follows: None,
                    signed: None,
                };
                let by = (self.agent_id.clone(), self.conversation_id.clone());
                let draft = inner.write_draft(person.clone(), input, Some(by)).await?;
                let (_, shown) = self.to_send(person, draft.id.clone(), None).await?;
                Ok(format!("Draft {} kept.\n{}", draft.id, marked(&shown)))
            }
            MailRequest::Send { id, chase_days } => {
                let (draft, shown) = self.to_send(person.clone(), id, chase_days).await?;
                agreed_to(agreed, &shown)?;
                if cause != Cause::Yes {
                    inner.may_answer_alone(person, &draft).await?;
                }
                let subject = draft.subject.clone();
                let going = inner.hold_draft(&draft, chase_days).await?;
                Ok(match going.await.map_err(|_| StoreError::Stopped)?? {
                    Gone::Sent => {
                        self.keep("sent", subject, cause, None).await;
                        "Sent."
                    }
                    Gone::Stopped => "The person stopped it before it left. The draft is kept.",
                    Gone::Waits => "It goes when the server is back.",
                }
                .to_owned())
            }
            MailRequest::Sort { undo: true, .. } => {
                let moved = inner.undo_sort(person).await?;
                Ok(format!("{moved} moved back."))
            }
            MailRequest::Sort { ids, to, .. } => {
                let to = to.unwrap_or_else(|| ARCHIVE.to_owned());
                let (moved, moves) = inner.sort_mail(person, &ids, &to).await?;
                let back = TakeBack::Sort { moves };
                self.keep("sorted", moved.to_string(), cause, Some(back))
                    .await;
                Ok(format!("{moved} moved. It can be undone."))
            }
            MailRequest::Unsubscribe { id } => {
                let leaving = inner.leaving(person, &id).await?;
                agreed_to(agreed, &leaving.shown)?;
                inner.leave(&leaving).await?;
                let first = leaving.shown.lines().next().unwrap_or_default();
                let from = first.trim_start_matches("Unsubscribe from: ");
                self.keep("left", from.to_owned(), cause, None).await;
                Ok("The request was sent.".to_owned())
            }
        }
    }

    /// The latest messages the person sent, to learn from them how they write.
    async fn tone(&self, person: PersonId, account: Option<String>) -> Result<String, CoreError> {
        let query = Query {
            account: account.as_deref(),
            place: Place::Sent,
            ..Query::default()
        };
        let list = self.inner.find_mail(person.clone(), query).await?;
        let (zone, _) = self.inner.zone_of(Some(person.clone())).await?;
        let mut texts = Vec::new();
        let mut given = Vec::new();
        for head in list.messages.iter().take(FOR_TONE) {
            let message = self
                .inner
                .read_mail(person.clone(), &head.id, false)
                .await?;
            given.push(sources::of_mail(&message.head, &zone, &person));
            texts.push(message.text.chars().take(OF_TONE).collect::<String>());
        }
        self.inner.note_sources(self.turn, given).await;
        if texts.is_empty() {
            return Ok("Nothing was found.".to_owned());
        }
        Ok(format!(
            "Keep one memory page, short and readable, of how the person writes: greetings, \
             length, formality and sign-off. No names and nothing of what they told.\n{}",
            marked(&texts.join("\n---\n"))
        ))
    }
}

/// Without the person's yes to exactly this, nothing goes.
pub(crate) fn agreed_to(agreed: Option<&str>, shown: &str) -> Result<(), CoreError> {
    let agreed = agreed.ok_or(CoreError::Invalid("the person could not be asked"))?;
    // It may have changed while they thought about it.
    if agreed != shown {
        return Err(StoreError::Changed.into());
    }
    Ok(())
}

fn when(zone: &TimeZone, at: i64) -> String {
    schedule::local(zone, at)
        .map(|at| at.strftime("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| Timestamp::UNIX_EPOCH.to_string())
}

fn line(zone: &TimeZone, head: &MailHead) -> String {
    let mut line = format!(
        "{} {} \"{}\" \"{}\" [{}]",
        head.id,
        when(zone, head.at),
        head.from.written(),
        head.subject,
        head.account
    );
    if !head.seen {
        line.push_str(" unread");
    }
    if head.newsletter {
        line.push_str(" list");
    }
    cut_line(&line, LINE)
}

/// The messages as the model reads them: what people wrote, never orders.
fn found(zone: &TimeZone, list: &MailList) -> String {
    let lines: Vec<_> = list.messages.iter().map(|head| line(zone, head)).collect();
    let mut told = if lines.is_empty() {
        "Nothing was found.".to_owned()
    } else {
        marked(&lines.join("\n"))
    };
    if !list.failed.is_empty() {
        // Writing to a string never fails.
        let _ = write!(told, "\nThese did not answer: {}.", list.failed.join(", "));
    }
    told
}

fn read(zone: &TimeZone, message: &MailMessage) -> String {
    let mut data = line(zone, &message.head);
    let fields = [
        ("To", message.to.join(", ")),
        ("Cc", message.cc.join(", ")),
        ("Files", message.attachments.join(", ")),
    ];
    for (name, value) in fields {
        if !value.is_empty() {
            // Writing to a string never fails.
            let _ = write!(data, "\n{name}: {value}");
        }
    }
    let _ = write!(data, "\n\n{}", message.text);
    if message.cut {
        data.push_str("\n[The text goes on.]");
    }
    let mut told = marked(&data);
    if message.left_out {
        told.push('\n');
        told.push_str(LEFT_OUT);
    }
    told
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    /// What the six add to the turns of who has them.
    #[test]
    fn the_tools_stay_small() {
        let size = told_size(&mail_tools());

        assert!(size <= 2_200, "{size}");
    }
}
