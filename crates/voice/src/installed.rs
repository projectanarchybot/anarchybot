//! The real voice: what was downloaded into one folder, and what runs it. Nothing is loaded
//! until it is first used.

use std::{
    fs,
    future::Future,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use anarchy_tools::{DownloadError, Http, download};
use flate2::read::GzDecoder;
use tokio::sync::mpsc::Sender;
use tokio_util::sync::CancellationToken;

use crate::{
    catalogue::{File, HEARING, PROGRAM, SPEAKING},
    engine::Engine,
    protocol::{Failure, Part, PartKind, State, Status, Unable},
    speaking::{PROGRAM_NAME, Speaker},
};

/// Written last, so that it being there says everything else is.
pub(crate) const CONFIG: &str = "voice.yaml";
const LEAST_PROCESSORS: usize = 2;
/// Both models together take about half of this.
const LEAST_MEMORY: u64 = 3 * 1000 * 1000 * 1000;
/// Left free on the disk after everything is there.
const SPARE_DISK: u64 = 500 * 1000 * 1000;
/// The program inside its archive is far smaller.
const LARGEST_PROGRAM: u64 = 200 * 1024 * 1024;

#[derive(Debug)]
pub struct Installed {
    folder: PathBuf,
    done: AtomicU64,
    installing: AtomicBool,
    failed: Mutex<Option<Failure>>,
    speaker: tokio::sync::Mutex<Option<Speaker>>,
    #[cfg(feature = "sherpa")]
    ears: Arc<Mutex<Option<crate::hearing::Ears>>>,
}

impl Installed {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            done: AtomicU64::new(0),
            installing: AtomicBool::new(false),
            failed: Mutex::default(),
            speaker: tokio::sync::Mutex::default(),
            #[cfg(feature = "sherpa")]
            ears: Arc::default(),
        }
    }

    fn whole(&self) -> bool {
        self.folder.join(CONFIG).is_file()
    }

    async fn fetch(&self, cancel: &CancellationToken) -> Result<(), Failure> {
        let program = PROGRAM.ok_or(Failure::Broken)?;
        fs::create_dir_all(&self.folder).map_err(|error| written(&error))?;
        let free = nix::sys::statvfs::statvfs(&self.folder)
            .map(|found| found.blocks_available() * found.fragment_size())
            .map_err(|_| Failure::Disk)?;
        let present: u64 = wanted()
            .filter_map(|file| {
                let name = self.folder.join(file.name);
                let part = self.folder.join(format!("{}.part", file.name));
                fs::metadata(name)
                    .or_else(|_| fs::metadata(part))
                    .ok()
                    .map(|found| found.len().min(file.bytes))
            })
            .sum();
        if free < total().saturating_sub(present) + SPARE_DISK {
            return Err(Failure::Disk);
        }
        let http = Http::guarded().map_err(|_| Failure::Network)?;
        for file in wanted() {
            let into = self.folder.join(file.name);
            download(&http, file.wanted(), &into, &self.done, cancel)
                .await
                .map_err(|error| match error {
                    DownloadError::Checksum => Failure::Checksum,
                    DownloadError::Write(error) => written(&error),
                    DownloadError::Network | DownloadError::Cancelled => Failure::Network,
                })?;
        }
        let folder = self.folder.clone();
        tokio::task::spawn_blocking(move || {
            unpack(&folder.join(program.name), &folder.join(PROGRAM_NAME))?;
            configure(&folder)
        })
        .await
        .map_err(|_| Failure::Broken)?
        .map_err(|error| written(&error))
    }
}

/// Everything that is downloaded.
fn wanted() -> impl Iterator<Item = File> {
    HEARING.iter().chain(SPEAKING).copied().chain(PROGRAM)
}

fn total() -> u64 {
    wanted().map(|file| file.bytes).sum()
}

fn parts() -> Vec<Part> {
    let weight = |files: &[File]| files.iter().map(|file| file.bytes).sum::<u64>();
    vec![
        Part {
            kind: PartKind::Hearing,
            bytes: weight(HEARING),
        },
        Part {
            kind: PartKind::Speaking,
            bytes: weight(SPEAKING) + PROGRAM.map_or(0, |program| program.bytes),
        },
    ]
}

fn written(error: &io::Error) -> Failure {
    if error.kind() == io::ErrorKind::StorageFull {
        Failure::Disk
    } else {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "the voice was not kept"
        );
        Failure::Broken
    }
}

/// Takes the one program out of its archive, under a name of ours: no path comes from it.
fn unpack(archive: &Path, into: &Path) -> io::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(fs::File::open(archive)?));
    for entry in archive.entries()? {
        let entry = entry?;
        let named = entry.path()?.file_name() == Some(PROGRAM_NAME.as_ref());
        if !named || !entry.header().entry_type().is_file() {
            continue;
        }
        let mut program = fs::File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o700)
            .open(into)?;
        io::copy(&mut entry.take(LARGEST_PROGRAM), &mut program)?;
        return program.flush();
    }
    Err(io::ErrorKind::NotFound.into())
}

/// Points the configuration of the model at the files here, so that it asks the network nothing.
fn configure(folder: &Path) -> io::Result<()> {
    let given = fs::read_to_string(folder.join("portuguese.yaml"))?;
    fs::write(folder.join(CONFIG), local(&given))
}

fn local(config: &str) -> String {
    const PLACES: [(&str, &str); 3] = [
        ("weights_path:", "model.safetensors"),
        ("weights_path_without_voice_cloning:", "model.safetensors"),
        ("tokenizer_path:", "tokenizer.json"),
    ];
    let mut out = String::with_capacity(config.len());
    for line in config.lines() {
        let trimmed = line.trim_start();
        match PLACES.iter().find(|(key, _)| trimmed.starts_with(key)) {
            Some((key, file)) => {
                let indent = &line[..line.len() - trimmed.len()];
                out.extend([indent, key, " ", file]);
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

fn unable() -> Option<Unable> {
    if !cfg!(feature = "sherpa") || PROGRAM.is_none() {
        return Some(Unable::Platform);
    }
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    if processors < LEAST_PROCESSORS {
        return Some(Unable::Processor);
    }
    memory().filter(|memory| *memory < LEAST_MEMORY)?;
    Some(Unable::Memory)
}

/// All the memory of the machine, where it can be told.
fn memory() -> Option<u64> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    let line = info
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes * 1024)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine for Installed {
    fn status(&self) -> Status {
        let state = if self.installing.load(Ordering::Relaxed) {
            State::Installing {
                done: self.done.load(Ordering::Relaxed),
                total: total(),
            }
        } else if let Some(why) = unable() {
            State::Unable { why }
        } else if self.whole() {
            State::On
        } else {
            State::Off {
                failed: *lock(&self.failed),
            }
        };
        Status {
            state,
            parts: parts(),
        }
    }

    fn install(
        self: Arc<Self>,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<(), Failure>> + Send + 'static {
        let already = self.installing.swap(true, Ordering::Relaxed);
        if !already {
            self.done.store(0, Ordering::Relaxed);
            *lock(&self.failed) = None;
        }
        async move {
            if already {
                return Ok(());
            }
            // Cancelled by the person, it is no failure.
            let fetched = tokio::select! {
                () = cancel.cancelled() => Ok(()),
                fetched = self.fetch(&cancel) => fetched,
            };
            let fetched = if cancel.is_cancelled() {
                Ok(())
            } else {
                fetched
            };
            *lock(&self.failed) = fetched.err();
            self.installing.store(false, Ordering::Relaxed);
            fetched
        }
    }

    async fn remove(&self) -> Result<(), Failure> {
        self.speaker.lock().await.take();
        #[cfg(feature = "sherpa")]
        lock(&self.ears).take();
        *lock(&self.failed) = None;
        match tokio::fs::remove_dir_all(&self.folder).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(written(&error)),
            _ => Ok(()),
        }
    }

    #[cfg(feature = "sherpa")]
    async fn hear(&self, files: Vec<PathBuf>, names: Vec<String>) -> Result<Vec<String>, Failure> {
        if !self.whole() {
            return Err(Failure::Off);
        }
        let (folder, ears) = (self.folder.clone(), Arc::clone(&self.ears));
        tokio::task::spawn_blocking(move || {
            let mut ears = lock(&ears);
            let ears = match &mut *ears {
                Some(ears) => ears,
                empty => empty.insert(crate::hearing::Ears::load(&folder)?),
            };
            files.iter().map(|file| ears.hear(file, &names)).collect()
        })
        .await
        .map_err(|_| Failure::Broken)?
    }

    #[cfg(not(feature = "sherpa"))]
    async fn hear(&self, _: Vec<PathBuf>, _: Vec<String>) -> Result<Vec<String>, Failure> {
        Err(Failure::Broken)
    }

    async fn speak(&self, sentence: String, sound: Sender<Vec<u8>>) -> Result<(), Failure> {
        if !self.whole() {
            return Err(Failure::Off);
        }
        // One sentence at a time, as the model makes them.
        let mut speaker = self.speaker.lock().await;
        if !speaker.as_mut().is_some_and(Speaker::running) {
            *speaker = None;
        }
        let speaker = match &mut *speaker {
            Some(speaker) => speaker,
            other => other.insert(Speaker::start(&self.folder).await?),
        };
        speaker.speak(&sentence, &sound).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configuration_points_at_the_files_here() {
        let given = "weights_path: hf://a/b@c\nflow_lm:\n  lookup_table:\n    tokenizer: tokenizers\n    tokenizer_path: hf://d/e@f\n";
        assert_eq!(
            local(given),
            "weights_path: model.safetensors\nflow_lm:\n  lookup_table:\n    tokenizer: tokenizers\n    tokenizer_path: tokenizer.json\n",
        );
    }

    #[test]
    fn every_file_has_a_sum_and_an_encrypted_address() {
        for file in wanted() {
            assert_eq!(file.sha256.len(), 64, "{}", file.name);
            assert!(file.address.starts_with("https://"), "{}", file.name);
        }
    }
}
