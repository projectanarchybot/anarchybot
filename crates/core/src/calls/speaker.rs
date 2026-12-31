//! Makes the sound of the sentences of a call, one after the other. Dropped, what it was saying
//! and was about to say is gone.

use anarchy_store::Voice;
use anarchy_voice::{Client, ClientError, Language, Speech};
use tokio::sync::mpsc;

use crate::log;

/// Sentences that may wait to be said.
const SENTENCES: usize = 128;
/// Pieces of sound ahead of who takes them.
const PIECES: usize = 8;

pub(super) enum Voiced {
    Begins(String),
    Sound(Vec<u8>),
    Ends,
}

pub(super) struct Speaker {
    /// Each with the voice of the bot that says it.
    pub(super) sentences: mpsc::Sender<(String, Voice)>,
    pub(super) voiced: mpsc::Receiver<Voiced>,
}

impl Speaker {
    pub(super) fn new(client: Option<Client>, language: Language, speed: u16) -> Self {
        let (sentences, mut queue) = mpsc::channel::<(String, Voice)>(SENTENCES);
        let (made, voiced) = mpsc::channel(PIECES);
        tokio::spawn(async move {
            let Some(client) = client else {
                return;
            };
            while let Some((sentence, voice)) = queue.recv().await {
                if made.send(Voiced::Begins(sentence.clone())).await.is_err() {
                    return;
                }
                match spoken(&client, sentence, language, voice, speed).await {
                    Ok((mut speech, mut first)) => {
                        // A sample may arrive halved between two pieces.
                        let mut half = None;
                        while let Some(piece) = match first.take() {
                            Some(piece) => Some(piece),
                            None => speech.next().await,
                        } {
                            match piece {
                                Ok(mut piece) => {
                                    if let Some(byte) = half.take() {
                                        piece.insert(0, byte);
                                    }
                                    if piece.len() % 2 == 1 {
                                        half = piece.pop();
                                    }
                                    if made.send(Voiced::Sound(piece)).await.is_err() {
                                        return;
                                    }
                                }
                                Err(error) => log("could not say a sentence", &error),
                            }
                        }
                    }
                    Err(error) => log("could not say a sentence", &error),
                }
                if made.send(Voiced::Ends).await.is_err() {
                    return;
                }
            }
        });
        Self { sentences, voiced }
    }
}

/// The sound of a sentence, with its first piece already taken. A voice that cannot be had yet
/// gives way to the one that comes with the program, so that the call is not left silent.
async fn spoken(
    client: &Client,
    sentence: String,
    language: Language,
    voice: Voice,
    speed: u16,
) -> Result<(Speech, Option<Result<Vec<u8>, ClientError>>), ClientError> {
    let mut speech = client
        .speak(sentence.clone(), language, voice.as_str(), speed)
        .await?;
    let first = speech.next().await;
    if matches!(first, Some(Err(_))) && voice != Voice::Eve {
        let mut speech = client
            .speak(sentence, language, Voice::Eve.as_str(), speed)
            .await?;
        let first = speech.next().await;
        return Ok((speech, first));
    }
    Ok((speech, first))
}
