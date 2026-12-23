//! Imitates the voice program, with no model: it "downloads" a mark, hears one sentence in every
//! recording and speaks a short tone.

use std::{
    env, fs,
    future::Future,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_voice::{Engine, Failure, IDLE, Part, PartKind, State, Status, serve};
use tokio::{sync::mpsc::Sender, time::sleep};
use tokio_util::sync::CancellationToken;

const HEARD: &str = "Lembra de pagar a conta de luz sexta.";
/// A tenth of a second of 24 kHz samples.
const PIECE: usize = 4_800;

struct Fake {
    mark: PathBuf,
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
        let part = |kind, bytes| Part { kind, bytes };
        Status {
            state,
            parts: vec![
                part(PartKind::Hearing, 671_000_000),
                part(PartKind::Speaking, 225_000_000),
            ],
        }
    }

    fn install(
        self: Arc<Self>,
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

    async fn hear(&self, files: Vec<PathBuf>, _: Vec<String>) -> Result<Vec<String>, Failure> {
        Ok(files.iter().map(|_| HEARD.to_owned()).collect())
    }

    async fn speak(&self, _: String, sound: Sender<Vec<u8>>) -> Result<(), Failure> {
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
}

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let (Some(_), Some(data), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: fake-voice --data <folder>");
        return ExitCode::FAILURE;
    };
    let mark = PathBuf::from(data).join("fake-voice-on");
    let engine = Arc::new(Fake {
        mark,
        installing: AtomicBool::new(false),
    });
    match serve(engine, tokio::io::stdin(), tokio::io::stdout(), IDLE).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("fake-voice: {error}");
            ExitCode::FAILURE
        }
    }
}
