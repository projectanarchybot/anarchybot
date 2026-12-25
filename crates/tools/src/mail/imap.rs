//! Reading and filing: the few commands of IMAP that are used. Everything a person or a model
//! typed goes as a literal, which no text can break out of.

use std::{fmt::Write, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD};
use tokio::time::timeout;

use super::{Endpoint, MailError, SignIn, line::Lines, structure, structure::Part};

/// For the whole of one command.
const PATIENCE: Duration = Duration::from_secs(60);
const LARGEST_LITERAL: usize = 1024 * 1024;
/// Of everything one command brings.
const MOST_BYTES: usize = 16 * 1024 * 1024;
const MOST_RESPONSES: usize = 20_000;
/// The headers a list needs, and what tells an answer, a newsletter and a machine apart.
const HEADERS: &str = "BODY.PEEK[HEADER.FIELDS (FROM TO CC SUBJECT DATE MESSAGE-ID IN-REPLY-TO \
    CONTENT-TYPE REFERENCES LIST-ID LIST-UNSUBSCRIBE LIST-UNSUBSCRIBE-POST AUTO-SUBMITTED PRECEDENCE \
    X-AUTO-RESPONSE-SUPPRESS)]";

/// A piece of a command.
enum Arg<'a> {
    Plain(&'a str),
    Literal(&'a [u8]),
}

/// One line the server sent on its own, with the pieces it carried.
#[derive(Debug, Default)]
struct Response {
    text: String,
    literals: Vec<Vec<u8>>,
}

/// A folder, and what the server says it is for, such as `\Sent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// As the server writes it.
    pub name: String,
    pub attributes: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Selected {
    pub uid_validity: u32,
    /// The uid the next message to arrive will get.
    pub uid_next: u32,
    /// How many messages it holds.
    pub exists: u32,
}

/// What a folder holds, counted without opening it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counted {
    pub messages: u32,
    pub unseen: u32,
}

/// What a search asks of a message.
#[derive(Debug, Clone, Copy)]
pub enum Criterion<'a> {
    Unseen,
    /// With a star.
    Flagged,
    /// Uids after this one.
    After(u32),
    From(&'a str),
    Subject(&'a str),
    Text(&'a str),
    MessageId(&'a str),
    /// Arrived on or after this day, written as `01-Jan-2027`.
    Since(&'a str),
}

/// A message, or its headers, as the server keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub uid: u32,
    pub seen: bool,
    /// It has a star.
    pub flagged: bool,
    pub bytes: Vec<u8>,
}

/// A signed in connection.
pub struct Imap {
    lines: Lines,
    tag: u32,
    capabilities: String,
}

impl std::fmt::Debug for Imap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Imap")
    }
}

impl Folder {
    /// The name as a person reads it: the server writes what is not plain in modified UTF-7.
    #[must_use]
    pub fn shown(&self) -> String {
        decoded(&self.name)
    }

    /// Whether the server marks it for this use, such as `\Sent`.
    #[must_use]
    pub fn is_for(&self, attribute: &str) -> bool {
        let mut own = self.attributes.split_whitespace();
        own.any(|one| one.eq_ignore_ascii_case(attribute))
    }
}

/// The length of the literal a line ends with.
fn literal_of(line: &str) -> Option<usize> {
    let open = line.strip_suffix('}')?.rsplit_once('{')?.1;
    open.parse().ok()
}

/// The number that follows `name` in a line.
fn number_after(line: &str, name: &str) -> Option<u32> {
    let rest = line.split_once(name)?.1.trim_start();
    let end = rest.find(|one: char| !one.is_ascii_digit());
    rest[..end.unwrap_or(rest.len())].parse().ok()
}

/// A folder name as IMAP writes what is not plain: modified UTF-7.
fn encoded(name: &str) -> String {
    let mut written = String::new();
    let mut other: Vec<u8> = Vec::new();
    let flush = |written: &mut String, other: &mut Vec<u8>| {
        if !other.is_empty() {
            let base = STANDARD_NO_PAD.encode(&other).replace('/', ",");
            // Writing to a string never fails.
            let _ = write!(written, "&{base}-");
            other.clear();
        }
    };
    for one in name.chars() {
        if matches!(one, ' '..='~') {
            flush(&mut written, &mut other);
            written.push(one);
            if one == '&' {
                written.push('-');
            }
        } else {
            let mut units = [0; 2];
            for unit in one.encode_utf16(&mut units) {
                other.extend_from_slice(&unit.to_be_bytes());
            }
        }
    }
    flush(&mut written, &mut other);
    written
}

/// What [`encoded`] wrote, as it was typed. What cannot be read is left as it is.
fn decoded(name: &str) -> String {
    let mut shown = String::new();
    let mut rest = name;
    while let Some((plain, after)) = rest.split_once('&') {
        shown.push_str(plain);
        let Some((piece, left)) = after.split_once('-') else {
            shown.push('&');
            rest = after;
            continue;
        };
        let units = STANDARD_NO_PAD
            .decode(piece.replace(',', "/"))
            .ok()
            .filter(|bytes| !bytes.is_empty())
            .and_then(|bytes| {
                let (pairs, odd) = bytes.as_chunks::<2>();
                let units: Vec<_> = pairs.iter().map(|two| u16::from_be_bytes(*two)).collect();
                odd.is_empty()
                    .then(|| String::from_utf16(&units).ok())
                    .flatten()
            });
        match units {
            Some(text) => shown.push_str(&text),
            None if piece.is_empty() => shown.push('&'),
            None => {
                shown.push('&');
                shown.push_str(piece);
                shown.push('-');
            }
        }
        rest = left;
    }
    shown.push_str(rest);
    shown
}

/// The folder of a `LIST` line.
fn folder_of(response: &Response) -> Option<Folder> {
    let rest = response.text.strip_prefix("* LIST (")?;
    let (attributes, rest) = rest.split_once(')')?;
    // The separator, quoted or NIL, and then the name.
    let rest = rest.trim_start();
    let rest = match rest.strip_prefix('"') {
        Some(rest) => rest.split_once("\" ")?.1,
        None => rest.split_once(' ')?.1,
    };
    let name = match response.literals.first() {
        Some(literal) => String::from_utf8_lossy(literal).into_owned(),
        None => match rest.strip_prefix('"') {
            Some(quoted) => quoted
                .strip_suffix('"')?
                .replace("\\\"", "\"")
                .replace("\\\\", "\\"),
            None => rest.to_owned(),
        },
    };
    Some(Folder {
        name,
        attributes: attributes.to_owned(),
    })
}

impl Imap {
    /// Connects and signs in.
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be reached safely, or refuses the sign-in.
    pub async fn connect(
        at: &Endpoint,
        public_only: bool,
        sign_in: &dyn SignIn,
    ) -> Result<Self, MailError> {
        let mut lines = Lines::connect(at, public_only).await?;
        if !lines.line().await?.starts_with("* OK") {
            return Err(MailError::Unreadable);
        }
        let mut imap = Self {
            lines,
            tag: 0,
            capabilities: String::new(),
        };
        imap.ask_capabilities().await?;
        if !imap.lines.encrypted && imap.capabilities.contains("STARTTLS") {
            imap.run(&[Arg::Plain("STARTTLS")]).await?;
            imap.lines = imap.lines.encrypt().await?;
            imap.ask_capabilities().await?;
        }
        imap.lines.private()?;
        imap.authenticate(sign_in).await?;
        // It may say more once someone is in.
        imap.ask_capabilities().await?;
        Ok(imap)
    }

    async fn ask_capabilities(&mut self) -> Result<(), MailError> {
        let responses = self.run(&[Arg::Plain("CAPABILITY")]).await?;
        let listed = responses
            .iter()
            .find(|one| one.text.starts_with("* CAPABILITY"));
        self.capabilities = listed
            .map(|one| one.text.to_ascii_uppercase())
            .unwrap_or_default();
        Ok(())
    }

    async fn authenticate(&mut self, sign_in: &dyn SignIn) -> Result<(), MailError> {
        let (mechanism, answers) = sign_in.answers(&self.capabilities.replace("AUTH=", " "));
        let tag = self.next_tag();
        let command = format!("{tag} AUTHENTICATE {mechanism}\r\n");
        self.lines.send(command.as_bytes()).await?;
        for answer in &answers {
            if !self.lines.line().await?.starts_with('+') {
                return Err(MailError::Refused);
            }
            self.lines.send(answer.as_bytes()).await?;
            self.lines.send(b"\r\n").await?;
        }
        self.finish(&tag, &mut Vec::new()).await
    }

    fn next_tag(&mut self) -> String {
        self.tag += 1;
        format!("a{}", self.tag)
    }

    /// A line with its literals, already begun by `text`.
    async fn response(&mut self, mut text: String) -> Result<Response, MailError> {
        let mut response = Response::default();
        let mut total = 0;
        while let Some(length) = literal_of(&text) {
            total += length;
            if length > LARGEST_LITERAL || total > MOST_BYTES {
                return Err(MailError::Unreadable);
            }
            response.literals.push(self.lines.exact(length).await?);
            text.truncate(text.rfind('{').unwrap_or_default());
            response.text.push_str(&text);
            // Where it was, for what reads the line by its shape.
            response.text.push('\0');
            text = self.lines.line().await?;
        }
        response.text.push_str(&text);
        Ok(response)
    }

    /// Reads until the command of `tag` ends, keeping what came on the way.
    async fn finish(&mut self, tag: &str, kept: &mut Vec<Response>) -> Result<(), MailError> {
        let mut bytes = 0;
        loop {
            let line = self.lines.line().await?;
            if let Some(end) = line.strip_prefix(tag).and_then(|end| end.strip_prefix(' ')) {
                return if end.starts_with("OK") {
                    Ok(())
                } else {
                    Err(MailError::Refused)
                };
            }
            // A sign-in by token that failed says why and waits for an empty line to refuse.
            if line.starts_with('+') {
                self.lines.send(b"\r\n").await?;
                continue;
            }
            let response = self.response(line).await?;
            bytes += response.text.len();
            bytes += response.literals.iter().map(Vec::len).sum::<usize>();
            if bytes > MOST_BYTES || kept.len() >= MOST_RESPONSES {
                return Err(MailError::Unreadable);
            }
            kept.push(response);
        }
    }

    async fn run(&mut self, args: &[Arg<'_>]) -> Result<Vec<Response>, MailError> {
        timeout(PATIENCE, self.exchange(args))
            .await
            .map_err(|_| MailError::Unreachable)?
    }

    async fn exchange(&mut self, args: &[Arg<'_>]) -> Result<Vec<Response>, MailError> {
        let tag = self.next_tag();
        let mut line = tag.clone().into_bytes();
        let mut kept = Vec::new();
        for arg in args {
            line.push(b' ');
            match arg {
                Arg::Plain(text) => line.extend_from_slice(text.as_bytes()),
                Arg::Literal(bytes) => {
                    line.extend_from_slice(format!("{{{}}}\r\n", bytes.len()).as_bytes());
                    self.lines.send(&line).await?;
                    // The server says when it is ready for it, or refuses.
                    loop {
                        let answer = self.lines.line().await?;
                        if answer.starts_with('+') {
                            break;
                        }
                        if answer.starts_with(&tag) {
                            return Err(MailError::Refused);
                        }
                        kept.push(self.response(answer).await?);
                    }
                    line = bytes.to_vec();
                }
            }
        }
        line.extend_from_slice(b"\r\n");
        self.lines.send(&line).await?;
        self.finish(&tag, &mut kept).await?;
        Ok(kept)
    }

    /// Whether the connection still answers.
    ///
    /// # Errors
    ///
    /// Fails when it does not.
    pub async fn noop(&mut self) -> Result<(), MailError> {
        self.run(&[Arg::Plain("NOOP")]).await.map(drop)
    }

    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn folders(&mut self) -> Result<Vec<Folder>, MailError> {
        let responses = self.run(&[Arg::Plain("LIST \"\" \"*\"")]).await?;
        Ok(responses.iter().filter_map(folder_of).collect())
    }

    /// Opens a folder, named as the server writes it, to read it or also to change it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such folder.
    pub async fn select(&mut self, folder: &str, change: bool) -> Result<Selected, MailError> {
        let command = if change { "SELECT" } else { "EXAMINE" };
        let name = folder.as_bytes();
        let responses = self.run(&[Arg::Plain(command), Arg::Literal(name)]).await?;
        let mut selected = Selected::default();
        for response in responses {
            if let Some(found) = number_after(&response.text, "[UIDVALIDITY") {
                selected.uid_validity = found;
            }
            if let Some(found) = number_after(&response.text, "[UIDNEXT") {
                selected.uid_next = found;
            }
            let exists = response.text.strip_suffix(" EXISTS");
            if let Some(found) = exists.and_then(|line| line.strip_prefix("* ")) {
                selected.exists = found.parse().unwrap_or(0);
            }
        }
        Ok(selected)
    }

    /// The uids of the messages of the open folder that are all of these, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn search(&mut self, criteria: &[Criterion<'_>]) -> Result<Vec<u32>, MailError> {
        // Atoms made of what was asked, kept while the command is sent.
        let atoms: Vec<_> = criteria
            .iter()
            .map(|criterion| match criterion {
                Criterion::After(uid) => format!("UID {}:*", uid.saturating_add(1)),
                Criterion::Since(day) => format!("SINCE {day}"),
                _ => String::new(),
            })
            .collect();
        let mut args = vec![Arg::Plain("UID SEARCH CHARSET UTF-8 ALL")];
        for (criterion, atom) in criteria.iter().zip(&atoms) {
            let (name, value) = match *criterion {
                Criterion::Unseen => ("UNSEEN", None),
                Criterion::Flagged => ("FLAGGED", None),
                Criterion::After(_) | Criterion::Since(_) => (atom.as_str(), None),
                Criterion::From(value) => ("FROM", Some(value)),
                Criterion::Subject(value) => ("SUBJECT", Some(value)),
                Criterion::Text(value) => ("TEXT", Some(value)),
                Criterion::MessageId(value) => ("HEADER Message-ID", Some(value)),
            };
            args.push(Arg::Plain(name));
            args.extend(value.map(|value| Arg::Literal(value.as_bytes())));
        }
        let responses = self.run(&args).await?;
        let mut uids: Vec<u32> = responses
            .iter()
            .filter_map(|one| one.text.strip_prefix("* SEARCH"))
            .flat_map(str::split_whitespace)
            .filter_map(|uid| uid.parse().ok())
            .collect();
        uids.sort_unstable();
        // A range that ends in "*" holds the last message even when it is before it.
        if let Some(after) = criteria.iter().find_map(|one| match one {
            Criterion::After(uid) => Some(*uid),
            _ => None,
        }) {
            uids.retain(|uid| *uid > after);
        }
        Ok(uids)
    }

    async fn fetch(&mut self, uids: &[u32], what: &str) -> Result<Vec<Message>, MailError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let set: Vec<_> = uids.iter().map(u32::to_string).collect();
        let command = format!("UID FETCH {} (UID FLAGS {what})", set.join(","));
        self.fetched(&command).await
    }

    /// The messages a command that fetches brings, by their number.
    async fn fetched(&mut self, command: &str) -> Result<Vec<Message>, MailError> {
        let responses = self.run(&[Arg::Plain(command)]).await?;
        let mut messages: Vec<_> = responses
            .into_iter()
            .filter_map(|response| {
                let uid = number_after(&response.text, "UID ")?;
                let flags = response.text.split_once("FLAGS (");
                let flags = flags.and_then(|(_, rest)| Some(rest.split_once(')')?.0));
                let has = |flag: &str| flags.is_some_and(|flags| flags.contains(flag));
                let (seen, flagged) = (has("\\Seen"), has("\\Flagged"));
                let bytes = response.literals.into_iter().next()?;
                Some(Message {
                    uid,
                    seen,
                    flagged,
                    bytes,
                })
            })
            .collect();
        messages.sort_unstable_by_key(|one| one.uid);
        Ok(messages)
    }

    /// The headers of the latest `most` messages of the open folder, the oldest first, found by
    /// their place in it: a search of all of them would bring every number there is.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn latest(&mut self, exists: u32, most: u32) -> Result<Vec<Message>, MailError> {
        if exists == 0 || most == 0 {
            return Ok(Vec::new());
        }
        let first = exists.saturating_sub(most - 1).max(1);
        let command = format!("FETCH {first}:{exists} (UID FLAGS {HEADERS})");
        self.fetched(&command).await
    }

    /// How much a folder holds, without opening it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such folder.
    pub async fn status(&mut self, folder: &str) -> Result<Counted, MailError> {
        let args = [
            Arg::Plain("STATUS"),
            Arg::Literal(folder.as_bytes()),
            Arg::Plain("(MESSAGES UNSEEN)"),
        ];
        let responses = self.run(&args).await?;
        let line = responses
            .iter()
            .find(|one| one.text.starts_with("* STATUS"));
        let line = line.ok_or(MailError::Unreadable)?;
        Ok(Counted {
            messages: number_after(&line.text, "MESSAGES").unwrap_or(0),
            unseen: number_after(&line.text, "UNSEEN").unwrap_or(0),
        })
    }

    /// Gives a message of the open folder a star, or takes it.
    ///
    /// # Errors
    ///
    /// Fails when the server does not take it.
    pub async fn star(&mut self, uid: u32, on: bool) -> Result<(), MailError> {
        let sign = if on { '+' } else { '-' };
        let command = format!("UID STORE {uid} {sign}FLAGS.SILENT (\\Flagged)");
        self.run(&[Arg::Plain(&command)]).await.map(drop)
    }

    /// The headers of these messages of the open folder, the oldest first. None is marked read.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn headers(&mut self, uids: &[u32]) -> Result<Vec<Message>, MailError> {
        self.fetch(uids, HEADERS).await
    }

    /// The first `most` bytes of a message of the open folder, without marking it read.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn message(&mut self, uid: u32, most: usize) -> Result<Option<Message>, MailError> {
        let what = format!("BODY.PEEK[]<0.{}>", most.min(LARGEST_LITERAL));
        Ok(self.fetch(&[uid], &what).await?.pop())
    }

    /// The pieces a message of the open folder is made of, as the server tells them without
    /// bringing any.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer, or what it tells cannot be read.
    pub async fn structure(&mut self, uid: u32) -> Result<Vec<Part>, MailError> {
        let command = format!("UID FETCH {uid} (UID BODYSTRUCTURE)");
        let responses = self.run(&[Arg::Plain(&command)]).await?;
        let found = responses.iter().find_map(|response| {
            let (_, told) = response.text.split_once("BODYSTRUCTURE ")?;
            Some(structure::parts(told, &response.literals))
        });
        found.ok_or(MailError::Unreadable)?
    }

    /// Some bytes of each of these sections of a message, from `offset` on and at most `most`
    /// of each, without marking it read. The empty section is the whole message.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn sections(
        &mut self,
        uid: u32,
        sections: &[String],
        offset: usize,
        most: usize,
    ) -> Result<Vec<Vec<u8>>, MailError> {
        let most = most.min(LARGEST_LITERAL);
        let wanted: Vec<_> = sections
            .iter()
            .map(|section| format!("BODY.PEEK[{section}]<{offset}.{most}>"))
            .collect();
        let command = format!("UID FETCH {uid} (UID {})", wanted.join(" "));
        let responses = self.run(&[Arg::Plain(&command)]).await?;
        // A server answers in the order asked; one that begins past the end brings nothing.
        Ok(responses
            .into_iter()
            .find(|one| one.text.contains(" FETCH "))
            .map(|one| one.literals)
            .unwrap_or_default())
    }

    /// The whole of one section, brought in pieces; refused when it is bigger than `limit`.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer, or it is too big.
    pub async fn section(
        &mut self,
        uid: u32,
        section: &str,
        limit: usize,
    ) -> Result<Vec<u8>, MailError> {
        let asked = [section.to_owned()];
        let mut all = Vec::new();
        loop {
            let pieces = self
                .sections(uid, &asked, all.len(), LARGEST_LITERAL)
                .await?;
            let piece = pieces.into_iter().next().unwrap_or_default();
            let last = piece.len() < LARGEST_LITERAL;
            all.extend(piece);
            if all.len() > limit {
                return Err(MailError::Unreadable);
            }
            if last {
                return Ok(all);
            }
        }
    }

    /// Makes a folder, named by a person, and returns its name as the server writes it. One that
    /// is there already is fine.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn create(&mut self, name: &str) -> Result<String, MailError> {
        let name = encoded(name);
        let created = self
            .run(&[Arg::Plain("CREATE"), Arg::Literal(name.as_bytes())])
            .await;
        match created {
            Ok(_) | Err(MailError::Refused) => Ok(name),
            Err(error) => Err(error),
        }
    }

    /// Moves messages of the open folder to another, which the server must be able to do.
    ///
    /// # Errors
    ///
    /// Fails when it cannot, or there is no such folder.
    pub async fn move_to(&mut self, uids: &[u32], folder: &str) -> Result<(), MailError> {
        if !self.capabilities.contains("MOVE") {
            return Err(MailError::Unsupported);
        }
        let set: Vec<_> = uids.iter().map(u32::to_string).collect();
        let command = format!("UID MOVE {}", set.join(","));
        let args = [Arg::Plain(&command), Arg::Literal(folder.as_bytes())];
        self.run(&args).await.map(drop)
    }

    /// Keeps a message in a folder, as one already read.
    ///
    /// # Errors
    ///
    /// Fails when there is no such folder.
    pub async fn append(&mut self, folder: &str, message: &[u8]) -> Result<(), MailError> {
        let args = [
            Arg::Plain("APPEND"),
            Arg::Literal(folder.as_bytes()),
            Arg::Plain("(\\Seen)"),
            Arg::Literal(message),
        ];
        self.run(&args).await.map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_server_writes_is_read() {
        assert_eq!(literal_of("* 1 FETCH (BODY[] {42}"), Some(42));
        assert_eq!(literal_of("* SEARCH 1 2"), None);
        assert_eq!(
            number_after("* OK [UIDNEXT 4392] next", "[UIDNEXT"),
            Some(4392)
        );
        assert_eq!(encoded("Trabalho & Família"), "Trabalho &- Fam&AO0-lia");
        for name in ["Trabalho & Família", "Escola", "a-b", "Ações &-", "日本"] {
            assert_eq!(decoded(&encoded(name)), name);
        }
        for (line, name) in [
            (
                r#"* LIST (\HasNoChildren \Sent) "/" "Itens enviados""#,
                "Itens enviados",
            ),
            (r#"* LIST () "." INBOX"#, "INBOX"),
        ] {
            let response = Response {
                text: line.to_owned(),
                literals: Vec::new(),
            };
            assert_eq!(
                folder_of(&response).map(|one| one.name).as_deref(),
                Some(name)
            );
        }
    }
}
