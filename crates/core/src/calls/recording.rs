//! The recording of a call: started and stopped by a touch of the person, told to who is on the
//! line, and kept with the conversation as a sound file with what was said written.

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anarchy_platform::files::private_options;
use anarchy_store::{
    AgentId, Attachment, AttachmentId, AttachmentKind, ConversationId, PersonId, Recorded,
};
use anarchy_voice::{HEARD_RATE, wav_header};
use serde::{Deserialize, Serialize};
use tokio::{
    fs::{self, File, OpenOptions},
    io::{AsyncSeekExt, AsyncWriteExt},
    time::Instant,
};

use super::tape::Tape;
use crate::{CoreError, Inner, log, now};

/// How often what is settled goes to the disk.
const WRITE_EVERY: Duration = Duration::from_secs(1);

/// What the file beside the sound of a recording is called.
const NOTES: &str = "recording";

/// The first line beside the sound: with it and the lines that follow, one said each, a server
/// that fell in the middle of a recording keeps it at its next start.
#[derive(Serialize, Deserialize)]
struct Noted {
    conversation_id: ConversationId,
    name: String,
    of: Recorded,
}

pub(super) struct Recording {
    tape: Arc<Tape>,
    id: AttachmentId,
    sound: File,
    notes: File,
    due: Instant,
}

impl Recording {
    /// Begins the recording of the call with `agent_id`, made by `by`, under `name`.
    pub(super) async fn begin(
        inner: &Inner,
        conversation_id: ConversationId,
        name: String,
        agent_id: AgentId,
        by: PersonId,
    ) -> io::Result<Self> {
        let id = AttachmentId::random();
        let path = inner.incoming(&id);
        let mut sound = private_file(&path).await?;
        // Its length is written over once it is known.
        sound.write_all(&wav_header(HEARD_RATE, 0)).await?;
        let mut notes = private_file(&notes_of(&path)).await?;
        let of = Recorded {
            agent_id,
            at: now(),
            by,
        };
        let noted = Noted {
            conversation_id,
            name,
            of,
        };
        note(&mut notes, &noted).await?;
        let tape = Arc::new(Tape::new());
        Ok(Self {
            due: tape.began() + WRITE_EVERY,
            tape,
            id,
            sound,
            notes,
        })
    }

    pub(super) fn tape(&self) -> &Arc<Tape> {
        &self.tape
    }

    /// How long it has been going, in milliseconds.
    pub(super) fn elapsed(&self) -> u64 {
        u64::try_from(self.tape.began().elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Writes down what was said. The sound is kept even where this cannot be.
    pub(super) async fn line(&mut self, who: &str, text: &str) {
        if let Err(error) = note(&mut self.notes, &format!("{who}: {text}")).await {
            log("could not write what was said in a recorded call", &error);
        }
    }

    /// When what is settled is next to be written.
    pub(super) fn due(&self) -> Instant {
        self.due
    }

    pub(super) async fn write_due(&mut self) -> io::Result<()> {
        if Instant::now() < self.due {
            return Ok(());
        }
        self.due = Instant::now() + WRITE_EVERY;
        let settled = self.tape.settled();
        self.sound.write_all(&settled).await?;
        self.sound.flush().await
    }

    /// Ends it and keeps it as a file of the conversation.
    pub(super) async fn keep(mut self, inner: &Inner) -> Result<(), CoreError> {
        let rest = self.tape.rest();
        let written = async {
            self.sound.write_all(&rest).await?;
            self.sound.flush().await
        };
        let written = written.await;
        drop((self.sound, self.notes));
        let path = inner.incoming(&self.id);
        let kept = match written {
            Ok(()) => keep_written(inner, self.id).await,
            Err(error) => Err(error.into()),
        };
        if kept.is_err() {
            // Either is gone already when it failed after being moved to its place.
            let _ = fs::remove_file(notes_of(&path)).await;
            let _ = fs::remove_file(path).await;
        }
        kept
    }
}

/// A new file only the server reads, from its first byte.
async fn private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::from(private_options());
    options.write(true).create_new(true).open(path).await
}

fn notes_of(sound: &Path) -> PathBuf {
    sound.with_extension(NOTES)
}

/// One line beside the sound.
async fn note(notes: &mut File, value: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    notes.write_all(&line).await?;
    notes.flush().await
}

/// Keeps what is written of a recording as a file of its conversation.
async fn keep_written(inner: &Inner, id: AttachmentId) -> Result<(), CoreError> {
    let path = inner.incoming(&id);
    let notes = fs::read_to_string(notes_of(&path)).await?;
    let mut notes = notes.lines();
    let noted: Noted =
        serde_json::from_str(notes.next().unwrap_or_default()).map_err(io::Error::from)?;
    // A last line cut in the middle is left out.
    let lines: Vec<String> = notes
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let header = wav_header(HEARD_RATE, 0).len() as u64;
    let mut file = OpenOptions::new().write(true).open(&path).await?;
    // Whole samples only, of two bytes.
    let sound = file.metadata().await?.len().saturating_sub(header) & !1;
    let sound = u32::try_from(sound).map_err(|_| CoreError::TooBig)?;
    file.set_len(header + u64::from(sound)).await?;
    file.seek(io::SeekFrom::Start(0)).await?;
    file.write_all(&wav_header(HEARD_RATE, sound)).await?;
    file.flush().await?;
    drop(file);
    let lines = lines.join("\n");
    let by = noted.of.by.clone();
    let recording = Attachment {
        id,
        name: noted.name,
        bytes: i64::try_from(header + u64::from(sound)).map_err(|_| CoreError::TooBig)?,
        kind: AttachmentKind::Other,
        extension: "wav".to_owned(),
        heard: (!lines.is_empty()).then_some(lines),
        said_in: None,
        message_id: None,
        pages: None,
        made: None,
        recorded: Some(noted.of),
    };
    inner
        .keep_recording(noted.conversation_id, recording, by)
        .await?;
    fs::remove_file(notes_of(&path)).await?;
    Ok(())
}

/// Keeps what a server that fell was recording, before what was left unfinished is swept.
pub(crate) async fn recover(inner: &Inner) -> io::Result<()> {
    let incoming = inner.incoming_folder();
    // Not there yet on the first start.
    if !fs::try_exists(&incoming).await? {
        return Ok(());
    }
    let mut entries = fs::read_dir(incoming).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().is_none_or(|one| one != NOTES) {
            continue;
        }
        let id = path.file_stem().and_then(|stem| stem.to_str());
        let Some(id) = id.and_then(|id| id.parse().ok()) else {
            continue;
        };
        if let Err(error) = keep_written(inner, id).await {
            log("could not keep a recording that was cut", &error);
        }
    }
    Ok(())
}
