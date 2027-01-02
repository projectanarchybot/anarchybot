//! Where the copy of the backup is sent too. What proves who asks there and what the copies are
//! locked with are sealed by the vault, whose key never goes into a copy.

use anarchy_store::{Elsewhere, Peered, PlaceKind, Sealed};
use anarchy_tools::{Address, PlaceError, StorageService, find_bucket};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Core, CoreError, notices::Happened, vault::Secret};

const SECRET: &str = "elsewhere:secret";
const LOCKED_WITH: &str = "elsewhere:locked";
const KEPT_FOR: &str = "elsewhere:kept";
const LONGEST: usize = 400;
/// What a service that speaks S3 takes when it is told no other.
const REGION: &str = "us-east-1";

/// How it stands, as the screen is told.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopiesState {
    pub sends: bool,
    pub kind: PlaceKind,
    pub address: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub region: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub access_key: String,
    /// When the last copy was kept there, and its size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_bytes: Option<u64>,
    pub failed: bool,
    /// Copies of another server are taken here.
    pub takes: bool,
    /// What the person calls the server of the account the copies go to.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub server: String,
    /// And the one whose copies are kept here.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub keeps: String,
}

/// The bucket the person says to send copies to. What is absent stays as it is kept, which only
/// holds for the same place.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendCopies {
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub access_key: String,
    pub secret: Option<Secret>,
    /// What the copies are locked with.
    pub locked_with: Option<Secret>,
    /// A service known by its name, which stands for the address and the region.
    #[serde(default)]
    pub service: Option<StorageService>,
}

/// Where to send, with the secrets open.
#[derive(Debug)]
pub struct CopyPlace {
    pub kind: PlaceKind,
    pub address: String,
    pub region: String,
    pub access_key: String,
    pub secret: Secret,
    pub locked_with: Secret,
    /// The server of the account this one is, when it was chosen by its name.
    pub peer: Option<Peered>,
}

/// The address as it is kept, when a key may be sent there: of another server the place alone, and
/// of a bucket the endpoint with the bucket after it.
///
/// # Errors
///
/// Fails when the address cannot be used.
pub fn copy_address(kind: PlaceKind, written: &str) -> Result<Address, CoreError> {
    const WRONG: CoreError = CoreError::Invalid("this address cannot be used");
    let written = written.trim().trim_end_matches('/');
    let written = if written.contains("://") {
        written.to_owned()
    } else {
        format!("https://{written}")
    };
    if written.len() > LONGEST || written.contains(['?', '#']) {
        return Err(WRONG);
    }
    let address = Address::parse(&written).map_err(|_| WRONG)?;
    let has_bucket = address.path() != "/";
    let right = has_bucket == (kind == PlaceKind::Bucket);
    if right && address.may_carry_a_key() && !address.is_metadata() {
        Ok(address)
    } else {
        Err(WRONG)
    }
}

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn copies_state(&self) -> Result<CopiesState, CoreError> {
        let kept = self.inner.store.elsewhere().await?;
        Ok(CopiesState {
            sends: kept.sends,
            kind: kept.kind,
            address: kept.address,
            region: kept.region,
            access_key: kept.access_key,
            sent_at: kept.sent_at,
            sent_bytes: kept.sent_bytes,
            failed: kept.failed,
            takes: kept.takes,
            server: match kept.kind {
                PlaceKind::Server => kept.to.label,
                PlaceKind::Bucket => String::new(),
            },
            keeps: kept.from.label,
        })
    }

    /// Sends copies to a bucket from now on.
    ///
    /// # Errors
    ///
    /// Fails when the address cannot be used, or a key is missing.
    pub async fn send_copies(&self, to: SendCopies) -> Result<(), CoreError> {
        const TYPE_AGAIN: CoreError = CoreError::Invalid("type the key of this place");
        let to = match to.service {
            Some(service) => self.at_service(service, to).await?,
            None => to,
        };
        let address = copy_address(PlaceKind::Bucket, &to.address)?.text();
        let address = address.trim_end_matches('/').to_owned();
        let vault = self.inner.accounts.vault()?;
        let seal = |id: &str, secret: &Secret| -> Result<Sealed, CoreError> {
            let typed = secret.expose().trim();
            if typed.is_empty() || typed.len() > LONGEST {
                return Err(TYPE_AGAIN);
            }
            vault.seal(id, &Secret::new(typed.to_owned()))
        };
        let kept = self.inner.store.elsewhere().await?;
        // A key is only ever sent to the place it was typed for.
        let same = kept.kind == PlaceKind::Bucket
            && kept.address == address
            && kept.access_key == to.access_key.trim();
        // A backup restored on a new machine brings what only the vault of the old one opens.
        let opens = |id: &str, sealed: &Sealed| vault.unseal(id, sealed).is_ok();
        let secret = match &to.secret {
            Some(typed) => seal(SECRET, typed)?,
            None => kept
                .secret
                .filter(|one| same && opens(SECRET, one))
                .ok_or(TYPE_AGAIN)?,
        };
        let locked_with = match &to.locked_with {
            Some(typed) => seal(LOCKED_WITH, typed)?,
            None => kept
                .locked_with
                .filter(|one| opens(LOCKED_WITH, one))
                .ok_or(CoreError::Invalid("keep the key of the copies first"))?,
        };
        let region = to.region.trim();
        let region = if region.is_empty() { REGION } else { region };
        let access_key = to.access_key.trim();
        let plain = |text: &str| {
            !text.is_empty()
                && text.len() <= LONGEST
                && text.bytes().all(|byte| byte.is_ascii_graphic())
        };
        if !plain(region) || !plain(access_key) {
            return Err(TYPE_AGAIN);
        }
        let place = Elsewhere {
            sends: true,
            kind: PlaceKind::Bucket,
            address,
            region: region.to_owned(),
            access_key: access_key.to_owned(),
            secret: Some(secret),
            locked_with: Some(locked_with),
            ..Elsewhere::default()
        };
        Ok(self.inner.store.set_elsewhere(place).await?)
    }

    /// Where the copies go at a storage service, found out with the keys alone.
    async fn at_service(
        &self,
        service: StorageService,
        mut to: SendCopies,
    ) -> Result<SendCopies, CoreError> {
        const REFUSED: CoreError = CoreError::Invalid("the storage service did not take the keys");
        let access_key = to.access_key.trim();
        let secret = to.secret.as_ref().map(|typed| typed.expose().trim());
        let secret = secret.filter(|typed| !typed.is_empty()).ok_or(REFUSED)?;
        let region = service.entry_region(access_key).ok_or(REFUSED)?;
        let address = Address::parse(&service.endpoint(region)).map_err(|_| REFUSED)?;
        let found = find_bucket(
            self.inner.connectors.http.clone(),
            &address,
            region,
            access_key,
            Zeroizing::new(secret.to_owned()),
        );
        let (bucket, region) = found.await.map_err(|error| match error {
            PlaceError::Unreachable => CoreError::Offline,
            _ => REFUSED,
        })?;
        to.address = format!("{}/{bucket}", service.endpoint(&region));
        to.region = region;
        Ok(to)
    }

    /// The server of the account copies were last sent to.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn copies_server(&self) -> Result<Peered, CoreError> {
        Ok(self.inner.store.elsewhere().await?.to)
    }

    /// The key the server of the account called `name` showed the first time, if it ever did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn copies_server_key(&self, name: &str) -> Result<Option<String>, CoreError> {
        Ok(self.inner.store.copy_server_key(name.to_owned()).await?)
    }

    /// Takes `key` as that of the server called `name` from now on, as its owner said.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn confirm_copies_server(&self, name: &str, key: &str) -> Result<(), CoreError> {
        let (name, key) = (name.to_owned(), key.to_owned());
        Ok(self.inner.store.confirm_copy_server(name, key).await?)
    }

    /// Sends copies to a server of the account that agreed to keep them, locked with `key`.
    ///
    /// # Errors
    ///
    /// Fails when the keys cannot be sealed or the database cannot be written.
    pub async fn send_copies_to_server(
        &self,
        to: Peered,
        address: String,
        secret: Secret,
        key: &Secret,
    ) -> Result<(), CoreError> {
        let vault = self.inner.accounts.vault()?;
        let place = Elsewhere {
            sends: true,
            kind: PlaceKind::Server,
            address,
            secret: Some(vault.seal(SECRET, &secret)?),
            locked_with: Some(vault.seal(LOCKED_WITH, key)?),
            to,
            ..Elsewhere::default()
        };
        Ok(self.inner.store.set_elsewhere(place).await?)
    }

    /// Keeps the copies of another server of the account, which asks with the key of `hash`, and
    /// what they are locked with, so that both keep it.
    ///
    /// # Errors
    ///
    /// Fails when the copies of another are kept already, or nothing can be written.
    pub async fn keep_copies_of(
        &self,
        from: Peered,
        key: &Secret,
        hash: Vec<u8>,
    ) -> Result<(), CoreError> {
        let locked = self.inner.accounts.vault()?.seal(KEPT_FOR, key)?;
        match self.inner.store.keep_copies_of(from, locked, hash).await? {
            true => Ok(()),
            false => Err(CoreError::Busy),
        }
    }

    /// The server of the account whose copies are kept here.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn copies_sender(&self) -> Result<Peered, CoreError> {
        Ok(self.inner.store.elsewhere().await?.from)
    }

    /// The server `new` takes the place of the one of the key `old` as whose copies are kept here.
    ///
    /// # Errors
    ///
    /// Fails when those of `old` are no longer kept, or nothing can be written.
    pub async fn replace_copies_sender(&self, old: String, new: Peered) -> Result<(), CoreError> {
        match self.inner.store.replace_copies_of(old, new).await? {
            true => Ok(()),
            false => Err(CoreError::Busy),
        }
    }

    /// Tells the owner that copies now go between this server and `other`.
    pub fn copies_agreed(&self, other: String, kept_here: bool) {
        self.inner
            .notices
            .happened(Happened::CopiesAgreed { other, kept_here });
    }

    /// What the copies are locked with: of this server, or of the one whose copies are kept here.
    /// None when there is none, or it was sealed on another machine.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn copies_key(&self, kept_here: bool) -> Result<Option<Secret>, CoreError> {
        let kept = self.inner.store.elsewhere().await?;
        let (id, sealed) = match kept_here {
            true => (KEPT_FOR, kept.from_locked),
            false => (LOCKED_WITH, kept.locked_with),
        };
        let vault = self.inner.accounts.vault()?;
        Ok(sealed.and_then(|sealed| vault.unseal(id, &sealed).ok()))
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_copies(&self) -> Result<(), CoreError> {
        Ok(self.inner.store.stop_elsewhere().await?)
    }

    /// Where copies are to be sent, when they are.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read, or what was sealed cannot be opened.
    pub async fn copy_place(&self) -> Result<Option<CopyPlace>, CoreError> {
        let kept = self.inner.store.elsewhere().await?;
        let (true, Some(secret), Some(locked_with)) = (kept.sends, kept.secret, kept.locked_with)
        else {
            return Ok(None);
        };
        let vault = self.inner.accounts.vault()?;
        let peer = (kept.kind == PlaceKind::Server && !kept.to.label.is_empty()).then_some(kept.to);
        Ok(Some(CopyPlace {
            peer,
            kind: kept.kind,
            address: kept.address,
            region: kept.region,
            access_key: kept.access_key,
            secret: vault.unseal(SECRET, &secret)?,
            locked_with: vault.unseal(LOCKED_WITH, &locked_with)?,
        }))
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn copies_sent(&self, sent: Option<(i64, u64)>) -> Result<(), CoreError> {
        Ok(self.inner.store.elsewhere_sent(sent).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_taking_copies(&self) -> Result<(), CoreError> {
        Ok(self.inner.store.stop_taking_copies().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn takes_copies_with(&self, hash: Vec<u8>) -> Result<bool, CoreError> {
        Ok(self.inner.store.takes_copies_with(hash).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_only_goes_encrypted_or_within_the_house() {
        for (kind, written, taken) in [
            (PlaceKind::Server, "other.example.com", true),
            (PlaceKind::Server, "http://192.168.0.9:4317/", true),
            (PlaceKind::Server, "http://other.example.com", false),
            (PlaceKind::Server, "https://other.example.com/path", false),
            (PlaceKind::Bucket, "https://s3.example.com/copies", true),
            (PlaceKind::Bucket, "https://s3.example.com", false),
            (PlaceKind::Bucket, "http://s3.example.com/copies", false),
            (PlaceKind::Bucket, "https://s3.example.com/c?x=1", false),
            (PlaceKind::Server, "http://169.254.169.254", false),
        ] {
            assert_eq!(copy_address(kind, written).is_ok(), taken, "{written}");
        }
    }
}
