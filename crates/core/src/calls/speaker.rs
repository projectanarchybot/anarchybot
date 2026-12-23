//! Makes the sound of the sentences of a call, one after the other. Dropped, what it was saying
//! and was about to say is gone.

use anarchy_voice::{Client, Language};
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
    pub(super) sentences: mpsc::Sender<String>,
    pub(super) voiced: mpsc::Receiver<Voiced>,
}

impl Speaker {
    pub(super) fn new(client: Option<Client>, language: Language) -> Self {
        let (sentences, mut queue) = mpsc::channel::<String>(SENTENCES);
        let (made, voiced) = mpsc::channel(PIECES);
        tokio::spawn(async move {
            let Some(client) = client else {
                return;
            };
            while let Some(sentence) = queue.recv().await {
                if made.send(Voiced::Begins(sentence.clone())).await.is_err() {
                    return;
                }
                match client.speak(sentence, language).await {
                    Ok(mut speech) => {
                        // A sample may arrive halved between two pieces.
                        let mut half = None;
                        while let Some(piece) = speech.next().await {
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
