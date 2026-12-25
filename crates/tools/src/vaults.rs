//! The password vaults a person sets apart for the bots, read through the program each service
//! offers for this: `op` with a service account, `bw` with the key of an account, `pass-cli` with
//! an access token. What opens a vault goes to the program in its environment, never in its
//! arguments, where the other programs of the computer could read it, and nothing a program says
//! is ever logged.

use std::{
    fmt,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anarchy_platform::{env::inherited, files, process::Tree, program};
use serde_json::Value;
use thiserror::Error;
use tokio::{io::AsyncReadExt, process::Command, sync::Mutex, time::timeout};
use zeroize::Zeroizing;

/// How long a program of a vault is given for one thing.
const PATIENCE: Duration = Duration::from_secs(60);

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
    #[error("the program of the vault is not installed")]
    Missing,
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
    /// Where the programs are looked for, instead of `PATH`.
    programs: Option<PathBuf>,
    /// One at a time: a program keeps its session in a folder, which two would spoil.
    turn: Mutex<()>,
}

impl Vaults {
    #[must_use]
    pub fn new(programs: Option<PathBuf>) -> Self {
        Self {
            programs,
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

    /// Runs the program once and returns what it said.
    async fn said(&self, opened: &Opened, args: &[&str]) -> Result<Zeroizing<String>, VaultError> {
        let named = match &self.programs {
            Some(folder) => folder.join(opened.program),
            None => PathBuf::from(opened.program),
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
                let complaint = String::from_utf8_lossy(&complaint).to_ascii_lowercase();
                return Err(if OFFLINE.iter().any(|sign| complaint.contains(sign)) {
                    VaultError::Unreachable
                } else {
                    VaultError::Refused
                });
            }
            let said = std::str::from_utf8(&said).map_err(|_| VaultError::Unreadable)?;
            Ok(Zeroizing::new(said.to_owned()))
        };
        timeout(PATIENCE, run)
            .await
            .map_err(|_| VaultError::Unreachable)?
    }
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
}
