//! Who may talk to the server: only who received the link it printed, from a page it served.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

use anyhow::{Context, Result, anyhow, ensure};
use axum::http::{HeaderMap, header};

const COOKIE: &str = "anarchy";
const SECRET_BYTES: usize = 32;
const CODE_BYTES: usize = 16;
/// As long as browsers accept.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;

pub(crate) struct Access {
    /// The value of the session cookie. Kept on disk, so that tabs come back after a restart.
    secret: String,
    /// What the printed link carries, new at each start.
    code: String,
    /// The only names the server answers to, which stops pages that rebind a name to it.
    hosts: [String; 2],
}

impl Access {
    pub(crate) fn load(data: &Path, port: u16) -> Result<Self> {
        Ok(Self {
            secret: secret(&data.join("access"))?,
            code: random_hex::<CODE_BYTES>()?,
            hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        })
    }

    pub(crate) fn link(&self) -> String {
        format!("http://{}/enter?code={}", self.hosts[0], self.code)
    }

    /// The host asked for, when it is one of the server's.
    pub(crate) fn host<'a>(&self, headers: &'a HeaderMap) -> Option<&'a str> {
        let host = headers.get(header::HOST)?.to_str().ok()?;
        self.hosts.iter().any(|known| known == host).then_some(host)
    }

    pub(crate) fn has_cookie(&self, headers: &HeaderMap) -> bool {
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .filter_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
            .any(|value| same(value, &self.secret))
    }

    /// The cookie for who brings the code of this start.
    pub(crate) fn enter(&self, query: Option<&str>) -> Option<String> {
        let code = query?.strip_prefix("code=")?;
        same(code, &self.code).then(|| {
            format!(
                "{COOKIE}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={COOKIE_SECONDS}",
                self.secret
            )
        })
    }
}

/// Takes the same time wherever the two differ.
fn same(given: &str, known: &str) -> bool {
    let differences = given
        .bytes()
        .zip(known.bytes())
        .fold(0, |found, (a, b)| found | std::hint::black_box(a ^ b));
    given.len() == known.len() && differences == 0
}

fn random_hex<const BYTES: usize>() -> Result<String> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes).map_err(|error| anyhow!("no random numbers: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Reads the secret, making it at the first start.
fn secret(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(secret) => {
            ensure!(
                secret.len() == 2 * SECRET_BYTES,
                "{} is damaged: remove it to make another",
                path.display()
            );
            Ok(secret)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let secret = random_hex::<SECRET_BYTES>()?;
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
                .and_then(|mut file| file.write_all(secret.as_bytes()))
                .with_context(|| format!("could not write {}", path.display()))?;
            Ok(secret)
        }
        Err(error) => Err(error).with_context(|| format!("could not read {}", path.display())),
    }
}
