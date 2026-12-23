//! The program of Pocket TTS, kept running while it is used. It listens on this machine only, on
//! a port chosen at the start, and reads nothing but the files that were downloaded.

use std::{net::TcpListener, path::Path, process::Stdio, time::Duration};

use anarchy_platform::{env, process};
use anarchy_tools::{Address, Http};
use http_body_util::BodyExt;
use tokio::{
    process::{Child, Command},
    sync::mpsc::Sender,
    time::{Instant, sleep},
};

use crate::protocol::Failure;

pub(crate) const PROGRAM_NAME: &str = if cfg!(windows) {
    "pocket-tts.exe"
} else {
    "pocket-tts"
};
/// Loading the model takes a few seconds on a small server.
const START_WITHIN: Duration = Duration::from_secs(60);
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// The head of a WAV, which comes before the sound.
const HEAD: usize = 44;

#[derive(Debug)]
pub(crate) struct Speaker {
    child: Child,
    http: Http,
    address: Address,
}

impl Speaker {
    /// `config` and `voice` are files of the folder, of one language.
    pub(crate) async fn start(folder: &Path, config: &str, voice: &str) -> Result<Self, Failure> {
        // The port is free at this moment, which is all that can be asked for.
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .map_err(|_| Failure::Broken)?
            .port();
        let mut command = Command::new(folder.join(PROGRAM_NAME));
        process::without_window(&mut command);
        let child = command
            .args(["serve", "--quantize", "--host", "127.0.0.1", "--port"])
            .arg(port.to_string())
            .args(["--config", config, "--default-voice", voice])
            .current_dir(folder)
            .env_clear()
            .envs(env::own_home(folder))
            .env("HF_HUB_OFFLINE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| Failure::Broken)?;
        let mut speaker = Self {
            child,
            http: Http::new().map_err(|_| Failure::Broken)?,
            address: Address::parse(&format!("http://127.0.0.1:{port}/tts"))
                .map_err(|_| Failure::Broken)?,
        };
        let health = speaker.address.resolve("/health").ok_or(Failure::Broken)?;
        let until = Instant::now() + START_WITHIN;
        while speaker.running() && Instant::now() < until {
            let answer = speaker.http.look(&health, 64, Duration::from_secs(1)).await;
            if matches!(answer, Some((200, _))) {
                return Ok(speaker);
            }
            sleep(LOOK_EVERY).await;
        }
        Err(Failure::Broken)
    }

    pub(crate) fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Passes the sound on as it arrives. Leaving early closes the connection, which stops the
    /// program from making more of it.
    pub(crate) async fn speak(
        &self,
        sentence: &str,
        voice: Option<&str>,
        sound: &Sender<Vec<u8>>,
    ) -> Result<(), Failure> {
        let mut form = vec![("text", sentence)];
        form.extend(voice.map(|voice| ("voice_url", voice)));
        let mut body = self
            .http
            .post_form(&self.address, &form)
            .await
            .ok_or(Failure::Broken)?;
        let mut head = HEAD;
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| Failure::Broken)?;
            let Some(data) = frame.data_ref() else {
                continue;
            };
            let skipped = head.min(data.len());
            head -= skipped;
            if skipped < data.len() && sound.send(data[skipped..].to_vec()).await.is_err() {
                break;
            }
        }
        Ok(())
    }
}
