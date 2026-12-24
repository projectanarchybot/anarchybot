//! What keeping every change, to go back to a moment, adds to a write, with a database of a common
//! size.

use std::time::{Duration, Instant};

use anarchy_store::{ConversationId, Store};
use anyhow::{Context, Result};

use super::{
    percentile, project, report,
    search::{Dice, message, write},
};

/// A year of somebody who talks to their bots every day.
const MESSAGES: u64 = 10_000;
const ROUNDS: u64 = 20;
/// Writes one after the other, in each round, on each of the two.
const WRITES: u64 = 50;

pub(crate) async fn run() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let without = folder.path().join("without.db");
    let store = Store::open(&without)?;
    let large = project(&store, "large").await?;
    let small = project(&store, "small").await?;
    let conversations = write(&store, &large, &small, MESSAGES).await?;
    store.close();
    let with = folder.path().join("with.db");
    std::fs::copy(&without, &with)?;

    let stores = [Store::open(&without)?, Store::open(&with)?];
    stores[1]
        .keep_moments(folder.path().join("moments"))
        .await?;
    let mut times = [Vec::new(), Vec::new()];
    let mut dice = Dice(3);
    // One after the other in turns, so that what the machine does meanwhile falls on both.
    for round in 0..ROUNDS {
        for (store, times) in stores.iter().zip(&mut times) {
            times.extend(written(store, &conversations, &mut dice, round).await?);
        }
    }
    let [plain, kept] = times.map(|mut times| {
        times.sort_unstable();
        times
    });
    let mut whole = [Duration::ZERO; 2];
    for ((name, times), whole) in [("without", &plain), ("with", &kept)]
        .into_iter()
        .zip(&mut whole)
    {
        *whole = times.iter().sum();
        let count = u32::try_from(times.len()).context("too many writes")?;
        report(&format!("moments: a write {name}, mean"), *whole / count);
        for percent in [50, 95] {
            let sample = percentile(times, percent).context("no samples")?;
            report(&format!("moments: a write {name}, p{percent}"), sample);
        }
    }
    let [plain, kept] = whole;
    let added = (kept.as_secs_f64() / plain.as_secs_f64() - 1.0) * 100.0;
    println!("moments: added to a write {added:>27.1} %");
    let (mut copy, mut changes) = (0, 0);
    for entry in std::fs::read_dir(folder.path().join("moments"))? {
        let entry = entry?;
        let bytes = entry.metadata()?.len();
        if entry.path().extension().is_some_and(|ext| ext == "log") {
            changes += bytes;
        } else {
            copy += bytes;
        }
    }
    println!("moments: the copy a moment begins with {} KiB", copy / 1024);
    let writes = ROUNDS * WRITES;
    println!("moments: kept of {writes} writes {} KiB", changes / 1024);
    for store in stores {
        store.close();
    }
    Ok(())
}

/// How long each of a round of messages takes to be saved, one asked after the other.
async fn written(
    store: &Store,
    conversations: &[ConversationId],
    dice: &mut Dice,
    round: u64,
) -> Result<Vec<Duration>> {
    let mut times = Vec::new();
    for number in 0..WRITES {
        let at = MESSAGES + round * WRITES + number;
        let conversation = conversations[(at as usize) % conversations.len()].clone();
        let sent = message(dice, at);
        let started = Instant::now();
        store.send(conversation, sent, Vec::new()).await?;
        times.push(started.elapsed());
    }
    Ok(times)
}
