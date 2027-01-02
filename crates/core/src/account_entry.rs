//! Signing an account in from any device, and out of it. The tool's own command runs where the tools
//! run, with no screen: the person is shown the page it names, and gives it the code it asks for or
//! types on that page the code it shows. The page, the codes and all it prints stay in memory, for
//! the screen: none of it is logged or saved.

use std::{
    collections::HashMap,
    env, fmt,
    sync::{self, Arc, PoisonError},
    time::Duration,
};

use anarchy_engine::Dialogue;
use anarchy_store::{AccountId, AcpTool, Engine};
use tokio::{
    sync::{mpsc, watch},
    time::{sleep, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{
    Core, CoreError, Event, Inner,
    accounts::{of_the_person, slot},
    acp_tools::way_of,
    log,
    vault::Secret,
};

/// How long a person has to sign in: as long as the code of Codex is good for.
pub(crate) const ENTRY_TIME: Duration = Duration::from_secs(15 * 60);
/// How long a tool has to name its page.
const NAMES_ITS_PAGE: Duration = Duration::from_secs(30);
/// How long whoever asked waits for the tool to say something before being answered anyway.
const FIRST_WORD: Duration = Duration::from_secs(10);
/// The codes of a sign-in are far shorter.
const LONGEST_CODE: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStep {
    /// The tool was started and has not named its page yet.
    Starting,
    /// It waits for the person.
    Waiting,
    /// The code was typed to it.
    Checking,
    Done,
    Failed(EntryFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryFailure {
    /// The code was not taken.
    Code,
    Expired,
    Refused,
    Network,
    /// The program is not there.
    Missing,
    /// It does not know how to sign in this way.
    Old,
    Other,
}

/// How signing one account in goes.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountEntry {
    pub id: AccountId,
    pub engine: Engine,
    /// The page of the maker where the person signs in.
    pub address: Option<String>,
    /// The code the person types on that page, of Codex and of another tool.
    pub code: Option<String>,
    /// The page shows a code the person brings back here.
    pub takes_code: bool,
    pub step: EntryStep,
}

/// Where a `ChatGPT` account turns on signing in by code.
const CODEX_SETTING: &str = "https://chatgpt.com/#settings/Security";

impl AccountEntry {
    /// The page already has the code, by its address: nothing is to be carried there.
    #[must_use]
    pub fn code_carried(&self) -> bool {
        self.code
            .as_deref()
            .zip(self.address.as_deref())
            .is_some_and(|(code, address)| address.contains(code))
    }

    /// Where the person turns on what their account refused, for a maker that has such a switch.
    #[must_use]
    pub fn setting(&self) -> Option<&'static str> {
        (self.engine == Engine::Codex && self.step == EntryStep::Failed(EntryFailure::Refused))
            .then_some(CODEX_SETTING)
    }
}

impl fmt::Debug for AccountEntry {
    /// Without the page and the code, which are never written down.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountEntry")
            .field("id", &self.id)
            .field("engine", &self.engine)
            .field("step", &self.step)
            .finish_non_exhaustive()
    }
}

/// One sign-in, running or ended and not yet put away.
#[derive(Debug)]
struct Going {
    shown: watch::Sender<AccountEntry>,
    typed: mpsc::Sender<Secret>,
    stop: CancellationToken,
}

impl Going {
    fn running(&self) -> bool {
        !matches!(
            self.shown.borrow().step,
            EntryStep::Done | EntryStep::Failed(_)
        )
    }
}

/// The sign-ins of the accounts, one at most for each.
#[derive(Debug, Default)]
pub(crate) struct Entries(sync::Mutex<HashMap<AccountId, Going>>);

impl Entries {
    fn going(&self) -> sync::MutexGuard<'_, HashMap<AccountId, Going>> {
        // Nothing done under this lock can panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn stop(&self, id: &AccountId) {
        if let Some(going) = self.going().remove(id) {
            going.stop.cancel();
        }
    }
}

impl Core {
    /// Starts to sign an account or another tool in, or gives how the sign-in that runs for it
    /// stands. Whoever comes back to it, or asks meanwhile, sees the same one.
    ///
    /// # Errors
    ///
    /// Fails when signing in is not offered, or there is no such account.
    pub async fn enter_account(&self, id: AccountId) -> Result<AccountEntry, CoreError> {
        let inner = &self.inner;
        inner.signs_in(&id)?;
        let tool = match id.as_str().parse() {
            Ok(tool) => inner.store.acp_tool(tool).await?,
            Err(_) => None,
        };
        let engine = if tool.is_some() {
            Engine::Acp
        } else {
            let engine = inner.engine_of(&id).await?;
            slot(engine)?;
            engine
        };
        let mut shown = inner.start_entry(id, engine, tool);
        // Answered anyway when it says nothing: the screen asks again.
        let _ = timeout(
            FIRST_WORD,
            shown.wait_for(|one| one.step != EntryStep::Starting),
        )
        .await;
        let entry = shown.borrow().clone();
        Ok(entry)
    }

    /// How the sign-in of an account stands. None when there is none, as after the server
    /// started again.
    #[must_use]
    pub fn account_entry(&self, id: &AccountId) -> Option<AccountEntry> {
        let going = self.inner.accounts.entries.going();
        going.get(id).map(|going| going.shown.borrow().clone())
    }

    /// Gives the tool the code the page showed.
    ///
    /// # Errors
    ///
    /// Fails when it is not a code, or no sign-in is waiting for one.
    pub fn type_account_code(
        &self,
        id: &AccountId,
        code: &Secret,
    ) -> Result<AccountEntry, CoreError> {
        let code = code.expose().trim();
        if code.is_empty()
            || code.len() > LONGEST_CODE
            || !code.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(CoreError::Invalid("this code cannot be used"));
        }
        let going = self.inner.accounts.entries.going();
        let waiting = going
            .get(id)
            .filter(|going| going.shown.borrow().step == EntryStep::Waiting)
            .filter(|going| going.shown.borrow().takes_code);
        let waiting = waiting.ok_or(CoreError::Invalid("no sign-in waits for a code"))?;
        waiting
            .typed
            .try_send(Secret::new(code.to_owned()))
            .map_err(|_| CoreError::Invalid("no sign-in waits for a code"))?;
        waiting
            .shown
            .send_modify(|one| one.step = EntryStep::Checking);
        Ok(waiting.shown.borrow().clone())
    }

    /// Ends the sign-in of an account, or puts away one that ended.
    pub fn stop_entry(&self, id: &AccountId) {
        self.inner.accounts.entries.stop(id);
    }

    /// Signs an account out with its tool's own command, once who is answering with it ended.
    ///
    /// # Errors
    ///
    /// Fails when signing in is not offered, or there is no such account.
    pub async fn leave_account(&self, id: AccountId) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner.signs_in(&id)?;
        let engine = inner.engine_of(&id).await?;
        inner.accounts.entries.stop(&id);
        inner
            .engines
            .idle(|used, account| used == engine && account == id.as_str())
            .await;
        inner.sign_out_tool(&id, engine).await;
        inner.sign_in_changed(engine, &id).await;
        inner.fall_back(engine).await?;
        inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Inner {
    fn signs_in(&self, id: &AccountId) -> Result<(), CoreError> {
        if self.accounts.keys_only() {
            return Err(CoreError::Invalid("only API keys are taken here"));
        }
        of_the_person(id)
    }

    /// The sign-in that runs for the account, started when there is none.
    fn start_entry(
        self: &Arc<Self>,
        id: AccountId,
        engine: Engine,
        tool: Option<AcpTool>,
    ) -> watch::Receiver<AccountEntry> {
        let mut going = self.accounts.entries.going();
        if let Some(running) = going.get(&id).filter(|going| going.running()) {
            return running.shown.subscribe();
        }
        let way = match (engine, tool.as_ref()) {
            (Engine::Claude, _) => Some(CLAUDE_WAY),
            (Engine::Codex, _) => Some(CODEX_WAY),
            (Engine::Acp, tool) => tool.and_then(way_of),
        };
        let shown = watch::Sender::new(AccountEntry {
            id: id.clone(),
            engine,
            address: None,
            code: None,
            takes_code: way.is_some_and(|way| way.takes_code),
            step: EntryStep::Starting,
        });
        let receiver = shown.subscribe();
        let (typed, to_type) = mpsc::channel(1);
        let stop = self.stop.child_token();
        let started = way.ok_or(EntryFailure::Old).and_then(|way| {
            let dialogue = self.sign_in_dialogue(&id, engine, tool.as_ref())?;
            Ok((way, dialogue))
        });
        match started {
            Ok((way, dialogue)) => {
                let talk = Talk {
                    id: id.clone(),
                    engine,
                    way,
                    tool,
                    dialogue,
                    shown: shown.clone(),
                    typed: to_type,
                };
                let (inner, stop) = (Arc::clone(self), stop.clone());
                self.spawn(async move {
                    tokio::select! {
                        () = stop.cancelled() => {}
                        () = inner.talk(talk) => {}
                    }
                });
            }
            Err(failure) => shown.send_modify(|one| one.step = EntryStep::Failed(failure)),
        }
        going.insert(id, Going { shown, typed, stop });
        receiver
    }

    fn sign_in_dialogue(
        &self,
        id: &AccountId,
        engine: Engine,
        tool: Option<&AcpTool>,
    ) -> Result<Dialogue, EntryFailure> {
        let (access, words) = if let Some(tool) = tool {
            self.tool_entry(tool).ok_or(EntryFailure::Old)?
        } else {
            let words: &[&str] = match engine {
                Engine::Claude => &["auth", "login"],
                Engine::Codex | Engine::Acp => &["login", "--device-auth"],
            };
            let words = words.iter().map(|&word| word.to_owned()).collect();
            (self.engines.account_access(id, engine, None), words)
        };
        if let Err(error) = self.engines.prepare(&access) {
            tracing::warn!(%error, "could not make the folder of an account");
        }
        let mut launch = self.engines.launch(&access, env::temp_dir());
        // No browser is opened on the server: whoever signs in is somewhere else.
        launch.env.push(("BROWSER".into(), "true".into()));
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        Dialogue::start(&launch, &words).map_err(|error| {
            tracing::debug!(%error, "a sign-in did not start");
            EntryFailure::Missing
        })
    }

    /// Follows a sign-in to its end. Given up, the tool ends with it.
    async fn talk(&self, talk: Talk) {
        let Talk {
            id,
            engine,
            way,
            tool,
            mut dialogue,
            shown,
            mut typed,
        } = talk;
        let unnamed = sleep(NAMES_ITS_PAGE);
        let over = sleep(self.entry_time);
        tokio::pin!(unnamed, over);
        let cut = loop {
            let named = shown.borrow().address.is_some();
            tokio::select! {
                () = &mut over => break Some(EntryFailure::Expired),
                () = &mut unnamed, if !named => break Some(why(&dialogue.said(), None)),
                Some(code) = typed.recv() => dialogue.say(code.expose()).await,
                more = dialogue.hear() => {
                    if !more {
                        break None;
                    }
                    match read(engine, way, &dialogue.said()) {
                        Said::NotYet => {}
                        Said::Elsewhere => break Some(EntryFailure::Other),
                        Said::Page { address, code } => {
                            shown.send_if_modified(|one| {
                                let first = one.step == EntryStep::Starting;
                                if first {
                                    (one.address, one.code) = (Some(address), code);
                                    one.step = EntryStep::Waiting;
                                }
                                first
                            });
                        }
                    }
                }
            }
        };
        let step = match cut {
            Some(failure) => EntryStep::Failed(failure),
            None => {
                let code = dialogue.end().await;
                if code == Some(0) {
                    match &tool {
                        // It says itself whether it is in, and what it offers.
                        Some(tool) => self.greet_again(tool).await,
                        None => self.account_entered(engine, &id).await,
                    }
                    EntryStep::Done
                } else {
                    EntryStep::Failed(why(&dialogue.said(), code))
                }
            }
        };
        shown.send_modify(|one| one.step = step);
    }

    /// What follows a sign-in that worked.
    async fn account_entered(&self, engine: Engine, id: &AccountId) {
        self.sign_in_changed(engine, id).await;
        if let Err(error) = self.own_first(engine, id).await {
            log("could not put the account in use", &error);
        }
        self.signed_in_again(id.clone()).await;
        self.tell(Event::Workspace);
    }
}

struct Talk {
    id: AccountId,
    engine: Engine,
    way: Way,
    /// Of another tool, which has no account.
    tool: Option<AcpTool>,
    dialogue: Dialogue,
    shown: watch::Sender<AccountEntry>,
    typed: mpsc::Receiver<Secret>,
}

/// What of what a tool printed is for the screen.
#[derive(Debug, PartialEq, Eq)]
enum Said {
    NotYet,
    /// It asks for the person, and names no page of its maker.
    Elsewhere,
    Page {
        address: String,
        code: Option<String>,
    },
}

/// How the sign-in of one maker goes, as far as what it prints is read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Way {
    /// The hosts of the pages where it signs a person in. No other is ever shown.
    pub hosts: &'static [&'static str],
    /// What it says, in small letters, when it wants the person.
    pub asks: &'static str,
    /// The page shows a code for the person to bring back; else the tool shows one for the page.
    pub takes_code: bool,
}

const CLAUDE_WAY: Way = Way {
    hosts: &[
        "claude.ai",
        "claude.com",
        "platform.claude.com",
        "console.anthropic.com",
    ],
    asks: "paste code here",
    takes_code: true,
};

const CODEX_WAY: Way = Way {
    hosts: &["auth.openai.com"],
    asks: "one-time code",
    takes_code: false,
};

/// An `https` address of one of the maker's hosts, with no name, password or port before it.
fn official(way: Way, address: &str) -> bool {
    address.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        way.hosts.contains(&host)
    })
}

/// Reads only what is whole: a word or line still being printed is left for later.
fn read(engine: Engine, way: Way, said: &str) -> Said {
    let words = || {
        said.split_inclusive(char::is_whitespace)
            .filter(|word| word.ends_with(char::is_whitespace))
            .map(str::trim_end)
    };
    let Some(address) = words().find(|word| official(way, word)) else {
        let elsewhere = said.to_lowercase().contains(way.asks) && said.contains("://");
        return if elsewhere {
            Said::Elsewhere
        } else {
            Said::NotYet
        };
    };
    let code = match engine {
        _ if way.takes_code => None,
        Engine::Codex => words().find(|word| one_time_code(word)),
        Engine::Claude | Engine::Acp => words()
            .skip_while(|word| *word != "code:")
            .nth(1)
            .filter(|word| device_code(word)),
    };
    if code.is_none() && !way.takes_code {
        return Said::NotYet;
    }
    Said::Page {
        address: address.to_owned(),
        code: code.map(str::to_owned),
    }
}

/// The code of another tool, as its maker writes it after `code:`.
fn device_code(word: &str) -> bool {
    (4..=20).contains(&word.len())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Two groups of capitals and figures, as `KD7F-4MQ2R`.
fn one_time_code(word: &str) -> bool {
    let group = |one: &str| {
        (3..=8).contains(&one.len())
            && one
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    };
    word.split_once('-')
        .is_some_and(|(first, second)| group(first) && group(second))
}

/// Why a sign-in that did not work ended, from the words of the tool.
fn why(said: &str, code: Option<i32>) -> EntryFailure {
    let said = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    // What the runner says of a program that is not there.
    if code == Some(127) {
        EntryFailure::Missing
    } else if has(&[
        "error sending request",
        "enotfound",
        "eai_again",
        "econnrefused",
        "econnreset",
        "etimedout",
        "getaddrinfo",
        "network",
        "fetch failed",
    ]) {
        EntryFailure::Network
    } else if has(&["wasn't accepted", "invalid code", "invalid_grant"]) {
        EntryFailure::Code
    } else if has(&["expired", "timed out"]) {
        EntryFailure::Expired
    } else if has(&["not enabled", "denied", "forbidden", "status 403"]) {
        EntryFailure::Refused
    } else if has(&[
        "unexpected argument",
        "unrecognized",
        "unknown option",
        "unknown command",
    ]) {
        EntryFailure::Old
    } else {
        EntryFailure::Other
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    const CLAUDE: &str = "Opening browser to sign in…\nIf the browser didn't open, visit:\n\
        https://claude.ai/oauth/authorize?code=true\nPaste code here if prompted > ";
    const CODEX: &str = "1. Open this link in your browser and sign in to your account\n   \
        https://auth.openai.com/codex/device\n\n2. Enter this one-time code (expires in 15 \
        minutes)\n   KD7F-4MQ2R\n";

    #[test]
    fn only_a_whole_page_of_the_maker_is_shown() -> Result<()> {
        let page = |address: &str, code: Option<&str>| Said::Page {
            address: address.to_owned(),
            code: code.map(str::to_owned),
        };
        ensure!(
            read(Engine::Claude, CLAUDE_WAY, CLAUDE)
                == page("https://claude.ai/oauth/authorize?code=true", None)
        );
        ensure!(
            read(Engine::Codex, CODEX_WAY, CODEX)
                == page("https://auth.openai.com/codex/device", Some("KD7F-4MQ2R"))
        );
        // Cut in the middle of the address or of the code, nothing is shown yet.
        for (engine, way, said, cut) in [
            (Engine::Claude, CLAUDE_WAY, CLAUDE, "oauth/auth"),
            (Engine::Codex, CODEX_WAY, CODEX, "KD7F-4M"),
        ] {
            let at = said.find(cut).map_or(0, |at| at + cut.len());
            ensure!(read(engine, way, &said[..at]) == Said::NotYet, "{cut}");
        }
        Ok(())
    }

    const KIMI: &str = "Opening browser for Kimi device login: \
        https://www.kimi.com/code/authorize_device?user_code=WXYZ-9K2Q\nIf the browser did not \
        open, paste the URL above and enter code: WXYZ-9K2Q\nCode expires in 600s.\n";

    #[test]
    fn the_page_and_the_code_of_another_tool_are_read_whole() -> Result<()> {
        let whole = Said::Page {
            address: "https://www.kimi.com/code/authorize_device?user_code=WXYZ-9K2Q".to_owned(),
            code: Some("WXYZ-9K2Q".to_owned()),
        };
        let kimi = listed_way("kimi")?;
        ensure!(read(Engine::Acp, kimi, KIMI) == whole);
        let cut = KIMI.find("code: WXYZ").map_or(0, |at| at + 10);
        ensure!(read(Engine::Acp, kimi, &KIMI[..cut]) == Said::NotYet);
        let elsewhere = KIMI.replace("www.kimi.com", "kimi.com.exemplo.com");
        ensure!(read(Engine::Acp, kimi, &elsewhere) == Said::Elsewhere);
        Ok(())
    }

    fn listed_way(id: &str) -> Result<Way> {
        let listed = crate::acp_tools::way_of_listed(id);
        listed.context("a tool that signs in on a page")
    }

    const OPENCODE: &str =
        "Enter code: Ab3d-9Kqz\nhttps://opencode.ai/console/device?user_code=Ab3d-9Kqz\n";
    const ANTIGRAVITY: &str = "Open this link to sign in:\n\
        https://accounts.google.com/o/oauth2/auth?client_id=1\nEnter the authorization code: ";

    #[test]
    fn the_two_new_tools_are_read_by_their_own_pages() -> Result<()> {
        ensure!(
            read(Engine::Acp, listed_way("opencode")?, OPENCODE)
                == Said::Page {
                    address: "https://opencode.ai/console/device?user_code=Ab3d-9Kqz".to_owned(),
                    code: Some("Ab3d-9Kqz".to_owned()),
                }
        );
        // Google's page gives the code, which the person brings back.
        let antigravity = listed_way("antigravity")?;
        ensure!(antigravity.takes_code);
        ensure!(
            read(Engine::Acp, antigravity, ANTIGRAVITY)
                == Said::Page {
                    address: "https://accounts.google.com/o/oauth2/auth?client_id=1".to_owned(),
                    code: None,
                }
        );
        let elsewhere =
            ANTIGRAVITY.replace("accounts.google.com", "accounts.google.com.exemplo.com");
        ensure!(read(Engine::Acp, antigravity, &elsewhere) == Said::Elsewhere);
        Ok(())
    }

    // It catches the apps asking the person to carry a code the page already has, or a button to a
    // setting where there is none to turn on.
    #[test]
    fn what_the_screens_offer_is_told_by_the_sign_in() -> Result<()> {
        let entry = |engine, address: &str, step| AccountEntry {
            id: AccountId::random(),
            engine,
            address: Some(address.to_owned()),
            code: Some("WXYZ-9K2Q".to_owned()),
            takes_code: false,
            step,
        };
        let refused = EntryStep::Failed(EntryFailure::Refused);
        let carried = entry(
            Engine::Acp,
            "https://www.kimi.com/code?user_code=WXYZ-9K2Q",
            EntryStep::Waiting,
        );
        ensure!(carried.code_carried() && carried.setting().is_none());
        let typed = entry(
            Engine::Codex,
            "https://auth.openai.com/codex/device",
            refused,
        );
        ensure!(!typed.code_carried());
        ensure!(typed.setting() == Some("https://chatgpt.com/#settings/Security"));
        let another = entry(Engine::Claude, "https://claude.ai/oauth", refused);
        ensure!(another.setting().is_none());
        Ok(())
    }

    #[test]
    fn a_page_elsewhere_is_never_shown() -> Result<()> {
        for address in [
            "https://claude.ai.example.com/oauth",
            "https://example.com/?next=https://claude.ai/",
            "https://claude.ai@example.com/oauth",
            "http://claude.ai/oauth",
            "https://claude.ai:8443/oauth",
            "https://auth.openai.com/codex/device",
        ] {
            let said = CLAUDE.replace("https://claude.ai/oauth/authorize?code=true", address);
            ensure!(
                read(Engine::Claude, CLAUDE_WAY, &said) == Said::Elsewhere,
                "{address}"
            );
        }
        Ok(())
    }

    #[test]
    fn each_way_of_failing_is_told_apart() {
        let cases = [
            (
                "Couldn't log in: That code wasn't accepted. It may be expired.",
                EntryFailure::Code,
            ),
            (
                "Error logging in: error sending request for url (https://a.example)",
                EntryFailure::Network,
            ),
            (
                "Error logging in: device auth timed out after 15 minutes",
                EntryFailure::Expired,
            ),
            (
                "Error logging in: device code login is not enabled for this Codex server",
                EntryFailure::Refused,
            ),
            (
                "error: unexpected argument '--device-auth' found",
                EntryFailure::Old,
            ),
            ("something else", EntryFailure::Other),
        ];
        for (said, expected) in cases {
            assert_eq!(why(said, Some(1)), expected, "{said}");
        }
        assert_eq!(why("", Some(127)), EntryFailure::Missing);
    }
}
