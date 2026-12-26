//! What hiding the words people chose costs, with as many as one person may keep over 1 MB of
//! text: all at once, and as it streams, in pieces that cut words.

use std::{
    hint::black_box,
    time::{Duration, Instant},
};

use anarchy_store::{HIDDEN_WORD, HiddenStream, MOST_HIDDEN, Mask};
use anyhow::{Result, ensure};

use super::{report_percentiles, within};

const TEXT_BYTES: usize = 1024 * 1024;
const PIECE_BYTES: usize = 16;
const PASSES: usize = 40;
const MESSAGE_BYTES: usize = 100 * 1024;
const MESSAGE_LIMIT: Duration = Duration::from_millis(2);
const LETTERS: usize = 20;
const PIECE_LIMIT: Duration = Duration::from_micros(20);

/// The text cut about every so many bytes, never inside a character.
fn pieces(text: &str, bytes: usize) -> Vec<&str> {
    let mut found = Vec::with_capacity(text.len() / bytes + 1);
    let mut from = 0;
    for (at, _) in text.char_indices() {
        if at - from >= bytes {
            found.push(&text[from..at]);
            from = at;
        }
    }
    found.push(&text[from..]);
    found
}

fn timed(name: &str, limit: Duration, mut pass: impl FnMut() -> String) -> Result<()> {
    let mut took = Vec::with_capacity(PASSES);
    for _ in 0..PASSES {
        let started = Instant::now();
        let shown = pass();
        took.push(started.elapsed());
        ensure!(
            shown.contains(HIDDEN_WORD) && !shown.contains("segredo7"),
            "{name}: the word was not hidden"
        );
    }
    took.sort_unstable();
    within(report_percentiles(name, &took, &[95])?, Some(limit))
}

pub(crate) fn run(limit: Duration) -> Result<()> {
    let mask = Mask::new((0..MOST_HIDDEN).map(|number| format!("segredo{number}")));
    let part = "Ofertas da semana: maçã, café e pão. O segredo7 fica guardado, sem taxa.\n";
    let text = part.repeat(TEXT_BYTES / part.len());
    timed("100 hidden words over 1 MB", limit, || {
        mask.apply(black_box(&text)).into_owned()
    })?;
    let pieces = pieces(&text, PIECE_BYTES);
    timed("the same, as it streams", limit, || {
        let mut stream = HiddenStream::default();
        let mut shown = String::with_capacity(text.len());
        for piece in &pieces {
            shown.push_str(&stream.push(&mask, black_box(piece)));
        }
        shown.push_str(&stream.end(&mask));
        shown
    })?;
    // As many as are brought from a browser.
    for count in [0, 50, 1000] {
        kept(count)?;
    }
    Ok(())
}

/// What covering costs with this many passwords kept: a long message, and each piece of one that
/// streams.
fn kept(count: usize) -> Result<()> {
    let values: Vec<String> = (0..count)
        .map(|number| format!("Kx{number:04}!qZ-vR7#m"))
        .collect();
    let written = values.last().cloned().unwrap_or_default();
    let mask = Mask::default().keeping(values);
    let part = "Ofertas da semana: maçã e pão. A senha do wifi fica no roteador, sem taxa.\n";
    let text = format!("{}{written}\n", part.repeat(MESSAGE_BYTES / part.len()));

    let mut took = Vec::with_capacity(PASSES);
    for _ in 0..PASSES {
        let started = Instant::now();
        let shown = mask.apply(black_box(&text));
        took.push(started.elapsed());
        ensure!(
            count == 0 || !shown.contains(&written),
            "a kept value was shown"
        );
    }
    took.sort_unstable();
    let name = format!("100 KB with {count} kept");
    within(
        report_percentiles(&name, &took, &[95])?,
        Some(MESSAGE_LIMIT),
    )?;

    let mut stream = HiddenStream::default();
    let mut took = Vec::new();
    for piece in pieces(&text, LETTERS) {
        let started = Instant::now();
        black_box(stream.push(&mask, black_box(piece)));
        took.push(started.elapsed());
    }
    took.sort_unstable();
    let name = format!("a piece of 20 letters with {count} kept");
    within(report_percentiles(&name, &took, &[95])?, Some(PIECE_LIMIT))
}
