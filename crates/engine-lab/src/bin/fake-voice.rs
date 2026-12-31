//! Imitates the voice program, with no model: it "downloads" a mark, hears one sentence in every
//! recording and in whatever is loud enough, and speaks a short tone.

use std::{
    fs,
    future::Future,
    io::Write,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_voice::{
    Engine, Failure, HEARD_RATE, Heard, Language, Part, PartKind, Pause, State, Status, join,
    program,
};
use tokio::{
    sync::mpsc::{Receiver, Sender},
    time::sleep,
};
use tokio_util::sync::CancellationToken;

const HEARD: &str = "Lembra de pagar a conta de luz sexta.";
/// A tenth of a second of 24 kHz samples.
const PIECE: usize = 4_800;
const SLOW: Duration = Duration::from_secs(3);
/// A sample beyond this is speech.
const LOUD: i16 = 1_000;
/// Loud for this long and the person is speaking; quiet for this long and they ended.
const INTERRUPTS_AFTER: usize = HEARD_RATE as usize * 3 / 10;

struct Fake {
    mark: PathBuf,
    says: PathBuf,
    /// Where a test reads which voice each sentence was spoken with.
    spoke: PathBuf,
    /// While a test keeps this file, hearing takes long.
    slow: PathBuf,
    installing: AtomicBool,
}

impl Engine for Fake {
    fn status(&self) -> Status {
        let state = if self.installing.load(Ordering::Relaxed) {
            State::Installing { done: 1, total: 2 }
        } else if self.mark.exists() {
            State::On
        } else {
            State::Off { failed: None }
        };
        let there = self.mark.exists();
        let part = |kind, bytes| Part { kind, bytes, there };
        Status {
            state,
            ready: there,
            parts: vec![
                part(PartKind::Hearing, 671_000_000),
                part(PartKind::Speaking, 225_000_000),
                part(PartKind::Live, 683_000_000),
                part(PartKind::English, 225_000_000),
            ],
        }
    }

    fn install(
        self: Arc<Self>,
        _: bool,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<(), Failure>> + Send + 'static {
        self.installing.store(true, Ordering::Relaxed);
        async move {
            let waited = tokio::select! {
                () = cancel.cancelled() => Ok(()),
                () = sleep(Duration::from_millis(500)) => {
                    fs::write(&self.mark, b"").map_err(|_| Failure::Disk)
                }
            };
            self.installing.store(false, Ordering::Relaxed);
            waited
        }
    }

    async fn remove(&self) -> Result<(), Failure> {
        let _ = fs::remove_file(&self.mark);
        Ok(())
    }

    async fn hear(
        &self,
        files: Vec<PathBuf>,
        _: Vec<String>,
        from: Option<u32>,
    ) -> Result<Vec<String>, Failure> {
        if self.slow.exists() {
            sleep(SLOW).await;
        }
        let mut heard = String::new();
        join(&mut heard, HEARD, from);
        Ok(files.iter().map(|_| heard.clone()).collect())
    }

    async fn speak(
        &self,
        sentence: String,
        _: Language,
        voice: String,
        sound: Sender<Vec<u8>>,
    ) -> Result<(), Failure> {
        let line = format!("{voice}: {sentence}\n");
        let kept = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.spoke)
            .and_then(|mut file| file.write_all(line.as_bytes()));
        kept.map_err(|_| Failure::Disk)?;
        for _ in 0..5 {
            let tone = (0..PIECE / 2)
                .flat_map(|at| if at / 30 % 2 == 0 { 2_000_i16 } else { -2_000 }.to_le_bytes())
                .collect();
            if sound.send(tone).await.is_err() {
                break;
            }
        }
        Ok(())
    }

    async fn listen(
        &self,
        _: Language,
        pause: Pause,
        mut sound: Receiver<Vec<u8>>,
        heard: Sender<Heard>,
    ) -> Result<(), Failure> {
        let end_silence = HEARD_RATE as usize * usize::from(pause.millis()) / 1_000;
        let (mut loud, mut quiet) = (0, 0);
        while let Some(frame) = sound.recv().await {
            // What a person who holds to speak lets go with.
            if frame.is_empty() {
                let said = match loud {
                    0 => String::new(),
                    _ => fs::read_to_string(&self.says).unwrap_or_else(|_| HEARD.to_owned()),
                };
                (loud, quiet) = (0, 0);
                if heard.send(Heard::Released(said)).await.is_err() {
                    return Ok(());
                }
                continue;
            }
            let samples = frame.len() / 2;
            let speaks = frame
                .as_chunks::<2>()
                .0
                .iter()
                .any(|two| i16::from_le_bytes(*two).saturating_abs() > LOUD);
            let mut told = Vec::new();
            if speaks {
                if loud == 0 {
                    told.push(Heard::Partial("Lembra de pagar".to_owned()));
                }
                if loud < INTERRUPTS_AFTER && loud + samples >= INTERRUPTS_AFTER {
                    told.push(Heard::Speech);
                }
                (loud, quiet) = (loud + samples, 0);
            } else if loud > 0 {
                quiet += samples;
                if quiet >= end_silence {
                    // What a test wrote here is heard instead.
                    let said = fs::read_to_string(&self.says);
                    told.push(Heard::Said(said.unwrap_or_else(|_| HEARD.to_owned())));
                    (loud, quiet) = (0, 0);
                }
            }
            for what in told {
                if heard.send(what).await.is_err() {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    program("fake-voice", |data| Fake {
        mark: data.join("fake-voice-on"),
        says: data.join("fake-voice-says"),
        spoke: data.join("fake-voice-spoke"),
        slow: data.join("fake-voice-slow"),
        installing: AtomicBool::new(false),
    })
    .await
}
