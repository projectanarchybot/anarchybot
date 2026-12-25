//! What the public records of certificates show of the name of this computer. A certificate it did
//! not ask for is how whoever holds the domain or the bridge could pretend to be it.

use std::{collections::HashSet, fs, path::Path, sync::Arc, time::Duration};

use anarchy_core::now;
use anarchy_tools::{Address, Http};
use anyhow::Context;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use super::{Watched, chance, changed};
use crate::{App, https};

const KEPT: &str = "watch.json";
/// Reads that keep failing for this many times the wait between them are said, quietly.
const STALE: u32 = 12;
const PATIENCE: Duration = Duration::from_secs(30);
/// Of one page of the answer.
const LARGEST: usize = 512 * 1024;
/// Far more than what a name has certificates for at once.
const PAGES: usize = 16;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    name: String,
    /// The last time the records were read whole, or when watching began, in seconds since 1970.
    read: i64,
    /// The keys of certificates of the name that are not ours, while those last.
    strange: Vec<Strange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Strange {
    key: String,
    until: i64,
}

/// One certificate, as the search writes it.
#[derive(Deserialize)]
struct Written {
    id: String,
    pubkey_sha256: String,
    not_after: String,
}

impl Record {
    /// What was kept of `name`, or a new record that begins now.
    fn kept(folder: &Path, name: &str, time: i64) -> Self {
        let kept = fs::read(folder.join(KEPT)).ok();
        let kept = kept.and_then(|text| serde_json::from_slice::<Self>(&text).ok());
        let mut record = kept.filter(|one| one.name == name).unwrap_or_else(|| Self {
            name: name.to_owned(),
            read: time,
            strange: Vec::new(),
        });
        record.strange.retain(|one| time < one.until);
        record
    }

    fn keep(&self, folder: &Path) {
        let kept = serde_json::to_vec(self)
            .context("not written")
            .and_then(|text| https::keep(folder, KEPT, &text));
        if let Err(error) = kept {
            tracing::warn!(%error, "could not keep what the records show");
        }
    }

    /// Takes what was read, at `time`. `true` when a key that is not ours was not known yet.
    fn take(&mut self, read: Vec<Strange>, ours: &HashSet<String>, time: i64) -> bool {
        self.read = time;
        self.strange.retain(|one| time < one.until);
        let mut news = false;
        let foreign = read.into_iter().filter(|one| !ours.contains(&one.key));
        for one in foreign.filter(|one| time < one.until) {
            match self.strange.iter_mut().find(|held| held.key == one.key) {
                Some(held) => held.until = held.until.max(one.until),
                None => {
                    self.strange.push(one);
                    news = true;
                }
            }
        }
        news
    }
}

/// The certificates the records have for `name`, wildcards that cover it included. `None` when
/// they could not be read whole.
async fn read(http: &Http, log: &str, name: &str) -> Option<Vec<Strange>> {
    let mut all = Vec::new();
    let mut after = String::new();
    for _ in 0..PAGES {
        let asked = format!("{log}?domain={name}&match_wildcards=true{after}");
        let address = Address::parse(&asked).ok()?;
        let Some((200, page)) = http.look(&address, LARGEST, PATIENCE).await else {
            return None;
        };
        let page: Vec<Written> = serde_json::from_slice(&page).ok()?;
        let Some(last) = page.last() else {
            break;
        };
        // It goes in the next address as it came.
        if !last.id.bytes().all(|mark| mark.is_ascii_alphanumeric()) {
            return None;
        }
        after = format!("&after={}", last.id);
        for one in page {
            let until = one.not_after.parse::<Timestamp>().ok()?.as_second();
            let key = one.pubkey_sha256.to_ascii_lowercase();
            all.push(Strange { key, until });
        }
    }
    Some(all)
}

/// Has the screens told how the name stands.
fn tell(app: &App, record: &Record, unchecked: bool) {
    let watched = Watched {
        strange: !record.strange.is_empty(),
        unchecked,
    };
    if app.anywhere.watched(&record.name, watched) {
        changed(app);
    }
}

/// Reads the records of `name` a few times a day, at `log`, until dropped.
pub(super) async fn run(app: Arc<App>, name: String, log: String, every: Duration, http: Http) {
    let folder = &app.anywhere.folder;
    let mut record = Record::kept(folder, &name, now() / 1000);
    record.keep(folder);
    tell(&app, &record, false);
    // Homes started together do not all ask together.
    sleep(chance(every / 6)).await;
    loop {
        let listed = read(&http, &log, &name).await;
        let time = now() / 1000;
        // Our keys are read after the records, so that one asked for meanwhile counts.
        let found = listed.and_then(|listed| {
            let ours = https::recorded_keys(folder)
                .inspect_err(|error| tracing::warn!(%error, "the records cannot be judged"));
            Some((listed, ours.ok()?))
        });
        let unchecked = match found {
            Some((listed, ours)) => {
                if record.take(listed, &ours, time) {
                    tracing::warn!(name, "a certificate of this name was asked for by another");
                    app.core.another_may_pretend();
                }
                record.keep(folder);
                false
            }
            None => {
                let since = Duration::from_secs(u64::try_from(time - record.read).unwrap_or(0));
                since > every * STALE
            }
        };
        tell(&app, &record, unchecked);
        sleep(every / 2 + chance(every)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certificate(key: &str, until: i64) -> Strange {
        Strange {
            key: key.to_owned(),
            until,
        }
    }

    #[test]
    fn a_key_of_ours_is_never_strange_and_another_is_news_only_once() {
        let ours = HashSet::from(["old".to_owned(), "new".to_owned()]);
        let mut record = Record::default();
        // A renewal leaves both of them in the records.
        let renewed = vec![certificate("old", 100), certificate("new", 200)];
        assert!(!record.take(renewed, &ours, 10));
        assert!(record.strange.is_empty());

        assert!(record.take(vec![certificate("other", 100)], &ours, 20));
        assert!(!record.take(vec![certificate("other", 150)], &ours, 30));
        // Gone from the answer, it is held while it lasts.
        assert!(!record.take(Vec::new(), &ours, 40));
        assert_eq!(record.strange.len(), 1);
        assert!(!record.take(vec![certificate("late", 40)], &ours, 160));
        assert!(record.strange.is_empty(), "over");
    }
}
