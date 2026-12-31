//! What there is to hear, and the sound of each, spoken once by the voice and kept while it is
//! still listed.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use anarchy_store::{
    AgentId, ConversationId, Hearable, Item, ItemFilter, MessageId, PersonId, StoreError, Voice,
};
use anarchy_voice::{Language, SAMPLE_RATE, wav_file};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::fs;

use crate::{Core, CoreError, now, vault::hex};

const HOUR: i64 = 60 * 60 * 1000;
/// What a routine said is news for two days, what a meeting closed with for a week.
const ROUTINES: i64 = 48 * HOUR;
const MEETINGS: i64 = 7 * 24 * HOUR;
/// Things of one list read at most.
const MOST: u32 = 20;
/// The list a bot that trains a language writes the words in, in either language of the screen.
const WORD_LISTS: [&str; 2] = ["Palavras", "Words"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ListenKind {
    Summary,
    News,
    Minutes,
    Later,
    Words,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    pub id: String,
    pub title: String,
    /// Who made it, when a bot did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    /// What is spoken.
    #[serde(skip)]
    text: String,
    #[serde(skip)]
    voice: Voice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListenedGroup {
    pub kind: ListenKind,
    /// When the latest of them was made.
    pub at: i64,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listened {
    /// Whether the server can speak them.
    pub voice: bool,
    pub groups: Vec<ListenedGroup>,
}

impl Core {
    /// What `person` may hear now. What was spoken before and is no longer listed goes away.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn listening(
        &self,
        person: PersonId,
        language: Language,
    ) -> Result<Listened, CoreError> {
        let groups = self.listed(&person).await?;
        let speed = self.inner.voice_of_person(&person).await.speed;
        let kept: HashSet<_> = groups
            .iter()
            .flat_map(|group| &group.pieces)
            .map(|piece| file_name(language, speed, piece))
            .collect();
        forget_others(&self.folder_of(&person), &kept).await?;
        let voice = self.inner.voice_status().await;
        let voice = voice.is_ok_and(|status| status.ready);
        Ok(Listened { voice, groups })
    }

    /// The sound of a piece that is listed for `person`, as a WAV file, spoken the first time it
    /// is asked for.
    ///
    /// # Errors
    ///
    /// Fails when there is no such piece for that person or it cannot be spoken.
    pub async fn listen(
        &self,
        person: PersonId,
        id: &str,
        language: Language,
    ) -> Result<PathBuf, CoreError> {
        let groups = self.listed(&person).await?;
        let piece = groups
            .into_iter()
            .flat_map(|group| group.pieces)
            .find(|piece| piece.id == id)
            .ok_or(StoreError::NotFound("audio"))?;
        let folder = self.folder_of(&person);
        let speed = self.inner.voice_of_person(&person).await.speed;
        let file = folder.join(file_name(language, speed, &piece));
        if fs::try_exists(&file).await? {
            return Ok(file);
        }
        self.inner.want_voice_of(&piece.text).await;
        let client = self.inner.voice_client()?;
        let mut speech = client
            .speak(piece.text, language, piece.voice.as_str(), speed)
            .await?;
        let mut sound = Vec::new();
        while let Some(part) = speech.next().await {
            sound.extend(part?);
        }
        fs::create_dir_all(&folder).await?;
        // Written apart and put in place at once, so that half of one is never played.
        let part = folder.join(format!("{}.part", MessageId::random()));
        fs::write(&part, wav_file(SAMPLE_RATE, &sound)).await?;
        fs::rename(&part, &file).await?;
        Ok(file)
    }

    /// Takes away what was spoken for a person who goes.
    pub(crate) async fn forget_heard(&self, person: &PersonId) -> Result<(), CoreError> {
        forget_others(&self.folder_of(person), &HashSet::new()).await
    }

    fn folder_of(&self, person: &PersonId) -> PathBuf {
        let name = hex(&Sha256::digest(person.to_string()));
        self.inner.heard_folder().join(name)
    }

    async fn listed(&self, person: &PersonId) -> Result<Vec<ListenedGroup>, CoreError> {
        let store = &self.inner.store;
        let at = now();
        let routines = at - ROUTINES;
        let summary = store
            .routines_heard(person.clone(), routines, false)
            .await?;
        let news = store.routines_heard(person.clone(), routines, true).await?;
        let minutes = store.meetings_heard(person.clone(), at - MEETINGS).await?;
        let mut later = self.things(person, Some("bookmark"), None).await?;
        later.sort_by_key(|item| item.created_at);
        let mut words = Vec::new();
        for list in WORD_LISTS {
            words.extend(self.things(person, None, Some(list)).await?);
        }
        let mut groups = Vec::new();
        for (kind, heard) in [
            (ListenKind::Summary, summary),
            (ListenKind::News, news),
            (ListenKind::Minutes, minutes),
        ] {
            let mut seen = Vec::new();
            for one in heard {
                if self.may_hear(person, &one.conversation_id).await {
                    seen.push(one);
                }
            }
            let latest = seen.iter().map(|one| one.at).max().unwrap_or(at);
            groups.push((kind, latest, seen.into_iter().map(said).collect::<Vec<_>>()));
        }
        for (kind, things) in [(ListenKind::Later, later), (ListenKind::Words, words)] {
            let latest = things
                .iter()
                .map(|item| item.created_at)
                .max()
                .unwrap_or(at);
            groups.push((kind, latest, things.into_iter().map(written).collect()));
        }
        Ok(groups
            .into_iter()
            .filter(|(_, _, pieces)| !pieces.is_empty())
            .map(|(kind, at, pieces)| ListenedGroup { kind, at, pieces })
            .collect())
    }

    async fn may_hear(&self, person: &PersonId, conversation_id: &ConversationId) -> bool {
        self.reach(person, conversation_id).await.is_ok()
    }

    async fn things(
        &self,
        person: &PersonId,
        kind: Option<&str>,
        list: Option<&str>,
    ) -> Result<Vec<Item>, CoreError> {
        let filter = ItemFilter {
            kind: kind.map(str::to_owned),
            list: list.map(str::to_owned),
            done: Some(false),
            limit: MOST,
            ..ItemFilter::default()
        };
        Ok(self.inner.store.items(Some(person.clone()), filter).await?)
    }
}

fn said(one: Hearable) -> Piece {
    Piece {
        id: format!("m{}", one.message_id),
        title: one.title,
        agent_id: Some(one.agent_id),
        text: one.text,
        voice: one.voice,
    }
}

/// A thing kept to be read later, or a word: its name and what is written of it, never its address.
fn written(item: Item) -> Piece {
    let summary = item.data.get("summary").and_then(Value::as_str);
    let text = [Some(item.title.as_str()), Some(item.text.as_str()), summary]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(". ");
    Piece {
        id: format!("i{}", item.id),
        title: item.title,
        agent_id: None,
        text,
        voice: Voice::default(),
    }
}

fn file_name(language: Language, speed: u16, piece: &Piece) -> String {
    let mut hash = Sha256::new();
    hash.update([match language {
        Language::Pt => 0,
        Language::En => 1,
        Language::Es => 2,
    }]);
    hash.update(speed.to_le_bytes());
    hash.update(piece.voice.as_str());
    hash.update([0]);
    hash.update(&piece.text);
    format!("{}.wav", hex(&hash.finalize()))
}

/// Takes away the sounds of what is not listed any more. One being written is left alone.
async fn forget_others(folder: &Path, kept: &HashSet<String>) -> Result<(), CoreError> {
    let mut entries = match fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".wav") && !kept.contains(name.as_ref()) {
            fs::remove_file(entry.path()).await?;
        }
    }
    Ok(())
}
