//! Joining an account, in the two ways of the protocol: a page of this computer asks with a
//! secret it keeps and brings back what the site gave, or the terminal is given a code to be
//! compared there. A home waits for one joining at a time.

use std::time::{Duration, Instant};

use anarchy_line::{Join, SiteAsk, challenge, is_this_computer, mark};
use anarchy_store::BrowserId;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use super::Anywhere;

/// How long a code of the terminal is good, as the protocol says.
pub(super) const CODE_GOOD: Duration = Duration::from_secs(10 * 60);
/// How long a page has to bring back what the site gave it.
const SECRET_KEPT: Duration = Duration::from_secs(15 * 60);
const CODE_LENGTH: usize = 6;
/// Without the marks that are read as one another: 0 and O, 1, I and L.
const CODE_MARKS: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// Longer than anything the site would give.
const LONGEST_GRANT: usize = 256;

/// The way to a page of the site, and what stays behind.
pub(super) struct SitePage {
    pub(super) url: String,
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
        url: String,
        secret: String,
        grant: Option<String>,
        /// The bridge was given the grant.
        sent: bool,
        until: Instant,
    },
    /// Asked at the terminal, whose code no page is shown.
    Terminal {
        code: String,
        url: String,
        sent: bool,
        until: Instant,
    },
}

impl Joining {
    fn until(&self) -> Instant {
        match self {
            Self::Page { until, .. } | Self::Terminal { until, .. } => *until,
        }
    }

    pub(super) fn is_over(&self, now: Instant) -> bool {
        self.until() <= now
    }

    /// The bridge was asked: a welcome from here on is of this joining.
    pub(super) fn is_sent(&self) -> bool {
        match self {
            Self::Page { sent, .. } | Self::Terminal { sent, .. } => *sent,
        }
    }

    /// What the bridge is to be asked, once there is something.
    pub(super) fn ask(&self) -> Option<Join> {
        match self {
            Self::Page { secret, grant, .. } => Some(Join::Grant {
                grant: grant.clone()?,
                secret: secret.clone(),
            }),
            Self::Terminal { code, .. } => Some(Join::Code { code: code.clone() }),
        }
    }

    /// Where the page that asked goes, shown to no other.
    pub(super) fn url_for(&self, browser: &BrowserId) -> Option<&str> {
        match self {
            Self::Page {
                browser: asked,
                url,
                ..
            } => (asked == browser).then_some(url),
            Self::Terminal { .. } => None,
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
        ensure!(is_this_computer(back), "{back} is not of this computer");
        let asked = self.site_page("join", back)?;
        self.wait_for(Joining::Page {
            browser: browser.clone(),
            url: asked.url,
            secret: asked.secret,
            grant: None,
            sent: false,
            until: Instant::now() + SECRET_KEPT,
        });
        Ok(())
    }

    /// What a page goes to the site with, to `page`, which sends it back to `back`.
    ///
    /// # Errors
    ///
    /// Fails when there is no service, or the system gives no random numbers.
    pub(super) fn site_page(&self, page: &str, back: &str) -> Result<SitePage> {
        let secret = URL_SAFE_NO_PAD.encode(crate::access::random::<32>()?);
        let asked = SiteAsk {
            mark: self.mark()?,
            challenge: challenge(&secret).context("a secret with no challenge")?,
            back: back.to_owned(),
        };
        Ok(SitePage {
            url: format!("{}{page}#{}", self.asked_of()?, asked.fragment()),
            challenge: asked.challenge,
            secret,
        })
    }

    /// Makes a code to be compared on the site, and the address it is compared at.
    ///
    /// # Errors
    ///
    /// Fails when there is no service, or the system gives no random numbers.
    pub(super) fn join_by_code(&self) -> Result<()> {
        let code = code()?;
        // The site links the code only to the key of this mark, so no bridge can give it another.
        let url = format!("{}link#{code}.{}", self.asked_of()?, self.mark()?);
        self.wait_for(Joining::Terminal {
            code,
            url,
            sent: false,
            until: Instant::now() + CODE_GOOD,
        });
        Ok(())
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
        match self.state().joining.as_mut()? {
            Joining::Page { sent, .. } => {
                *sent = true;
                None
            }
            Joining::Terminal {
                code, url, sent, ..
            } => {
                *sent = true;
                Some((url.clone(), code.clone()))
            }
        }
    }

    /// The line a code went on is gone, and the code with it: it is good for one.
    pub(super) fn line_gone(&self) {
        self.state()
            .joining
            .take_if(|joining| matches!(joining, Joining::Terminal { sent: true, .. }));
    }

    /// The mark of the key of this home, which the site is told so that nobody else passes for it.
    pub(super) fn mark(&self) -> Result<String> {
        mark(&self.identity()?.public()).context("a key with no mark")
    }

    /// The site of the accounts.
    ///
    /// # Errors
    ///
    /// Fails when there is no service.
    pub(super) fn asked_of(&self) -> Result<String> {
        self.site().context("there is no service of accounts")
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
    use crate::{AnywhereSetting, TestService};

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
            }),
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
            home.state()
                .joining
                .as_ref()
                .is_some_and(|one| one.url_for(&page).is_none() && one.url_for(&another).is_some())
        );
        Ok(())
    }
}
