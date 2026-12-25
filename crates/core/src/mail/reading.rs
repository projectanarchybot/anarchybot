//! Reading on demand: what is in a folder and one message, as text. Nothing that arrived is kept,
//! and no link or image of a message is ever fetched.

use std::borrow::Cow;

use anarchy_store::{MailAccount, MailAccountId, PersonId, StoreError};
use anarchy_tools::{Criterion, Imap, MailBytes, text::seen, unseen::in_page};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use mail_parser::{Mailbox, Message, MessageParser, PartKind, decoders::html::html_to_text};
use serde::Serialize;

use super::{
    Session,
    compose::usable_id,
    received::{MailFile, listed_in},
    refused,
};
use crate::{Core, CoreError, Inner, log, prompt::cut_line};

/// Bytes read of a message, which is where its text is: what comes after are its files.
pub(super) const MOST_BYTES: usize = 512 * 1024;
/// Characters of its text.
const MOST_TEXT: usize = 20_000;
/// Characters of a name, a subject or a name of a file.
const LONGEST_LINE: usize = 300;
/// Addresses told of one field.
const MOST_ADDRESSES: usize = 50;
/// Messages told at once.
pub(super) const MOST_FOUND: usize = 30;
pub(super) const INBOX: &str = "INBOX";

/// A folder that is read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum Place {
    #[default]
    Inbox,
    Sent,
    /// A folder of the server, by the name a person reads.
    Folder(String),
}

/// What is looked for.
#[derive(Debug, Default)]
pub(super) struct Query<'a> {
    pub(super) account: Option<&'a str>,
    pub(super) place: Place,
    pub(super) from: Option<&'a str>,
    pub(super) subject: Option<&'a str>,
    pub(super) text: Option<&'a str>,
    pub(super) unread: bool,
    /// Only those with a star, wherever the server keeps them.
    pub(super) starred: bool,
}

/// What tells a message from every other: its account, folder, numbering and number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Reference {
    pub(super) account: String,
    pub(super) place: Place,
    pub(super) uid_validity: u32,
    pub(super) uid: u32,
}

impl Reference {
    pub(super) fn written(&self) -> String {
        let place = match &self.place {
            Place::Inbox => "i".to_owned(),
            Place::Sent => "s".to_owned(),
            Place::Folder(name) => format!("f~{}", URL_SAFE_NO_PAD.encode(name)),
        };
        format!(
            "{}.{place}.{}.{}",
            self.account, self.uid_validity, self.uid
        )
    }

    pub(super) fn parse(text: &str) -> Result<Self, CoreError> {
        let mut parts = text.trim().split('.');
        let mut read = || {
            let account = parts.next()?.to_owned();
            let place = match parts.next()? {
                "i" => Place::Inbox,
                "s" => Place::Sent,
                folder => {
                    let name = URL_SAFE_NO_PAD.decode(folder.strip_prefix("f~")?).ok()?;
                    Place::Folder(String::from_utf8(name).ok()?)
                }
            };
            let uid_validity = parts.next()?.parse().ok()?;
            let uid = parts.next()?.parse().ok()?;
            parts.next().is_none().then_some(Self {
                account,
                place,
                uid_validity,
                uid,
            })
        };
        Ok(read().ok_or(StoreError::NotFound("message"))?)
    }
}

/// A name and an address, as they came.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Contact {
    pub name: String,
    pub address: String,
}

impl Contact {
    fn of(mailbox: Mailbox<'_>) -> Self {
        let line = |text: Option<&str>| cut_line(text.unwrap_or_default(), LONGEST_LINE);
        Self {
            name: line(mailbox.name()),
            address: line(mailbox.address()),
        }
    }

    /// `Name <address>`, or only the address.
    pub(super) fn written(&self) -> String {
        match self.name.as_str() {
            "" => self.address.clone(),
            name => format!("{name} <{}>", self.address),
        }
    }
}

/// What the headers of a message say.
#[derive(Debug, Default)]
pub(super) struct Headers {
    pub(super) from: Contact,
    /// Where an answer goes, when not to who it is from.
    pub(super) reply_to: Option<Contact>,
    pub(super) to: Vec<String>,
    pub(super) cc: Vec<String>,
    pub(super) subject: String,
    pub(super) at: i64,
    pub(super) message_id: Option<String>,
    /// The ids of what it answers.
    pub(super) references: Vec<String>,
    /// Where one request leaves the list it came from.
    pub(super) one_click: Option<String>,
    /// It came from a list.
    pub(super) newsletter: bool,
    /// A machine says it sent it.
    pub(super) automatic: bool,
}

/// Bounded, so that a message made to be hard costs little.
pub(crate) fn parser() -> MessageParser {
    MessageParser::new()
        .max_depth(24)
        .max_parts(200)
        .max_encoded_nesting(1)
}

fn headers_of(message: &Message<'_>) -> Headers {
    let contacts = |list: Option<mail_parser::AddressList<'_>>| {
        list.map(|list| {
            list.mailboxes()
                .take(MOST_ADDRESSES)
                .map(|one| Contact::of(one).written())
                .collect()
        })
        .unwrap_or_default()
    };
    let ids = |list: Option<mail_parser::TextList<'_>>| {
        list.into_iter()
            .flat_map(|list| list.iter())
            .filter(|one| usable_id(one))
            .take(20)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let unsubscribe = message.list_unsubscribe();
    let post = message.headers().value("List-Unsubscribe-Post");
    let one_click = post.and_then(|value| value.as_text()).is_some_and(|value| {
        value
            .trim()
            .eq_ignore_ascii_case("List-Unsubscribe=One-Click")
    });
    let one_click = unsubscribe.filter(|_| one_click).and_then(|list| {
        list.mailboxes()
            .filter_map(|one| one.address())
            .find(|address| address.starts_with("http"))
            .map(str::to_owned)
    });
    let mut references = ids(message.references());
    for id in ids(message.in_reply_to()) {
        if !references.contains(&id) {
            references.push(id);
        }
    }
    Headers {
        from: message
            .from()
            .and_then(|from| from.first())
            .map(Contact::of)
            .unwrap_or_default(),
        reply_to: message
            .reply_to()
            .and_then(|to| to.first())
            .map(Contact::of),
        to: contacts(message.to()),
        cc: contacts(message.cc()),
        subject: cut_line(message.subject().unwrap_or_default(), LONGEST_LINE),
        at: message
            .date()
            .filter(mail_parser::DateTime::is_valid)
            .map(|date| date.to_timestamp().saturating_mul(1000))
            .unwrap_or_default(),
        message_id: message
            .message_id()
            .filter(|one| usable_id(one))
            .map(str::to_owned),
        references,
        one_click,
        newsletter: unsubscribe.is_some() || message.list_id().is_some(),
        automatic: automatic(message),
    }
}

/// The headers only a machine writes (RFC 3834 and what is used besides it).
fn automatic(message: &Message<'_>) -> bool {
    let value = |name: &str| {
        let value = message.headers().value(name)?.as_text()?;
        Some(value.trim().to_ascii_lowercase())
    };
    value("Auto-Submitted").is_some_and(|one| one != "no")
        || value("Precedence")
            .is_some_and(|one| ["bulk", "list", "junk", "auto_reply"].contains(&one.as_str()))
        || value("X-Auto-Response-Suppress").is_some()
}

/// What the headers of these bytes say; nothing when they are not a message.
pub(super) fn headers(bytes: &[u8]) -> Headers {
    let parsed = parser().parse_headers(bytes);
    parsed.map(|one| headers_of(&one)).unwrap_or_default()
}

/// The subject of a message and its text, as who opens it sees them.
pub(super) fn subject_and_text(bytes: &[u8]) -> Option<(String, String)> {
    let parsed = parser().parse(bytes)?;
    Some((headers_of(&parsed).subject, body(&parsed).text))
}

/// What is read of the text of a message.
struct Body {
    text: String,
    cut: bool,
    /// Something a person would not see was left out of it.
    left_out: bool,
    files: Vec<String>,
}

/// The text of a message as who opens it sees it: of its HTML, when it has one, without what that
/// hides, and of its plain part otherwise. With the names of its files.
fn body(message: &Message<'_>) -> Body {
    let mut left_out = false;
    let mut text = String::new();
    if message
        .html_body()
        .any(|part| matches!(part.kind(), PartKind::Html))
    {
        let parts = message.html_body().filter_map(|part| match part.kind() {
            PartKind::Html => part.text().map(|html| {
                let looked = in_page(&html);
                left_out |= looked.left_out;
                html_to_text(&looked.text)
            }),
            PartKind::Text => part.text().map(Cow::into_owned),
            _ => None,
        });
        text = parts.collect::<Vec<_>>().join("\n");
    }
    // No HTML, or one that shows no word: the plain part, never the HTML turned into it unlooked.
    if text.trim().is_empty() {
        let parts = message
            .text_body()
            .filter(|part| matches!(part.kind(), PartKind::Text))
            .filter_map(|part| part.text());
        text = parts.collect::<Vec<_>>().join("\n");
    }
    let looked = seen(&text);
    left_out |= looked.left_out;
    let cut = looked.text.chars().nth(MOST_TEXT).is_some();
    let text = looked.text.chars().take(MOST_TEXT).collect();
    let files = message
        .attachments()
        .filter_map(|one| one.attachment_name())
        .take(20)
        .map(|name| cut_line(name, LONGEST_LINE))
        .collect();
    Body {
        text,
        cut,
        left_out,
        files,
    }
}

/// One message of a list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailHead {
    pub id: String,
    pub account_id: MailAccountId,
    pub account: String,
    pub from: Contact,
    pub subject: String,
    pub at: i64,
    pub seen: bool,
    pub starred: bool,
    pub newsletter: bool,
    /// Whether its list can be left from here.
    pub unsubscribe: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MailList {
    pub messages: Vec<MailHead>,
    /// The names of the accounts that did not answer.
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MailMessage {
    #[serde(flatten)]
    pub head: MailHead,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub text: String,
    /// The text goes on.
    pub cut: bool,
    /// The names of its files, as a bot is told them.
    #[serde(skip)]
    pub attachments: Vec<String>,
    /// Its files, as the person opens and keeps them.
    pub files: Vec<MailFile>,
    /// It can be seen as it was made.
    pub original: bool,
    /// For the bot, which is told; the person sees the message as it shows itself.
    #[serde(skip)]
    pub left_out: bool,
}

fn head(
    account: &MailAccount,
    reference: &Reference,
    (seen, starred): (bool, bool),
    read: &Headers,
) -> MailHead {
    MailHead {
        id: reference.written(),
        account_id: account.id.clone(),
        account: account.name.clone(),
        from: read.from.clone(),
        subject: read.subject.clone(),
        at: read.at,
        seen,
        starred,
        newsletter: read.newsletter,
        unsubscribe: read.one_click.is_some(),
    }
}

/// The folder a server marks for a use, such as `\Sent`.
pub(super) async fn folder_for(
    imap: &mut Imap,
    attributes: &[&str],
) -> Result<Option<String>, CoreError> {
    let folders = imap.folders().await.map_err(refused)?;
    Ok(attributes.iter().find_map(|wanted| {
        let found = folders.iter().find(|one| one.is_for(wanted));
        found.map(|one| one.name.clone())
    }))
}

/// The name a person reads of a folder the server writes so.
async fn shown_name(imap: &mut Imap, name: &str) -> Result<String, CoreError> {
    let folders = imap.folders().await.map_err(refused)?;
    let found = folders.iter().find(|one| one.name == name);
    Ok(found.ok_or(StoreError::NotFound("folder"))?.shown())
}

/// The name of a folder of an account.
pub(super) async fn name_of_place(imap: &mut Imap, place: &Place) -> Result<String, CoreError> {
    Ok(match place {
        Place::Inbox => INBOX.to_owned(),
        Place::Sent => folder_for(imap, &["\\Sent"])
            .await?
            .unwrap_or_else(|| "Sent".to_owned()),
        Place::Folder(name) => {
            let folders = imap.folders().await.map_err(refused)?;
            let found = folders.into_iter().find(|one| one.shown() == *name);
            found.ok_or(StoreError::NotFound("folder"))?.name
        }
    })
}

impl Inner {
    /// The connection of the account of a message, its folder open and still numbered as when the
    /// message was found.
    pub(super) async fn open_at(
        &self,
        person: PersonId,
        reference: &Reference,
        change: bool,
    ) -> Result<(MailAccount, Session, String), CoreError> {
        let accounts = self.store.mail_accounts(Some(person)).await?;
        let account = accounts
            .into_iter()
            .find(|one| one.id.to_string() == reference.account)
            .ok_or(StoreError::NotFound("message"))?;
        let mut session = self.session(&account).await?;
        let folder = name_of_place(&mut session, &reference.place).await?;
        let selected = session.select(&folder, change).await.map_err(refused)?;
        if selected.uid_validity != reference.uid_validity {
            return Err(StoreError::NotFound("message").into());
        }
        Ok((account, session, folder))
    }

    /// The headers of a message.
    pub(super) async fn mail_headers(
        self: &std::sync::Arc<Self>,
        person: PersonId,
        reference: &Reference,
    ) -> Result<(MailAccount, Headers), CoreError> {
        let (account, mut session, _) = self.open_at(person, reference, false).await?;
        let found = session.headers(&[reference.uid]).await.map_err(refused)?;
        session.done(self);
        let found = found.first().ok_or(StoreError::NotFound("message"))?;
        Ok((account, headers(&found.bytes)))
    }

    async fn find_in(
        self: &std::sync::Arc<Self>,
        account: &MailAccount,
        query: &Query<'_>,
    ) -> Result<Vec<MailHead>, CoreError> {
        let mut session = self.session(account).await?;
        let mut place = query.place.clone();
        let mut starred = query.starred;
        // Some servers keep what has a star in a folder of its own.
        if starred && let Some(name) = folder_for(&mut session, &["\\Flagged"]).await? {
            place = Place::Folder(shown_name(&mut session, &name).await?);
            starred = false;
        }
        // An account without this folder has nothing in it.
        let folder = match name_of_place(&mut session, &place).await {
            Ok(folder) => folder,
            Err(CoreError::Store(StoreError::NotFound(_))) => {
                session.done(self);
                return Ok(Vec::new());
            }
            Err(error) => return Err(error),
        };
        let selected = session.select(&folder, false).await.map_err(refused)?;
        let mut criteria = Vec::new();
        criteria.extend(query.from.map(Criterion::From));
        criteria.extend(query.subject.map(Criterion::Subject));
        criteria.extend(query.text.map(Criterion::Text));
        criteria.extend(query.unread.then_some(Criterion::Unseen));
        criteria.extend(starred.then_some(Criterion::Flagged));
        let found = if criteria.is_empty() {
            let most = u32::try_from(MOST_FOUND).unwrap_or(u32::MAX);
            session.latest(selected.exists, most).await
        } else {
            let uids = session.search(&criteria).await.map_err(refused)?;
            let newest = &uids[uids.len().saturating_sub(MOST_FOUND)..];
            session.headers(newest).await
        };
        let found = found.map_err(refused)?;
        session.done(self);
        Ok(found
            .iter()
            .map(
                |MailBytes {
                     uid,
                     seen,
                     flagged,
                     bytes,
                 }| {
                    let reference = Reference {
                        account: account.id.to_string(),
                        place: place.clone(),
                        uid_validity: selected.uid_validity,
                        uid: *uid,
                    };
                    head(account, &reference, (*seen, *flagged), &headers(bytes))
                },
            )
            .collect())
    }

    /// The latest messages that are all the query asks, in every account it names.
    pub(super) async fn find_mail(
        self: &std::sync::Arc<Self>,
        person: PersonId,
        query: Query<'_>,
    ) -> Result<MailList, CoreError> {
        let accounts = self.mail_accounts_of(person, query.account).await?;
        let mut list = MailList {
            messages: Vec::new(),
            failed: Vec::new(),
        };
        for account in accounts {
            match self.find_in(&account, &query).await {
                Ok(found) => list.messages.extend(found),
                Err(error) => {
                    log("could not read an e-mail account", &error);
                    list.failed.push(account.name);
                }
            }
        }
        list.messages
            .sort_by(|one, other| (other.at, &other.id).cmp(&(one.at, &one.id)));
        list.messages.truncate(MOST_FOUND);
        Ok(list)
    }

    pub(super) async fn read_mail(
        self: &std::sync::Arc<Self>,
        person: PersonId,
        id: &str,
        pieces: bool,
    ) -> Result<MailMessage, CoreError> {
        let reference = Reference::parse(id)?;
        let (account, mut session, _) = self.open_at(person, &reference, false).await?;
        let found = session
            .message(reference.uid, MOST_BYTES)
            .await
            .map_err(refused)?;
        // A server that cannot tell the pieces still has its words read. A connection where
        // that failed is not used again.
        let listed = if pieces {
            Some(listed_in(&mut session, reference.uid).await)
        } else {
            None
        };
        let listed = match listed {
            Some(Err(error)) => {
                log("could not read the files of a message", &error);
                None
            }
            listed => {
                session.done(self);
                listed.and_then(Result::ok)
            }
        };
        let (files, original) = listed.unwrap_or_default();
        let found = found.ok_or(StoreError::NotFound("message"))?;
        let parsed = parser().parse(&found.bytes);
        let Some(parsed) = parsed else {
            return Err(StoreError::NotFound("message").into());
        };
        let read = headers_of(&parsed);
        let body = body(&parsed);
        Ok(MailMessage {
            head: head(&account, &reference, (found.seen, found.flagged), &read),
            to: read.to,
            cc: read.cc,
            text: body.text,
            cut: body.cut || found.bytes.len() >= MOST_BYTES,
            attachments: body.files,
            files,
            original,
            left_out: body.left_out,
        })
    }
}

impl Core {
    /// The latest messages of the inbox, or of the sent ones, of one account or all.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such account. An account that does not answer is named in the
    /// list.
    pub async fn mail_list(
        &self,
        person: PersonId,
        account: Option<String>,
        sent: bool,
        unread: bool,
    ) -> Result<MailList, CoreError> {
        let query = Query {
            account: account.as_deref(),
            place: if sent { Place::Sent } else { Place::Inbox },
            unread,
            ..Query::default()
        };
        self.inner.find_mail(person, query).await
    }

    /// The latest messages of a folder of the person's, by its name, or those with a star.
    ///
    /// # Errors
    ///
    /// As [`Core::mail_list`].
    pub async fn mail_in(
        &self,
        person: PersonId,
        account: Option<String>,
        folder: Option<String>,
        starred: bool,
    ) -> Result<MailList, CoreError> {
        let query = Query {
            account: account.as_deref(),
            place: folder.map_or(Place::Inbox, Place::Folder),
            starred,
            ..Query::default()
        };
        self.inner.find_mail(person, query).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such message, or the server does not answer.
    pub async fn mail_message(&self, person: PersonId, id: &str) -> Result<MailMessage, CoreError> {
        self.inner.read_mail(person, id, true).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn a_reference_is_read_back() -> Result<()> {
        let reference = Reference {
            account: "abc".to_owned(),
            place: Place::Sent,
            uid_validity: 7,
            uid: 12,
        };

        assert_eq!(Reference::parse(&reference.written())?, reference);
        let kept = Reference {
            place: Place::Folder("Escola.1".to_owned()),
            ..reference.clone()
        };
        assert_eq!(Reference::parse(&kept.written())?, kept);
        for broken in ["", "abc.i.1", "abc.x.1.2", "abc.i.1.2.3"] {
            assert!(Reference::parse(broken).is_err(), "{broken}");
        }
        Ok(())
    }

    #[test]
    fn a_hard_message_is_read_as_text_without_falling() {
        let mut nested = String::new();
        for level in 0..5_000 {
            nested.push_str(&format!(
                "Content-Type: multipart/mixed; boundary=b{level}\r\n\r\n--b{level}\r\n"
            ));
        }
        for message in [
            nested.as_bytes(),
            b"\xff\xfe\x00 not a message",
            b"Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\n",
        ] {
            headers(message);
            if let Some(parsed) = parser().parse(message) {
                body(&parsed);
            }
        }
        let html = b"Subject: Oi\r\nContent-Type: text/html\r\n\r\n\
            <p>Ol&aacute; <a href=\"http://example.com/t\">aqui</a></p>\
            <img src=\"http://example.com/p.png\">";
        let parsed = parser().parse(html);
        let text = parsed.map(|parsed| body(&parsed).text).unwrap_or_default();
        assert!(text.contains("Olá") && !text.contains('<'), "{text}");
    }

    #[test]
    fn what_a_letter_hides_is_not_in_its_text() {
        let both = "Content-Type: multipart/alternative; boundary=x\r\n\r\n--x\r\n\
            Content-Type: text/plain\r\n\r\nOi SECRET\r\n--x\r\n\
            Content-Type: text/html\r\n\r\n<p>Oi</p><p style=\"display:none\">SECRET</p>\
            <p style=\"color:#ffffff\">SECRET</p><!-- SECRET -->&#8238;\r\n--x--\r\n";
        let only = "Content-Type: text/html\r\n\r\n<div hidden>SECRET</div>";
        for (letter, shown) in [(both, "Oi"), (only, "")] {
            let parsed = parser().parse(letter.as_bytes());
            let read = parsed.map(|parsed| body(&parsed));
            let (text, left_out) = read
                .map(|body| (body.text, body.left_out))
                .unwrap_or_default();
            assert_eq!((text.trim(), left_out), (shown, true), "{letter}");
        }
    }
}
