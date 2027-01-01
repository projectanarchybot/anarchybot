//! Sound in and out over HTTP: a recording to be written down, and a message to be spoken, sent
//! on as it is made.

use std::{io, sync::Arc};

use anarchy_core::{CoreError, SAMPLE_RATE, Speech, SpokenLanguage, Who};
use anarchy_store::{Attachment, ConversationId, FileId, MessageId, Voice};
use axum::{
    Extension,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};

use crate::{
    App,
    attachments::{refuse, take, too_big},
};

#[derive(Deserialize)]
pub(crate) struct Recording {
    /// Where to keep it. Without one it is written down and forgotten.
    conversation: Option<ConversationId>,
    /// The message it is the voice of.
    message: Option<MessageId>,
    /// Given for the sound of a video: the second it begins at, so that each line says its time.
    from: Option<u32>,
    name: String,
}

#[derive(Serialize)]
struct Heard {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    attachment: Option<Attachment>,
}

pub(crate) async fn hear(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(recording): Query<Recording>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if too_big(&headers) {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let heard = async {
        let keep = recording.conversation.is_some();
        let conversation = recording
            .conversation
            .unwrap_or_else(ConversationId::random);
        let mut upload = app
            .core
            .upload(conversation, &recording.name, who.person)
            .await?;
        if !take(&mut upload, body).await? {
            return Ok(None);
        }
        let (message, from) = (recording.message, recording.from);
        let (text, attachment) = app.core.hear(upload, keep, message, from).await?;
        let heard = Heard { text, attachment };
        let json = serde_json::to_string(&heard).map_err(io::Error::from)?;
        Ok::<_, CoreError>(Some(json))
    };
    match heard.await {
        Ok(Some(json)) => ([(header::CONTENT_TYPE, "application/json")], json).into_response(),
        Ok(None) => StatusCode::BAD_REQUEST.into_response(),
        // A recording cut or broken on the way can never be heard.
        Err(CoreError::Invalid(_)) => StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        Err(error) => refuse(&error),
    }
}

#[derive(Deserialize)]
pub(crate) struct Spoken {
    language: SpokenLanguage,
    /// What is selected of the message, to be read alone.
    piece: Option<String>,
}

/// Raw samples: 16 bits, one channel, at the rate named in the type.
pub(crate) async fn speak(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<MessageId>,
    Query(spoken): Query<Spoken>,
) -> Response {
    let Spoken { language, piece } = spoken;
    sounded(app.core.speak(who.person, id, language, piece).await).await
}

/// The same, of a text of the app of files.
pub(crate) async fn speak_file(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<FileId>,
    Query(spoken): Query<Spoken>,
) -> Response {
    let sight = who.sight();
    let speech = app
        .core
        .speak_file(who.person, sight, id, spoken.language)
        .await;
    sounded(speech).await
}

/// The same, of the sample of one voice of the list. Any other name is refused.
pub(crate) async fn sample(
    State(app): State<Arc<App>>,
    Path(voice): Path<Voice>,
    Query(spoken): Query<Spoken>,
) -> Response {
    sounded(app.core.voice_sample(voice, spoken.language).await).await
}

async fn sounded(speech: Result<Speech, CoreError>) -> Response {
    let mut speech = match speech {
        Ok(speech) => speech,
        Err(error) => return refuse(&error),
    };
    // The first piece decides the status: after it, a failure can only end the sound.
    let first = match speech.next().await {
        Some(Err(error)) => return refuse(&error.into()),
        first => first,
    };
    let kind = format!("audio/L16;rate={SAMPLE_RATE};channels=1");
    let pieces = stream::iter(first).chain(rest(speech));
    ([(header::CONTENT_TYPE, kind)], Body::from_stream(pieces)).into_response()
}

fn rest(
    speech: Speech,
) -> impl futures_util::Stream<Item = Result<Vec<u8>, anarchy_core::ClientError>> {
    stream::unfold(speech, |mut speech| async {
        let piece = speech.next().await?;
        Some((piece, speech))
    })
}

/// One piece of what there is to hear, as a WAV file kept once it was spoken.
pub(crate) async fn listen(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<String>,
    Query(spoken): Query<Spoken>,
) -> Response {
    let read = async {
        let file = app.core.listen(who.person, &id, spoken.language).await?;
        Ok::<_, CoreError>(tokio::fs::read(file).await?)
    };
    match read.await {
        Ok(sound) => ([(header::CONTENT_TYPE, "audio/wav")], sound).into_response(),
        Err(error) => refuse(&error),
    }
}
