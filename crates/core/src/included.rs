//! The AI account a server may be started with, for whoever runs one for others: an address that
//! answers as the services of both tools do, and a token. The token is read once and kept in
//! memory alone. A person has their own accounts before this one.

use std::{fs, path::Path, time::Duration};

use anarchy_engine::{AccountLimits, EngineError, FailureKind, QuotaWindow, TurnStatus};
use anarchy_store::{AccountId, Engine, Language, PersonId, Via};
use anarchy_tools::{Address, Http};
use serde::Deserialize;

use crate::{CoreError, Inner, engines::Answer, turn::Draft, vault::Secret};

/// The tools that have accounts.
const ENGINES: [Engine; 2] = [Engine::Claude, Engine::Codex];
/// As a key typed by a person.
const LONGEST_TOKEN: usize = 500;
/// A token is one short line, and a longer file is something else.
const LARGEST_FILE: u64 = 4096;
/// How long the address has to say what is left.
const LOOK: Duration = Duration::from_secs(5);
const LARGEST_ANSWER: usize = 16 * 1024;

#[derive(Debug, Clone)]
pub struct Included {
    pub(crate) address: String,
    pub(crate) token: Secret,
}

impl Included {
    /// # Errors
    ///
    /// Fails when the address may not carry a key, or the file holds no token.
    pub fn read(address: &str, token_file: &Path) -> Result<Self, CoreError> {
        let address = address.trim_end_matches('/');
        let may_carry = Address::parse(address)
            .is_ok_and(|parsed| parsed.may_carry_a_key() && !parsed.is_metadata());
        if !may_carry {
            return Err(CoreError::Invalid("this address cannot be used"));
        }
        let unreadable = CoreError::Invalid("the file of the token cannot be read");
        if !fs::metadata(token_file).is_ok_and(|file| file.len() <= LARGEST_FILE) {
            return Err(unreadable);
        }
        let token = fs::read_to_string(token_file).map_err(|_| unreadable)?;
        let token = token.trim();
        let usable = !token.is_empty()
            && token.len() <= LONGEST_TOKEN
            && token.bytes().all(|byte| byte.is_ascii_graphic());
        if !usable {
            return Err(CoreError::Invalid("this key cannot be used"));
        }
        Ok(Self {
            address: address.to_owned(),
            token: Secret::new(token.to_owned()),
        })
    }

    /// What the address says is left. `None` when it does not say.
    pub(crate) async fn limits(&self, http: &Http) -> Option<AccountLimits> {
        let address = Address::parse(&format!("{}/limits", self.address)).ok()?;
        let key = Some(self.token.expose());
        let (status, body) = http
            .look_with_key(&address, key, LARGEST_ANSWER, LOOK)
            .await?;
        (status == 200).then(|| read_limits(&body)).flatten()
    }
}

#[derive(Deserialize)]
struct Told {
    windows: Vec<Window>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    minutes: u64,
    used_percent: f64,
    resets_at: Option<u64>,
}

fn read_limits(body: &[u8]) -> Option<AccountLimits> {
    let told: Told = serde_json::from_slice(body).ok()?;
    let windows = told.windows.into_iter().map(|window| QuotaWindow {
        name: None,
        minutes: Some(window.minutes),
        used_percent: Some(window.used_percent),
        resets_at: window.resets_at,
    });
    Some(AccountLimits {
        plan: None,
        windows: windows.collect(),
    })
}

impl Inner {
    /// Puts the included account beside those of each tool, or takes it away when the server was
    /// started without one.
    pub(crate) async fn place_included(&self) -> Result<(), CoreError> {
        let name = match self.language_of(PersonId::owner()).await? {
            Language::Pt => "IA inclusa",
            Language::Es => "IA incluida",
            Language::En => "Included AI",
        };
        let kept = self.store.accounts().await?;
        for engine in ENGINES {
            let id = AccountId::included(engine);
            if self.engines.included().is_some() {
                let name = Some(name.to_owned());
                self.store.put_account(id, engine, name, None).await?;
                self.fall_back(engine).await?;
            } else if kept.iter().any(|one| one.id == id) {
                self.store.remove_account(id).await?;
            }
        }
        Ok(())
    }

    /// Puts the included account in use when the one in use has nothing to answer with: the first
    /// one, without a key and not signed in.
    pub(crate) async fn fall_back(&self, engine: Engine) -> Result<(), CoreError> {
        if self.engines.included().is_none() {
            return Ok(());
        }
        let chosen = self.store.chosen_account(engine).await?;
        if chosen.is_first() && chosen.key.is_none() && !self.probe_account(&chosen).await.signed_in
        {
            self.choose(AccountId::included(engine)).await?;
        }
        Ok(())
    }

    /// Puts an account of the person that got a way in in the place of the included one.
    pub(crate) async fn own_first(&self, engine: Engine, id: &AccountId) -> Result<(), CoreError> {
        if self.store.chosen_account(engine).await?.id.is_included() {
            self.choose(id.clone()).await?;
        }
        Ok(())
    }

    /// The tools do not say when a limit of this account comes back: its address does.
    pub(crate) async fn ask_included_at_limit(
        &self,
        via: &Via,
        answer: &Result<Answer, EngineError>,
        draft: &mut Draft<'_>,
    ) {
        let included = matches!(via, Via::Account(account) if account.id.is_included());
        let at_limit = matches!(
            answer,
            Ok(Answer { outcome, .. }) if matches!(
                &outcome.status,
                TurnStatus::Failed(failure) if failure.kind == FailureKind::QuotaExceeded
            )
        );
        let Some(account) = self.engines.included().filter(|_| included && at_limit) else {
            return;
        };
        match account.limits(&self.connectors.http).await {
            Some(limits) => {
                draft.quota = limits.windows;
                draft.quota_is_old = false;
            }
            None => tracing::warn!("the included account did not say when its limit comes back"),
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn takes_only_an_address_and_a_token_that_can_be_used() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("token");
        fs::write(&file, "one-token\n")?;

        let included = Included::read("http://10.0.0.1:4330/", &file)?;

        assert_eq!(included.address, "http://10.0.0.1:4330");
        assert_eq!(included.token.expose(), "one-token");
        assert!(!format!("{included:?}").contains("one-token"));
        for address in ["http://example.com", "http://169.254.169.254", "nowhere"] {
            assert!(Included::read(address, &file).is_err(), "{address}");
        }
        let empty = folder.path().join("empty");
        fs::write(&empty, "\n")?;
        assert!(Included::read("https://example.com", &empty).is_err());
        assert!(Included::read("https://example.com", &folder.path().join("none")).is_err());
        Ok(())
    }

    #[test]
    fn reads_the_windows_the_address_tells() -> Result<()> {
        let body = br#"{"windows": [{"minutes": 300, "usedPercent": 40.5, "resetsAt": 90},
            {"minutes": 10080, "usedPercent": 100, "resetsAt": null}]}"#;

        let limits = read_limits(body).context("not read")?;

        assert_eq!(limits.windows.len(), 2);
        assert_eq!(limits.windows[0].resets_at, Some(90));
        assert_eq!(limits.windows[1].used_percent, Some(100.0));
        assert_eq!(read_limits(b"{}"), None);
        Ok(())
    }
}
