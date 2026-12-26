//! Who may talk to the server: a browser that holds a token it got by following the link of this
//! run or by typing its code. Only the hash of each token is kept.
//!
//! None of this protects from other programs of the same user, which can read the files of the
//! server.

use std::{
    fmt::Display,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError, RwLock},
    time::{Duration, Instant},
};

use anarchy_core::{Core, CoreError, Who};
use anarchy_store::{BrowserId, PersonId};
use anyhow::{Result, anyhow, ensure};
use axum::http::{HeaderMap, header};
use sha2::{Digest, Sha256};

use crate::{App, links, lockout::Lockout};

const COOKIE: &str = "anarchy";
/// The headers a proxy says it is passing a request on with.
const FORWARDED: [&str; 3] = ["x-forwarded-for", "x-forwarded-host", "forwarded"];
const TOKEN_BYTES: usize = 32;
const LINK_BYTES: usize = 16;
const CODES: u32 = 1_000_000;
/// How long the code and the link that bring another device in are good.
pub(crate) const PAIR_LASTS: Duration = Duration::from_secs(5 * 60);
/// Wrong codes after which they are not good anymore.
const PAIR_TRIES: u32 = 5;
/// As long as browsers accept. The server ends an unused session long before.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;

pub(crate) struct Access {
    codes: Mutex<Codes>,
    /// Where the codes made beside the server wait.
    made: PathBuf,
    /// The address given at the start, where people reach the server from other machines.
    given: Option<String>,
    /// The program serves `given` with its own HTTPS, so nothing else answers to it.
    encrypts: bool,
    /// The address of the private network, turned on and off from the screen.
    private: RwLock<Option<String>>,
    /// The address in the network of the house, turned on and off from the screen.
    house: RwLock<Option<String>>,
    /// The name of this computer in an account of the service, while it has one.
    account: RwLock<Option<String>>,
    /// Those of this computer. With the four above, the only ones the server answers to, which
    /// stops pages that rebind a name to it.
    here: [String; 2],
}

/// Where a request arrived.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub(crate) origin: String,
    /// From a browser of the computer of the server, with nothing passing it on.
    pub(crate) here: bool,
    /// By the name of the account, from wherever.
    pub(crate) anywhere: bool,
}

/// Marks what did not come in by the port of the server itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Door {
    /// The HTTPS of the program.
    Encrypted,
    /// The network of the house.
    House,
    /// The name of this computer in the account: by the bridge, or straight.
    Anywhere,
}

struct Codes {
    /// What the printed link carries.
    link: String,
    /// Six digits, to be typed.
    typed: String,
    /// The code in use was shown to a browser, not in the window of the program.
    shown: bool,
    lockout: Lockout,
    /// Of who came by the name of the account: the guesses of the whole internet lock nobody
    /// at home out.
    outside: Lockout,
    /// What brings another device in, asked from the screen.
    pair: Option<Pair>,
    /// What links the extension of a person's browser, and whose it is. Apart from the one above:
    /// its code enters nothing but that one door.
    extension: Option<(Pair, PersonId)>,
}

struct Pair {
    code: String,
    link: String,
    until: Instant,
    wrong: u32,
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
    /// `given` is where people reach the server when it is not by this machine, and `encrypts`
    /// says that the program serves it with its own HTTPS.
    /// Codes made beside the server wait in `made`.
    pub(crate) fn new(
        port: u16,
        given: Option<String>,
        encrypts: bool,
        made: PathBuf,
    ) -> Result<Self> {
        let here = ["127.0.0.1", "localhost"].map(|name| format!("http://{name}:{port}"));
        Ok(Self {
            codes: Mutex::new(Codes {
                link: random_hex::<LINK_BYTES>()?,
                typed: random_code()?,
                shown: false,
                lockout: Lockout::default(),
                outside: Lockout::default(),
                pair: None,
                extension: None,
            }),
            made,
            given,
            encrypts,
            private: RwLock::default(),
            house: RwLock::default(),
            account: RwLock::default(),
            here,
        })
    }

    /// Where someone on another machine would reach the server, or this computer's address when
    /// there is no other.
    pub(crate) fn address(&self) -> String {
        self.outside().unwrap_or_else(|| self.here[0].clone())
    }

    /// The address others reach the server at, when there is one.
    pub(crate) fn outside(&self) -> Option<String> {
        let web = self.web_address();
        web.or_else(|| self.private()).or_else(|| self.house())
    }

    /// The address at the computer of the server, as people write it.
    pub(crate) fn local(&self) -> &str {
        host_of(&self.here[1]).unwrap_or_default()
    }

    pub(crate) fn given(&self) -> Option<&str> {
        self.given.as_deref()
    }

    /// The server was started to be reached from other machines.
    pub(crate) fn is_public(&self) -> bool {
        self.given.is_some()
    }

    /// Where services of the internet reach the server: the address given at the start, or else
    /// the name of the account.
    pub(crate) fn web_address(&self) -> Option<String> {
        self.given.clone().or_else(|| read(&self.account))
    }

    pub(crate) fn private(&self) -> Option<String> {
        read(&self.private)
    }

    pub(crate) fn set_private(&self, origin: Option<String>) {
        write(&self.private, origin);
    }

    fn house(&self) -> Option<String> {
        read(&self.house)
    }

    pub(crate) fn set_house(&self, origin: Option<String>) {
        write(&self.house, origin);
    }

    pub(crate) fn set_account(&self, origin: Option<String>) {
        write(&self.account, origin);
    }

    pub(crate) fn link(&self) -> String {
        let address = self.given.as_ref().unwrap_or(&self.here[0]);
        format!("{address}/enter?code={}", self.codes().link)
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

    /// A code and the token of a link that bring one device in, once, instead of those asked for
    /// before.
    pub(crate) fn pair(&self, now: Instant) -> Result<(String, String)> {
        let code = random_code()?;
        // Shorter than the other, so that the drawing of it is easy to read with a camera.
        let link = random_hex::<LINK_BYTES>()?;
        self.codes().pair = Some(Pair {
            code: code.clone(),
            link: link.clone(),
            until: now + PAIR_LASTS,
            wrong: 0,
        });
        Ok((code, link))
    }

    /// A code that links the extension of one browser of `person`, once, instead of the one
    /// asked for before.
    pub(crate) fn pair_extension(&self, person: PersonId, now: Instant) -> Result<String> {
        let code = random_code()?;
        let pair = Pair {
            code: code.clone(),
            link: String::new(),
            until: now + PAIR_LASTS,
            wrong: 0,
        };
        self.codes().extension = Some((pair, person));
        Ok(code)
    }

    /// Whose extension this code links, which spends it. Wrong tries count with those of
    /// entering.
    pub(crate) fn link_extension(&self, code: &str, now: Instant) -> Result<PersonId, Attempt> {
        let mut codes = self.codes();
        if let Some(wait) = codes.lockout.wait(now) {
            return Err(Attempt::Locked(wait));
        }
        let asked = codes
            .extension
            .take_if(|(pair, _)| now < pair.until && same(code, &pair.code));
        if let Some((_, person)) = asked {
            codes.lockout = Lockout::default();
            return Ok(person);
        }
        codes.lockout.wrong(now);
        let spent = codes.extension.as_mut().is_some_and(|(pair, _)| {
            pair.wrong += 1;
            pair.wrong >= PAIR_TRIES
        });
        if spent {
            codes.extension = None;
        }
        Err(Attempt::Wrong)
    }

    /// Whether this is the query of the link of a pairing still good, which is then spent.
    pub(crate) fn spend_pair(&self, query: Option<&str>, now: Instant) -> bool {
        let Some(token) = query.and_then(|query| query.strip_prefix("pair=")) else {
            return false;
        };
        let mut codes = self.codes();
        codes
            .pair
            .take_if(|pair| now < pair.until && same(token, &pair.link))
            .is_some()
    }

    /// The addresses that have a preview of their own: the one given and those of this computer.
    pub(crate) fn origins(&self) -> impl Iterator<Item = &String> {
        self.given.iter().chain(&self.here)
    }

    /// Where a request arrived, when it asked for one of the addresses of the server by the port
    /// that answers to it.
    pub(crate) fn place(&self, headers: &HeaderMap, door: Option<Door>) -> Option<Place> {
        let host = headers.get(header::HOST)?.to_str().ok()?;
        let asked = |origin: &&String| host_of(origin) == Some(host);
        let place = |origin: &String, here| Place {
            origin: origin.clone(),
            here,
            anywhere: door == Some(Door::Anywhere),
        };
        let house = || {
            let house = self.house().filter(|house| asked(&house))?;
            Some(place(&house, false))
        };
        if door == Some(Door::Anywhere) {
            let account = read(&self.account).filter(|account| asked(&account))?;
            return Some(place(&account, false));
        }
        // Whoever comes by the house and says to be at the computer is not.
        if door == Some(Door::House) {
            return house();
        }
        if door == Some(Door::Encrypted) {
            let ours = self.given.as_ref().filter(|_| self.encrypts);
            return ours.filter(asked).map(|origin| place(origin, false));
        }
        if let Some(origin) = self.here.iter().find(asked) {
            // What passes a request on says so, whatever name it asks for.
            let passed_on = FORWARDED.iter().any(|name| headers.contains_key(*name));
            return Some(place(origin, !passed_on));
        }
        let proxied = self.given.as_ref().filter(|_| !self.encrypts);
        if let Some(origin) = proxied.filter(asked) {
            return Some(place(origin, false));
        }
        let private = self.private().filter(|private| asked(&private));
        private.map(|private| place(&private, false)).or_else(house)
    }

    /// Whether this is the query of the link. It is too long to be guessed, so it is not counted.
    pub(crate) fn is_link(&self, query: Option<&str>) -> bool {
        query
            .and_then(|query| query.strip_prefix("code="))
            .is_some_and(|code| same(code, &self.codes().link))
    }

    /// A code typed to enter: the one of the window, one made beside the server, or one made to
    /// bring another device in. `outside`, by the name of the account.
    pub(crate) fn try_code(&self, code: &str, now: Instant, outside: bool) -> Attempt {
        self.check(code, now, true, outside)
    }

    /// `entering`, or else proving, for which a code that a browser saw is not good.
    fn check(&self, code: &str, now: Instant, entering: bool, outside: bool) -> Attempt {
        // One lock for the whole try, so that many at once are counted one by one.
        let mut codes = self.codes();
        let codes = &mut *codes;
        let lockout = if outside {
            &mut codes.outside
        } else {
            &mut codes.lockout
        };
        if let Some(wait) = lockout.wait(now) {
            return Attempt::Locked(wait);
        }
        let paired = entering
            && codes
                .pair
                .take_if(|pair| now < pair.until && same(code, &pair.code))
                .is_some();
        let typed = same(code, &codes.typed) && (entering || !codes.shown);
        if paired || typed || links::spend_code(&self.made, code) {
            *lockout = Lockout::default();
            return Attempt::Accepted;
        }
        lockout.wrong(now);
        if entering && let Some(pair) = &mut codes.pair {
            pair.wrong += 1;
            if pair.wrong >= PAIR_TRIES {
                codes.pair = None;
            }
        }
        if !entering && codes.shown {
            return Attempt::Shown;
        }
        Attempt::Wrong
    }

    /// Proves that whoever asks reads the window of the program: more than being in, which a
    /// stolen session is too. Wrong tries count with those of entering.
    pub(crate) fn prove(&self, code: &str, now: Instant) -> Attempt {
        self.check(code, now, false, false)
    }

    fn codes(&self) -> MutexGuard<'_, Codes> {
        // Nothing done under this lock can panic halfway.
        self.codes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What is kept under these locks is whole at every moment.
fn read(lock: &RwLock<Option<String>>) -> Option<String> {
    lock.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn write(lock: &RwLock<Option<String>>, value: Option<String>) {
    *lock.write().unwrap_or_else(PoisonError::into_inner) = value;
}

/// The browser asking and whose it is, when it holds the token of one that may come in, or of a
/// visit still going on.
pub(crate) async fn who(
    app: &App,
    headers: &HeaderMap,
    at: &Place,
) -> Result<Option<Who>, CoreError> {
    let cookie = cookie_name(&app.core, at.anywhere);
    for token in cookies(headers, &cookie) {
        if let Some(who) = app.core.browser(kept(token, at)).await? {
            return Ok(Some(who));
        }
    }
    Ok(cookies(headers, &cookie).find_map(|token| app.visits.who(token)))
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

/// Gives a new token to the browser asking, as one of the owner, and returns which it is with the
/// cookie that carries it.
pub(crate) async fn admit(
    app: &App,
    headers: &HeaderMap,
    at: &Place,
) -> Result<(BrowserId, String)> {
    let token = random_hex::<TOKEN_BYTES>()?;
    let (hash, name) = (kept(&token, at), described(headers));
    let browser = match at.anywhere {
        true => app.core.add_browser_by_account(hash, name).await?,
        false => app.core.add_browser(hash, name).await?,
    };
    Ok((browser, cookie(app, at, &token, COOKIE_SECONDS)))
}

/// Spends the link of a visit and returns the cookie that carries it, which dies with it. `None`
/// when the link is not good.
pub(crate) fn visit(app: &App, at: &Place, link: &str) -> Result<Option<String>> {
    let entered = app.visits.enter(link)?;
    Ok(entered.map(|entered| cookie(app, at, &entered.token, entered.seconds)))
}

/// What the token of an invitation brought in, as [`admit`] does with the code of the server.
/// `None` when the invitation is not good.
pub(crate) async fn join(
    app: &App,
    headers: &HeaderMap,
    at: &Place,
    invite: &str,
    person: &str,
) -> Result<Option<String>, CoreError> {
    let token = random_hex::<TOKEN_BYTES>().map_err(|_| CoreError::Crypto)?;
    let accepted = app
        .core
        .accept_invitation(hash(invite), person, kept(&token, at), described(headers))
        .await?;
    Ok(accepted.then(|| cookie(app, at, &token, COOKIE_SECONDS)))
}

/// The link that invites whoever opens it, and the hash kept of its token. The token goes in the
/// fragment, which is never sent: programs that preview links, and logs, do not see it.
pub(crate) fn invitation(app: &App) -> Result<(String, [u8; 32]), CoreError> {
    let token = random_hex::<TOKEN_BYTES>().map_err(|_| CoreError::Crypto)?;
    let link = format!("{}/#invite={token}", app.access.address());
    Ok((link, hash(&token)))
}

/// The browser and system asking.
pub(crate) fn described(headers: &HeaderMap) -> String {
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    name(agent)
}

fn cookie(app: &App, at: &Place, token: &str, seconds: impl Display) -> String {
    let secure = if at.origin.starts_with("https:") {
        "; Secure"
    } else {
        ""
    };
    let cookie = cookie_name(&app.core, at.anywhere);
    format!("{cookie}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}{secure}")
}

/// What is kept of a token. One given by the name of the account is good there alone, so that a
/// token seen in the network of the house, where nothing is encrypted, opens nothing from outside.
fn kept(token: &str, at: &Place) -> [u8; 32] {
    match at.anywhere {
        true => hash(&format!("outside:{token}")),
        false => hash(token),
    }
}

/// Browsers do not keep cookies apart by port, so two servers of one computer need two names, or
/// each one would end the session of the other. By the name of the account, a prefix keeps a
/// computer of another person, under the same domain, from setting it.
fn cookie_name(core: &Core, anywhere: bool) -> String {
    let prefix = if anywhere { "__Host-" } else { "" };
    format!("{prefix}{COOKIE}-{}", core.server_id())
}

/// The cookie held while waiting at the door of the account.
pub(crate) fn arrival_name(core: &Core) -> String {
    format!("__Host-{COOKIE}-arrival-{}", core.server_id())
}

pub(crate) fn hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// The browser and system a `User-Agent` speaks of. Only words from here, never its own.
fn name(agent: &str) -> String {
    // The order matters: most browsers also claim to be the ones further down.
    const BROWSERS: [(&str, &str); 7] = [
        ("anarchy-android", "anarchy"),
        ("anarchy-ios", "anarchy"),
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ];
    const SYSTEMS: [(&str, &str); 7] = [
        ("Wear OS", "Wear OS"),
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

pub(crate) fn random<const BYTES: usize>() -> Result<[u8; BYTES]> {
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
pub(crate) fn random_code() -> Result<String> {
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
        let access = Access::new(1, None, false, PathBuf::new())?;
        let now = Instant::now();
        let code = access.code();
        for _ in 0..5 {
            assert_eq!(access.try_code("x", now, false), Attempt::Wrong);
        }

        let wait = Duration::from_secs(30);
        assert_eq!(access.try_code(&code, now, false), Attempt::Locked(wait));
        assert_eq!(access.try_code(&code, now + wait, false), Attempt::Accepted);
        assert_eq!(access.try_code("x", now + wait, false), Attempt::Wrong);
        Ok(())
    }

    #[test]
    fn a_new_code_ends_the_old_one_and_the_old_link() -> Result<()> {
        let access = Access::new(1, None, false, PathBuf::new())?;
        let (link, old) = (access.link(), access.code());

        let new = access.new_code()?;

        assert_eq!((new.len(), access.code()), (6, new.clone()));
        assert_ne!(access.link(), link);
        if new != old {
            assert_eq!(access.try_code(&old, Instant::now(), false), Attempt::Wrong);
        }
        Ok(())
    }

    #[test]
    fn a_code_shown_to_a_browser_proves_nothing() -> Result<()> {
        let access = Access::new(1, None, false, PathBuf::new())?;
        let now = Instant::now();
        assert_eq!(access.prove(&access.code(), now), Attempt::Accepted);

        let shown = access.new_code()?;

        assert_eq!(access.prove(&shown, now), Attempt::Shown);
        assert_eq!(access.try_code(&shown, now, false), Attempt::Accepted);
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
        // What tells a phone to the alarms of the core.
        assert_eq!(name("anarchy-android (Android)"), anarchy_core::PHONE_APP);
        assert_eq!(name("anarchy-android (Wear OS 14)"), "anarchy · Wear OS");
        assert_eq!(name("anarchy-ios (iPhone; iOS 26.0)"), "anarchy · iPhone");
        assert_eq!(name("<b>evil</b>"), "");
    }

    fn headers(host: &'static str, passed_on: bool) -> HeaderMap {
        let host = (header::HOST, header::HeaderValue::from_static(host));
        let by = header::HeaderValue::from_static("100.64.0.9");
        let passed = passed_on.then(|| (header::HeaderName::from_static("x-forwarded-for"), by));
        std::iter::once(host).chain(passed).collect()
    }

    /// The origin and whether it is here.
    fn at(access: &Access, host: &'static str, door: Option<Door>) -> Option<(String, bool)> {
        let place = access.place(&headers(host, false), door)?;
        Some((place.origin, place.here))
    }

    #[test]
    fn only_its_own_addresses_are_answered() -> Result<()> {
        let given = address("https://Team.example.com/")?;
        let access = Access::new(4317, Some(given), false, PathBuf::new())?;
        let team = |here| Some(("https://team.example.com".to_owned(), here));
        let local = Some(("http://localhost:4317".to_owned(), true));

        assert!(access.link().starts_with("https://team.example.com/enter?"));
        assert_eq!(at(&access, "team.example.com", None), team(false));
        assert_eq!(at(&access, "localhost:4317", None), local);
        assert_eq!(at(&access, "127.0.0.1:80", None), None);
        assert_eq!(at(&access, "evil.example.com", None), None);
        let passed = access.place(&headers("localhost:4317", true), None);
        assert!(passed.is_some_and(|place| !place.here));
        for wrong in ["team.example.com", "https://", "https://a/b", "ftp://a"] {
            assert!(address(wrong).is_err(), "{wrong}");
        }
        Ok(())
    }

    #[test]
    fn each_port_answers_only_to_its_own_addresses() -> Result<()> {
        let given = address("https://team.example.com")?;
        let access = Access::new(4317, Some(given), true, PathBuf::new())?;
        let private = "https://house.example.ts.net";
        assert_eq!(at(&access, "house.example.ts.net", None), None);

        access.set_private(Some(private.to_owned()));

        assert!(at(&access, "team.example.com", Some(Door::Encrypted)).is_some());
        for (host, door) in [
            ("team.example.com", None),
            ("localhost:4317", Some(Door::Encrypted)),
            ("house.example.ts.net", Some(Door::Encrypted)),
            ("house.example.ts.net", Some(Door::House)),
            ("other.example.com", None),
        ] {
            assert_eq!(at(&access, host, door), None, "{host}");
        }
        assert_eq!(
            at(&access, "house.example.ts.net", None),
            Some((private.to_owned(), false))
        );
        access.set_private(None);
        assert_eq!(at(&access, "house.example.ts.net", None), None);
        Ok(())
    }

    #[test]
    fn the_name_of_the_account_is_answered_only_by_its_own_door() -> Result<()> {
        let access = Access::new(4317, None, false, PathBuf::new())?;
        let name = "https://q4x7.example.org";
        let door = Some(Door::Anywhere);
        assert_eq!(at(&access, "q4x7.example.org", door), None);

        access.set_account(Some(name.to_owned()));

        assert_eq!(
            at(&access, "q4x7.example.org", door),
            Some((name.to_owned(), false))
        );
        assert_eq!(at(&access, "q4x7.example.org", None), None);
        assert_eq!(at(&access, "localhost:4317", door), None);
        assert_eq!(access.outside().as_deref(), Some(name));
        Ok(())
    }

    #[test]
    fn wrong_codes_from_outside_lock_nobody_at_home_out() -> Result<()> {
        let access = Access::new(1, None, false, PathBuf::new())?;
        let now = Instant::now();
        for _ in 0..5 {
            assert_eq!(access.try_code("x", now, true), Attempt::Wrong);
        }

        let code = access.code();

        assert_ne!(access.try_code(&code, now, true), Attempt::Accepted);
        assert_eq!(access.try_code(&code, now, false), Attempt::Accepted);
        Ok(())
    }

    #[test]
    fn who_comes_by_the_house_is_never_at_the_computer() -> Result<()> {
        let access = Access::new(4317, None, false, PathBuf::new())?;
        let house = "http://192.168.0.10:4317";
        assert_eq!(at(&access, "192.168.0.10:4317", Some(Door::House)), None);
        assert_eq!(access.outside(), None);

        access.set_house(Some(house.to_owned()));

        for door in [Some(Door::House), None] {
            let found = at(&access, "192.168.0.10:4317", door);
            assert_eq!(found, Some((house.to_owned(), false)));
        }
        assert_eq!(at(&access, "localhost:4317", Some(Door::House)), None);
        assert_eq!(
            at(&access, "192.168.0.10:4317", Some(Door::Encrypted)),
            None
        );
        assert_eq!(access.outside().as_deref(), Some(house));
        access.set_private(Some("https://house.example.ts.net".to_owned()));
        let better = access.outside();
        assert_eq!(better.as_deref(), Some("https://house.example.ts.net"));
        Ok(())
    }

    #[test]
    fn a_pairing_enters_once_and_ends_after_five_wrong_tries() -> Result<()> {
        let access = Access::new(1, None, false, PathBuf::new())?;
        let now = Instant::now();
        let (code, link) = access.pair(now)?;
        let query = format!("pair={link}");

        assert_eq!(access.prove(&code, now), Attempt::Wrong);
        assert_eq!(access.try_code(&code, now, false), Attempt::Accepted);
        assert_eq!(access.try_code(&code, now, false), Attempt::Wrong);
        assert!(!access.spend_pair(Some(&query), now));

        let (code, link) = access.pair(now)?;
        let query = format!("pair={link}");
        assert!(!access.spend_pair(Some(&query), now + PAIR_LASTS));
        assert!(access.spend_pair(Some(&query), now));
        assert!(!access.spend_pair(Some(&query), now));
        assert_ne!(access.try_code(&code, now, false), Attempt::Accepted);

        let later = now + Duration::from_secs(3600);
        // The wrong tries above are forgotten by a right one.
        assert_eq!(
            access.try_code(&access.code(), later, false),
            Attempt::Accepted
        );
        let (code, _) = access.pair(later)?;
        for _ in 0..PAIR_TRIES {
            assert_eq!(access.try_code("x", later, false), Attempt::Wrong);
        }
        let after = later + Duration::from_secs(3600);
        assert_eq!(access.try_code(&code, after, false), Attempt::Wrong);
        Ok(())
    }
}
