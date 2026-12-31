//! What the program does with a request. The real one is [`crate::Installed`]; tests have a fake
//! one, so that no model is ever downloaded by them.

use std::{future::Future, path::PathBuf, sync::Arc};

use tokio::sync::mpsc::{Receiver, Sender};
use tokio_util::sync::CancellationToken;

use crate::protocol::{Failure, Heard, Language, Pause, Status};

pub trait Engine: Send + Sync + 'static {
    fn status(&self) -> Status;

    /// Downloads what is missing, with the voice of English too when `english`. [`Engine::status`]
    /// says it is doing so from the moment this is called, and how far it is.
    fn install(
        self: Arc<Self>,
        english: bool,
        cancel: CancellationToken,
    ) -> impl Future<Output = Result<(), Failure>> + Send + 'static;

    fn remove(&self) -> impl Future<Output = Result<(), Failure>> + Send;

    /// What was said in each recording, in the same order. `names` are of bots and people. With
    /// `from`, the second the recordings begin at, each stretch is a line after its time.
    fn hear(
        &self,
        files: Vec<PathBuf>,
        names: Vec<String>,
        from: Option<u32>,
    ) -> impl Future<Output = Result<Vec<String>, Failure>> + Send;

    /// Sends the sound of one sentence, piece by piece as it is made. Ends early when nobody
    /// takes it any more.
    fn speak(
        &self,
        sentence: String,
        language: Language,
        voice: String,
        sound: Sender<Vec<u8>>,
    ) -> impl Future<Output = Result<(), Failure>> + Send;

    /// Hears the sound as it comes, and tells what it understands, until the sound ends. A quiet
    /// of `pause` ends what was being said.
    fn listen(
        &self,
        language: Language,
        pause: Pause,
        sound: Receiver<Vec<u8>>,
        heard: Sender<Heard>,
    ) -> impl Future<Output = Result<(), Failure>> + Send;
}
