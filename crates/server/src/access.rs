//! Who may talk to the server: a browser that holds a token it got by following the link of this
//! run or by typing its code. Only the hash of each token is kept.
//!
//! None of this protects from other programs of the same user, which can read the files of the
//! server.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::{Core, CoreError, Who};
use anyhow::{Result, anyhow, ensure};
use axum::http::{HeaderMap, header};
use sha2::{Digest, Sha256};

use crate::{App, lockout::Lockout};

const COOKIE: &str = "anarchy";
const TOKEN_BYTES: usize = 32;
const LINK_BYTES: usize = 16;
const CODES: u32 = 1_000_000;
/// As long as browsers accept. The server ends an unused session long before.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;

pub(crate) struct Access {
    codes: Mutex<Codes>,
    /// The only addresses the server answers to, which stops pages that rebind a name to it. The
    /// first is the one of the link.
    origins: Vec<String>,
    /// The first of them is reached from other machines.
    public: bool,
}

struct Codes {
    /// What the printed link carries.
    link: String,
    /// Six digits, to be typed.
    typed: String,
    /// The code in use was shown to a browser, not in the window of the program.
    shown: bool,
    lockout: Lockout,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Attempt {
    Accepted,
    Wrong,
    /// The code in use came from a browser, so typing it proves nothing about the computer.
    Shown,
    /// Too many wrong ones: nothing is looked at for this long.
    Locked(Duration),
}

impl Access {
    /// `address` is where people reach the server when it is not by this machine.
    pub(crate) fn new(port: u16, address: Option<String>) -> Result<Self> {
        let here = ["127.0.0.1", "localhost"].map(|name| format!("http://{name}:{port}"));
        Ok(Self {
            codes: Mutex::new(Codes {
                link: random_hex::<LINK_BYTES>()?,
                typed: random_code()?,
                shown: false,
                lockout: Lockout::default(),
            }),
            public: address.is_some(),
            origins: address.into_iter().chain(here).collect(),
        })
    }

    /// Where people reach the server.
    pub(crate) fn address(&self) -> &str {
        &self.origins[0]
    }

    pub(crate) fn is_public(&self) -> bool {
        self.public
    }

    pub(crate) fn link(&self) -> String {
        format!("{}/enter?code={}", self.address(), self.codes().link)
    }

    pub(crate) fn code(&self) -> String {
        self.codes().typed.clone()
    }

    /// Makes another code, and another link: whoever saw the old ones cannot use them.
    pub(crate) fn new_code(&self) -> Result<String> {
        let link = random_hex::<LINK_BYTES>()?;
        let typed = random_code()?;
        let mut codes = self.codes();
        codes.link = link;
        codes.typed.clone_from(&typed);
        codes.shown = true;
        Ok(typed)
    }

    /// The addresses the server answers to.
    pub(crate) fn origins(&self) -> &[String] {
        &self.origins
    }

    /// The address asked for, when it is one of the server's.
    pub(crate) fn origin(&self, headers: &HeaderMap) -> Option<&str> {
        let host = headers.get(header::HOST)?.to_str().ok()?;
        self.origins
            .iter()
            .find(|origin| host_of(origin) == Some(host))
            .map(String::as_str)
    }

    /// Whether this is the query of the link. It is too long to be guessed, so it is not counted.
    pub(crate) fn is_link(&self, query: Option<&str>) -> bool {
        query
            .and_then(|query| query.strip_prefix("code="))
            .is_some_and(|code| same(code, &self.codes().link))
    }

    pub(crate) fn try_code(&self, code: &str, now: Instant) -> Attempt {
        // One lock for the whole try, so that many at once are counted one by one.
        let mut codes = self.codes();
        if let Some(wait) = codes.lockout.wait(now) {
            Attempt::Locked(wait)
        } else if same(code, &codes.typed) {
            codes.lockout = Lockout::default();
            Attempt::Accepted
        } else {
            codes.lockout.wrong(now);
            Attempt::Wrong
        }
    }

    /// Proves that whoever asks reads the window of the program: more than being in, which a
    /// stolen session is too. Wrong tries count with those of entering.
    pub(crate) fn prove(&self, code: &str, now: Instant) -> Attempt {
        if self.codes().shown {
            return Attempt::Shown;
        }
        self.try_code(code, now)
    }

    fn codes(&self) -> MutexGuard<'_, Codes> {
        // Nothing done under this lock can panic halfway.
        self.codes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The browser asking and whose it is, when it holds the token of one that may come in.
pub(crate) async fn browser(core: &Core, headers: &HeaderMap) -> Result<Option<Who>, CoreError> {
    let cookie = cookie_name(core);
    for token in cookies(headers, &cookie) {
        if let Some(who) = core.browser(hash(token)).await? {
            return Ok(Some(who));
        }
    }
    Ok(None)
}

/// The values of the cookies with this name.
pub(crate) fn cookies<'a>(headers: &'a HeaderMap, name: &'a str) -> impl Iterator<Item = &'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(move |pair| pair.trim().strip_prefix(name)?.strip_prefix('='))
}

/// An address as people write it, turned into what browsers send as `Origin`.
pub(crate) fn address(written: &str) -> Result<String> {
    let origin = written.trim_end_matches('/').to_ascii_lowercase();
    let is_whole = host_of(&origin).is_some_and(|host| {
        !host.is_empty()
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b".-:[]".contains(&byte))
    });
    ensure!(is_whole, "{written} is not like https://team.example.com");
    Ok(origin)
}

pub(crate) fn host_of(origin: &str) -> Option<&str> {
    let after = |scheme| origin.strip_prefix(scheme);
    after("https://").or_else(|| after("http://"))
}

/// Gives a new token to the browser asking, as one of the owner, and returns the cookie that
/// carries it.
pub(crate) async fn admit(app: &App, headers: &HeaderMap) -> Result<String> {
    let token = random_hex::<TOKEN_BYTES>()?;
    app.core
        .add_browser(hash(&token), described(headers))
        .await?;
    Ok(cookie(app, headers, &token))
}

/// What the token of an invitation brought in, as [`admit`] does with the code of the server.
/// `None` when the invitation is not good.
pub(crate) async fn join(
    app: &App,
    headers: &HeaderMap,
    invite: &str,
    person: &str,
) -> Result<Option<String>, CoreError> {
    let token = random_hex::<TOKEN_BYTES>().map_err(|_| CoreError::Crypto)?;
    let accepted = app
        .core
        .accept_invitation(hash(invite), person, hash(&token), described(headers))
        .await?;
    Ok(accepted.then(|| cookie(app, headers, &token)))
}

/// The link that invites whoever opens it, and the hash kept of its token. The token goes in the
/// fragment, which is never sent: programs that preview links, and logs, do not see it.
pub(crate) fn invitation(app: &App) -> Result<(String, [u8; 32]), CoreError> {
    let token = random_hex::<TOKEN_BYTES>().map_err(|_| CoreError::Crypto)?;
    let link = format!("{}/#invite={token}", app.access.address());
    Ok((link, hash(&token)))
}

/// The browser and system asking.
fn described(headers: &HeaderMap) -> String {
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    name(agent)
}

fn cookie(app: &App, headers: &HeaderMap, token: &str) -> String {
    let origin = app.access.origin(headers).unwrap_or_default();
    let secure = if origin.starts_with("https:") {
        "; Secure"
    } else {
        ""
    };
    let cookie = cookie_name(&app.core);
    format!("{cookie}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={COOKIE_SECONDS}{secure}")
}

/// Browsers do not keep cookies apart by port, so two servers of one computer need two names, or
/// each one would end the session of the other.
fn cookie_name(core: &Core) -> String {
    format!("{COOKIE}-{}", core.server_id())
}

pub(crate) fn hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// The browser and system a `User-Agent` speaks of. Only words from here, never its own.
fn name(agent: &str) -> String {
    // The order matters: most browsers also claim to be the ones further down.
    const BROWSERS: [(&str, &str); 5] = [
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ];
    const SYSTEMS: [(&str, &str); 6] = [
        ("Android", "Android"),
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Mac OS X", "macOS"),
        ("Windows", "Windows"),
        ("Linux", "Linux"),
    ];
    let known = |words: &[(&str, &'static str)]| {
        words
            .iter()
            .find(|(mark, _)| agent.contains(mark))
            .map(|(_, word)| *word)
    };
    let parts: Vec<_> = [known(&BROWSERS), known(&SYSTEMS)]
        .into_iter()
        .flatten()
        .collect();
    parts.join(" · ")
}

/// Takes the same time wherever the two differ.
pub(crate) fn same(given: &str, known: &str) -> bool {
    let differences = given
        .bytes()
        .zip(known.bytes())
        .fold(0, |found, (a, b)| found | std::hint::black_box(a ^ b));
    given.len() == known.len() && differences == 0
}

fn random<const BYTES: usize>() -> Result<[u8; BYTES]> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes).map_err(|error| anyhow!("no random numbers: {error}"))?;
    Ok(bytes)
}

pub(crate) fn random_hex<const BYTES: usize>() -> Result<String> {
    Ok(hex(&random::<BYTES>()?))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Six digits, each code as likely as any other.
fn random_code() -> Result<String> {
    // Numbers above the last whole group of codes would favour the small ones.
    let fair = u32::MAX - u32::MAX % CODES;
    loop {
        let number = u32::from_le_bytes(random()?);
        if number < fair {
            return Ok(format!("{:06}", number % CODES));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_shuts_out_even_the_right_code() -> Result<()> {
        let access = Access::new(1, None)?;
        let now = Instant::now();
        let code = access.code();
        for _ in 0..5 {
            assert_eq!(access.try_code("x", now), Attempt::Wrong);
        }

        let wait = Duration::from_secs(30);
        assert_eq!(access.try_code(&code, now), Attempt::Locked(wait));
        assert_eq!(access.try_code(&code, now + wait), Attempt::Accepted);
        assert_eq!(access.try_code("x", now + wait), Attempt::Wrong);
        Ok(())
    }

    #[test]
    fn a_new_code_ends_the_old_one_and_the_old_link() -> Result<()> {
        let access = Access::new(1, None)?;
        let (link, old) = (access.link(), access.code());

        let new = access.new_code()?;

        assert_eq!((new.len(), access.code()), (6, new.clone()));
        assert_ne!(access.link(), link);
        if new != old {
            assert_eq!(access.try_code(&old, Instant::now()), Attempt::Wrong);
        }
        Ok(())
    }

    #[test]
    fn a_code_shown_to_a_browser_proves_nothing() -> Result<()> {
        let access = Access::new(1, None)?;
        let now = Instant::now();
        assert_eq!(access.prove(&access.code(), now), Attempt::Accepted);

        let shown = access.new_code()?;

        assert_eq!(access.prove(&shown, now), Attempt::Shown);
        assert_eq!(access.try_code(&shown, now), Attempt::Accepted);
        Ok(())
    }

    #[test]
    fn a_browser_is_named_only_with_known_words() {
        let agent = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) \
            Chrome/140.0 Safari/537.36 <script>";

        assert_eq!(name(agent), "Chrome · Linux");
        assert_eq!(
            name("Mozilla/5.0 (Windows NT) Firefox/140.0"),
            "Firefox · Windows"
        );
        assert_eq!(name("<b>evil</b>"), "");
    }

    #[test]
    fn only_its_own_addresses_are_answered() -> Result<()> {
        let access = Access::new(4317, Some(address("https://Team.example.com/")?))?;
        let origin = |host: &'static str| {
            let headers = [(header::HOST, header::HeaderValue::from_static(host))];
            access.origin(&HeaderMap::from_iter(headers))
        };

        assert!(access.link().starts_with("https://team.example.com/enter?"));
        assert_eq!(origin("team.example.com"), Some("https://team.example.com"));
        assert_eq!(origin("localhost:4317"), Some("http://localhost:4317"));
        assert_eq!(origin("127.0.0.1:80"), None);
        assert_eq!(origin("evil.example.com"), None);
        for wrong in ["team.example.com", "https://", "https://a/b", "ftp://a"] {
            assert!(address(wrong).is_err(), "{wrong}");
        }
        Ok(())
    }
}
