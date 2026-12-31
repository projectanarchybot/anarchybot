//! The recording of a call: started and stopped by a touch of the person, told to who is on the
//! line, and kept with the conversation as a sound file with what was said written.

use std::{io, sync::Arc, time::Duration};

use anarchy_store::{
    AgentId, Attachment, AttachmentId, AttachmentKind, ConversationId, PersonId, Recorded,
};
use anarchy_voice::{HEARD_RATE, wav_header};
use tokio::{
    fs::{self, File},
    io::{AsyncSeekExt, AsyncWriteExt},
    time::Instant,
};

use super::tape::Tape;
use crate::{CoreError, Inner, now};

/// How often what is settled goes to the disk.
const WRITE_EVERY: Duration = Duration::from_secs(1);

pub(super) struct Recording {
    tape: Arc<Tape>,
    /// The bot of the call, whose name it goes by.
    of: Recorded,
    id: AttachmentId,
    file: File,
    /// Of sound written so far.
    bytes: u64,
    /// What was said, a line each.
    lines: Vec<String>,
    due: Instant,
}

impl Recording {
    pub(super) async fn begin(inner: &Inner, agent_id: AgentId) -> io::Result<Self> {
        let id = AttachmentId::random();
        let mut file = File::create(inner.incoming(&id)).await?;
        // Its length is written over once it is known.
        file.write_all(&wav_header(HEARD_RATE, 0)).await?;
        let tape = Arc::new(Tape::new());
        Ok(Self {
            due: tape.began() + WRITE_EVERY,
            tape,
            of: Recorded {
                agent_id,
                at: now(),
            },
            id,
            file,
            bytes: 0,
            lines: Vec::new(),
        })
    }

    pub(super) fn tape(&self) -> &Arc<Tape> {
        &self.tape
    }

    /// How long it has been going, in milliseconds.
    pub(super) fn elapsed(&self) -> u64 {
        u64::try_from(self.tape.began().elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub(super) fn line(&mut self, who: &str, text: &str) {
        self.lines.push(format!("{who}: {text}"));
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
        self.write(&settled).await
    }

    async fn write(&mut self, sound: &[u8]) -> io::Result<()> {
        self.file.write_all(sound).await?;
        self.bytes += sound.len() as u64;
        Ok(())
    }

    /// Ends it and keeps it as a file of the conversation, by the name given.
    pub(super) async fn keep(
        mut self,
        inner: &Inner,
        conversation_id: ConversationId,
        name: String,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let id = self.id.clone();
        let kept = async {
            let rest = self.tape.rest();
            self.write(&rest).await?;
            let sound = u32::try_from(self.bytes).map_err(|_| CoreError::TooBig)?;
            self.file.seek(io::SeekFrom::Start(0)).await?;
            self.file.write_all(&wav_header(HEARD_RATE, sound)).await?;
            self.file.flush().await?;
            let header = wav_header(HEARD_RATE, sound).len() as i64;
            let lines = self.lines.join("\n");
            let recording = Attachment {
                id: self.id,
                name,
                bytes: header + i64::from(sound),
                kind: AttachmentKind::Other,
                extension: "wav".to_owned(),
                heard: (!lines.is_empty()).then_some(lines),
                said_in: None,
                message_id: None,
                pages: None,
                made: None,
                recorded: Some(self.of),
            };
            inner.keep_recording(conversation_id, recording, by).await
        };
        let kept = kept.await;
        if kept.is_err() {
            // Gone already when it failed after being moved to its place.
            let _ = fs::remove_file(inner.incoming(&id)).await;
        }
        kept
    }
}
