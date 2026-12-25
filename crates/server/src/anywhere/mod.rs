//! Reaching this computer from anywhere with an account of the service: a line to its bridge, a
//! name and a certificate of its own, and a door where the home says who gets in. While the
//! program has no service, none of it exists.

mod door;
pub(crate) mod entering;
mod kept;
mod line;
mod watch;

use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::now;
use anarchy_line::{Identity, Refusal, Ticket, mark};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tokio::sync::Notify;

pub(crate) use line::{changed, run};

use crate::https::Report;
use door::{ArrivalShown, Arriving, Door, Waits};
use kept::Linked;

/// The domain of the service. While there is none, nothing of this is shown nor tried.
const DOMAIN: Option<&str> = None;
/// Inside the data folder: in no backup and no export, and only the server reads it.
const FOLDER: &str = "anywhere";
const RETRY: Duration = Duration::from_secs(1);
/// Where the public records of certificates are searched: the search of Cert Spotter, which asks
/// for no account.
const LOG: &str = "https://api.certspotter.com/v1/issuances";
/// Between two reads of them, more or less: a few times a day.
const WATCH: Duration = Duration::from_secs(6 * 60 * 60);
/// The authority holds whoever fails to a few tries an hour.
const CERTIFICATE_RETRY: Duration = Duration::from_secs(60);
/// For the service to hear which account this home has at the authority, and to say in the DNS
/// that no other may certify its name.
const SETTLE: Duration = line::LOOK_EVERY.saturating_mul(2);
/// How long a code of joining is good, as the protocol says.
const JOINING: Duration = Duration::from_secs(10 * 60);
const CODE_LENGTH: usize = 6;
/// Without the marks that are read as one another: 0 and O, 1, I and L.
const CODE_MARKS: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// What a start of the server is told about it.
#[derive(Debug, Clone, Default)]
pub struct AnywhereSetting {
    /// A service of this machine in the place of the one of the program, to test with.
    pub test: Option<TestService>,
}

#[derive(Debug, Clone)]
pub struct TestService {
    pub domain: String,
    /// The bridge, of this machine.
    pub bridge: SocketAddr,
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
}

struct Service {
    domain: String,
    /// The host and port the line is opened to.
    bridge: String,
    root: Option<PathBuf>,
    authority: String,
    port: u16,
    retry: Duration,
    certificate_retry: Duration,
    settle: Duration,
    log: String,
    watch: Duration,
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
    joining: Option<Joining>,
    /// Someone may pretend to be this computer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    strange: bool,
    /// The public records of the name could not be read for days.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unchecked: bool,
    /// Where the accounts are.
    site: String,
}

/// What the person compares on the site, and where.
#[derive(Debug, Clone, Serialize)]
struct Joining {
    code: String,
    url: String,
    #[serde(skip)]
    until: Option<Instant>,
}

/// What the screen of the owner is told as it happens.
#[derive(Debug, Serialize)]
pub(crate) struct Shown {
    /// Grows whenever what the screen shows of the account changes.
    rev: u32,
    /// Who waits at the door.
    arrivals: Vec<ArrivalShown>,
}

/// What the line has yet to say to the bridge.
enum Owes {
    Nothing,
    Join(String),
    Leave,
    /// There is nothing to keep it for.
    Goodbye,
}

#[derive(Default)]
struct State {
    linked: Option<Linked>,
    joining: Option<Joining>,
    trouble: Option<Trouble>,
    /// A certificate is in use.
    certified: bool,
    /// The name the public records were read for, and what they said.
    watched: (String, Watched),
    /// How far the clock of the service is ahead of this one, in seconds.
    ahead: i64,
    rev: u32,
}

pub(crate) struct Anywhere {
    service: Option<Service>,
    folder: PathBuf,
    state: Mutex<State>,
    /// Wakes the line when what is asked of it changes.
    asked: Notify,
    pub(crate) door: Door,
}

impl Anywhere {
    /// # Errors
    ///
    /// Fails when a bridge is given that is not of this machine.
    pub(crate) fn new(setting: &AnywhereSetting, data: &Path) -> Result<Self> {
        let service = match &setting.test {
            None => DOMAIN.map(|domain| Service {
                domain: domain.to_owned(),
                bridge: format!("bridge.{domain}:443"),
                root: None,
                authority: instant_acme::LetsEncrypt::Production.url().to_owned(),
                port: 443,
                retry: RETRY,
                certificate_retry: CERTIFICATE_RETRY,
                settle: SETTLE,
                log: LOG.to_owned(),
                watch: WATCH,
            }),
            Some(test) => {
                ensure!(
                    test.bridge.ip().is_loopback() && test.log.ip().is_loopback(),
                    "a service to test with is of this machine"
                );
                Some(Service {
                    domain: test.domain.clone(),
                    bridge: test.bridge.to_string(),
                    root: Some(test.root.clone()),
                    authority: test.authority.clone(),
                    port: test.port,
                    retry: test.retry,
                    certificate_retry: test.retry,
                    settle: Duration::ZERO,
                    log: format!("http://{}/v1/issuances", test.log),
                    watch: test.watch,
                })
            }
        };
        let folder = data.join(FOLDER);
        let linked = service.as_ref().and_then(|_| kept::linked(&folder));
        Ok(Self {
            service,
            folder,
            state: Mutex::new(State {
                linked,
                ..State::default()
            }),
            asked: Notify::new(),
            door: Door::default(),
        })
    }

    pub(crate) fn exists(&self) -> bool {
        self.service.is_some()
    }

    /// The port who comes straight to the home comes to.
    pub(crate) fn port(&self) -> Option<u16> {
        self.service.as_ref().map(|service| service.port)
    }

    /// The name of this computer in the account, while it is of one.
    pub(crate) fn name(&self) -> Option<String> {
        let state = self.state();
        let linked = state.linked.as_ref().filter(|linked| !linked.leaving);
        linked.map(|linked| linked.name.clone())
    }

    /// What the person calls this computer, and where the accounts are.
    pub(crate) fn greeting(&self) -> Option<(String, String)> {
        let site = self.site()?;
        let state = self.state();
        Some((state.linked.as_ref()?.label.clone(), site))
    }

    fn site(&self) -> Option<String> {
        let service = self.service.as_ref()?;
        Some(format!("https://{}/", service.domain))
    }

    pub(crate) fn place(&self) -> Option<AccountPlace> {
        let site = self.site()?;
        let name = self.name();
        let mut state = self.state();
        let now = Instant::now();
        state
            .joining
            .take_if(|joining| joining.until.is_some_and(|until| until <= now));
        let (watched, said) = &state.watched;
        let said = if name.as_ref() == Some(watched) {
            *said
        } else {
            Watched::default()
        };
        Some(AccountPlace {
            preparing: name.is_some() && !state.certified,
            name,
            trouble: state.trouble,
            joining: state.joining.clone(),
            strange: said.strange,
            unchecked: said.unchecked,
            site,
        })
    }

    /// What the public records say of `name`. `true` when that is news.
    fn watched(&self, name: &str, said: Watched) -> bool {
        let mut state = self.state();
        let news = state.watched.0 != name || state.watched.1 != said;
        state.watched = (name.to_owned(), said);
        news
    }

    pub(crate) fn shown(&self) -> Option<Shown> {
        self.service.as_ref()?;
        Some(Shown {
            rev: self.state().rev,
            arrivals: self.door.shown(Instant::now()),
        })
    }

    /// Whether there is anything to keep a line up for.
    fn wanted(&self) -> bool {
        let mut state = self.state();
        let now = Instant::now();
        state
            .joining
            .take_if(|joining| joining.until.is_some_and(|until| until <= now));
        state.linked.is_some() || state.joining.is_some()
    }

    /// What the line has yet to say.
    fn owes(&self) -> Owes {
        let state = self.state();
        match (&state.linked, &state.joining) {
            (Some(linked), _) if linked.leaving => Owes::Leave,
            (Some(_), _) => Owes::Nothing,
            (None, Some(joining)) => Owes::Join(joining.code.clone()),
            (None, None) => Owes::Goodbye,
        }
    }

    /// The bridge says this home is of an account.
    ///
    /// # Errors
    ///
    /// Fails on a name the service may not give, or when it cannot be kept.
    fn welcomed(&self, name: String, label: String, ticket_key: String, time: i64) -> Result<()> {
        let domain = self.service.as_ref().map(|service| &service.domain);
        ensure!(
            domain.is_some_and(|domain| of_service(&name, domain)),
            "{name} is not a name of the service"
        );
        let mut state = self.state();
        let leaving = state.linked.as_ref().is_some_and(|linked| linked.leaving);
        let linked = Linked {
            name,
            label,
            ticket_key,
            leaving,
        };
        kept::keep_linked(&self.folder, Some(&linked))?;
        state.linked = Some(linked);
        state.joining = None;
        state.trouble = None;
        state.ahead = time - now() / 1000;
        Ok(())
    }

    /// The bridge says this home is of no account.
    ///
    /// # Errors
    ///
    /// Fails when what was kept of the account cannot be removed.
    fn unlinked(&self, time: i64) -> Result<()> {
        kept::keep_linked(&self.folder, None)?;
        let mut state = self.state();
        state.linked = None;
        state.certified = false;
        state.trouble = None;
        state.ahead = time - now() / 1000;
        Ok(())
    }

    fn refused(&self, reason: Refusal) {
        let mut state = self.state();
        match reason {
            Refusal::Expired => state.joining = None,
            Refusal::Version | Refusal::Proof | Refusal::Busy => {
                state.trouble = Some(Trouble::Refused);
            }
        }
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

    /// Makes a code to be compared on the site. Nothing for a computer already of an account.
    ///
    /// # Errors
    ///
    /// Fails when there is no service, or the system gives no random numbers.
    pub(crate) fn join(&self) -> Result<()> {
        let service = self.service.as_ref();
        let domain = &service.ok_or_else(|| anyhow::anyhow!("no service"))?.domain;
        let code = code()?;
        // The site links the code only to the key of this mark, so no bridge can give it another.
        let mark = mark(&self.identity()?.public()).context("a key with no mark")?;
        let mut state = self.state();
        if state.linked.is_none() {
            state.joining = Some(Joining {
                url: format!("https://{domain}/link#{code}.{mark}"),
                code,
                until: Some(Instant::now() + JOINING),
            });
            state.trouble = None;
        }
        drop(state);
        self.asked.notify_one();
        Ok(())
    }

    pub(crate) fn cancel(&self) {
        self.state().joining = None;
        self.asked.notify_one();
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
        drop(state);
        self.asked.notify_one();
        Ok(())
    }

    /// The ticket a visitor came with, when it is good for this home now.
    pub(crate) fn ticket(&self, written: &str) -> Option<Ticket> {
        let identity = self.identity().ok()?;
        let state = self.state();
        let linked = state.linked.as_ref().filter(|linked| !linked.leaving)?;
        let now = now() / 1000 + state.ahead;
        Ticket::read(written, &linked.ticket_key, &identity.public(), now)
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

/// A code of joining, each as likely as any other.
fn code() -> Result<String> {
    // Bytes above the last whole group of marks would favour the first ones.
    let fair = u8::MAX - u8::MAX % u8::try_from(CODE_MARKS.len())?;
    let mut code = String::with_capacity(CODE_LENGTH);
    while code.len() < CODE_LENGTH {
        let bytes: [u8; 8] = crate::access::random()?;
        let marks = bytes.iter().filter(|byte| **byte < fair);
        let marks = marks.map(|byte| char::from(CODE_MARKS[usize::from(*byte) % CODE_MARKS.len()]));
        code.extend(marks.take(CODE_LENGTH - code.len()));
    }
    Ok(code)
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

    #[test]
    fn a_code_of_joining_has_only_marks_told_apart() -> Result<()> {
        for _ in 0..100 {
            let code = code()?;
            assert_eq!(code.len(), CODE_LENGTH);
            assert!(code.bytes().all(|mark| CODE_MARKS.contains(&mark)));
        }
        Ok(())
    }
}
