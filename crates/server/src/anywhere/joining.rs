//! Joining an account, in the three ways of the protocol: a page of this computer asks with a
//! secret it keeps and brings back what the site gave, the terminal is given a code to be compared
//! there, or the installer brings the word a computer of the account was given. A home waits for one joining at a time.

use std::time::{Duration, Instant};

use tokio::time::timeout;

use anarchy_line::{Join, SiteAsk, challenge, is_this_computer, mark};
use anarchy_store::BrowserId;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use super::Anywhere;

/// How long a code of the terminal is good, as the protocol says.
pub(super) const CODE_GOOD: Duration = Duration::from_secs(10 * 60);
/// How long a page that asked waits for the bridge to answer or not, at each of its ports.
const BRIDGE_ANSWERS_WITHIN: Duration = Duration::from_secs(30);
/// How long a page has to bring back what the site gave it.
const SECRET_KEPT: Duration = Duration::from_secs(15 * 60);
const CODE_LENGTH: usize = 6;
/// Without the marks that are read as one another: 0 and O, 1, I and L.
const CODE_MARKS: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// Longer than anything the site would give.
const LONGEST_GRANT: usize = 256;

/// What a page of the site is asked with, and what stays behind.
pub(super) struct SitePage {
    /// What comes after the address of the site.
    pub(super) page: String,
    /// Of the secret, which the site is told.
    pub(super) challenge: String,
    /// Made for this page alone.
    secret: String,
}

pub(super) enum Joining {
    /// Asked by a page of this computer, which alone is shown where to go and brings back the
    /// grant of the site.
    Page {
        browser: BrowserId,
        /// What comes after the address of the site.
        page: String,
        secret: String,
        grant: Option<String>,
        /// The bridge was given the grant.
        sent: bool,
        until: Instant,
    },
    /// Brought by the installer of a new server.
    Invite {
        word: String,
        sent: bool,
        until: Instant,
    },
    /// Asked at the terminal, whose code no page is shown.
    Terminal {
        code: String,
        page: String,
        sent: bool,
        until: Instant,
    },
}

impl Joining {
    fn until(&self) -> Instant {
        match self {
            Self::Page { until, .. }
            | Self::Invite { until, .. }
            | Self::Terminal { until, .. } => *until,
        }
    }

    pub(super) fn is_over(&self, now: Instant) -> bool {
        self.until() <= now
    }

    /// The bridge was asked: a welcome from here on is of this joining.
    pub(super) fn is_sent(&self) -> bool {
        match self {
            Self::Page { sent, .. } | Self::Invite { sent, .. } | Self::Terminal { sent, .. } => {
                *sent
            }
        }
    }

    /// What the bridge is to be asked, once there is something.
    pub(super) fn ask(&self) -> Option<Join> {
        match self {
            Self::Page { secret, grant, .. } => Some(Join::Grant {
                grant: grant.clone()?,
                secret: secret.clone(),
            }),
            Self::Invite { word, .. } => Some(Join::Invite {
                invite: word.clone(),
            }),
            Self::Terminal { code, .. } => Some(Join::Code { code: code.clone() }),
        }
    }

    /// The page of the site where the page that asked goes, shown to no other.
    pub(super) fn page_for(&self, browser: &BrowserId) -> Option<&str> {
        match self {
            Self::Page {
                browser: asked,
                page,
                ..
            } => (asked == browser).then_some(page),
            Self::Invite { .. } | Self::Terminal { .. } => None,
        }
    }
}

impl Anywhere {
    /// Has the page at `back` of this computer ask to join: it goes to the address this keeps
    /// for it. Nothing for a computer already of an account.
    ///
    /// # Errors
    ///
    /// Fails when there is no service, `back` is not of this computer, or the system gives no
    /// random numbers.
    pub(crate) fn join(&self, browser: &BrowserId, back: &str) -> Result<()> {
        ensure!(self.exists(), "there is no service of accounts");
        ensure!(is_this_computer(back), "{back} is not of this computer");
        let asked = self.site_page("join", back)?;
        self.wait_for(Joining::Page {
            browser: browser.clone(),
            page: asked.page,
            secret: asked.secret,
            grant: None,
            sent: false,
            until: Instant::now() + SECRET_KEPT,
        });
        Ok(())
    }

    /// Waits, while the page of `browser` waits for where to go, to hear whether the bridge is
    /// reached: only then is the port of the site known.
    pub(crate) async fn link_for(&self, browser: &BrowserId) {
        let tried = self.tried.notified();
        let waits = {
            let state = self.state();
            let joining = state.joining.as_ref();
            let asked = joining.and_then(|joining| joining.page_for(browser));
            asked.is_some() && !state.reached && state.trouble.is_none()
        };
        if waits {
            // Without an answer, the screen shows what it knows.
            let _ = timeout(BRIDGE_ANSWERS_WITHIN, tried).await;
        }
    }

    /// What a page goes to the site with, to `page`, which sends it back to `back`.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no random numbers.
    pub(super) fn site_page(&self, page: &str, back: &str) -> Result<SitePage> {
        let secret = URL_SAFE_NO_PAD.encode(crate::access::random::<32>()?);
        let asked = SiteAsk {
            mark: self.mark()?,
            challenge: challenge(&secret).context("a secret with no challenge")?,
            back: back.to_owned(),
        };
        Ok(SitePage {
            page: format!("{page}#{}", asked.fragment()),
            challenge: asked.challenge,
            secret,
        })
    }

    /// Makes a code to be compared on the site, and the page it is compared at.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no random numbers.
    pub(super) fn join_by_code(&self) -> Result<()> {
        let code = code()?;
        // The site links the code only to the key of this mark, so no bridge can give it another.
        let page = format!("link#{code}.{}", self.mark()?);
        self.wait_for(Joining::Terminal {
            code,
            page,
            sent: false,
            until: Instant::now() + CODE_GOOD,
        });
        Ok(())
    }

    /// Joins with the word the installer brought, which is good for one new computer.
    pub(super) fn join_by_invite(&self, word: String) {
        self.wait_for(Joining::Invite {
            word,
            sent: false,
            until: Instant::now() + CODE_GOOD,
        });
    }

    /// A word brought by the installer is waiting for the answer of the service.
    pub(super) fn invited(&self) -> bool {
        matches!(self.state().joining, Some(Joining::Invite { .. }))
    }

    fn wait_for(&self, joining: Joining) {
        let mut state = self.state();
        if state.linked.is_none() {
            state.joining = Some(joining);
            state.trouble = None;
        }
        drop(state);
        self.asked.notify_one();
    }

    /// Takes what the site gave the page that asked. `false` when that page asked for nothing,
    /// took too long, or what it brings is not written as a grant.
    pub(crate) fn granted(&self, browser: &BrowserId, given: String) -> bool {
        let written = (1..=LONGEST_GRANT).contains(&given.len())
            && given.bytes().all(|byte| byte.is_ascii_graphic());
        let mut state = self.state();
        let now = Instant::now();
        let taken = match &mut state.joining {
            Some(Joining::Page {
                browser: asked,
                grant,
                until,
                ..
            }) if written && asked == browser && now < *until && grant.is_none() => {
                *grant = Some(given);
                true
            }
            _ => false,
        };
        drop(state);
        self.asked.notify_one();
        taken
    }

    pub(crate) fn cancel(&self) {
        self.state().joining = None;
        self.asked.notify_one();
    }

    /// The bridge was given what it was to be asked. Where the terminal is to be told to go, when it
    /// is the one that asked.
    pub(super) fn sent(&self) -> Option<(String, String)> {
        // It takes the lock of the state, so it is asked before.
        let site = self.site();
        match self.state().joining.as_mut()? {
            Joining::Page { sent, .. } => {
                *sent = true;
                None
            }
            Joining::Invite { sent, .. } => {
                *sent = true;
                None
            }
            Joining::Terminal {
                code, page, sent, ..
            } => {
                *sent = true;
                Some((format!("{}{page}", site?), code.clone()))
            }
        }
    }

    /// The line is gone, and with it what is known of where the bridge answers now. A code that
    /// went on it goes too: it is good for one.
    pub(super) fn line_gone(&self) {
        let mut state = self.state();
        state.reached = false;
        // What was to be asked of that service is over with its line.
        state.lists = false;
        state.outbox.clear();
        state
            .joining
            .take_if(|joining| matches!(joining, Joining::Terminal { sent: true, .. }));
    }

    /// The mark of the key of this home, which the site is told so that nobody else passes for it.
    pub(super) fn mark(&self) -> Result<String> {
        mark(&self.identity()?.public()).context("a key with no mark")
    }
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{AnywhereSetting, Lent, TestService};

    /// A home of a service that is never reached.
    fn home(data: &Path) -> Result<Anywhere> {
        let nowhere = "127.0.0.1:1".parse()?;
        let setting = AnywhereSetting {
            test: Some(TestService {
                domain: "lab.test".to_owned(),
                bridges: vec![nowhere],
                root: data.join("root.pem"),
                authority: "https://127.0.0.1:1/dir".to_owned(),
                port: 0,
                retry: Duration::from_secs(1),
                log: nowhere,
                watch: Duration::from_secs(1),
                lent: Lent::default(),
                names_root: None,
            }),
            ..AnywhereSetting::default()
        };
        Anywhere::new(&setting, data)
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

    #[test]
    fn what_the_site_gave_is_taken_only_from_the_page_that_asked() -> Result<()> {
        let data = tempfile::tempdir()?;
        let home = home(data.path())?;
        let (page, another) = (BrowserId::random(), BrowserId::random());
        let grant = || "grant".to_owned();
        assert!(!home.granted(&page, grant()), "nothing was asked");
        assert!(
            home.join(&page, "team.example.com:443").is_err(),
            "sent back"
        );

        home.join(&page, "localhost:4317")?;

        assert!(!home.granted(&another, grant()));
        assert!(!home.granted(&page, "not one".to_owned()));
        assert!(!home.granted(&page, "g".repeat(LONGEST_GRANT + 1)));
        assert!(home.state().joining.as_ref().is_some_and(|one| {
            !one.is_over(Instant::now()) && one.is_over(Instant::now() + SECRET_KEPT)
        }));
        assert!(home.granted(&page, grant()));
        assert!(!home.granted(&page, "another".to_owned()), "once");

        // Another joining takes its place, and the secret of the one before is gone.
        home.join(&another, "127.0.0.1:4317")?;
        assert!(!home.granted(&page, grant()));
        assert!(
            home.state().joining.as_ref().is_some_and(
                |one| one.page_for(&page).is_none() && one.page_for(&another).is_some()
            )
        );
        Ok(())
    }

    #[test]
    fn the_site_is_at_the_port_the_bridge_answered_and_remembered() -> Result<()> {
        let data = tempfile::tempdir()?;
        let first = home(data.path())?;
        assert_eq!(first.site(), None, "no address before one answered");

        first.answered_at(4443);

        let other = Some("https://lab.test:4443/".to_owned());
        assert_eq!(
            (first.site(), first.site_now()),
            (other.clone(), other.clone())
        );
        first.line_gone();
        assert_eq!(
            first.site_now(),
            None,
            "nobody is sent while it is not reached"
        );
        let again = home(data.path())?;
        assert_eq!((again.site(), again.site_now()), (other, None));
        again.answered_at(443);
        assert_eq!(again.site_now(), Some("https://lab.test/".to_owned()));
        Ok(())
    }
}
