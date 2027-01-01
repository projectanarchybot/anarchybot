//! The signs of life of the server. It cannot tell of its own fall, and so it notes every minute
//! that it is there: a start that finds no goodbye after the last note knows it fell, and says from
//! when to when. It also calls the address of the person's choosing, for a service of theirs that
//! waits for it, and looks at the memory of the machine.

use std::{
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_core::{CoreError, Most, WhyOut, now};
use anarchy_platform::{files::private_options, machine};
use anarchy_tools::{Address, Http};
use serde::{Deserialize, Serialize};
use tokio::{
    sync::Notify,
    time::{Instant, interval},
};
use tokio_util::sync::CancellationToken;

use crate::{
    App, errors,
    happened::What,
    updating::{VERSION, is_newer},
};

/// Holds the last note.
const NOTE: &str = "alive";
const BEAT: Duration = Duration::from_secs(60);
const CALL_EVERY: Duration = Duration::from_secs(5 * 60);
const PATIENCE: Duration = Duration::from_secs(10);
/// A server that falls over and over tells of it once in this long.
const QUIET: i64 = 10 * 60 * 1000;
/// A shorter absence is not told when the screens come back.
const NOTICED: i64 = 60 * 1000;
const TOLD_FOR: i64 = 60 * 60 * 1000;
/// From this much of the memory in use the owner is told, and again only after it went below.
const FULL_PERCENT: u64 = 90;
const CALM_PERCENT: u64 = 85;
/// Looks in a row that find it full before it is said, so that a moment of it says nothing.
const FULL_LOOKS: u8 = 2;

/// A stop that was not asked for, from the last sign of life to the start after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fall {
    pub(crate) from: i64,
    pub(crate) to: i64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Note {
    at: i64,
    /// It was asked to stop.
    clean: bool,
    fall: Option<Fall>,
    /// The stop it asked for was to start again.
    #[serde(default)]
    restart: bool,
    /// The version that wrote it. Empty in a note of before this was kept.
    #[serde(default)]
    version: String,
    /// What the system had ended for lack of memory, when it says.
    #[serde(default)]
    killed: Option<u64>,
}

/// What the system says at a start of the machine since the last note.
#[derive(Clone, Copy)]
struct Since {
    turned_on_at: Option<i64>,
    killed: Option<u64>,
}

/// What the run before left to be told.
fn came_back(before: &Note, since: Since) -> What {
    let from = before.at;
    if !before.version.is_empty() && before.version != VERSION {
        return What::Version {
            from,
            version: VERSION.to_owned(),
            newer: is_newer(VERSION, &before.version),
        };
    }
    let memory = since.killed.zip(before.killed);
    let why = if before.clean && before.restart {
        WhyOut::Restarted
    } else if before.clean {
        WhyOut::Off
    } else if since.turned_on_at.is_some_and(|at| at > from) {
        WhyOut::Power
    } else if memory.is_some_and(|(now, then)| now > then) {
        WhyOut::Memory
    } else {
        WhyOut::Stopped
    };
    What::Out { from, why }
}

/// An absence worth telling on the screens: of a minute or more, told for an hour after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct WasOut {
    from: i64,
    at: i64,
    /// Absent when it came back as another version.
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<WhyOut>,
}

/// How this start came after the run before, when that is still worth telling.
pub(crate) fn was_out(came_back: Option<&What>, at: i64, now: i64) -> Option<WasOut> {
    let (from, why) = match *came_back? {
        What::Out { from, why } => (from, Some(why)),
        What::Version { from, .. } => (from, None),
        _ => return None,
    };
    (at - from >= NOTICED && now - at < TOLD_FOR).then_some(WasOut { from, at, why })
}

#[derive(Debug)]
pub(crate) struct Pulse {
    note: PathBuf,
    pub(crate) started: i64,
    pub(crate) fall: Option<Fall>,
    /// How this start came after the run before, when there was one.
    pub(crate) came_back: Option<What>,
    /// Woken when the address changes, so that the new one is called at once.
    pub(crate) changed: Notify,
    /// The last call was not answered.
    pub(crate) unanswered: AtomicBool,
    /// Held while the note is written, and set once the last one was.
    ended: Mutex<bool>,
}

impl Pulse {
    /// Reads how the run before ended. The second is a fall the owner is still to be told of.
    pub(crate) fn read(data: &Path) -> (Self, Option<Fall>) {
        let note = data.join(NOTE);
        let started = now();
        let before: Option<Note> = fs::read(&note)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let since = Since {
            turned_on_at: machine::turned_on_at(),
            killed: machine::killed_for_memory(),
        };
        let came_back = before.as_ref().map(|before| came_back(before, since));
        let last = before.as_ref().and_then(|note| note.fall);
        let fell = before.filter(|note| !note.clean).map(|note| Fall {
            from: note.at,
            to: started,
        });
        let to_tell = fell.filter(|_| last.is_none_or(|last| started - last.to >= QUIET));
        let pulse = Self {
            note,
            started,
            fall: fell.or(last),
            came_back,
            changed: Notify::new(),
            unanswered: AtomicBool::new(false),
            ended: Mutex::new(false),
        };
        (pulse, to_tell)
    }

    /// Notes that the server is there.
    pub(crate) fn beat(&self) {
        self.write_note(false, false);
    }

    /// Notes that the server was asked to stop, to start again when `restart`. Nothing is noted
    /// after it.
    pub(crate) fn goodbye(&self, restart: bool) {
        self.write_note(true, restart);
    }

    fn write_note(&self, clean: bool, restart: bool) {
        let mut ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        if *ended {
            return;
        }
        *ended = clean;
        let note = Note {
            at: now(),
            clean,
            fall: self.fall,
            restart,
            version: VERSION.to_owned(),
            killed: machine::killed_for_memory(),
        };
        if let Err(error) = write(&self.note, &note) {
            tracing::warn!(%error, "could not note that the server is there");
        }
    }
}

/// Writes a file of the server whole, or not at all.
pub(crate) fn write<T: Serialize>(path: &Path, kept: &T) -> io::Result<()> {
    let unfinished = path.with_extension("unfinished");
    let mut file = private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&unfinished)?;
    file.write_all(&serde_json::to_vec(kept)?)?;
    file.sync_all()?;
    fs::rename(unfinished, path)
}

/// Whether a sign of life may be sent there: an address of the web, never one inside, or the one
/// a test gave.
pub(crate) fn may_call(address: &Address, tested: Option<&str>) -> bool {
    tested.is_some_and(|origin| address.text().starts_with(origin))
        || address.is_of_the_web() && !address.is_metadata()
}

/// Whether the address answered. Nothing goes with the call.
async fn call(address: &str, tested: Option<&str>) -> bool {
    let Ok(address) = Address::parse(address) else {
        return false;
    };
    if !may_call(&address, tested) {
        return false;
    }
    // A name only leads to the web, whatever it stands for by now.
    let by_test = tested.is_some_and(|origin| address.text().starts_with(origin));
    let http = if by_test { Http::new() } else { Http::public() };
    let Ok(http) = http else {
        return false;
    };
    let answered = http.look(&address, 1024, PATIENCE).await;
    answered.is_some_and(|(status, _)| status < 400)
}

/// Whether the owner is still to be told that the memory is filling.
#[derive(Debug, Default)]
struct Filling {
    looks: u8,
    told: bool,
}

impl Filling {
    fn tell(&mut self, used: u64, total: u64) -> bool {
        let percent = used.saturating_mul(100) / total.max(1);
        if percent < CALM_PERCENT {
            *self = Self::default();
        }
        if percent < FULL_PERCENT {
            self.looks = 0;
            return false;
        }
        self.looks = self.looks.saturating_add(1);
        let tell = self.looks >= FULL_LOOKS && !self.told;
        self.told |= tell;
        tell
    }
}

/// What takes most of the memory in use, of this program, what it started and the rest.
fn most(own: &[(String, u64)], used: u64) -> Most {
    if own.is_empty() {
        return Most::Unknown;
    }
    let others = used.saturating_sub(own.iter().map(|one| one.1).sum());
    let mut takers = [
        (Most::Bots, 0),
        (Most::Browser, 0),
        (Most::Voice, 0),
        (Most::Program, 0),
        (Most::Others, others),
    ];
    for (name, bytes) in own {
        let name = name.to_ascii_lowercase();
        let at = if name.contains("chrom") || name.contains("headless") {
            1
        } else if name.starts_with("anarchy-voice") {
            2
        } else if name.starts_with("anarchy-bot") {
            3
        } else {
            0
        };
        takers[at].1 += bytes;
    }
    let first = takers.iter().max_by_key(|taker| taker.1);
    first.map_or(Most::Unknown, |taker| taker.0)
}

/// Notes, calls and looks until told to stop.
pub(crate) async fn beat(app: Arc<App>, stop: CancellationToken) {
    let mut every = interval(BEAT);
    let mut called: Option<Instant> = None;
    let mut filling = Filling::default();
    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            _ = every.tick() => {}
            () = app.pulse.changed.notified() => called = None,
        }
        save_errors(&app).await;
        let noting = Arc::clone(&app);
        // Waited for, so that no note is written after the goodbye.
        let _ = tokio::task::spawn_blocking(move || noting.pulse.beat()).await;
        if let Some((used, total)) = machine::memory_use()
            && filling.tell(used, total)
        {
            app.core
                .memory_is_filling(most(&machine::memory_of_own(), used));
        }
        if called.is_none_or(|at| at.elapsed() >= CALL_EVERY) {
            called = Some(Instant::now());
            if let Err(error) = call_away(&app).await {
                tracing::warn!(cause = errors::cause(&error), "could not call");
            }
        }
    }
    // Those of since the last beat would otherwise be lost.
    save_errors(&app).await;
}

/// Saves what was counted of errors since the last time, when there is any.
async fn save_errors(app: &App) {
    let counted = errors::take_counted();
    if counted.is_empty() {
        return;
    }
    let today = errors::day_of(now());
    if let Err(error) = app.core.count_errors(today, counted.clone()).await {
        tracing::warn!(cause = errors::cause(&error), "could not count the errors");
        errors::put_back(counted);
    }
}

async fn call_away(app: &App) -> Result<(), CoreError> {
    let answered = match app.core.away_address().await? {
        Some(address) => call(&address, app.tested_origin.as_deref()).await,
        None => true,
    };
    app.pulse.unanswered.store(!answered, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn a_restart_of_seconds_is_not_told_and_an_old_absence_is_forgotten() {
        let out = What::Out {
            from: 1000,
            why: WhyOut::Power,
        };
        let at = 1000 + NOTICED;
        assert!(was_out(Some(&out), at, at).is_some());
        assert!(was_out(Some(&out), at - 1, at - 1).is_none());
        assert!(was_out(Some(&out), at, at + TOLD_FOR).is_none());
    }

    #[test]
    fn a_stop_nobody_asked_for_is_told_once() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let (first, fell) = Pulse::read(folder.path());
        ensure!(fell.is_none() && first.fall.is_none());
        first.beat();
        // Killed: no goodbye.
        let (second, fell) = Pulse::read(folder.path());
        ensure!(fell.is_some() && second.fall == fell);
        second.beat();
        // A fall is told from another by its instant.
        std::thread::sleep(Duration::from_millis(5));
        // Falling again at once is not told again, and is the last fall all the same.
        let (third, fell) = Pulse::read(folder.path());
        ensure!(fell.is_none() && third.fall != second.fall);
        third.goodbye(false);
        // Nothing is noted after the goodbye.
        third.beat();
        let (fourth, fell) = Pulse::read(folder.path());
        ensure!(fell.is_none() && fourth.fall == third.fall);
        Ok(())
    }

    #[test]
    fn why_it_was_out_is_what_the_marks_say() -> Result<()> {
        let note = |clean, restart, version: &str| Note {
            at: 1_000,
            clean,
            fall: None,
            restart,
            version: version.to_owned(),
            killed: Some(2),
        };
        let since = |turned_on_at, killed| Since {
            turned_on_at: Some(turned_on_at),
            killed: Some(killed),
        };
        let out = |why| What::Out { from: 1_000, why };
        let same = since(500, 2);
        ensure!(came_back(&note(true, false, VERSION), same) == out(WhyOut::Off));
        ensure!(came_back(&note(true, true, VERSION), same) == out(WhyOut::Restarted));
        ensure!(came_back(&note(false, false, VERSION), same) == out(WhyOut::Stopped));
        // The machine was turned on again after the last sign of life, with no goodbye.
        let again = since(2_000, 0);
        ensure!(came_back(&note(false, false, VERSION), again) == out(WhyOut::Power));
        let ended = since(500, 3);
        ensure!(came_back(&note(false, false, VERSION), ended) == out(WhyOut::Memory));
        // A goodbye says more than the counter, which is of the whole machine.
        ensure!(came_back(&note(true, false, VERSION), ended) == out(WhyOut::Off));
        let older = came_back(&note(true, false, "0.0.1"), same);
        ensure!(
            matches!(older, What::Version { newer: true, .. }),
            "{older:?}"
        );
        // A note of before the version was kept says nothing of a change.
        ensure!(came_back(&note(true, false, ""), same) == out(WhyOut::Off));
        Ok(())
    }

    #[test]
    fn only_an_address_of_the_web_is_called() -> Result<()> {
        for inside in [
            "http://127.0.0.1:9/a",
            "http://localhost/a",
            "http://192.168.0.1/a",
            "http://10.0.0.1/a",
            "http://[::1]/a",
            "http://router/a",
            "http://nas.local/a",
            "http://169.254.169.254/a",
            "http://2130706433/a",
        ] {
            ensure!(!may_call(&Address::parse(inside)?, None), "{inside}");
        }
        ensure!(may_call(&Address::parse("https://example.com/ping")?, None));
        Ok(())
    }

    #[test]
    fn memory_nearly_full_is_said_once_until_it_empties() -> Result<()> {
        let mut filling = Filling::default();
        ensure!(!filling.tell(95, 100));
        ensure!(filling.tell(95, 100));
        ensure!(!filling.tell(99, 100));
        // Still high: not said again.
        ensure!(!filling.tell(88, 100) && !filling.tell(95, 100) && !filling.tell(95, 100));
        ensure!(!filling.tell(50, 100) && !filling.tell(95, 100));
        ensure!(filling.tell(95, 100));
        Ok(())
    }

    #[test]
    fn what_takes_most_is_named() -> Result<()> {
        let own = [("chrome".to_owned(), 50), ("claude".to_owned(), 30)];
        ensure!(most(&own, 100) == Most::Browser);
        ensure!(most(&own, 500) == Most::Others);
        ensure!(most(&[], 100) == Most::Unknown);
        Ok(())
    }
}
