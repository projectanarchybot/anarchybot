//! Numbers for who keeps the server by a program: how long each kind of command takes, the line
//! of work and the errors, in the text form such programs read. Off until the owner turns them on.
//!
//! Counting one command takes no lock: an atomic add in a table that only grows.

use std::{
    fmt::Write as _,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::{App, access, apps, errors};

/// More than there are kinds of commands.
const KINDS: usize = 1024;
/// Four to each power of two of microseconds, up to over an hour.
const BUCKETS: usize = 128;
const QUANTILES: [f64; 3] = [0.5, 0.95, 0.99];
const TYPE: &str = "\"type\":\"";

/// The kind of command a frame of a tab is, read without taking the whole of it apart.
pub(crate) fn kind_of(frame: &str) -> &str {
    let after = frame.split_once(TYPE).map_or("", |(_, after)| after);
    after.split_once('"').map_or("", |(kind, _)| kind)
}

struct Counted {
    kind: Box<str>,
    buckets: [AtomicU64; BUCKETS],
    sum: AtomicU64,
}

/// How long the commands of the tabs take.
pub struct Figures {
    on: AtomicBool,
    kinds: Box<[OnceLock<Counted>]>,
}

impl Default for Figures {
    fn default() -> Self {
        Self {
            on: AtomicBool::new(false),
            kinds: (0..KINDS).map(|_| OnceLock::new()).collect(),
        }
    }
}

impl Figures {
    /// Nothing is counted while they are off.
    pub fn turn(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    /// Counts one command, given as the frame the tab sent.
    pub fn count(&self, frame: &str, took: Duration) {
        if !self.on.load(Ordering::Relaxed) {
            return;
        }
        if let Some(counted) = self.counted(kind_of(frame)) {
            let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
            counted.buckets[bucket(micros)].fetch_add(1, Ordering::Relaxed);
            counted.sum.fetch_add(micros, Ordering::Relaxed);
        }
    }

    fn counted(&self, kind: &str) -> Option<&Counted> {
        // FNV-1a: the kinds are our own words, which nobody chooses to collide.
        let hash = kind.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let start = usize::try_from(hash % KINDS as u64).unwrap_or(0);
        (0..KINDS).find_map(|step| {
            let counted = self.kinds[(start + step) % KINDS].get_or_init(|| Counted {
                kind: kind.into(),
                buckets: std::array::from_fn(|_| AtomicU64::new(0)),
                sum: AtomicU64::new(0),
            });
            (*counted.kind == *kind).then_some(counted)
        })
    }

    fn write(&self, text: &mut String) {
        text.push_str("# TYPE anarchy_command_seconds summary\n");
        for counted in self.kinds.iter().filter_map(OnceLock::get) {
            let buckets: Vec<u64> = counted
                .buckets
                .iter()
                .map(|bucket| bucket.load(Ordering::Relaxed))
                .collect();
            let all: u64 = buckets.iter().sum();
            let kind = &counted.kind;
            for quantile in QUANTILES {
                let micros = at_quantile(&buckets, all, quantile);
                let _ = writeln!(
                    text,
                    "anarchy_command_seconds{{kind=\"{kind}\",quantile=\"{quantile}\"}} {}",
                    seconds(micros)
                );
            }
            let sum = seconds(counted.sum.load(Ordering::Relaxed));
            let _ = writeln!(text, "anarchy_command_seconds_sum{{kind=\"{kind}\"}} {sum}");
            let _ = writeln!(
                text,
                "anarchy_command_seconds_count{{kind=\"{kind}\"}} {all}"
            );
        }
    }
}

fn seconds(micros: u64) -> f64 {
    Duration::from_micros(micros).as_secs_f64()
}

fn bucket(micros: u64) -> usize {
    if micros < 8 {
        return micros as usize;
    }
    let power = 63 - micros.leading_zeros() as usize;
    let part = (micros >> (power - 2)) as usize & 3;
    (8 + (power - 3) * 4 + part).min(BUCKETS - 1)
}

/// The longest a command of this bucket takes.
fn longest(bucket: usize) -> u64 {
    if bucket < 8 {
        return bucket as u64;
    }
    let (power, part) = ((bucket - 8) / 4 + 3, (bucket - 8) % 4);
    ((5 + part as u64) << (power - 2)) - 1
}

fn at_quantile(buckets: &[u64], all: u64, quantile: f64) -> u64 {
    // The first bucket by which this share of them ended.
    let wanted = (all as f64 * quantile).ceil() as u64;
    let mut seen = 0;
    let found = buckets.iter().position(|count| {
        seen += count;
        seen >= wanted
    });
    found.map_or(0, longest)
}

/// `GET /figures`, with the key as a bearer.
pub(crate) async fn numbers(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let (running, queued) = match app.core.turns_now().await {
        Ok(turns) => turns,
        Err(error) => return apps::failed(&error),
    };
    match app.core.figures_key().await {
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Ok(Some(key)) => {
            let given = apps::bearer(&headers).map(|given| access::hash(given).to_vec());
            if given != Some(key) {
                return StatusCode::UNAUTHORIZED.into_response();
            }
        }
        Err(error) => return apps::failed(&error),
    }
    let mut text = format!(
        "# TYPE anarchy_start_time_seconds gauge\n\
         anarchy_start_time_seconds {}\n\
         # TYPE anarchy_turns_running gauge\nanarchy_turns_running {running}\n\
         # TYPE anarchy_turns_queued gauge\nanarchy_turns_queued {queued}\n\
         # TYPE anarchy_errors_total counter\nanarchy_errors_total {}\n",
        app.pulse.started / 1000,
        errors::count(),
    );
    app.figures.write(&mut text);
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], text).into_response()
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn a_command_is_counted_by_its_kind_and_time() -> Result<()> {
        let figures = Figures::default();
        let frame = r#"{"request":1,"type":"items","text":"\"type\":\"no\""}"#;
        figures.count(frame, Duration::from_millis(1));
        let mut text = String::new();
        figures.write(&mut text);
        ensure!(!text.contains("items"), "counted while off");

        figures.turn(true);
        for micros in [10, 20, 30, 40, 1_000_000] {
            figures.count(frame, Duration::from_micros(micros));
        }
        figures.write(&mut text);
        ensure!(
            text.contains("anarchy_command_seconds_count{kind=\"items\"} 5"),
            "{text}"
        );
        ensure!(text.contains("quantile=\"0.5\"} 0.000031"), "{text}");
        ensure!(!text.contains("kind=\"no\""), "{text}");
        Ok(())
    }

    #[test]
    fn a_bucket_holds_what_it_says() -> Result<()> {
        for micros in [0, 1, 7, 8, 9, 100, 1_023, 1_024, 5_000_000] {
            let at = bucket(micros);
            ensure!(longest(at) >= micros, "{micros}");
            ensure!(at == 0 || longest(at - 1) < micros, "{micros}");
        }
        Ok(())
    }
}
