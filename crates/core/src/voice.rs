//! Talking and listening, through the voice program when the server has it.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use anarchy_store::{Attachment, FileId, MessageId, PersonId, Sight, VoiceOwn, VoiceWait};
use anarchy_voice::{
    Client, ClientError, Failure, Language, NORMAL_SPEED, PartKind, Pause, Speech, State, Status,
    spoken,
};

use crate::{Core, CoreError, Event, Inner, Upload, log};

/// The speeds a person may choose, in hundredths.
const SPEEDS: [u16; 4] = [80, NORMAL_SPEED, 125, 150];

/// The quiet that ends what is said in a call, as the person chose it.
pub(crate) fn pause_of(wait: VoiceWait) -> Pause {
    match wait {
        VoiceWait::Short => Pause::Short,
        VoiceWait::Normal => Pause::Normal,
        VoiceWait::Long => Pause::Long,
    }
}

#[derive(Debug)]
pub(crate) struct Voice {
    client: Option<Client>,
    /// Where what was spoken to be heard again is kept.
    heard: PathBuf,
    /// Where a piece of a noted meeting waits while it is heard.
    noting: PathBuf,
    /// Whether it was last seen on, which the first screen asks without starting anything.
    on: AtomicBool,
    /// The same, of what a call needs.
    live: AtomicBool,
    /// What people wait to have written down, which comes before what is done in the background.
    awaited: AtomicUsize,
    /// Held by the one video being written.
    video: tokio::sync::Mutex<()>,
}

/// Held while a person waits for what they said to be written down.
pub(crate) struct Awaited<'a>(&'a AtomicUsize);

impl Drop for Awaited<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Voice {
    pub(crate) fn new(program: Option<PathBuf>, data: PathBuf) -> Self {
        Self {
            heard: data.join("heard"),
            noting: data.join("noting"),
            client: program.map(|program| Client::new(program, data)),
            on: AtomicBool::new(false),
            live: AtomicBool::new(false),
            awaited: AtomicUsize::new(0),
            video: tokio::sync::Mutex::default(),
        }
    }
}

impl Inner {
    pub(crate) fn voice_client(&self) -> Result<&Client, CoreError> {
        let client = self.voice.client.as_ref();
        client.ok_or(CoreError::Voice(Failure::Off.into()))
    }

    pub(crate) fn heard_folder(&self) -> &Path {
        &self.voice.heard
    }

    pub(crate) fn noting_folder(&self) -> &Path {
        &self.voice.noting
    }

    pub(crate) fn person_awaits(&self) -> Awaited<'_> {
        self.voice.awaited.fetch_add(1, Ordering::Relaxed);
        Awaited(&self.voice.awaited)
    }

    /// Whether a call or a person needs the model now.
    pub(crate) fn voice_is_wanted(&self) -> bool {
        self.calls.going() || self.voice.awaited.load(Ordering::Relaxed) > 0
    }

    /// The turn to write a video, when no other has it.
    pub(crate) fn one_video(&self) -> Option<tokio::sync::MutexGuard<'_, ()>> {
        self.voice.video.try_lock().ok()
    }

    /// Whether it was last seen on.
    pub(crate) fn voice_is_on(&self) -> bool {
        self.voice.on.load(Ordering::Relaxed)
    }

    /// Asks how it stands, and tells the screens when it came on or went off.
    pub(crate) async fn voice_status(&self) -> Result<Status, CoreError> {
        let status = self.voice_client()?.status().await?;
        let on = status.ready;
        let live = status
            .parts
            .iter()
            .any(|part| part.kind == PartKind::Live && part.there);
        let came_or_went = self.voice.on.swap(on, Ordering::Relaxed) != on;
        if self.voice.live.swap(live, Ordering::Relaxed) != live || came_or_went {
            self.tell(Event::Workspace);
        }
        Ok(status)
    }

    /// Downloads what is missing, and goes on by itself. Returns how it stood before.
    async fn download_voice(self: &Arc<Self>, english: bool) -> Result<Status, CoreError> {
        let client = self.voice_client()?.clone();
        let inner = Arc::clone(self);
        let before = client.status().await?;
        self.spawn(async move {
            // Why it did not come is part of how it stands.
            if let Err(error) = client.install(english).await {
                log("the voice was not downloaded", &error);
            }
            inner.notice_voice().await;
        });
        Ok(before)
    }

    /// Who is answered in English gets its voice too, once calls have what they need: until it
    /// arrives, the one there is reads it.
    pub(crate) async fn want_voice_of(self: &Arc<Self>, text: &str) {
        if spoken::language_of(text) != Some(Language::En) {
            return;
        }
        let Ok(status) = self.voice_status().await else {
            return;
        };
        let there = |kind| {
            status
                .parts
                .iter()
                .any(|part| part.kind == kind && part.there)
        };
        let idle = !matches!(status.state, State::Installing { .. });
        if idle
            && there(PartKind::Live)
            && !there(PartKind::English)
            && let Err(error) = self.download_voice(true).await
        {
            log("could not download the voice of English", &error);
        }
    }

    /// How the person has the voice. One that cannot be read leaves it as it starts, so that the
    /// voice is still heard.
    pub(crate) async fn voice_of_person(&self, person: &PersonId) -> VoiceOwn {
        match self.store.voice_own(person.clone()).await {
            Ok(own) => own,
            Err(error) => {
                log("could not read how a person has the voice", &error);
                VoiceOwn::default()
            }
        }
    }

    pub(crate) async fn notice_voice(&self) {
        if self.voice.client.is_some()
            && let Err(error) = self.voice_status().await
        {
            log("could not ask the voice program", &error);
        }
    }
}

impl Core {
    /// Whether the voice is on. Absent where the server has no way to run it.
    #[must_use]
    pub fn voice_on(&self) -> Option<bool> {
        let voice = &self.inner.voice;
        voice.client.is_some().then(|| self.inner.voice_is_on())
    }

    /// Whether what a call needs is there.
    #[must_use]
    pub fn calls_on(&self) -> bool {
        let voice = &self.inner.voice;
        voice.on.load(Ordering::Relaxed) && voice.live.load(Ordering::Relaxed)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn voice_own(&self, person: PersonId) -> Result<VoiceOwn, CoreError> {
        Ok(self.inner.store.voice_own(person).await?)
    }

    /// # Errors
    ///
    /// Fails when the speed is not one of those offered or it cannot be kept.
    pub async fn set_voice_own(&self, person: PersonId, own: VoiceOwn) -> Result<(), CoreError> {
        if !SPEEDS.contains(&own.speed) {
            return Err(CoreError::Invalid("there is no such speed"));
        }
        Ok(self.inner.store.set_voice_own(person, own).await?)
    }

    /// # Errors
    ///
    /// Fails when the voice program cannot be run.
    pub async fn voice_status(&self) -> Result<Status, CoreError> {
        self.inner.voice_status().await
    }

    /// Starts to download what the voice needs, with that of English for who reads in it, and
    /// goes on by itself.
    ///
    /// # Errors
    ///
    /// Fails when the voice program cannot be run.
    pub async fn voice_install(&self, english: bool) -> Result<Status, CoreError> {
        self.inner.download_voice(english).await
    }

    /// # Errors
    ///
    /// Fails when the voice program cannot be run.
    pub async fn voice_cancel(&self) -> Result<Status, CoreError> {
        self.inner.voice_client()?.cancel_install().await?;
        self.voice_status().await
    }

    /// Takes back what was downloaded.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be removed.
    pub async fn voice_remove(&self) -> Result<Status, CoreError> {
        self.inner.voice_client()?.remove().await?;
        self.voice_status().await
    }

    /// Writes down what a recording says. With `keep`, it then stays with its conversation, as
    /// the voice of that message when one is named; without, it is forgotten.
    ///
    /// # Errors
    ///
    /// Fails when the voice is off, the recording cannot be heard or cannot be kept.
    pub async fn hear(
        &self,
        mut upload: Upload,
        keep: bool,
        said_in: Option<MessageId>,
        from: Option<u32>,
    ) -> Result<(String, Option<Attachment>), CoreError> {
        let _awaited = self.inner.person_awaits();
        let client = self.inner.voice_client()?;
        upload.unpack().await?;
        let file = upload.path().await?;
        let names = self.names(&upload.by).await?;
        let mut heard = client.hear(vec![file], names, from).await?;
        let heard = heard.pop().ok_or(ClientError::Gone)?;
        let kept = if keep {
            upload.heard = Some(heard.clone());
            upload.said_in = said_in;
            Some(self.attach(upload).await?)
        } else {
            None
        };
        Ok((heard, kept))
    }

    /// The names of the bots and of the people, for whoever writes speech down.
    pub(crate) async fn names(&self, person: &PersonId) -> Result<Vec<String>, CoreError> {
        let agents = self.inner.team_of(Some(person.clone())).await?;
        let people = self.person_names();
        let agents = agents.into_iter().filter(|agent| !agent.removed);
        Ok(agents
            .map(|agent| agent.profile.name)
            .chain(people.iter().map(|person| person.name.clone()))
            .collect())
    }

    /// The sound of a message, or of the `piece` of it that is selected, made as it is taken.
    ///
    /// # Errors
    ///
    /// Fails when there is no such message for that person or the voice cannot be run.
    pub async fn speak(
        &self,
        person: PersonId,
        id: MessageId,
        language: Language,
        piece: Option<String>,
    ) -> Result<Speech, CoreError> {
        let (conversation_id, mut text, voice) = self.inner.store.message_text(id).await?;
        self.reach(&person, &conversation_id).await?;
        // A selection is what the screen shows of the message: never more than the message.
        if let Some(piece) = piece.filter(|piece| !piece.trim().is_empty()) {
            text = piece.chars().take(text.chars().count()).collect();
        }
        self.inner.want_voice_of(&text).await;
        let speed = self.inner.voice_of_person(&person).await.speed;
        let client = self.inner.voice_client()?;
        Ok(client.speak(text, language, voice.as_str(), speed).await?)
    }

    /// The sound of a text file the person reads, in the usual voice.
    ///
    /// # Errors
    ///
    /// Fails when there is no such text for that person or the voice cannot be run.
    pub async fn speak_file(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        language: Language,
    ) -> Result<Speech, CoreError> {
        let text = self.file_text(&person, sight, id).await?.text;
        self.inner.want_voice_of(&text).await;
        let speed = self.inner.voice_of_person(&person).await.speed;
        let client = self.inner.voice_client()?;
        let voice = anarchy_store::Voice::default();
        Ok(client.speak(text, language, voice.as_str(), speed).await?)
    }

    /// A short sentence in one voice of the list, so that it can be chosen by ear.
    ///
    /// # Errors
    ///
    /// Fails when the voice cannot be run, or the one asked for cannot be downloaded.
    pub async fn voice_sample(
        &self,
        voice: anarchy_store::Voice,
        language: Language,
    ) -> Result<Speech, CoreError> {
        let sample = match language {
            Language::Pt => "Olá. Esta é a minha voz.",
            Language::Es => "Hola. Esta es mi voz.",
            Language::En => "Hello. This is how I speak.",
        };
        let client = self.inner.voice_client()?;
        Ok(client
            .speak(sample.to_owned(), language, voice.as_str(), NORMAL_SPEED)
            .await?)
    }
}
