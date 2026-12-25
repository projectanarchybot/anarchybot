//! The list of the store a release carries, signed with a key of its own. It is asked for once a
//! day, at an hour of this server's own and with nothing of who asks, and only one that is whole,
//! well signed, of a shape that is known and later than the one there is takes its place.

use std::{fs, path::Path};

use anarchy_core::{Core, StoreList, now};
use anarchy_tools::{DownloadError, Http, read};

use super::{
    LONGEST_SIGNATURE, VERSION,
    channel::{self, Key},
    write_whole,
};
use crate::App;

/// The public keys that sign it, apart from those of the releases.
pub(super) const KEYS: &str = include_str!("../../list-keys.txt");
const FILE: &str = "store-list.json";
const SIGNATURE: &str = "store-list.json.sig";
/// Far more than a list of the store takes.
const LONGEST: usize = 2 * 1024 * 1024;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// A list that may take the place of the one with the number `seen`, when `signature` is of one
/// of `keys` over exactly `bytes`. `Ok(None)` when it is not later than that one.
fn taken(
    bytes: &[u8],
    signature: &[u8],
    keys: &[Key],
    seen: u64,
) -> Result<Option<StoreList>, DownloadError> {
    if !channel::signed_by(keys, bytes, signature) {
        return Err(DownloadError::Checksum);
    }
    let list = StoreList::read(bytes).ok_or(DownloadError::Checksum)?;
    Ok((list.serial() > seen).then_some(list))
}

/// Whether a list is of this version or a later one. One made for an older program would say of
/// its services what they were before.
fn applies(list: &StoreList) -> bool {
    list.version() == VERSION || channel::is_newer(list.version(), VERSION)
}

/// The number of the last good list, kept in `folder`; 0 before the first.
fn seen(folder: &Path) -> u64 {
    let kept = fs::read(folder.join(FILE)).ok();
    let kept = kept.and_then(|bytes| StoreList::read(&bytes));
    kept.map_or(0, |list| list.serial())
}

/// Takes the list kept from before, if it is still good: its signature is looked at again.
pub(crate) fn kept(folder: &Path, keys: &[Key], core: &Core) {
    let found = fs::read(folder.join(FILE))
        .ok()
        .zip(fs::read(folder.join(SIGNATURE)).ok());
    let list =
        found.and_then(|(bytes, signature)| taken(&bytes, &signature, keys, 0).ok().flatten());
    if let Some(list) = list.filter(applies) {
        core.take_store_list(&list);
    }
}

impl App {
    /// Asks for the list of the latest release and takes it when it is good.
    pub(super) async fn look_for_store_list(&self) -> Result<(), DownloadError> {
        let program = &self.program;
        if program.list_keys.is_empty() {
            return Ok(());
        }
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let address = format!("{}/latest/download/{FILE}", program.releases);
        let bytes = match read(&http, &address, LONGEST).await {
            Err(DownloadError::Missing) => return Ok(()),
            bytes => bytes?,
        };
        let address = format!("{address}.sig");
        let signature = match read(&http, &address, LONGEST_SIGNATURE).await {
            Err(DownloadError::Missing) => return Err(DownloadError::Checksum),
            signature => signature?,
        };
        let folder = &program.folder;
        let Some(list) = taken(&bytes, &signature, &program.list_keys, seen(folder))? else {
            return Ok(());
        };
        for (name, content) in [(SIGNATURE, &signature), (FILE, &bytes)] {
            write_whole(&folder.join(name), content).map_err(DownloadError::Write)?;
        }
        if applies(&list) {
            self.core.take_store_list(&list);
        }
        Ok(())
    }

    /// The same, logged and no more: without it the store goes on with what it has.
    pub(super) async fn refresh_store_list(&self) {
        if let Err(error) = self.look_for_store_list().await {
            tracing::warn!(%error, "could not take the list of the store");
        }
    }

    /// Once a day, at the hour this server drew for itself the first time.
    pub(super) async fn refresh_store_list_when_due(&self) {
        if self.program.list_keys.is_empty() {
            return;
        }
        let at = now();
        let due = self.program.kept.change(|kept| {
            let next = *kept.store_at.get_or_insert_with(|| {
                at + getrandom::u32().map_or(0, |number| i64::from(number) % DAY)
            });
            let due = at >= next;
            if due {
                kept.store_at = Some(at + DAY);
            }
            due
        });
        if due {
            self.refresh_store_list().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use ring::signature::Ed25519KeyPair;

    use super::{
        super::channel::{keys, tests::pair},
        *,
    };

    fn list(serial: u64, format: u32) -> Vec<u8> {
        format!(
            r#"{{"list":"store","format":{format},"version":"{VERSION}","serial":{serial},
            "services":[{{"key":"one","name":"One","address":"https://one.example/mcp",
            "enters":"open","subject":"work","site":"https://one.example"}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn only_a_whole_later_list_signed_by_its_own_key_is_taken() -> Result<()> {
        let (main, line): (Ed25519KeyPair, String) = pair()?;
        let (other, _) = pair()?;
        let keys = keys(&line)?;
        let file = list(7, 1);
        let signature = main.sign(&file);

        let good = taken(&file, signature.as_ref(), &keys, 6)?;
        let good = good.context("refused")?;
        assert!(good.serial() == 7 && applies(&good));
        for seen in [7, 8] {
            assert!(taken(&file, signature.as_ref(), &keys, seen)?.is_none());
        }
        let half = &file[..file.len() / 2];
        let unknown = list(7, 2);
        for (bytes, signature) in [
            (&file[..], other.sign(&file)),
            (half, signature),
            (half, main.sign(half)),
            (&unknown, main.sign(&unknown)),
        ] {
            assert!(taken(bytes, signature.as_ref(), &keys, 0).is_err());
        }
        assert!(taken(&file, main.sign(&file).as_ref(), &[], 0).is_err());
        Ok(())
    }

    #[test]
    fn the_number_of_the_kept_list_is_read() -> Result<()> {
        let temp = tempfile::tempdir()?;
        assert_eq!(seen(temp.path()), 0);

        fs::write(temp.path().join(FILE), list(9, 1))?;

        assert_eq!(seen(temp.path()), 9);
        Ok(())
    }

    #[test]
    fn no_key_signs_both_the_releases_and_the_list() {
        let lines = |file: &'static str| {
            file.lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .collect::<Vec<_>>()
        };
        let releases = lines(super::super::KEYS);
        assert!(lines(KEYS).iter().all(|key| !releases.contains(key)));
    }
}
