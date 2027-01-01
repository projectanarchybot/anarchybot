//! Reaching this computer from anywhere with an account of the service: a line to its bridge, a
//! name and a certificate of its own, and a door where the home says who gets in. Nothing of it
//! is reached until a person asks to join, and a server started without accounts has none of it.

mod borrowing;
mod central;
mod confirming;
mod door;
pub(crate) mod entering;
mod joining;
mod kept;
pub(crate) mod lending;
mod line;
mod peers;
mod terminal;
mod watch;

use std::{
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::now;
use anarchy_line::{Homes, Identity, Join, Message, OtherHome, PORTS, Refusal, Ticket};
use anarchy_store::BrowserId;
use anyhow::{Result, ensure};
use serde::Serialize;
use tokio::sync::{Notify, broadcast};

pub(crate) use borrowing::through;
pub(crate) use central::{Central, keep as keep_entry};
pub(crate) use confirming::Sensitive;
pub(crate) use line::{changed, reached_at, run};
pub(crate) use peers::{Brought, Dialled, Link, plain_label};
pub use terminal::{Setup, set_up};

use crate::{
    elsewhere::CopyAsked,
    https::{self, Dns, Report},
};
use confirming::Questions;
use door::{ArrivalShown, Arriving, Door, Waits};
use joining::Joining;
use kept::Linked;
use lending::{Lending, LendingShown, Lent};

/// The domain of the service.
const DOMAIN: &str = "anarchybot.click";
/// Inside the data folder: in no backup and no export, and only the server reads it.
const FOLDER: &str = "anywhere";
const RETRY: Duration = Duration::from_secs(1);
/// How long the screen says who got in, to who does not close it.
const TOLD_FOR: Duration = Duration::from_secs(15 * 60);
/// Where the public records of certificates are searched: the search of Cert Spotter, which asks
/// for no account.
const LOG: &str = "https://api.certspotter.com/v1/issuances";
/// Between two reads of them, more or less: a few times a day.
const WATCH: Duration = Duration::from_secs(6 * 60 * 60);
/// A clock this far from that of the service is wrong: tickets and certificates go by it.
const SKEW_SECONDS: i64 = 5 * 60;
/// The authority holds whoever fails to a few tries an hour.
const CERTIFICATE_RETRY: Duration = Duration::from_secs(60);
/// For the service to hear which account this home has at the authority, and to say in the DNS
/// that no other may certify its name.
const SETTLE: Duration = line::LOOK_EVERY.saturating_mul(2);
/// Longer than any e-mail, masked or not.
const LONGEST_EMAIL: usize = 320;

/// What a start of the server is told about it.
#[derive(Debug, Clone, Default)]
pub struct AnywhereSetting {
    /// Without the service of accounts.
    pub off: bool,
    /// A service of this machine in the place of the one of the program, to test with.
    pub test: Option<TestService>,
}

#[derive(Debug, Clone)]
pub struct TestService {
    pub domain: String,
    /// The bridge, of this machine, at each port it may answer at, the first tried first.
    pub bridges: Vec<SocketAddr>,
    /// What signs the certificates of the bridge and of the authority.
    pub root: PathBuf,
    /// The directory of the authority of certificates.
    pub authority: String,
    /// Where the home listens for who comes straight to it.
    pub port: u16,
    /// The first wait after the line falls, or a certificate is not had.
    pub retry: Duration,
    /// The search of the public records of certificates, of this machine.
    pub log: SocketAddr,
    /// Between two reads of them.
    pub watch: Duration,
    /// How this home lends its internet.
    pub lent: Lent,
    /// What signs the certificates of the names, which another home checks as it visits one.
    pub names_root: Option<PathBuf>,
}

/// Where the line may be opened to. The site of the accounts answers on the same port.
struct Bridge {
    /// Its host and port, as they are dialled.
    at: String,
    port: u16,
}

struct Service {
    domain: String,
    /// The first tried first, when none ever answered.
    bridges: Vec<Bridge>,
    root: Option<PathBuf>,
    authority: String,
    /// Where the home may listen for who comes straight to it, the best first.
    ports: Vec<u16>,
    retry: Duration,
    certificate_retry: Duration,
    settle: Duration,
    log: String,
    watch: Duration,
    /// With a service to test with alone: what signs the certificates of the names.
    names_root: Option<PathBuf>,
}

/// What keeps the account from working, which the screen has words for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Trouble {
    /// The bridge is not reached.
    Offline,
    /// The clock of this computer is too wrong to check certificates.
    Clock,
    /// No certificate was had for the name.
    Certificate,
    /// The service does not take this computer.
    Refused,
}

/// How a server of an account stands with its service.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Standing {
    pub(crate) reached: bool,
    pub(crate) certified: bool,
    pub(crate) wrong_clock: bool,
}

/// What the public records of certificates say of the name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Watched {
    /// There is a certificate of the name that this computer did not ask for.
    strange: bool,
    /// They could not be read for days.
    unchecked: bool,
}

/// What the screen shows of the account.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountPlace {
    /// Of this computer, once of an account.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// There is no certificate for the name yet.
    preparing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouble: Option<Trouble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    joining: Option<Asking>,
    /// The e-mail of the account, with its middle left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<String>,
    /// Who the person confirmed by e-mail gets in without being asked about.
    sure: bool,
    /// Someone may pretend to be this computer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    strange: bool,
    /// The public records of the name could not be read for days.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unchecked: bool,
    /// Where the accounts are, once the bridge ever answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    site: Option<String>,
    /// Lending the internet of this computer, with a service that knows of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    lending: Option<LendingShown>,
    /// The computers of the account that lend theirs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    computers: Vec<Computer>,
}

/// A computer of the account to go out by.
#[derive(Debug, Serialize)]
struct Computer {
    key: String,
    name: String,
}

/// Where the page that asked to join goes.
#[derive(Debug, Serialize)]
struct Asking {
    url: String,
}

/// What the screen of the owner is told as it happens.
#[derive(Debug, Serialize)]
pub(crate) struct Shown {
    /// Grows whenever what the screen shows of the account changes.
    rev: u32,
    /// This computer is of an account.
    joined: bool,
    /// Who waits at the door.
    arrivals: Vec<ArrivalShown>,
    /// The computer of the account that asks for the copy kept here.
    #[serde(rename = "copyAsked", skip_serializing_if = "Option::is_none")]
    pub(crate) copy_asked: Option<CopyAsked>,
    /// Who got in a moment ago, told to who was already in.
    #[serde(rename = "gotIn", skip_serializing_if = "Option::is_none")]
    got_in: Option<GotIn>,
}

/// One that got in.
#[derive(Debug, Clone, Serialize)]
struct GotIn {
    device: String,
    /// When, which also tells one from another.
    at: i64,
}

/// What the line has yet to say to the bridge.
enum Owes {
    Nothing,
    Join(Join),
    Leave,
    /// There is nothing to keep it for.
    Goodbye,
}

#[derive(Default)]
struct State {
    linked: Option<Linked>,
    /// Where the bridge last answered, kept across starts.
    port: Option<u16>,
    /// The line is up, so that the port is the one of now.
    reached: bool,
    /// Who the person confirmed by e-mail gets in without being asked about.
    sure: bool,
    joining: Option<Joining>,
    /// Who got in last, its own page, and until when the others are told.
    got_in: Option<(GotIn, BrowserId, Instant)>,
    trouble: Option<Trouble>,
    /// A certificate is in use.
    certified: bool,
    /// The name the public records were read for, and what they said.
    watched: (String, Watched),
    /// How far the clock of the service is ahead of this one, in seconds.
    ahead: i64,
    /// The other computers of the account, from a service that lists them.
    homes: Option<Vec<OtherHome>>,
    /// Grows with each list taken: what failed before one may work after it.
    heard: u32,
    /// The address the bridge sees this computer come from.
    from: Option<IpAddr>,
    rev: u32,
    /// The service of this line lists the computers of the account.
    lists: bool,
    /// What is to be asked of the service on the line.
    outbox: Vec<Message>,
}

pub(crate) struct Anywhere {
    service: Option<Service>,
    folder: PathBuf,
    state: Mutex<State>,
    /// Wakes the line when what is asked of it changes.
    asked: Notify,
    /// Wakes who waits to hear whether the bridge is reached.
    tried: Notify,
    pub(crate) door: Door,
    questions: Questions,
    /// The checks of the name by the DNS, on their way.
    dns: Dns,
    /// The internet of this computer, lent to the others of its account.
    pub(crate) lending: Lending,
    /// What the service answered of what was asked.
    answers: broadcast::Sender<Message>,
}

impl Anywhere {
    /// # Errors
    ///
    /// Fails when a bridge is given that is not of this machine.
    pub(crate) fn new(setting: &AnywhereSetting, data: &Path) -> Result<Self> {
        let service = match &setting.test {
            None => (!setting.off).then(|| Service {
                domain: DOMAIN.to_owned(),
                bridges: PORTS
                    .map(|port| Bridge {
                        at: format!("bridge.{DOMAIN}:{port}"),
                        port,
                    })
                    .into(),
                root: None,
                authority: instant_acme::LetsEncrypt::Production.url().to_owned(),
                ports: PORTS.into(),
                retry: RETRY,
                certificate_retry: CERTIFICATE_RETRY,
                settle: SETTLE,
                log: LOG.to_owned(),
                watch: WATCH,
                names_root: None,
            }),
            Some(test) => {
                let bridges = test.bridges.iter();
                ensure!(
                    bridges.clone().all(|at| at.ip().is_loopback()) && test.log.ip().is_loopback(),
                    "a service to test with is of this machine"
                );
                Some(Service {
                    domain: test.domain.clone(),
                    bridges: bridges
                        .map(|at| Bridge {
                            at: at.to_string(),
                            port: at.port(),
                        })
                        .collect(),
                    root: Some(test.root.clone()),
                    authority: test.authority.clone(),
                    ports: vec![test.port],
                    retry: test.retry,
                    certificate_retry: test.retry,
                    settle: Duration::ZERO,
                    log: format!("http://{}/v1/issuances", test.log),
                    watch: test.watch,
                    names_root: test.names_root.clone(),
                })
            }
        };
        let folder = data.join(FOLDER);
        let linked = service.as_ref().and_then(|_| kept::linked(&folder));
        let sure = kept::sure(&folder);
        let port = service.as_ref().and_then(|_| kept::port(&folder));
        let lent = setting.test.as_ref().map(|test| test.lent.clone());
        let lending = Lending::new(&folder, lent.unwrap_or_default());
        Ok(Self {
            service,
            folder,
            state: Mutex::new(State {
                linked,
                port,
                sure,
                ..State::default()
            }),
            asked: Notify::new(),
            tried: Notify::new(),
            door: Door::default(),
            questions: Questions::default(),
            dns: Dns::default(),
            lending,
            answers: broadcast::Sender::new(8),
        })
    }

    pub(crate) fn exists(&self) -> bool {
        self.service.is_some()
    }

    /// The ports who comes straight to the home may come to.
    pub(crate) fn ports(&self) -> &[u16] {
        self.service
            .as_ref()
            .map_or(&[], |service| service.ports.as_slice())
    }

    /// The account this computer is of, while it has not left it.
    fn account(&self) -> Option<Linked> {
        let state = self.state();
        let linked = state.linked.as_ref().filter(|linked| !linked.leaving);
        linked.cloned()
    }

    /// The name of this computer in the account, while it is of one.
    pub(crate) fn name(&self) -> Option<String> {
        self.account().map(|linked| linked.name)
    }

    /// The computer of the account that has this key.
    fn peer(&self, key: &str) -> Option<OtherHome> {
        let state = self.state();
        let homes = state.homes.iter().flatten();
        homes.into_iter().find(|peer| peer.key == key).cloned()
    }

    fn heard(&self) -> u32 {
        self.state().heard
    }

    /// Whether this computer says it lends its internet, which a service that does not list
    /// computers could tell nobody.
    fn lends(&self) -> bool {
        self.lending.on() && self.state().homes.is_some()
    }

    fn seen_from(&self) -> Option<IpAddr> {
        self.state().from
    }

    /// Where another computer of the account is visited in the place of its name, with a service
    /// to test with, and what signs its certificate then.
    fn visiting(&self) -> Option<(Option<SocketAddr>, Option<PathBuf>)> {
        let service = self.service.as_ref()?;
        let at = service
            .names_root
            .as_ref()
            .and_then(|_| service.bridges.first());
        let at = at.and_then(|bridge| bridge.at.parse().ok());
        Some((at, service.names_root.clone()))
    }

    /// Turns lending on or off, and has the bridge told.
    ///
    /// # Errors
    ///
    /// Fails when the choice cannot be kept.
    pub(crate) fn set_lending(&self, on: bool) -> Result<()> {
        self.lending.set(on)?;
        self.asked.notify_one();
        Ok(())
    }

    /// Nothing of the account left is lent or borrowed, and the next is asked again.
    fn forget_computers(&self) {
        let mut state = self.state();
        (state.homes, state.from) = (None, None);
        drop(state);
        if let Err(error) = self.lending.set(false) {
            tracing::warn!(error = %format!("{error:#}"), "lending was not turned off");
        }
    }

    /// Takes the list of computers of the account, when the service signed it for this one and it
    /// is no older than the last.
    fn computers(&self, written: Option<&str>, from: Option<IpAddr>) -> Result<()> {
        let home = self.identity()?.public();
        let mut state = self.state();
        state.from = from;
        let Some(linked) = &mut state.linked else {
            return Ok(());
        };
        let list = written
            .and_then(|written| Homes::read(written, &linked.ticket_key, &home, linked.homes_made));
        if let Some(list) = &list
            && list.made != linked.homes_made
        {
            linked.homes_made = list.made;
            kept::keep_linked(&self.folder, Some(linked))?;
        }
        // One that is not good leaves the last as it was.
        if written.is_some() && list.is_none() {
            return Ok(());
        }
        state.homes = list.map(|list| list.homes);
        state.heard = state.heard.wrapping_add(1);
        let keys: Vec<String> = state
            .homes
            .iter()
            .flatten()
            .map(|peer| peer.key.clone())
            .collect();
        drop(state);
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        self.lending.keep_only(&keys);
        Ok(())
    }

    /// What the person calls this computer, and where the accounts are.
    pub(crate) fn greeting(&self) -> Option<(String, String)> {
        let site = self.site()?;
        let state = self.state();
        Some((state.linked.as_ref()?.label.clone(), site))
    }

    /// The site of the accounts, on the port the bridge last answered at. None while it never did:
    /// an address with another port would be of whatever else is there.
    pub(crate) fn site(&self) -> Option<String> {
        let service = self.service.as_ref()?;
        let port = self.state().port?;
        Some(format!(
            "https://{}/",
            https::authority(&service.domain, port)
        ))
    }

    /// The same, only while the bridge is reached: where a person may be sent now.
    fn site_now(&self) -> Option<String> {
        let reached = self.state().reached;
        self.site().filter(|_| reached)
    }

    /// The bridge answered at `port`.
    fn answered_at(&self, port: u16) {
        let mut state = self.state();
        state.reached = true;
        if state.port != Some(port) {
            state.port = Some(port);
            if let Err(error) = kept::keep_port(&self.folder, port) {
                tracing::warn!(error = %format!("{error:#}"), "the port of the bridge is not kept");
            }
        }
        drop(state);
        self.tried.notify_waiters();
    }

    /// Where on the site who waits at the door asks for the e-mail, while the home takes it.
    pub(crate) fn sure_page(&self) -> Option<String> {
        if !self.state().sure {
            return None;
        }
        Some(format!("{}sure#{}", self.site()?, self.mark().ok()?))
    }

    /// Turns on or off getting in by what the person said in the e-mail of the account.
    ///
    /// # Errors
    ///
    /// Fails when the choice cannot be kept.
    pub(crate) fn set_sure(&self, on: bool) -> Result<()> {
        let mut state = self.state();
        kept::keep_sure(&self.folder, on)?;
        state.sure = on;
        Ok(())
    }

    /// Has who brought a good ticket wait, or get in. `false` when it may not.
    pub(crate) fn arrive(&self, ticket: Ticket, arriving: Arriving) -> bool {
        let by_email = self.state().sure;
        self.door.arrive(ticket, arriving, by_email, Instant::now())
    }

    /// What the screen shows of the account, to the page of `browser`.
    pub(crate) fn place(&self, browser: &BrowserId) -> Option<AccountPlace> {
        self.service.as_ref()?;
        let (site, site_now) = (self.site(), self.site_now());
        let linked = self.account();
        let name = linked.as_ref().map(|linked| linked.name.clone());
        let mut state = self.state();
        let now = Instant::now();
        state.joining.take_if(|joining| joining.is_over(now));
        let (watched, said) = &state.watched;
        let said = if name.as_ref() == Some(watched) {
            *said
        } else {
            Watched::default()
        };
        let joining = state.joining.as_ref();
        let joining = joining.and_then(|joining| joining.page_for(browser));
        let offering = state.homes.as_ref().filter(|_| linked.is_some());
        let lends = offering.is_some();
        let computers = offering
            .into_iter()
            .flatten()
            .filter(|peer| peer.lends)
            .map(|peer| Computer {
                key: peer.key.clone(),
                name: peer.label.clone(),
            })
            .collect();
        Some(AccountPlace {
            preparing: name.is_some() && !state.certified,
            name,
            trouble: state.trouble,
            joining: joining.zip(site_now).map(|(page, site)| Asking {
                url: format!("{site}{page}"),
            }),
            account: linked.and_then(|linked| linked.account),
            sure: state.sure,
            strange: said.strange,
            unchecked: said.unchecked,
            site,
            lending: lends.then(|| self.lending.shown()),
            computers,
        })
    }

    /// What the public records say of `name`. `true` when that is news.
    fn watched(&self, name: &str, said: Watched) -> bool {
        let mut state = self.state();
        let news = state.watched.0 != name || state.watched.1 != said;
        state.watched = (name.to_owned(), said);
        news
    }

    /// What the screen of the owner is told, on the page of `viewer`.
    pub(crate) fn shown(&self, viewer: &BrowserId) -> Option<Shown> {
        self.service.as_ref()?;
        let now = Instant::now();
        // Its lock is let go here: in the literal it would be held while `name` takes it again.
        let (rev, got_in) = {
            let state = self.state();
            let got_in = state.got_in.as_ref();
            let others = got_in.filter(|(_, by, until)| by != viewer && now < *until);
            (state.rev, others.map(|(got_in, ..)| got_in.clone()))
        };
        Some(Shown {
            rev,
            joined: self.name().is_some(),
            arrivals: self.door.shown(now),
            copy_asked: None,
            got_in,
        })
    }

    /// `device` got in, as the page of `browser`.
    fn entered(&self, browser: BrowserId, device: String) {
        let one = GotIn { device, at: now() };
        self.state().got_in = Some((one, browser, Instant::now() + TOLD_FOR));
    }

    /// Whether there is anything to keep a line up for.
    fn wanted(&self) -> bool {
        let mut state = self.state();
        let now = Instant::now();
        state.joining.take_if(|joining| joining.is_over(now));
        state.linked.is_some() || state.joining.is_some()
    }

    /// What the line has yet to say.
    fn owes(&self) -> Owes {
        let state = self.state();
        match (&state.linked, &state.joining) {
            (Some(linked), _) if linked.leaving => Owes::Leave,
            (Some(_), _) => Owes::Nothing,
            // A page that asked has nothing to say until the site gave it a grant.
            (None, Some(joining)) => joining.ask().map_or(Owes::Nothing, Owes::Join),
            (None, None) => Owes::Goodbye,
        }
    }

    /// The bridge says this home is of an account. `false` when nobody here asked for it, and it
    /// is to be left.
    ///
    /// # Errors
    ///
    /// Fails on a name or a port the service may not give, on another key for the tickets than the
    /// one of the day it joined, or when it cannot be kept.
    fn welcomed(&self, mut said: Linked, time: i64) -> Result<bool> {
        let domain = self.service.as_ref().map(|service| &service.domain);
        ensure!(
            domain.is_some_and(|domain| of_service(&said.name, domain)),
            "{} is not a name of the service",
            said.name
        );
        ensure!(said.port != 0, "a name has no visitors at port 0");
        said.account = said
            .account
            .filter(|email| email.len() <= LONGEST_EMAIL && !email.chars().any(char::is_control));
        let mut state = self.state();
        let joined = state.linked.is_none();
        match &state.linked {
            // No ticket is good any more, whoever signs it.
            Some(linked) if linked.leaving => said.leaving = true,
            // The bridge brings the key, and one that was taken would bring its own to let anybody
            // in.
            Some(linked) => ensure!(
                linked.ticket_key == said.ticket_key,
                "the tickets are signed by another than when this computer joined"
            ),
            // Nor is it put in an account no person asked for.
            None if !state.joining.as_ref().is_some_and(Joining::is_sent) => {
                tracing::warn!("welcomed to an account nobody asked for");
                return Ok(false);
            }
            None => {}
        }
        said.homes_made = state.linked.as_ref().map_or(0, |linked| linked.homes_made);
        kept::keep_linked(&self.folder, Some(&said))?;
        state.linked = Some(said);
        state.joining = None;
        state.trouble = None;
        state.ahead = time - now() / 1000;
        // Whoever installed it picks up their telephone.
        if joined {
            self.door.open_first(Instant::now());
        }
        Ok(true)
    }

    /// The bridge says this home is of no account.
    ///
    /// # Errors
    ///
    /// Fails when what was kept of the account cannot be removed.
    fn unlinked(&self, time: i64) -> Result<()> {
        kept::keep_linked(&self.folder, None)?;
        self.forget_visitors();
        self.forget_computers();
        let mut state = self.state();
        state.linked = None;
        state.certified = false;
        state.trouble = None;
        state.ahead = time - now() / 1000;
        Ok(())
    }

    /// Nobody waits at the door of an account left, nor is asked anything of it.
    fn forget_visitors(&self) {
        self.door.clear(Instant::now());
        self.questions.clear();
    }

    fn refused(&self, reason: Refusal) {
        let mut state = self.state();
        match reason {
            Refusal::Expired => state.joining = None,
            Refusal::Version | Refusal::Proof | Refusal::Busy | Refusal::Off | Refusal::Over => {
                state.trouble = Some(Trouble::Refused);
            }
        }
    }

    /// Of a server of an account: whether the service is reached and its certificate is there.
    /// Nothing for one of none.
    pub(crate) fn standing(&self) -> Option<Standing> {
        let state = self.state();
        state.linked.as_ref().filter(|linked| !linked.leaving)?;
        let skewed = state.reached && state.ahead.abs() > SKEW_SECONDS;
        Some(Standing {
            reached: state.reached,
            certified: state.certified,
            wrong_clock: state.trouble == Some(Trouble::Clock) || skewed,
        })
    }

    /// Has the line try again at once, instead of at the end of its wait.
    pub(crate) fn try_again(&self) {
        self.asked.notify_one();
    }

    /// The line fell, or could not be had.
    fn fell(&self, clock: bool) {
        let mut state = self.state();
        if state.trouble != Some(Trouble::Refused) {
            let offline = if clock {
                Trouble::Clock
            } else {
                Trouble::Offline
            };
            state.trouble = Some(offline);
        }
        drop(state);
        self.tried.notify_waiters();
    }

    /// How the certificate of the name is. `true` when that is news.
    fn certificate(&self, report: Report) -> bool {
        let mut state = self.state();
        let certified = report.days.is_some();
        let failing = !certified && report.problem.is_some();
        let trouble = match state.trouble {
            None if failing => Some(Trouble::Certificate),
            Some(Trouble::Certificate) if !failing => None,
            trouble => trouble,
        };
        let news = (certified, trouble) != (state.certified, state.trouble);
        state.certified = certified;
        state.trouble = trouble;
        news
    }

    /// Leaves the account at once here, and tells the bridge as soon as it is reached.
    ///
    /// # Errors
    ///
    /// Fails when that cannot be kept.
    pub(crate) fn leave(&self) -> Result<()> {
        let mut state = self.state();
        if let Some(linked) = &mut state.linked {
            linked.leaving = true;
            kept::keep_linked(&self.folder, Some(linked))?;
        }
        state.certified = false;
        state.trouble = None;
        state.joining = None;
        drop(state);
        self.forget_visitors();
        self.forget_computers();
        self.asked.notify_one();
        Ok(())
    }

    /// The ticket a visitor came with, when it is good for this home now.
    pub(crate) fn ticket(&self, written: &str) -> Option<Ticket> {
        let (key, home, now) = self.signed_for()?;
        Ticket::read(written, &key, &home, now)
    }

    /// What tells whether something was signed by the service for this home: its key, the key
    /// of this home and the time there.
    fn signed_for(&self) -> Option<(String, String, i64)> {
        let home = self.identity().ok()?.public();
        let state = self.state();
        let linked = state.linked.as_ref().filter(|linked| !linked.leaving)?;
        Some((linked.ticket_key.clone(), home, now() / 1000 + state.ahead))
    }

    fn identity(&self) -> Result<Identity> {
        kept::identity(&self.folder)
    }

    /// Has the screens told again.
    fn bump(&self) {
        let mut state = self.state();
        state.rev = state.rev.wrapping_add(1);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A length up to `most`, by chance, so that homes do not all ask at once.
fn chance(most: Duration) -> Duration {
    let chance = crate::access::random::<4>().map_or(0, u32::from_le_bytes);
    most.mul_f64(f64::from(chance) / f64::from(u32::MAX))
}

/// Whether `name` is a name the service at `domain` may give a home.
fn of_service(name: &str, domain: &str) -> bool {
    let label = name
        .strip_suffix(domain)
        .and_then(|name| name.strip_suffix('.'));
    label.is_some_and(|label| {
        (1..=63).contains(&label.len())
            && label != "bridge"
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_home_takes_only_a_name_of_one_label_under_its_service() {
        for good in ["q4x7.example.org", "a.example.org", "my-house2.example.org"] {
            assert!(of_service(good, "example.org"), "{good}");
        }
        for bad in [
            "example.org",
            ".example.org",
            "bridge.example.org",
            "a.b.example.org",
            "aexample.org",
            "-a.example.org",
            "a-.example.org",
            "A.example.org",
            "a.example.org.evil.com",
            "a_b.example.org",
        ] {
            assert!(!of_service(bad, "example.org"), "{bad}");
        }
    }
}
