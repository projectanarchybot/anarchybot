//! The real voice: what was downloaded into one folder, and what runs it. Nothing is loaded
//! until it is first used.

use std::{
    fs,
    future::Future,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use anarchy_platform::{files, machine};
use anarchy_tools::{DownloadError, Http, archive::entry, download};
use tokio::sync::mpsc::{Receiver, Sender};
use tokio_util::sync::CancellationToken;

use crate::{
    catalogue::{ENGLISH, File, HEARING, LIVE, PROGRAM, SPEAKING, VOICES},
    engine::Engine,
    protocol::{Failure, Heard, Language, Part, PartKind, Pause, State, Status, Unable},
    speaking::{PROGRAM_NAME, Speaker},
};

/// Written last, so that it being there says everything else is.
const CONFIG: &str = "voice.yaml";
/// The same, of English.
const ENGLISH_CONFIG: &str = "voice-en.yaml";
const LEAST_PROCESSORS: usize = 2;
/// The models together take about half of this.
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
    total: AtomicU64,
    /// One for each language spoken so far.
    speakers: tokio::sync::Mutex<[Option<Speaker>; 2]>,
    #[cfg(feature = "sherpa")]
    ears: Arc<Mutex<Option<crate::hearing::Ears>>>,
    #[cfg(feature = "sherpa")]
    live: Arc<Mutex<Option<Arc<crate::live::Live>>>>,
}

impl Installed {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            done: AtomicU64::new(0),
            installing: AtomicBool::new(false),
            failed: Mutex::default(),
            total: AtomicU64::new(0),
            speakers: tokio::sync::Mutex::default(),
            #[cfg(feature = "sherpa")]
            ears: Arc::default(),
            #[cfg(feature = "sherpa")]
            live: Arc::default(),
        }
    }

    fn whole(&self) -> bool {
        self.folder.join(CONFIG).is_file()
    }

    fn has(&self, files: &[File]) -> bool {
        let whole = |file: &File| {
            fs::metadata(self.folder.join(file.name)).is_ok_and(|found| found.len() == file.bytes)
        };
        files.iter().all(whole)
    }

    fn parts(&self) -> Vec<Part> {
        let weight = |files: &[File]| files.iter().map(|file| file.bytes).sum::<u64>();
        let part = |kind, bytes, there| Part { kind, bytes, there };
        let whole = self.whole();
        vec![
            part(PartKind::Hearing, weight(HEARING), whole),
            part(
                PartKind::Speaking,
                weight(SPEAKING) + PROGRAM.map_or(0, |program| program.bytes),
                whole,
            ),
            part(PartKind::Live, weight(LIVE), self.has(LIVE)),
            part(
                PartKind::English,
                weight(ENGLISH),
                self.folder.join(ENGLISH_CONFIG).is_file(),
            ),
        ]
    }

    /// Without the voice of English, the one there is reads it.
    fn english(&self, language: Language) -> bool {
        language == Language::En && self.folder.join(ENGLISH_CONFIG).is_file()
    }

    /// The address the speech program is asked to speak with, for a voice of the list besides the
    /// one it comes with, which is downloaded when first used.
    async fn voice_of(&self, name: &str, english: bool) -> Result<Option<&'static str>, Failure> {
        let Some(voice) = VOICES.iter().find(|voice| voice.name == name) else {
            return Ok(None);
        };
        let spoken = &voice.languages[usize::from(english)];
        if !self.has(&[spoken.file]) {
            let into = self.folder.join(spoken.file.name);
            if let Some(parent) = into.parent() {
                files::create_private_folder(parent).map_err(|error| written(&error))?;
            }
            let http = Http::guarded().map_err(|_| Failure::Network)?;
            let taken = AtomicU64::new(0);
            download(
                &http,
                spoken.file.wanted(),
                &into,
                &taken,
                &CancellationToken::new(),
            )
            .await
            .map_err(not_downloaded)?;
        }
        Ok(Some(spoken.url))
    }

    /// The program that speaks a language, started when it is not running.
    async fn speaker<'a>(
        &self,
        speakers: &'a mut [Option<Speaker>; 2],
        language: Language,
    ) -> Result<&'a mut Speaker, Failure> {
        let english = self.english(language);
        let (config, voice) = match english {
            true => (ENGLISH_CONFIG, "en-eve.safetensors"),
            false => (CONFIG, "eve.safetensors"),
        };
        let slot = &mut speakers[usize::from(english)];
        if !slot.as_mut().is_some_and(Speaker::running) {
            *slot = None;
        }
        Ok(match slot {
            Some(speaker) => speaker,
            other => other.insert(Speaker::start(&self.folder, config, voice).await?),
        })
    }

    async fn fetch(&self, english: bool, cancel: &CancellationToken) -> Result<(), Failure> {
        let program = PROGRAM.ok_or(Failure::Broken)?;
        fs::create_dir_all(&self.folder).map_err(|error| written(&error))?;
        let free = machine::free_space(&self.folder).map_err(|_| Failure::Disk)?;
        let total: u64 = wanted(english).map(|file| file.bytes).sum();
        self.total.store(total, Ordering::Relaxed);
        let present: u64 = wanted(english)
            .filter_map(|file| {
                let name = self.folder.join(file.name);
                let part = self.folder.join(format!("{}.part", file.name));
                fs::metadata(name)
                    .or_else(|_| fs::metadata(part))
                    .ok()
                    .map(|found| found.len().min(file.bytes))
            })
            .sum();
        if free < total.saturating_sub(present) + SPARE_DISK {
            return Err(Failure::Disk);
        }
        let http = Http::guarded().map_err(|_| Failure::Network)?;
        for file in wanted(english) {
            let into = self.folder.join(file.name);
            download(&http, file.wanted(), &into, &self.done, cancel)
                .await
                .map_err(not_downloaded)?;
        }
        let folder = self.folder.clone();
        tokio::task::spawn_blocking(move || {
            unpack(&folder.join(program.name), &folder.join(PROGRAM_NAME))?;
            if english {
                configure(&folder, "english.yaml", ENGLISH_CONFIG, "en-")?;
            }
            configure(&folder, "portuguese.yaml", CONFIG, "")
        })
        .await
        .map_err(|_| Failure::Broken)?
        .map_err(|error| written(&error))
    }
}

/// Everything that is downloaded.
fn wanted(english: bool) -> impl Iterator<Item = File> {
    let english = if english { ENGLISH } else { &[] };
    let files = HEARING.iter().chain(SPEAKING).chain(LIVE).chain(english);
    files.copied().chain(PROGRAM)
}

fn not_downloaded(error: DownloadError) -> Failure {
    match error {
        DownloadError::Checksum => Failure::Checksum,
        DownloadError::Write(error) => written(&error),
        DownloadError::Network | DownloadError::Missing | DownloadError::Cancelled => {
            Failure::Network
        }
    }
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
    entry(archive, PROGRAM_NAME, &mut |packed| {
        let mut program = files::private_options()
            .write(true)
            .create(true)
            .truncate(true)
            .open(into)?;
        io::copy(&mut packed.take(LARGEST_PROGRAM), &mut program)?;
        files::set_mode(into, 0o700)?;
        program.flush()
    })
}

/// Points the configuration of a model at the files here, so that it asks the network nothing.
fn configure(folder: &Path, given: &str, into: &str, prefix: &str) -> io::Result<()> {
    let given = fs::read_to_string(folder.join(given))?;
    fs::write(folder.join(into), local(&given, prefix))
}

fn local(config: &str, prefix: &str) -> String {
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
                out.extend([indent, key, " ", prefix, file]);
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
    machine::memory().filter(|memory| *memory < LEAST_MEMORY)?;
    Some(Unable::Memory)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine for Installed {
    fn status(&self) -> Status {
        let state = if self.installing.load(Ordering::Relaxed) {
            State::Installing {
                done: self.done.load(Ordering::Relaxed),
                total: self.total.load(Ordering::Relaxed),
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
            ready: self.whole() && unable().is_none(),
            parts: self.parts(),
        }
    }

    fn install(
        self: Arc<Self>,
        english: bool,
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
                fetched = self.fetch(english, &cancel) => fetched,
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
        *self.speakers.lock().await = [None, None];
        #[cfg(feature = "sherpa")]
        {
            lock(&self.ears).take();
            lock(&self.live).take();
        }
        *lock(&self.failed) = None;
        match tokio::fs::remove_dir_all(&self.folder).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(written(&error)),
            _ => Ok(()),
        }
    }

    #[cfg(feature = "sherpa")]
    async fn hear(
        &self,
        files: Vec<PathBuf>,
        names: Vec<String>,
        from: Option<u32>,
    ) -> Result<Vec<String>, Failure> {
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
            files
                .iter()
                .map(|file| ears.hear(file, &names, from))
                .collect()
        })
        .await
        .map_err(|_| Failure::Broken)?
    }

    #[cfg(not(feature = "sherpa"))]
    async fn hear(
        &self,
        _: Vec<PathBuf>,
        _: Vec<String>,
        _: Option<u32>,
    ) -> Result<Vec<String>, Failure> {
        Err(Failure::Broken)
    }

    async fn speak(
        &self,
        sentence: String,
        language: Language,
        voice: String,
        sound: Sender<Vec<u8>>,
    ) -> Result<(), Failure> {
        if !self.whole() {
            return Err(Failure::Off);
        }
        let voice = self.voice_of(&voice, self.english(language)).await?;
        // One sentence at a time, as the model makes them.
        let mut speakers = self.speakers.lock().await;
        let speaker = self.speaker(&mut speakers, language).await?;
        speaker.speak(&sentence, voice, &sound).await
    }

    #[cfg(feature = "sherpa")]
    async fn listen(
        &self,
        language: Language,
        pause: Pause,
        sound: Receiver<Vec<u8>>,
        heard: Sender<Heard>,
    ) -> Result<(), Failure> {
        if !self.has(LIVE) {
            return Err(Failure::Off);
        }
        // The model of recordings is as big as the one of calls, and both at once are seldom needed.
        if let Ok(mut ears) = self.ears.try_lock() {
            ears.take();
        }
        let (folder, live) = (self.folder.clone(), Arc::clone(&self.live));
        let hearing = tokio::task::spawn_blocking(move || {
            let live = {
                let mut live = lock(&live);
                match &*live {
                    Some(live) => Arc::clone(live),
                    None => Arc::clone(live.insert(Arc::new(crate::live::Live::load(&folder)?))),
                }
            };
            live.listen(language, pause, sound, &heard)
        });
        // Who listens will soon answer. One that cannot start is told of when it has to speak.
        let warming = async {
            let mut speakers = self.speakers.lock().await;
            let _ = self.speaker(&mut speakers, language).await;
        };
        let (heard, ()) = tokio::join!(hearing, warming);
        heard.map_err(|_| Failure::Broken)?
    }

    #[cfg(not(feature = "sherpa"))]
    async fn listen(
        &self,
        _: Language,
        _: Pause,
        _: Receiver<Vec<u8>>,
        _: Sender<Heard>,
    ) -> Result<(), Failure> {
        Err(Failure::Broken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configuration_points_at_the_files_here() {
        let given = "weights_path: hf://a/b@c\nflow_lm:\n  lookup_table:\n    tokenizer: tokenizers\n    tokenizer_path: hf://d/e@f\n";
        assert_eq!(
            local(given, ""),
            "weights_path: model.safetensors\nflow_lm:\n  lookup_table:\n    tokenizer: tokenizers\n    tokenizer_path: tokenizer.json\n",
        );
    }

    #[test]
    fn every_file_has_a_sum_and_an_encrypted_address() {
        for file in wanted(true) {
            assert_eq!(file.sha256.len(), 64, "{}", file.name);
            assert!(file.address.starts_with("https://"), "{}", file.name);
        }
    }
}
