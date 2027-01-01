//! A locked copy at its place: sent in parts, at a bounded speed, read back before it counts, and
//! fetched again.
//!
//! A copy is the objects `<stamp>/00000`, `<stamp>/00001`… and `<stamp>/done`, which is written
//! last and says what the parts make together.

use std::{collections::BTreeSet, io::SeekFrom, path::Path, time::Duration};

use anarchy_tools::{Kept, Place, PlaceError};
use anyhow::{Context as _, Result, bail, ensure};
use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::{
    fs::File,
    io::{AsyncReadExt as _, AsyncSeekExt as _, AsyncWriteExt as _},
    time::{Instant, sleep, sleep_until},
};

use crate::access;

/// What one object holds, which is also about what is held in memory.
pub(super) const PART: usize = 4 * 1024 * 1024;
/// Bytes a second, so that sending does not get in the way of the rest.
const PACE: u64 = 8 * 1024 * 1024;
/// Copies kept at the place.
const KEPT: usize = 7;
const TRIES: u32 = 4;
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// The object that says a copy is whole.
pub(super) const DONE: &str = "done";
const LONGEST_DONE: usize = 4096;
/// More than any copy of one person has: 4 TB.
const MOST_PARTS: u32 = 1_000_000;

#[derive(Debug, Serialize, Deserialize)]
struct Done {
    parts: u32,
    bytes: u64,
    sha256: String,
}

fn part_name(stamp: &str, number: u32) -> String {
    format!("{stamp}/{number:05}")
}

/// Sends the locked copy of `stamp`, and returns its size. When `fresh`, what the place has of
/// this stamp is of another locking and goes first; otherwise the parts it has are not sent again.
pub(super) async fn send(place: &Place, locked: &Path, stamp: &str, fresh: bool) -> Result<u64> {
    let mut there = patiently(|| place.list()).await?;
    if fresh {
        let under = format!("{stamp}/");
        for old in there.iter().filter(|old| old.name.starts_with(&under)) {
            patiently(|| place.delete(&old.name)).await?;
        }
        there.clear();
    }
    let mut file = File::open(locked).await?;
    let mut whole = Sha256::new();
    let mut bytes = 0;
    let mut parts = 0;
    loop {
        let part = next_part(&mut file).await?;
        if part.is_empty() {
            break;
        }
        whole.update(&part);
        bytes += part.len() as u64;
        let name = part_name(stamp, parts);
        let kept = |one: &Kept| one.name == name && one.bytes == part.len() as u64;
        if !there.iter().any(kept) {
            paced(part.len(), patiently(|| place.put(&name, part.clone()))).await?;
        }
        parts += 1;
    }
    // Read back before it counts.
    file.seek(SeekFrom::Start(0)).await?;
    for number in 0..parts {
        let part = next_part(&mut file).await?;
        let name = part_name(stamp, number);
        let back = paced(part.len(), patiently(|| place.get(&name, PART))).await?;
        if back != part {
            patiently(|| place.delete(&name)).await?;
            bail!("what was read back is not what was sent");
        }
    }
    let done = Done {
        parts,
        bytes,
        sha256: access::hex(&whole.finalize()),
    };
    let done = Bytes::from(serde_json::to_vec(&done)?);
    let name = format!("{stamp}/{DONE}");
    patiently(|| place.put(&name, done.clone())).await?;
    // The new one is kept: failing to take old ones away does not undo that.
    if let Err(error) = prune(place).await {
        tracing::warn!(%error, "could not take old copies away");
    }
    Ok(bytes)
}

/// Keeps the latest whole copies, and takes away the older ones and what was left unfinished
/// before the newest.
async fn prune(place: &Place) -> Result<(), PlaceError> {
    let there = patiently(|| place.list()).await?;
    let whole = whole_copies(&there);
    let kept: BTreeSet<&str> = whole.iter().rev().take(KEPT).copied().collect();
    let Some(newest) = whole.last() else {
        return Ok(());
    };
    let mut old: Vec<&str> = there
        .iter()
        .map(|one| one.name.as_str())
        .filter(|name| {
            let stamp = stamp_of(name);
            stamp < *newest && !kept.contains(stamp)
        })
        .collect();
    // What says it is whole goes first, so that one half taken away is not taken for one.
    old.sort_by_key(|name| !name.ends_with(DONE));
    for name in old {
        patiently(|| place.delete(name)).await?;
    }
    Ok(())
}

fn stamp_of(name: &str) -> &str {
    name.split_once('/').map_or(name, |(stamp, _)| stamp)
}

/// The stamps of the whole copies, the oldest first.
fn whole_copies(there: &[Kept]) -> BTreeSet<&str> {
    there
        .iter()
        .filter_map(|one| one.name.strip_suffix(DONE)?.strip_suffix('/'))
        .collect()
}

/// Writes the latest whole copy of the place, still locked, into `into`.
/// `progress` is told how many of the parts are here.
pub(super) async fn fetch(
    place: &Place,
    into: &Path,
    progress: &(dyn Fn(u32, u32) + Send + Sync),
) -> Result<()> {
    let there = patiently(|| place.list()).await?;
    let stamp = whole_copies(&there).pop_last();
    let stamp = stamp.context("there is no whole copy there")?;
    let name = format!("{stamp}/{DONE}");
    let done = patiently(|| place.get(&name, LONGEST_DONE)).await?;
    let done: Done = serde_json::from_slice(&done).context("the copy is not described")?;
    ensure!(done.parts <= MOST_PARTS, "the copy is not described");
    let mut file = File::create(into).await?;
    let mut whole = Sha256::new();
    for number in 0..done.parts {
        let name = part_name(stamp, number);
        let part = patiently(|| place.get(&name, PART)).await?;
        whole.update(&part);
        file.write_all(&part).await?;
        progress(number + 1, done.parts);
    }
    file.sync_all().await?;
    ensure!(
        access::hex(&whole.finalize()) == done.sha256,
        "what came is not what was kept"
    );
    Ok(())
}

async fn next_part(file: &mut File) -> std::io::Result<Bytes> {
    let mut part = Vec::with_capacity(PART);
    (&mut *file)
        .take(PART as u64)
        .read_to_end(&mut part)
        .await?;
    Ok(Bytes::from(part))
}

/// Does `work`, which moves `bytes`, and waits for as long as they are to take.
async fn paced<T>(bytes: usize, work: impl Future<Output = T>) -> T {
    let until = Instant::now() + Duration::from_millis(bytes as u64 * 1000 / PACE);
    let done = work.await;
    sleep_until(until).await;
    done
}

/// Asks again, waiting longer each time, when the place did not answer as it should.
async fn patiently<T, F>(mut ask: impl FnMut() -> F) -> Result<T, PlaceError>
where
    F: Future<Output = Result<T, PlaceError>>,
{
    let mut wait = FIRST_WAIT;
    for _ in 1..TRIES {
        match ask().await {
            Err(PlaceError::Unreachable | PlaceError::Unreadable) => {
                sleep(wait).await;
                wait *= 4;
            }
            done => return done,
        }
    }
    ask().await
}
