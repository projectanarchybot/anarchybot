//! An e-mail account of ours on this machine: IMAP and SMTP in the open, which only a server of
//! this machine may be, and the address that takes a request to leave a list.

use std::{
    collections::BTreeMap,
    fmt::Write,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use axum::{Router, extract::State, http::StatusCode};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use mail_parser::{MessageParser, MessagePart};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};

use crate::serving::{Serving, locked};

const USER: &str = "ana@example.com";
const PASSWORD: &str = "senha-do-app";
const INBOX: &str = "INBOX";
/// Of the one numbering every folder has.
const UID_VALIDITY: u32 = 7;

#[derive(Debug, Clone)]
struct Stored {
    uid: u32,
    seen: bool,
    /// It has a star.
    flagged: bool,
    /// With lines that end in CRLF.
    text: String,
}

#[derive(Debug, Default)]
struct Kept {
    folders: BTreeMap<String, Vec<Stored>>,
    /// The last number given to a message.
    last_uid: u32,
    /// Each message taken by SMTP, after the addresses it was to be delivered to.
    sent: Vec<(Vec<String>, String)>,
    /// What was asked of the address that leaves a list.
    left: Vec<String>,
    hangs_up: bool,
    /// Addresses besides its own that it lets the account send from.
    others: Vec<String>,
    /// Keeps by itself what it takes, as some providers do, this long after taking it.
    copies_after: Option<Duration>,
}

impl Kept {
    fn add(&mut self, folder: &str, seen: bool, text: String) {
        self.last_uid += 1;
        let uid = self.last_uid;
        let folder = self.folders.entry(folder.to_owned()).or_default();
        folder.push(Stored {
            uid,
            seen,
            flagged: false,
            text,
        });
    }
}

type Shared = Arc<Mutex<Kept>>;

#[derive(Debug)]
pub struct FakeMail {
    kept: Shared,
    pub imap_port: u16,
    pub smtp_port: u16,
    leaving: Serving,
    tasks: [JoinHandle<()>; 2],
}

impl Drop for FakeMail {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Speaks {
    Imap,
    Smtp,
}

async fn listen(kept: Shared, speaks: Speaks) -> Result<(u16, JoinHandle<()>)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    let task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            // Each line is written alone; held back to be joined, each would cost a round trip
            // that a real server does not.
            stream.set_nodelay(true).ok();
            let kept = Arc::clone(&kept);
            tokio::spawn(async move {
                let mut lines = Lines(BufReader::new(stream));
                // A client that hangs up ends the talk.
                let _ = match speaks {
                    Speaks::Imap => imap(&mut lines, &kept).await,
                    Speaks::Smtp => smtp(&mut lines, &kept).await,
                };
            });
        }
    });
    Ok((port, task))
}

async fn leave(State(kept): State<Shared>, body: String) -> StatusCode {
    locked(&kept).left.push(body);
    StatusCode::OK
}

impl FakeMail {
    pub const USER: &str = USER;
    pub const PASSWORD: &str = PASSWORD;

    /// With an inbox, a folder of what was sent and an archive, all empty.
    ///
    /// # Errors
    ///
    /// Fails when it cannot listen on this machine.
    pub async fn start() -> Result<Self> {
        let kept = Shared::default();
        {
            let mut kept = locked(&kept);
            for folder in [INBOX, "Sent", "Archive"] {
                kept.folders.insert(folder.to_owned(), Vec::new());
            }
        }
        let (imap_port, imap) = listen(Arc::clone(&kept), Speaks::Imap).await?;
        let (smtp_port, smtp) = listen(Arc::clone(&kept), Speaks::Smtp).await?;
        let router = Router::new().fallback(leave).with_state(Arc::clone(&kept));
        Ok(Self {
            kept,
            imap_port,
            smtp_port,
            leaving: Serving::start(router).await?,
            tasks: [imap, smtp],
        })
    }

    /// Where a list of this account is left.
    #[must_use]
    pub fn leaving_address(&self) -> String {
        format!("{}/sair", self.leaving.origin)
    }

    /// A message arrives in the inbox: its headers and its text, with lines that end in `\n`.
    pub fn arrives(&self, message: &str) {
        let text = message.replace('\n', "\r\n");
        locked(&self.kept).add(INBOX, false, text);
    }

    /// The whole messages of a folder.
    #[must_use]
    pub fn folder(&self, name: &str) -> Vec<String> {
        let kept = locked(&self.kept);
        let messages = kept.folders.get(name).into_iter().flatten();
        messages.map(|one| one.text.clone()).collect()
    }

    /// What was delivered by SMTP, each after who it was delivered to.
    #[must_use]
    pub fn sent(&self) -> Vec<(Vec<String>, String)> {
        locked(&self.kept).sent.clone()
    }

    /// Puts many messages in a folder, at once.
    pub fn fill(&self, folder: &str, count: u32, message: impl Fn(u32) -> String) {
        let mut kept = locked(&self.kept);
        for number in 0..count {
            let text = message(number).replace('\n', "\r\n");
            kept.add(folder, true, text);
        }
    }

    /// From now on it keeps by itself a copy of what it takes, `after` taking it.
    pub fn keeps_copies(&self, after: Duration) {
        locked(&self.kept).copies_after = Some(after);
    }

    /// From now on it takes a message and hangs up without a word.
    pub fn hangs_up_after_taking(&self) {
        locked(&self.kept).hangs_up = true;
    }

    /// Lets the account send from this address too.
    pub fn allows(&self, address: &str) {
        locked(&self.kept).others.push(address.to_owned());
    }

    /// The requests to leave a list.
    #[must_use]
    pub fn left(&self) -> Vec<String> {
        locked(&self.kept).left.clone()
    }
}

struct Lines(BufReader<TcpStream>);

impl Lines {
    async fn line(&mut self) -> Result<String> {
        let mut line = String::new();
        ensure!(self.0.read_line(&mut line).await? > 0, "hung up");
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }

    async fn say(&mut self, text: &str) -> Result<()> {
        self.0.write_all(format!("{text}\r\n").as_bytes()).await?;
        Ok(())
    }

    /// A command of IMAP, its literals taken out of the line and `\0` put where each was.
    async fn command(&mut self) -> Result<(String, Vec<String>)> {
        let mut text = self.line().await?;
        let mut literals = Vec::new();
        while let Some((before, length)) = text
            .strip_suffix('}')
            .and_then(|line| line.rsplit_once('{'))
        {
            let mut literal = vec![0; length.parse()?];
            let before = before.to_owned();
            self.say("+ go on").await?;
            self.0.read_exact(&mut literal).await?;
            literals.push(String::from_utf8(literal)?);
            text = format!("{before}\0{}", self.line().await?);
        }
        Ok((text, literals))
    }
}

/// What signing in sends: with the password by PLAIN, or with a token of the pretended sign-in
/// by XOAUTH2.
fn signed(answer: &str) -> bool {
    let sent = STANDARD.decode(answer).unwrap_or_default();
    let with_a_token = format!("user={USER}\x01auth=Bearer access-");
    sent == format!("\0{USER}\0{PASSWORD}").as_bytes() || sent.starts_with(with_a_token.as_bytes())
}

async fn imap(lines: &mut Lines, kept: &Mutex<Kept>) -> Result<()> {
    lines.say("* OK ready").await?;
    let mut open = INBOX.to_owned();
    loop {
        let (text, literals) = lines.command().await?;
        let (tag, command) = text.split_once(' ').context("no command")?;
        if command.starts_with("AUTHENTICATE") {
            lines.say("+").await?;
            let answer = lines.line().await?;
            let end = if signed(&answer) { "OK" } else { "NO" };
            lines.say(&format!("{tag} {end} done")).await?;
            continue;
        }
        let answers = respond(&mut locked(kept), &mut open, command, &literals);
        match answers {
            Some(answers) => {
                for answer in answers {
                    lines.say(&answer).await?;
                }
                lines.say(&format!("{tag} OK done")).await?;
            }
            None => lines.say(&format!("{tag} NO refused")).await?,
        }
    }
}

/// The lines a command brings before it ends well, or `None` when it is refused.
fn respond(
    kept: &mut Kept,
    open: &mut String,
    command: &str,
    literals: &[String],
) -> Option<Vec<String>> {
    let words: Vec<_> = command.split(' ').collect();
    let answers = match *words.first()? {
        "CAPABILITY" => vec!["* CAPABILITY IMAP4rev1 AUTH=PLAIN MOVE".to_owned()],
        "NOOP" => Vec::new(),
        "LIST" => kept
            .folders
            .keys()
            .map(|name| {
                let attributes = match name.as_str() {
                    "Sent" => "\\Sent",
                    "Archive" => "\\Archive",
                    "Lixeira" => "\\Trash",
                    _ => "",
                };
                format!("* LIST ({attributes}) \"/\" \"{name}\"")
            })
            .collect(),
        "SELECT" | "EXAMINE" => {
            let name = literals.first()?;
            let exists = kept.folders.get(name)?.len();
            open.clone_from(name);
            vec![
                format!("* {exists} EXISTS"),
                format!("* OK [UIDVALIDITY {UID_VALIDITY}] numbered"),
                format!("* OK [UIDNEXT {}] next", kept.last_uid + 1),
            ]
        }
        "CREATE" => {
            kept.folders.entry(literals.first()?.clone()).or_default();
            Vec::new()
        }
        "STATUS" => {
            let name = literals.first()?;
            let folder = kept.folders.get(name)?;
            let unseen = folder.iter().filter(|one| !one.seen).count();
            let messages = folder.len();
            vec![format!(
                "* STATUS \"{name}\" (MESSAGES {messages} UNSEEN {unseen})"
            )]
        }
        // By their place in the folder, the first being 1.
        "FETCH" => {
            let folder = kept.folders.get(open)?;
            let (first, last) = words.get(1)?.split_once(':')?;
            let first: usize = first.parse().ok()?;
            let last: usize = last.parse().ok()?;
            let some = folder.get(first.checked_sub(1)?..last.min(folder.len()))?;
            let uids: Vec<_> = some.iter().map(|one| one.uid.to_string()).collect();
            let uids = uids.join(",");
            let asked: Vec<_> = ["UID", "FETCH", &uids]
                .into_iter()
                .chain(words.iter().skip(2).copied())
                .collect();
            fetch(some, &asked)?
        }
        "APPEND" => {
            let [folder, message] = literals else {
                return None;
            };
            kept.add(folder, true, message.clone());
            Vec::new()
        }
        "UID" => match *words.get(1)? {
            "SEARCH" => vec![search(kept.folders.get(open)?, &words, literals)],
            "STORE" => {
                let uid = numbers(words.get(2)?);
                let on = words.get(3)?.starts_with('+');
                let folder = kept.folders.get_mut(open)?;
                for one in folder.iter_mut().filter(|one| uid.contains(&one.uid)) {
                    one.flagged = on;
                }
                Vec::new()
            }
            "FETCH" => fetch(kept.folders.get(open)?, &words)?,
            "MOVE" => {
                let uids = numbers(words.get(2)?);
                let to = literals.first()?;
                kept.folders.get(to)?;
                let from = kept.folders.get_mut(open)?;
                let (moved, left): (Vec<_>, _) =
                    from.drain(..).partition(|one| uids.contains(&one.uid));
                *from = left;
                // Moved ones are numbered anew, and keep their star.
                for one in moved {
                    kept.add(to, one.seen, one.text);
                    let added = kept.folders.get_mut(to).and_then(|all| all.last_mut());
                    if let Some(added) = added {
                        added.flagged = one.flagged;
                    }
                }
                Vec::new()
            }
            _ => return None,
        },
        _ => return None,
    };
    Some(answers)
}

fn numbers(set: &str) -> Vec<u32> {
    set.split(',').filter_map(|one| one.parse().ok()).collect()
}

/// The headers of a message, unfolded, as one text.
fn headers(message: &str) -> String {
    let head = message.split("\r\n\r\n").next().unwrap_or_default();
    head.replace("\r\n ", " ")
}

fn has(message: &str, name: &str, value: &str) -> bool {
    headers(message).lines().any(|line| {
        line.split_once(':').is_some_and(|(found, rest)| {
            found.eq_ignore_ascii_case(name) && rest.to_lowercase().contains(&value.to_lowercase())
        })
    })
}

/// `* SEARCH` with the uids that are all the command asks, each value taken from the literals.
fn search(folder: &[Stored], words: &[&str], literals: &[String]) -> String {
    let mut found = folder.to_vec();
    let mut literals = literals.iter();
    let mut words = words.iter().skip(2);
    while let Some(word) = words.next() {
        let mut wanted = |found: &mut Vec<Stored>, name: Option<&str>| {
            let value = literals.next().cloned().unwrap_or_default();
            found.retain(|one| match name {
                Some(name) => has(&one.text, name, &value),
                None => one.text.contains(&value),
            });
        };
        match *word {
            "UNSEEN" => found.retain(|one| !one.seen),
            "FLAGGED" => found.retain(|one| one.flagged),
            "UID" => {
                let first = words.next().and_then(|range| range.strip_suffix(":*"));
                let first: u32 = first.and_then(|first| first.parse().ok()).unwrap_or(0);
                found.retain(|one| one.uid >= first);
            }
            // What is kept here has no day of arrival: everything is recent.
            "SINCE" => {
                words.next();
            }
            "FROM" => wanted(&mut found, Some("From")),
            "SUBJECT" => wanted(&mut found, Some("Subject")),
            "TEXT" => wanted(&mut found, None),
            "HEADER" => {
                words.next();
                wanted(&mut found, Some("Message-ID"));
            }
            _ => {}
        }
    }
    let uids: String = found.iter().map(|one| format!(" {}", one.uid)).collect();
    format!("* SEARCH{uids}")
}

/// How `BODYSTRUCTURE` tells a piece and those inside it.
fn structure(part: MessagePart<'_>) -> String {
    let kind = part.content_type();
    let sub = kind.and_then(|kind| kind.subtype()).unwrap_or("plain");
    if part.is_multipart() {
        let children: String = part.children().map(structure).collect();
        return format!("({children} \"{sub}\")");
    }
    let main = kind.map_or("text", |kind| kind.ctype());
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let pairs = |name: &str, value: Option<&str>| {
        value.map_or("NIL".to_owned(), |value| {
            format!("(\"{name}\" {})", quoted(value))
        })
    };
    let named = pairs("name", kind.and_then(|kind| kind.attribute("name")));
    let id = part.content_id().map_or("NIL".to_owned(), quoted);
    let encoding = part.content_transfer_encoding().unwrap_or("7BIT");
    let size = part.raw_body().len();
    let lines = if main.eq_ignore_ascii_case("text") {
        " 1"
    } else {
        ""
    };
    let disposition = part.content_disposition().map_or("NIL".to_owned(), |one| {
        let file = pairs("filename", one.attribute("filename"));
        format!("(\"{}\" {file})", one.ctype())
    });
    format!(
        "(\"{main}\" \"{sub}\" {named} {id} NIL \"{encoding}\" {size}{lines} NIL {disposition})"
    )
}

/// The bytes of a section of a message, as a server numbers its pieces.
fn section(text: &str, section: &str) -> Option<Vec<u8>> {
    let whole = text.as_bytes();
    let parsed = MessageParser::new().parse(whole)?;
    let (path, mime) = match section.strip_suffix(".MIME") {
        Some(path) => (path, true),
        None => (section, false),
    };
    let mut part = parsed.root_part();
    match path {
        "" => return Some(whole.to_vec()),
        "HEADER" => {
            let body = usize::try_from(part.offset_body()).ok()?;
            return whole.get(..body).map(<[u8]>::to_vec);
        }
        path => {
            for number in path.split('.') {
                let number: usize = number.parse().ok()?;
                part = part.children().nth(number.checked_sub(1)?)?;
            }
        }
    }
    let at = |offset: u32| usize::try_from(offset).ok();
    let (from, to) = match mime {
        true => (part.offset_header(), part.offset_body()),
        false => (part.offset_body(), part.offset_end()),
    };
    whole.get(at(from)?..at(to)?).map(<[u8]>::to_vec)
}

/// `BODY.PEEK[section]<from.most>` for each asked, as literals.
fn pieces(text: &str, words: &[&str]) -> Option<String> {
    let mut told = String::new();
    for word in words {
        let Some(asked) = word.trim_start_matches('(').strip_prefix("BODY.PEEK[") else {
            continue;
        };
        let (name, range) = asked.split_once("]<")?;
        let (from, most) = range.trim_end_matches([')', '>']).split_once('.')?;
        let (from, most): (usize, usize) = (from.parse().ok()?, most.parse().ok()?);
        let all = section(text, name)?;
        let some = all.get(from.min(all.len())..all.len().min(from.saturating_add(most)))?;
        let some = String::from_utf8_lossy(some);
        // Writing to a string never fails.
        let _ = write!(told, " BODY[{name}]<{from}> {{{}}}\r\n{some}", some.len());
    }
    Some(told)
}

/// The headers alone, how the message is made, or pieces of it, as the command asks.
fn fetch(folder: &[Stored], words: &[&str]) -> Option<Vec<String>> {
    let uids = numbers(words.get(2)?);
    let only_headers = words.iter().any(|word| word.contains("HEADER.FIELDS"));
    let made = words.iter().any(|word| word.contains("BODYSTRUCTURE"));
    let lines = folder
        .iter()
        .filter(|one| uids.contains(&one.uid))
        .map(|one| {
            if made {
                let parsed = MessageParser::new().parse(one.text.as_bytes())?;
                let told = structure(parsed.root_part());
                return Some(format!("* 1 FETCH (UID {} BODYSTRUCTURE {told})", one.uid));
            }
            let flags = [(one.seen, "\\Seen"), (one.flagged, "\\Flagged")];
            let flags: Vec<_> = flags
                .iter()
                .filter_map(|(on, flag)| on.then_some(*flag))
                .collect();
            let flags = flags.join(" ");
            if !only_headers {
                let told = pieces(&one.text, words)?;
                return Some(format!("* 1 FETCH (UID {} FLAGS ({flags}){told})", one.uid));
            }
            let head = one.text.split("\r\n\r\n").next().unwrap_or_default();
            let body = format!("{head}\r\n\r\n");
            Some(format!(
                "* 1 FETCH (UID {} FLAGS ({flags}) BODY[] {{{}}}\r\n{body})",
                one.uid,
                body.len()
            ))
        })
        .collect::<Option<_>>()?;
    Some(lines)
}

/// The copy of a provider that keeps what is sent through it.
fn keep_later(kept: Shared, message: String, after: Duration) {
    tokio::spawn(async move {
        tokio::time::sleep(after).await;
        locked(&kept).add("Sent", true, message);
    });
}

async fn smtp(lines: &mut Lines, shared: &Shared) -> Result<()> {
    let kept: &Mutex<Kept> = shared;
    lines.say("220 ready").await?;
    let mut to = Vec::new();
    loop {
        let line = lines.line().await?;
        let answer = if line.starts_with("EHLO") {
            "250-here\r\n250 AUTH PLAIN"
        } else if line.starts_with("AUTH") {
            lines.say("334 ").await?;
            if signed(&lines.line().await?) {
                "235 in"
            } else {
                "535 refused"
            }
        } else if let Some(address) = line.strip_prefix("MAIL FROM:<") {
            let address = address.split('>').next().unwrap_or_default();
            let kept = locked(kept);
            if address == USER || kept.others.iter().any(|one| one == address) {
                "250 ok"
            } else {
                "553 not yours"
            }
        } else if line == "RSET" {
            to.clear();
            "250 ok"
        } else if let Some(address) = line.strip_prefix("RCPT TO:<") {
            to.push(address.trim_end_matches('>').to_owned());
            "250 ok"
        } else if line == "DATA" {
            lines.say("354 go on").await?;
            let mut message = String::new();
            loop {
                let line = lines.line().await?;
                if line == "." {
                    break;
                }
                message.push_str(line.strip_prefix('.').unwrap_or(&line));
                message.push_str("\r\n");
            }
            let mut kept = locked(kept);
            if let Some(after) = kept.copies_after {
                keep_later(Arc::clone(shared), message.clone(), after);
            }
            kept.sent.push((std::mem::take(&mut to), message));
            if kept.hangs_up {
                return Ok(());
            }
            "250 taken"
        } else if line == "QUIT" {
            lines.say("221 bye").await?;
            return Ok(());
        } else {
            "250 ok"
        };
        lines.say(answer).await?;
    }
}
