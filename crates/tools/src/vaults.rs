//! The password vaults a person sets apart for the bots, read through the program each service
//! offers for this: `op` with a service account, `bw` with the key of an account, `pass-cli` with
//! an access token. The program is brought from its maker when first needed. What opens a vault
//! goes to the program in its environment, never in its arguments, where the other programs of the
//! computer could read it, and nothing a program says is ever logged.

use std::{
    fmt,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_platform::{env::inherited, files, process::Tree, program};
use serde_json::Value;
use thiserror::Error;
use tokio::{io::AsyncReadExt, process::Command, sync::Mutex, time::timeout};
use zeroize::Zeroizing;

use crate::vault_programs;

/// How long a program of a vault is given for one thing.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long a person has to enter on the page of a maker.
const ENTRY_TIME: Duration = Duration::from_secs(15 * 60);

/// How the page where Proton signs a program in begins. No other is ever shown.
const PROTON_PAGE: &str = "https://account.proton.me/desktop/login";

/// The most a program may say: past this it is not a list of logins.
const MOST_SAID: u64 = 8 * 1024 * 1024;

/// What the complaint of a program says when it did not reach its service.
const OFFLINE: [&str; 6] = [
    "enotfound",
    "econnrefused",
    "etimedout",
    "dial tcp",
    "network",
    "fetch failed",
];

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum VaultError {
    #[error("the program of the vault could not be put here")]
    Missing,
    #[error("there is no vault with this name")]
    NoVault,
    #[error("the vault could not be reached")]
    Unreachable,
    #[error("the vault refused the access")]
    Refused,
    #[error("the program of the vault said nothing usable")]
    Unreadable,
}

/// What opens a vault.
#[derive(Clone, Copy)]
pub enum VaultKey<'a> {
    OnePassword {
        token: &'a str,
    },
    Bitwarden {
        client_id: &'a str,
        client_secret: &'a str,
        password: &'a str,
    },
    ProtonPass {
        token: &'a str,
    },
}

impl VaultKey<'_> {
    fn program(self) -> &'static str {
        match self {
            Self::OnePassword { .. } => "op",
            Self::Bitwarden { .. } => "bw",
            Self::ProtonPass { .. } => "pass-cli",
        }
    }
}

impl fmt::Debug for VaultKey<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_tuple("VaultKey").field(&self.program()).finish()
    }
}

/// One login of a vault, as it is filled.
pub struct VaultLogin {
    pub name: String,
    pub user: String,
    pub password: Zeroizing<String>,
    /// The secret of the second step: an `otpauth` address or its key.
    pub code: Option<Zeroizing<String>>,
}

impl fmt::Debug for VaultLogin {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("VaultLogin")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// What a login is filled with.
struct Fields {
    user: String,
    password: Zeroizing<String>,
    code: Option<Zeroizing<String>>,
}

/// One login as a list of its vault shows it.
struct Listed {
    id: String,
    /// The vault it is in, where asking for it needs to say.
    vault: String,
    name: String,
    addresses: Vec<String>,
    /// Some lists already bring what is filled.
    fields: Option<Fields>,
}

/// A program ready to be asked about one vault.
struct Opened {
    program: &'static str,
    env: Vec<(&'static str, Zeroizing<String>)>,
}

impl Opened {
    fn with(mut self, name: &'static str, value: &str) -> Self {
        self.env.push((name, Zeroizing::new(value.to_owned())));
        self
    }
}

/// The programs of the vaults of one server.
#[derive(Debug)]
pub struct Vaults {
    /// Where the programs are looked for, instead of bringing them, to test with.
    programs: Option<PathBuf>,
    /// Where those brought from their makers are kept.
    kept: PathBuf,
    /// One brought at a time.
    bringing: Mutex<()>,
    /// One at a time: a program keeps its session in a folder, which two would spoil.
    turn: Mutex<()>,
}

impl Vaults {
    #[must_use]
    pub fn new(programs: Option<PathBuf>, kept: PathBuf) -> Self {
        Self {
            programs,
            kept,
            bringing: Mutex::new(()),
            turn: Mutex::new(()),
        }
    }

    /// How many logins the vault holds. `folder` is where the program keeps its session, apart
    /// from the one the person uses on this computer.
    ///
    /// # Errors
    ///
    /// Fails when the program is not there, or the vault does not open.
    pub async fn count(&self, key: VaultKey<'_>, folder: &Path) -> Result<usize, VaultError> {
        let _turn = self.turn.lock().await;
        let opened = self.open(key, folder).await?;
        let listed = self.listed(key, &opened).await;
        self.close(key, &opened).await;
        Ok(listed?.len())
    }

    /// The first login of the vault that has an address `wanted`. Only that one is read whole.
    ///
    /// # Errors
    ///
    /// Fails when the program is not there, or the vault does not open.
    pub async fn login(
        &self,
        key: VaultKey<'_>,
        folder: &Path,
        wanted: impl Fn(&str) -> bool + Send,
    ) -> Result<Option<VaultLogin>, VaultError> {
        let _turn = self.turn.lock().await;
        let opened = self.open(key, folder).await?;
        let found = async {
            let listed = self.listed(key, &opened).await?;
            let named = listed
                .into_iter()
                .find(|one| one.addresses.iter().any(|address| wanted(address)));
            let Some(mut named) = named else {
                return Ok(None);
            };
            let fields = match named.fields.take() {
                Some(fields) => Some(fields),
                None => self.whole(key, &opened, &named).await?,
            };
            Ok(fields.map(|fields| VaultLogin {
                name: named.name,
                user: fields.user,
                password: fields.password,
                code: fields.code,
            }))
        }
        .await;
        self.close(key, &opened).await;
        found
    }

    /// Has the person enter Proton Pass on its own page, which `page` is told, and makes there
    /// the access of the bots: a token good for a year that only reads the vault named `vault`.
    /// `extra` is the second password of Pass, of who made one. `folder` holds the sign-in only
    /// while this runs.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be brought, nobody enters in time or there is no such vault.
    pub async fn proton_access(
        &self,
        folder: &Path,
        vault: &str,
        extra: &str,
        page: impl Fn(&str) + Send,
    ) -> Result<Zeroizing<String>, VaultError> {
        files::create_private_folder(folder).map_err(|_| VaultError::Unreadable)?;
        let folder = folder.to_str().ok_or(VaultError::Unreadable)?;
        let mut opened = Opened {
            program: "pass-cli",
            env: Vec::new(),
        }
        .with("PROTON_PASS_SESSION_DIR", folder)
        .with("PROTON_PASS_KEY_PROVIDER", "fs")
        // No browser is opened on the server: whoever enters is somewhere else.
        .with("BROWSER", "true");
        if !extra.is_empty() {
            opened = opened.with("PROTON_PASS_EXTRA_PASSWORD", extra);
        }
        self.entered(&opened, page).await?;
        let made = self.proton_token(&opened, vault).await;
        let _ = self.said(&opened, &["logout", "--force"]).await;
        made
    }

    /// Runs the sign-in to its end, telling its page as soon as it is printed whole.
    async fn entered(&self, opened: &Opened, page: impl Fn(&str) + Send) -> Result<(), VaultError> {
        let command = self.command(opened, &["login"]).await?;
        let run = async {
            let mut tree = Tree::spawn(command).map_err(|_| VaultError::Missing)?;
            let (stdin, mut stdout, mut stderr) =
                tree.take_pipes().ok_or(VaultError::Unreadable)?;
            drop(stdin);
            let mut said = Zeroizing::new(Vec::new());
            let (mut out, mut err) = ([0; 1024], [0; 1024]);
            let (mut more_out, mut more_err) = (true, true);
            let mut told = false;
            while (more_out || more_err) && (said.len() as u64) < MOST_SAID {
                tokio::select! {
                    read = stdout.read(&mut out), if more_out => match read {
                        Ok(0) | Err(_) => more_out = false,
                        Ok(read) => said.extend_from_slice(&out[..read]),
                    },
                    read = stderr.read(&mut err), if more_err => match read {
                        Ok(0) | Err(_) => more_err = false,
                        Ok(read) => said.extend_from_slice(&err[..read]),
                    },
                }
                if !told && let Some(address) = page_in(&String::from_utf8_lossy(&said)) {
                    told = true;
                    page(address);
                }
            }
            let ended = tree.wait().await.map_err(|_| VaultError::Unreadable)?;
            if ended.success() {
                Ok(())
            } else {
                Err(failed(&said))
            }
        };
        timeout(ENTRY_TIME, run)
            .await
            .map_err(|_| VaultError::Refused)?
    }

    async fn proton_token(
        &self,
        opened: &Opened,
        vault: &str,
    ) -> Result<Zeroizing<String>, VaultError> {
        // Each time another name, so that an older access never stands in the way.
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let name = format!("anarchy-{}", now.map_or(0, |now| now.as_secs()));
        let create = ["pat", "create", "--name", &name, "--expiration", "1y"];
        let made = self.said(opened, &create).await?;
        let token = token_in(&made).ok_or(VaultError::Unreadable)?;
        // Joined, so that a name that starts as a flag does is still a name.
        let vault = format!("--vault-name={vault}");
        let grant = [
            "pat",
            "access",
            "grant",
            "--personal-access-token-name",
            &name,
            &vault,
            "--role",
            "viewer",
        ];
        self.said(opened, &grant)
            .await
            .map_err(|error| match error {
                VaultError::Refused => VaultError::NoVault,
                error => error,
            })?;
        Ok(token)
    }

    async fn open(&self, key: VaultKey<'_>, folder: &Path) -> Result<Opened, VaultError> {
        files::create_private_folder(folder).map_err(|_| VaultError::Unreadable)?;
        let folder = folder.to_str().ok_or(VaultError::Unreadable)?;
        let opened = Opened {
            program: key.program(),
            env: Vec::new(),
        };
        match key {
            VaultKey::OnePassword { token } => Ok(opened
                .with("OP_CONFIG_DIR", folder)
                .with("OP_SERVICE_ACCOUNT_TOKEN", token)),
            VaultKey::Bitwarden {
                client_id,
                client_secret,
                password,
            } => {
                let mut opened = opened
                    .with("BITWARDENCLI_APPDATA_DIR", folder)
                    .with("BW_NOINTERACTION", "true")
                    .with("BW_CLIENTID", client_id)
                    .with("BW_CLIENTSECRET", client_secret)
                    .with("BW_PASSWORD", password);
                let status = self.json(&opened, &["status"]).await?;
                if status["status"] == "unauthenticated" {
                    self.said(&opened, &["login", "--apikey"]).await?;
                }
                let unlock = ["unlock", "--passwordenv", "BW_PASSWORD", "--raw"];
                let session = self.said(&opened, &unlock).await?;
                opened = opened.with("BW_SESSION", session.trim());
                self.said(&opened, &["sync"]).await?;
                Ok(opened)
            }
            VaultKey::ProtonPass { token } => {
                let opened = opened
                    .with("PROTON_PASS_SESSION_DIR", folder)
                    .with("PROTON_PASS_KEY_PROVIDER", "fs")
                    .with("PROTON_PASS_PERSONAL_ACCESS_TOKEN", token);
                // A session of a token lasts two hours: the one kept is tried first.
                if self.said(&opened, &PROTON_VAULTS).await.is_err() {
                    let _ = self.said(&opened, &["logout", "--force"]).await;
                    self.said(&opened, &["login"]).await?;
                }
                Ok(opened)
            }
        }
    }

    /// Locks what stays unlocked after it is read.
    async fn close(&self, key: VaultKey<'_>, opened: &Opened) {
        if matches!(key, VaultKey::Bitwarden { .. })
            && let Err(error) = self.said(opened, &["lock"]).await
        {
            eprintln!("anarchy: the vault could not be locked again: {error}");
        }
    }

    async fn listed(&self, key: VaultKey<'_>, opened: &Opened) -> Result<Vec<Listed>, VaultError> {
        match key {
            VaultKey::OnePassword { .. } => {
                let args = ["item", "list", "--categories", "Login", "--format", "json"];
                op_list(&self.json(opened, &args).await?)
            }
            VaultKey::Bitwarden { .. } => bw_list(&self.json(opened, &["list", "items"]).await?),
            VaultKey::ProtonPass { .. } => {
                let vaults = self.json(opened, &PROTON_VAULTS).await?;
                let mut listed = Vec::new();
                for share in proton_shares(&vaults) {
                    let share = format!("--share-id={share}");
                    let args = ["item", "list", &share, "--output", "json"];
                    listed.extend(proton_list(&self.json(opened, &args).await?));
                }
                Ok(listed)
            }
        }
    }

    /// What is filled of a login whose list did not bring it.
    async fn whole(
        &self,
        key: VaultKey<'_>,
        opened: &Opened,
        named: &Listed,
    ) -> Result<Option<Fields>, VaultError> {
        match key {
            VaultKey::OnePassword { .. } => {
                // An id never starts as a flag does.
                if named.id.starts_with('-') || named.vault.starts_with('-') {
                    return Err(VaultError::Unreadable);
                }
                let args = ["item", "get", &named.id, "--vault", &named.vault];
                let item = self
                    .json(opened, &[&args[..], &["--format", "json"]].concat())
                    .await?;
                Ok(op_fields(&item))
            }
            VaultKey::Bitwarden { .. } => Ok(None),
            VaultKey::ProtonPass { .. } => {
                let share = format!("--share-id={}", named.vault);
                let id = format!("--item-id={}", named.id);
                let args = ["item", "view", &share, &id, "--output", "json"];
                let item = self.json(opened, &args).await?;
                Ok(proton_login(&item).and_then(proton_fields))
            }
        }
    }

    async fn json(&self, opened: &Opened, args: &[&str]) -> Result<Value, VaultError> {
        let said = self.said(opened, args).await?;
        serde_json::from_str(&said).map_err(|_| VaultError::Unreadable)
    }

    /// The program, brought first where it has to be, ready to run with what opens the vault.
    async fn command(&self, opened: &Opened, args: &[&str]) -> Result<Command, VaultError> {
        let named = if let Some(folder) = &self.programs {
            folder.join(opened.program)
        } else {
            let _one = self.bringing.lock().await;
            vault_programs::fetched(&self.kept, opened.program).await?
        };
        let found = program::find(&named).ok_or(VaultError::Missing)?;
        let (program, before) = program::resolve(&found).map_err(|_| VaultError::Missing)?;
        let mut command = Command::new(program);
        command
            .args(before)
            .args(args)
            .env_clear()
            .envs(inherited())
            .envs(
                opened
                    .env
                    .iter()
                    .map(|(name, value)| (name, value.as_str())),
            )
            // Nothing is typed: a program that asks a question ends instead of waiting.
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(command)
    }

    /// Runs the program once and returns what it said.
    async fn said(&self, opened: &Opened, args: &[&str]) -> Result<Zeroizing<String>, VaultError> {
        let command = self.command(opened, args).await?;
        let run = async {
            let mut tree = Tree::spawn(command).map_err(|_| VaultError::Missing)?;
            let (stdin, stdout, stderr) = tree.take_pipes().ok_or(VaultError::Unreadable)?;
            drop(stdin);
            let mut said = Zeroizing::new(Vec::new());
            let mut complaint = Zeroizing::new(Vec::new());
            let (mut stdout, mut stderr) = (stdout.take(MOST_SAID), stderr.take(MOST_SAID));
            let (read, complained) = tokio::join!(
                stdout.read_to_end(&mut said),
                stderr.read_to_end(&mut complaint)
            );
            read.and(complained).map_err(|_| VaultError::Unreadable)?;
            let ended = tree.wait().await.map_err(|_| VaultError::Unreadable)?;
            if !ended.success() {
                return Err(failed(&complaint));
            }
            let said = std::str::from_utf8(&said).map_err(|_| VaultError::Unreadable)?;
            Ok(Zeroizing::new(said.to_owned()))
        };
        timeout(PATIENCE, run)
            .await
            .map_err(|_| VaultError::Unreachable)?
    }
}

/// Why a program that ended badly did, from its complaint.
fn failed(complaint: &[u8]) -> VaultError {
    let complaint = String::from_utf8_lossy(complaint).to_ascii_lowercase();
    if OFFLINE.iter().any(|sign| complaint.contains(sign)) {
        VaultError::Unreachable
    } else {
        VaultError::Refused
    }
}

/// The page of the sign-in, once something after it says it is whole.
fn page_in(said: &str) -> Option<&str> {
    let rest = &said[said.find(PROTON_PAGE)?..];
    let end = rest.find(|one: char| one.is_whitespace() || one.is_control())?;
    Some(&rest[..end])
}

/// The token the program shows once, however it writes around it.
fn token_in(said: &str) -> Option<Zeroizing<String>> {
    let rest = &said[said.find("pst_")?..];
    let of_a_token = |one: char| one.is_ascii_alphanumeric() || "_-:=+/".contains(one);
    let end = rest.find(|one| !of_a_token(one)).unwrap_or(rest.len());
    Some(Zeroizing::new(rest[..end].to_owned()))
}

const PROTON_VAULTS: [&str; 4] = ["vault", "list", "--output", "json"];

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn secret(value: &Value) -> Option<Zeroizing<String>> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(|text| Zeroizing::new(text.to_owned()))
}

fn each(value: &Value) -> Result<&Vec<Value>, VaultError> {
    value.as_array().ok_or(VaultError::Unreadable)
}

fn op_list(list: &Value) -> Result<Vec<Listed>, VaultError> {
    Ok(each(list)?
        .iter()
        .map(|item| Listed {
            id: text(&item["id"]),
            vault: text(&item["vault"]["id"]),
            name: text(&item["title"]),
            addresses: item["urls"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|url| text(&url["href"]))
                .collect(),
            fields: None,
        })
        .collect())
}

fn op_fields(item: &Value) -> Option<Fields> {
    let fields = item["fields"].as_array()?;
    let of = |key: &str, wanted: &str| {
        fields
            .iter()
            .find(|field| field[key] == wanted)
            .map(|field| &field["value"])
    };
    Some(Fields {
        user: of("purpose", "USERNAME").map(text).unwrap_or_default(),
        password: of("purpose", "PASSWORD").and_then(secret)?,
        code: of("type", "OTP").and_then(secret),
    })
}

/// Only what is in a collection: the person puts there what the bots may use.
fn bw_list(list: &Value) -> Result<Vec<Listed>, VaultError> {
    const LOGIN: u64 = 1;
    Ok(each(list)?
        .iter()
        .filter(|item| item["type"] == LOGIN)
        .filter(|item| {
            item["collectionIds"]
                .as_array()
                .is_some_and(|collections| !collections.is_empty())
        })
        .map(|item| {
            let login = &item["login"];
            Listed {
                id: text(&item["id"]),
                vault: String::new(),
                name: text(&item["name"]),
                addresses: login["uris"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|uri| text(&uri["uri"]))
                    .collect(),
                fields: secret(&login["password"]).map(|password| Fields {
                    user: text(&login["username"]),
                    password,
                    code: secret(&login["totp"]),
                }),
            }
        })
        .collect())
}

/// The vaults the token reaches.
fn proton_shares(vaults: &Value) -> Vec<String> {
    let list = vaults.get("vaults").unwrap_or(vaults);
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|vault| vault["share_id"].as_str())
        .map(str::to_owned)
        .collect()
}

/// The login inside an item, at whatever depth the program puts it.
fn proton_login(value: &Value) -> Option<&Value> {
    let object = value.as_object()?;
    object
        .get("Login")
        .or_else(|| object.values().find_map(proton_login))
}

fn proton_fields(login: &Value) -> Option<Fields> {
    let user = text(&login["username"]);
    Some(Fields {
        user: if user.is_empty() {
            text(&login["email"])
        } else {
            user
        },
        password: secret(&login["password"])?,
        code: secret(&login["totp_uri"]),
    })
}

fn proton_list(list: &Value) -> Vec<Listed> {
    list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let login = proton_login(item)?;
            Some(Listed {
                id: text(&item["id"]),
                vault: text(&item["share_id"]),
                name: text(&item["content"]["title"]),
                addresses: login["urls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect(),
                fields: proton_fields(login),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_lists_of_each_program_are_understood() -> Result<(), VaultError> {
        let op = op_list(&json!([{
            "id": "abc", "title": "Shop", "vault": {"id": "v1"},
            "urls": [{"primary": true, "href": "https://shop.example.com/in"}],
        }]))?;
        assert_eq!(op[0].addresses, ["https://shop.example.com/in"]);
        let fields = op_fields(&json!({"fields": [
            {"purpose": "USERNAME", "value": "ana"},
            {"purpose": "PASSWORD", "value": "s3cret"},
            {"type": "OTP", "value": "otpauth://totp/x?secret=JBSWY3DP"},
        ]}))
        .ok_or(VaultError::Unreadable)?;
        assert_eq!((fields.user.as_str(), fields.code.is_some()), ("ana", true));

        let login = json!({"username": "ana", "password": "s3cret",
            "uris": [{"uri": "https://bank.example.com"}]});
        let bw = bw_list(&json!([
            {"id": "1", "type": 1, "name": "Kept apart", "collectionIds": ["c"], "login": login},
            {"id": "2", "type": 1, "name": "Own", "collectionIds": [], "login": login},
            {"id": "3", "type": 2, "name": "Note", "collectionIds": ["c"]},
        ]))?;
        assert_eq!(bw.len(), 1);
        assert_eq!(bw[0].name, "Kept apart");

        let proton = proton_list(&json!({"folders": [], "items": [
            {"id": "i", "share_id": "s", "content": {"title": "Club", "content": {"Login": {
                "email": "ana@example.com", "username": "", "password": "s3cret",
                "urls": ["https://club.example.com"], "totp_uri": null,
            }}}},
            {"id": "n", "share_id": "s", "content": {"title": "Note", "content": {"Note": {}}}},
        ]}));
        assert_eq!(proton.len(), 1);
        let fields = proton[0].fields.as_ref().ok_or(VaultError::Unreadable)?;
        assert_eq!(fields.user, "ana@example.com");
        let shares = proton_shares(&json!({"vaults": [{"name": "Bots", "share_id": "s"}]}));
        assert_eq!(shares, ["s"]);
        Ok(())
    }

    #[test]
    fn the_page_and_the_token_are_read_whole() {
        let said =
            "Open https://account.proton.me/desktop/login?app=pass#payload=abc in your browser";
        let page = "https://account.proton.me/desktop/login?app=pass#payload=abc";
        assert_eq!(page_in(said), Some(page));
        assert_eq!(
            page_in("https://account.proton.me/desktop/login?app=pa"),
            None
        );
        assert_eq!(page_in("https://exemplo.com/desktop/login ok"), None);
        let made = "# PROTON_PASS_PERSONAL_ACCESS_TOKEN=pst_ab12::Ky-9_x\n";
        assert_eq!(
            token_in(made).as_deref().map(String::as_str),
            Some("pst_ab12::Ky-9_x")
        );
        assert!(token_in("no token here").is_none());
    }

    /// A stand-in for `pass-cli`, which has one vault, called Bots.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_access_of_the_bots_is_made_by_the_program() -> anyhow::Result<()> {
        const FAKE: &str = r#"#!/bin/sh
case "$1 $2" in
  "login ") echo "Open https://account.proton.me/desktop/login?app=pass#payload=abc to enter" ;;
  "pat create") echo "PROTON_PASS_PERSONAL_ACCESS_TOKEN=pst_abc123::KEY" ;;
  "pat access") case "$*" in *--vault-name=Bots*) ;; *) exit 1 ;; esac ;;
  "logout --force") ;;
  *) exit 1 ;;
esac
"#;
        let folder = tempfile::tempdir()?;
        let program = folder.path().join("pass-cli");
        std::fs::write(&program, FAKE)?;
        files::set_mode(&program, 0o755)?;
        let vaults = Vaults::new(Some(folder.path().into()), folder.path().into());
        let session = folder.path().join("session");
        let told = std::sync::Mutex::new(Vec::new());
        let page = |address: &str| {
            if let Ok(mut told) = told.lock() {
                told.push(address.to_owned());
            }
        };

        let token = vaults.proton_access(&session, "Bots", "", page).await?;
        anyhow::ensure!(token.as_str() == "pst_abc123::KEY");
        let pages = told.lock().map(|told| told.len()).unwrap_or_default();
        anyhow::ensure!(pages == 1);
        let other = vaults.proton_access(&session, "Casa", "", |_| {}).await;
        anyhow::ensure!(other.err() == Some(VaultError::NoVault));
        Ok(())
    }
}
