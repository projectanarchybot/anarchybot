//! Writing a message: addresses that cannot carry a second line into its headers, and what the
//! person reads of it before it goes.

use std::fmt::Write;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::ZonedDateTime;

use crate::CoreError;

const LONGEST_ADDRESS: usize = 254;
const LONGEST_NAME: usize = 100;
/// Bytes of one encoded word: its line stays under the limit of the format.
const WORD: usize = 42;
/// Characters of one line of the body as sent.
const BASE64_LINE: usize = 76;

/// Who a message goes to or comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mailbox {
    pub(crate) name: String,
    pub(crate) address: String,
}

fn wrong() -> CoreError {
    CoreError::Invalid("this e-mail address cannot be used")
}

/// An address alone, such as `ana@example.com`.
pub(crate) fn plain_address(typed: &str) -> Result<String, CoreError> {
    let typed = typed.trim();
    let forbidden = |one: char| !one.is_ascii_graphic() || "<>()[],;:\"\\".contains(one);
    let parts = typed
        .split_once('@')
        .filter(|(local, domain)| !local.is_empty() && !domain.is_empty() && !domain.contains('@'));
    if parts.is_none() || typed.len() > LONGEST_ADDRESS || typed.contains(forbidden) {
        return Err(wrong());
    }
    Ok(typed.to_owned())
}

/// `ana@example.com` or `Ana <ana@example.com>`.
pub(crate) fn mailbox(typed: &str) -> Result<Mailbox, CoreError> {
    let typed = typed.trim();
    let (name, address) = match typed.strip_suffix('>').and_then(|one| one.rsplit_once('<')) {
        Some((name, address)) => (name.trim().trim_matches('"'), address),
        None => ("", typed),
    };
    // A line break would begin another header, and a bracket is where another address was typed.
    let breaks = |one: char| one.is_control() || "<>".contains(one);
    if name.len() > LONGEST_NAME || name.contains(breaks) {
        return Err(wrong());
    }
    Ok(Mailbox {
        name: name.to_owned(),
        address: plain_address(address)?,
    })
}

/// Text as a header writes it: as it is when plain, in encoded words otherwise.
fn header_text(text: &str) -> String {
    let plain = text.bytes().all(|one| matches!(one, b' '..=b'~')) && !text.contains("=?");
    if plain {
        return text.to_owned();
    }
    let mut words = Vec::new();
    let mut from = 0;
    for (at, one) in text.char_indices() {
        if at + one.len_utf8() - from > WORD {
            words.push(&text[from..at]);
            from = at;
        }
    }
    words.push(&text[from..]);
    let words: Vec<_> = words
        .iter()
        .map(|word| format!("=?UTF-8?B?{}?=", STANDARD.encode(word)))
        .collect();
    words.join("\r\n ")
}

fn written(one: &Mailbox) -> String {
    let Mailbox { name, address } = one;
    if name.is_empty() {
        return format!("<{address}>");
    }
    let simple = name
        .bytes()
        .all(|one| one.is_ascii_alphanumeric() || b" -_'".contains(&one));
    let name = if simple {
        name.clone()
    } else if name.is_ascii() {
        format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        header_text(name)
    };
    format!("{name} <{address}>")
}

/// An id of a message as it may go into a header. One that came from outside and could break out
/// of it is left out.
pub(super) fn usable_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 250
        && id
            .bytes()
            .all(|one| one.is_ascii_graphic() && !b"<>".contains(&one))
}

/// What a message is made of.
#[derive(Debug, Clone)]
pub(crate) struct Letter {
    pub(crate) from: Mailbox,
    pub(crate) to: Vec<Mailbox>,
    pub(crate) cc: Vec<Mailbox>,
    pub(crate) bcc: Vec<Mailbox>,
    pub(crate) subject: String,
    pub(crate) text: String,
    pub(crate) in_reply_to: Option<String>,
    pub(crate) references: Vec<String>,
    /// The names and sizes of its files, which the person reads before it goes.
    pub(crate) files: Vec<(String, i64)>,
    /// The invitation that goes with the text, as iCalendar.
    pub(crate) calendar: Option<String>,
}

/// The type a file is said to be of, by how its name ends.
fn type_of(name: &str) -> &'static str {
    let ending = name.rsplit_once('.').map_or("", |(_, one)| one);
    match ending.to_ascii_lowercase().as_str() {
        "pdf" => "application/pdf",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "zip" => "application/zip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

/// A name of a file as a parameter of a header: quoted when plain, and by RFC 2231 otherwise.
fn file_name(name: &str) -> String {
    let name: String = name.chars().filter(|one| !one.is_control()).collect();
    if name
        .bytes()
        .all(|one| matches!(one, b' '..=b'~') && !b"\"\\".contains(&one))
    {
        return format!("filename=\"{name}\"");
    }
    let mut written = String::from("filename*=utf-8''");
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b".-_".contains(&byte) {
            written.push(char::from(byte));
        } else {
            // Writing to a string never fails.
            let _ = write!(written, "%{byte:02X}");
        }
    }
    written
}

/// Adds bytes as base64, in lines of the width the format asks for.
fn encoded(message: &mut String, bytes: &[u8]) {
    let encoded = STANDARD.encode(bytes);
    let mut rest = encoded.as_str();
    while !rest.is_empty() {
        let (line, after) = rest.split_at(rest.len().min(BASE64_LINE));
        message.push_str(line);
        message.push_str("\r\n");
        rest = after;
    }
}

const TEXT_TYPE: &str = "text/plain; charset=utf-8";
const INVITATION_TYPE: &str = "text/calendar; method=REQUEST; charset=utf-8";

/// A part of a message of several, its bytes written as base64.
fn piece(message: &mut String, more: &str, bytes: &[u8]) {
    // Writing to a string never fails.
    let _ = write!(message, "{more}Content-Transfer-Encoding: base64\r\n\r\n");
    encoded(message, bytes);
}

/// The same words twice: as text and as the calendar a program of e-mail answers.
fn invitation(mut message: String, boundary: &str, text: &str, calendar: &str) -> String {
    for (kind, words) in [(TEXT_TYPE, text), (INVITATION_TYPE, calendar)] {
        let more = format!("\r\n--{boundary}\r\nContent-Type: {kind}\r\n");
        piece(&mut message, &more, words.as_bytes());
    }
    // Writing to a string never fails.
    let _ = write!(message, "--{boundary}--\r\n");
    message
}

impl Letter {
    /// Everyone it is delivered to.
    pub(crate) fn recipients(&self) -> Vec<String> {
        let all = self.to.iter().chain(&self.cc).chain(&self.bcc);
        all.map(|one| one.address.clone()).collect()
    }

    /// The whole message as it goes, with lines that end in CRLF. The hidden recipients are only
    /// in the envelope. `files` are the names and bytes of what goes with it.
    pub(crate) fn message(
        &self,
        message_id: &str,
        at: &ZonedDateTime,
        files: &[(String, Vec<u8>)],
    ) -> String {
        let mut message = String::new();
        let mut header = |name: &str, value: &str| {
            if !value.is_empty() {
                // Writing to a string never fails.
                let _ = write!(message, "{name}: {value}\r\n");
            }
        };
        let list = |all: &[Mailbox]| {
            let all: Vec<_> = all.iter().map(written).collect();
            all.join(",\r\n ")
        };
        let id = |id: &String| format!("<{id}>");
        header("Date", &at.strftime("%a, %d %b %Y %H:%M:%S %z").to_string());
        header("From", &written(&self.from));
        header("To", &list(&self.to));
        header("Cc", &list(&self.cc));
        header("Subject", &header_text(&self.subject));
        header("Message-ID", &format!("<{message_id}>"));
        let replied = self.in_reply_to.as_ref().filter(|one| usable_id(one));
        header("In-Reply-To", &replied.map(id).unwrap_or_default());
        let references = self.references.iter().filter(|one| usable_id(one));
        header(
            "References",
            &references.map(id).collect::<Vec<_>>().join("\r\n "),
        );
        header("MIME-Version", "1.0");
        // "=_" is nowhere in base64, so no piece holds the line that parts them.
        let local = message_id.split('@').next().unwrap_or_default();
        let boundary = format!("=_{local}");
        let text = self.text.replace("\r\n", "\n").replace('\n', "\r\n");
        if let Some(calendar) = &self.calendar {
            header(
                "Content-Type",
                &format!("multipart/alternative;\r\n boundary=\"{boundary}\""),
            );
            return invitation(message, &boundary, &text, calendar);
        }
        if files.is_empty() {
            header("Content-Type", TEXT_TYPE);
        } else {
            header(
                "Content-Type",
                &format!("multipart/mixed;\r\n boundary=\"{boundary}\""),
            );
        }
        if files.is_empty() {
            piece(&mut message, "", text.as_bytes());
            return message;
        }
        let words = format!("\r\n--{boundary}\r\nContent-Type: {TEXT_TYPE}\r\n");
        piece(&mut message, &words, text.as_bytes());
        for (name, bytes) in files {
            let kind = type_of(name);
            let more = format!(
                "--{boundary}\r\nContent-Type: {kind}\r\nContent-Disposition: attachment;\r\n {}\r\n",
                file_name(name)
            );
            piece(&mut message, &more, bytes);
        }
        // Writing to a string never fails.
        let _ = write!(message, "--{boundary}--\r\n");
        message
    }

    /// What the person reads before saying yes: who it is from, everyone it goes to and the whole
    /// text.
    pub(super) fn shown(&self) -> String {
        let list = |all: &[Mailbox]| {
            let all: Vec<_> = all
                .iter()
                .map(|one| match one.name.as_str() {
                    "" => one.address.clone(),
                    name => format!("{name} <{}>", one.address),
                })
                .collect();
            all.join(", ")
        };
        let lines = [
            ("From", list(std::slice::from_ref(&self.from))),
            ("To", list(&self.to)),
            ("Cc", list(&self.cc)),
            ("Bcc", list(&self.bcc)),
            ("Subject", self.subject.clone()),
        ];
        let mut shown = String::new();
        for (name, value) in lines {
            if !value.is_empty() {
                // Writing to a string never fails.
                let _ = writeln!(shown, "{name}: {value}");
            }
        }
        if !self.files.is_empty() {
            let files: Vec<_> = self
                .files
                .iter()
                .map(|(name, bytes)| format!("{name} ({bytes} bytes)"))
                .collect();
            // Writing to a string never fails.
            let _ = writeln!(shown, "Files: {}", files.join(", "));
        }
        format!("{shown}\n{}", self.text)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use jiff::{Timestamp, tz::TimeZone};
    use mail_parser::MessageParser;

    use super::*;

    fn letter() -> Result<Letter> {
        Ok(Letter {
            from: mailbox("Ana Luz <ana@example.com>")?,
            to: vec![mailbox("João da Silva <joao@example.com>")?],
            cc: Vec::new(),
            bcc: vec![mailbox("oculto@example.com")?],
            subject: "Orçamento do portão, com um assunto bem comprido para quebrar".to_owned(),
            text: "Olá,\n.\nAté quinta.".to_owned(),
            in_reply_to: Some("a@b".to_owned()),
            references: vec!["a@b".to_owned(), "x>\r\nBcc: z@z".to_owned()],
            files: Vec::new(),
            calendar: None,
        })
    }

    #[test]
    fn nothing_typed_starts_another_header() {
        for typed in [
            "ana@example.com\r\nBcc: z@example.com",
            "Ana\r\nBcc: z@example.com <ana@example.com>",
            "<a@example.com> <b@example.com>",
            "a b@example.com",
            "a@b@c",
            "ana",
            "a@example.com,b@example.com",
        ] {
            assert!(mailbox(typed).is_err(), "{typed:?}");
        }
    }

    #[test]
    fn what_is_written_is_read_back_and_hides_the_hidden() -> Result<()> {
        let letter = letter()?;
        let at = Timestamp::UNIX_EPOCH.to_zoned_datetime(TimeZone::UTC);
        let message = letter.message("id@example.com", &at, &[]);

        let read = MessageParser::new()
            .parse(&message)
            .context("not a message")?;

        assert_eq!(read.subject(), Some(letter.subject.as_str()));
        let to = read.to().and_then(|to| to.first()).context("nobody")?;
        assert_eq!(to.name(), Some("João da Silva"));
        assert_eq!(read.message_id(), Some("id@example.com"));
        assert_eq!(
            read.body_text(0).as_deref(),
            Some("Olá,\r\n.\r\nAté quinta.")
        );
        assert!(
            !message.contains("oculto") && !message.contains("z@z"),
            "{message}"
        );
        assert!(message.lines().all(|line| line.len() < 100), "{message}");
        assert!(letter.shown().contains("Bcc: oculto@example.com"));
        assert_eq!(letter.recipients().len(), 2);
        Ok(())
    }

    #[test]
    fn files_go_beside_the_words_and_the_hidden_stay_out() -> Result<()> {
        let letter = letter()?;
        let at = Timestamp::UNIX_EPOCH.to_zoned_datetime(TimeZone::UTC);
        let files = [
            ("autorização.pdf".to_owned(), b"%PDF-1.7\n\x00\xff".to_vec()),
            ("a\"b.txt".to_owned(), b".\r\nx".to_vec()),
        ];
        let message = letter.message("id@example.com", &at, &files);

        let read = MessageParser::new()
            .parse(&message)
            .context("not a message")?;
        assert_eq!(
            read.body_text(0).as_deref(),
            Some("Olá,\r\n.\r\nAté quinta.")
        );
        let came: Vec<_> = read
            .attachments()
            .map(|one| {
                (
                    one.attachment_name().unwrap_or_default(),
                    one.decoded().into_owned(),
                )
            })
            .collect();
        assert_eq!(
            came,
            [
                (files[0].0.as_str(), files[0].1.clone()),
                (files[1].0.as_str(), files[1].1.clone()),
            ]
        );
        assert!(!message.contains("oculto"), "{message}");
        assert!(message.lines().all(|line| line.len() < 100), "{message}");
        Ok(())
    }
}
