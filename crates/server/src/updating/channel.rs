//! The file a release is told by, signed by who publishes it: `stable.json` and, beside it, the
//! signature of its exact bytes. What neither of the two keys signed is never run, so a repository
//! or an account taken over cannot make a server run something.

use std::{fs, io, path::Path};

use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;

use super::notes::{self, WhatChanged};

/// The channel of the versions that passed through who tests them first.
pub(crate) const STABLE: &str = "stable";
/// The channel of the ones still being tried.
pub(crate) const TEST: &str = "test";

/// The name of the file of a channel, under which its last good one is also kept.
pub(crate) fn file(channel: &str) -> String {
    format!("{channel}.json")
}

/// What comes before the key in a public key as `openssl pkey -pubout` writes it (RFC 8410).
const ED25519_PUBLIC: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];
/// Far more than any package weighs.
const LARGEST_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Key([u8; 32]);

/// The public keys of a list: one a line, the middle line of what `openssl pkey -pubout` writes.
/// Lines that begin with `#` only say something.
pub(crate) fn keys(list: &str) -> Result<Vec<Key>> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let written = STANDARD
                .decode(line)
                .context("a key of releases that cannot be read")?;
            let key = written.strip_prefix(&ED25519_PUBLIC);
            let key = key.and_then(|key| <[u8; 32]>::try_from(key).ok());
            key.map(Key)
                .context("a key of releases that is not Ed25519")
        })
        .collect()
}

#[derive(Debug, Deserialize)]
pub(crate) struct Channel {
    channel: String,
    version: String,
    /// Only grows, so that an older file is not taken again for the newest.
    pub(crate) serial: u64,
    /// Of the servers, how many in a hundred are to take it on their own.
    share: u8,
    /// Versions not to be taken.
    pub(crate) stopped: Vec<String>,
    packages: Vec<Package>,
    #[serde(default, deserialize_with = "notes::read")]
    changes: WhatChanged,
}

#[derive(Debug, Deserialize)]
struct Package {
    name: String,
    size: u64,
    sha256: String,
}

/// A package to change to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) version: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
    /// Of the servers, how many in a hundred are to take it on their own.
    pub(crate) share: u8,
}

/// Whether one of `keys` signed exactly these bytes.
pub(crate) fn signed_by(keys: &[Key], bytes: &[u8], signature: &[u8]) -> bool {
    keys.iter().any(|key| {
        let key = UnparsedPublicKey::new(&ED25519, key.0);
        key.verify(bytes, signature).is_ok()
    })
}

/// A file that one of `keys` signed and that says what such a file of `channel` says.
pub(crate) fn signed(
    bytes: &[u8],
    signature: &[u8],
    keys: &[Key],
    channel: &str,
) -> Option<Channel> {
    let by_one = signed_by(keys, bytes, signature);
    let told: Channel = by_one.then(|| serde_json::from_slice(bytes).ok())??;
    (told.channel == channel && told.share <= 100).then_some(told)
}

impl Channel {
    /// The channel it says it is of.
    pub(crate) fn name(&self) -> &str {
        &self.channel
    }

    /// Whether this file names a later version than `other` does.
    pub(crate) fn passes(&self, other: &Channel) -> bool {
        is_newer(&self.version, &other.version)
    }

    /// What changed, when the file is of `version`.
    pub(crate) fn changes_of(&self, version: &str) -> Option<&WhatChanged> {
        (self.version == version && !self.changes.is_empty()).then_some(&self.changes)
    }

    /// The words on what changed in the newest release of the file.
    pub(crate) fn changes(&self) -> &WhatChanged {
        &self.changes
    }

    /// The version the file is of, unless it says that one is not to be taken.
    pub(crate) fn takes(&self, version: &str) -> bool {
        self.version == version && !self.stopped.iter().any(|one| one == version)
    }

    /// The package `name` of the file's version, when the release has it. An error when what it
    /// says of it cannot be.
    pub(crate) fn package(&self, name: &str) -> Result<Option<Offer>, Impossible> {
        let Some(package) = self.packages.iter().find(|package| package.name == name) else {
            return Ok(None);
        };
        let sum = &package.sha256;
        let written = sum.len() == 64 && sum.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !written || package.size > LARGEST_PACKAGE {
            return Err(Impossible);
        }
        Ok(Some(Offer {
            version: self.version.clone(),
            bytes: package.size,
            sha256: sum.to_ascii_lowercase(),
            share: self.share,
        }))
    }

    /// The package `name` of a version that is newer than `current` and was not stopped, when the
    /// release has one of this computer. An error when what it says of it cannot be.
    pub(crate) fn offer(&self, current: &str, name: &str) -> Result<Option<Offer>, Impossible> {
        if !is_newer(&self.version, current) || self.stopped.contains(&self.version) {
            return Ok(None);
        }
        self.package(name)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Impossible;

/// The number of the last good file of a channel, kept in `folder`; 0 before the first.
pub(crate) fn seen(folder: &Path, channel: &str) -> u64 {
    let kept = fs::read(folder.join(file(channel))).ok();
    let kept = kept.and_then(|bytes| serde_json::from_slice::<Channel>(&bytes).ok());
    kept.map_or(0, |kept| kept.serial)
}

/// Keeps a good file and its signature, whole or not at all.
pub(crate) fn keep(folder: &Path, channel: &str, bytes: &[u8], signature: &[u8]) -> io::Result<()> {
    let name = file(channel);
    for (name, content) in [(format!("{name}.sig"), signature), (name.clone(), bytes)] {
        super::write_whole(&folder.join(name), content)?;
    }
    Ok(())
}

/// `1.2.3` against `1.2.0`. What is not three numbers is never newer.
pub(crate) fn is_newer(found: &str, ours: &str) -> bool {
    let numbers = |version: &str| {
        let mut parts = version.split('.').map(|part| part.parse::<u64>().ok());
        let numbers = (parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(numbers)
    };
    match (numbers(found), numbers(ours)) {
        (Some(found), Some(ours)) => found > ours,
        _ => false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use anyhow::anyhow;
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };

    use super::*;

    /// A pair made for one test, and the line of its public key.
    pub(crate) fn pair() -> Result<(Ed25519KeyPair, String)> {
        let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| anyhow!("no key was made"))?;
        let pair = Ed25519KeyPair::from_pkcs8(made.as_ref()).map_err(|_| anyhow!("no pair"))?;
        let written = [&ED25519_PUBLIC[..], pair.public_key().as_ref()].concat();
        Ok((pair, STANDARD.encode(written)))
    }

    fn told(channel: &str, version: &str, share: u8) -> Vec<u8> {
        let sum = "ab".repeat(32);
        format!(
            r#"{{"channel":"{channel}","version":"{version}","contract":1,"date":"2027-01-01",
            "serial":7,"share":{share},"stopped":["3.0.0"],"changes":{{"pt":"a","en":"b"}},
            "packages":[{{"name":"one.tar.gz","size":3,"sha256":"{sum}"}},
            {{"name":"odd.tar.gz","size":3,"sha256":"abc"}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn only_what_the_main_or_the_spare_key_signed_is_read() -> Result<()> {
        let (main, main_line) = pair()?;
        let (spare, spare_line) = pair()?;
        let (other, _) = pair()?;
        let keys = keys(&format!("# main\n{main_line}\n\n# spare\n{spare_line}\n"))?;
        let file = told("stable", "2.0.0", 100);

        for good in [&main, &spare] {
            let read = signed(&file, good.sign(&file).as_ref(), &keys, STABLE);
            let read = read.context("refused")?;
            assert_eq!(read.serial, 7);
        }
        let signature = main.sign(&file);
        let mut changed = file.clone();
        changed[file.len() / 2] ^= 1;
        let cut = &file[..file.len() / 2];
        for (file, signature) in [
            (&file[..], other.sign(&file)),
            (&changed, signature),
            (cut, main.sign(&file)),
        ] {
            assert!(signed(file, signature.as_ref(), &keys, STABLE).is_none());
        }
        assert!(signed(&file, b"", &keys, STABLE).is_none());
        assert!(signed(&file, main.sign(&file).as_ref(), &[], STABLE).is_none());
        Ok(())
    }

    /// Signed once with `release/sign.sh` by a key then thrown away: the program reads what the
    /// tool of the owner writes.
    #[test]
    fn reads_what_the_tool_of_the_owner_signs() -> Result<()> {
        let keys = keys("MCowBQYDK2VwAyEAwCaKlXXJK/qZehiDhZVJ/Z5zEQn2muOEzm21OhlNjQg=")?;
        let file = br#"{"channel":"stable","version":"9.9.9","serial":1798135952,"share":100,"stopped":[],"changes":{"pt":"Exemplo","en":"Example"},"packages":[]}"#;
        let signature = STANDARD.decode("aWplz2wXr54sc0tLTP0jHiC2jrgi6hcQxcNPZbUrdgbBVUhsc8VruSclguE8hj5tKVVclvuG43i3icDnjpIcBw==")?;

        let read = signed(file, &signature, &keys, STABLE).context("refused")?;

        assert_eq!(read.serial, 1_798_135_952);
        Ok(())
    }

    #[test]
    fn a_signed_file_of_another_channel_or_an_impossible_share_is_not_read() -> Result<()> {
        let (main, line) = pair()?;
        let keys = keys(&line)?;

        for file in [told("test", "2.0.0", 100), told("stable", "2.0.0", 101)] {
            assert!(signed(&file, main.sign(&file).as_ref(), &keys, STABLE).is_none());
        }
        let file = told("test", "2.0.0", 100);
        assert!(signed(&file, main.sign(&file).as_ref(), &keys, TEST).is_some());
        Ok(())
    }

    #[test]
    fn offers_only_a_newer_version_that_was_not_stopped() -> Result<()> {
        let read = |version| serde_json::from_slice::<Channel>(&told("stable", version, 10));
        let newer = read("2.0.0")?;

        let offer = newer.offer("1.9.9", "one.tar.gz");
        assert_eq!(
            offer.map(|offer| offer.map(|offer| offer.bytes)),
            Ok(Some(3))
        );
        for current in ["2.0.0", "2.0.1"] {
            assert_eq!(newer.offer(current, "one.tar.gz"), Ok(None));
        }
        assert_eq!(newer.offer("1.0.0", "other-computer.tar.gz"), Ok(None));
        assert_eq!(newer.offer("1.0.0", "odd.tar.gz"), Err(Impossible));
        assert_eq!(read("3.0.0")?.offer("1.0.0", "one.tar.gz"), Ok(None));
        Ok(())
    }

    #[test]
    fn only_a_later_version_is_newer() {
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("0.0.10", "0.0.9"));
        assert!(!is_newer("0.0.0", "0.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("1.0", "0.9.0"));
        assert!(!is_newer("1.0.0-beta", "0.9.0"));
    }

    #[test]
    fn the_number_of_the_last_good_file_is_kept() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("update");
        assert_eq!(seen(&folder, STABLE), 0);

        keep(&folder, STABLE, &told("stable", "2.0.0", 100), b"signature")?;

        assert_eq!(seen(&folder, STABLE), 7);
        // Each channel counts its own.
        assert_eq!(seen(&folder, TEST), 0);
        Ok(())
    }
}
