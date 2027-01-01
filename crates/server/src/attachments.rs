//! The one way bytes come in and go out over HTTP. The rest goes through the socket.

use std::{fmt::Write as _, io, path::PathBuf, sync::Arc};

use anarchy_core::{CoreError, LARGEST_FILE, Sending, Upload, Who};
use anarchy_store::{
    ApprovalId, AttachmentId, AttachmentKind, ConversationId, FileId, ItemId, PersonId, StoreError,
};
use axum::{
    Extension,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
};

use crate::{App, space};

/// How much of a file is read at a time.
const PIECE: usize = 64 * 1024;
/// What a file from the person may do when a browser opens it: nothing.
pub(crate) const NOTHING_RUNS: &str = "default-src 'none'; sandbox";

#[derive(Deserialize)]
pub(crate) struct Sent {
    conversation: ConversationId,
    name: String,
}

pub(crate) async fn upload(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(sent): Query<Sent>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if let Some(refusal) = refused(&app, declared(&headers)).await {
        return refusal;
    }
    answer(receive(&app, sent, who.person, body).await)
}

#[derive(Deserialize)]
pub(crate) struct Named {
    name: String,
}

/// What a file that comes by itself is sent with, besides its bytes.
type Alone = (State<Arc<App>>, Extension<Who>, Query<Named>, HeaderMap);

/// A file the person keeps as a document, outside any conversation.
pub(crate) async fn keep_document(
    (State(app), Extension(who), Query(Named { name }), headers): Alone,
    body: Body,
) -> Response {
    let upload = app.core.upload_document(&name, who.person);
    let keep = |upload| app.core.keep_upload(upload);
    keep_sent(&app, &headers, body, upload, keep).await
}

/// A file on its way to a skill, kept until one is saved with it.
pub(crate) async fn keep_skill_file(
    (State(app), Extension(who), Query(Named { name }), headers): Alone,
    body: Body,
) -> Response {
    let upload = app.core.upload_skill_file(&name, who.person);
    let keep = |upload| app.core.keep_skill_file(upload);
    keep_sent(&app, &headers, body, upload, keep).await
}

/// Receives a file that comes by itself and keeps it as `keep` says, telling what was made.
pub(crate) async fn keep_sent<T: Serialize, F: Future<Output = Result<T, CoreError>>>(
    app: &App,
    headers: &HeaderMap,
    body: Body,
    upload: impl Future<Output = Result<Upload, CoreError>>,
    keep: impl FnOnce(Upload) -> F,
) -> Response {
    if let Some(refusal) = refused(app, declared(headers)).await {
        return refusal;
    }
    let kept = async {
        let mut upload = upload.await?;
        if !take(&mut upload, body).await? {
            return Ok(None);
        }
        Ok(Some(json(&keep(upload).await?)?))
    };
    answer(kept.await)
}

/// What was made of a file that arrived, as JSON, or nothing when the upload was cut.
fn answer(made: Result<Option<String>, CoreError>) -> Response {
    match made {
        Ok(Some(json)) => {
            let headers = [(header::CONTENT_TYPE, "application/json")];
            (StatusCode::CREATED, headers, json).into_response()
        }
        // The connection fell: there is nobody to answer.
        Ok(None) => StatusCode::BAD_REQUEST.into_response(),
        Err(error) => refuse(&error),
    }
}

/// Writes a body into an upload. `false` when the connection was cut.
pub(crate) async fn take(upload: &mut Upload, body: Body) -> Result<bool, CoreError> {
    let mut pieces = body.into_data_stream();
    while let Some(piece) = pieces.next().await {
        let Ok(piece) = piece else {
            return Ok(false);
        };
        upload.write(&piece).await?;
    }
    Ok(true)
}

/// Whether what is announced is more than a recording or a small file may weigh.
pub(crate) fn too_big(headers: &HeaderMap) -> bool {
    declared(headers) > LARGEST_FILE
}

/// What is announced to weigh.
pub(crate) fn declared(headers: &HeaderMap) -> u64 {
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|length| length.to_str().ok()?.parse::<u64>().ok())
        .unwrap_or(0)
}

/// Why a file of this weight is not taken, before a byte of it: it is more than one may weigh, or
/// a big one that would take the room the disk keeps free.
async fn refused(app: &App, bytes: u64) -> Option<Response> {
    let largest = match app.core.largest_file().await {
        Ok(largest) => largest,
        Err(error) => return Some(refuse(&error)),
    };
    if bytes > largest {
        return Some(StatusCode::PAYLOAD_TOO_LARGE.into_response());
    }
    let crowds = crowds_the_disk(app, bytes).await;
    crowds.then(|| StatusCode::INSUFFICIENT_STORAGE.into_response())
}

/// Whether a big file of this weight would take the room the disk keeps free. A small one is
/// taken on any disk.
pub(crate) async fn crowds_the_disk(app: &App, bytes: u64) -> bool {
    if bytes <= LARGEST_FILE {
        return false;
    }
    let data = app.folders.data.clone();
    let disk = tokio::task::spawn_blocking(move || space::disk(&data)).await;
    matches!(disk, Ok(Ok((used, total))) if space::is_full(used.saturating_add(bytes), total))
}

#[derive(Deserialize)]
pub(crate) struct Announced {
    /// Absent: a document.
    conversation: Option<ConversationId>,
    name: String,
    bytes: u64,
}

pub(crate) async fn begin(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(sent): Query<Announced>,
) -> Response {
    if let Some(refusal) = refused(&app, sent.bytes).await {
        return refusal;
    }
    let begun = app
        .core
        .begin_upload(who.person, sent.conversation, sent.name, sent.bytes);
    told(begun.await)
}

pub(crate) async fn sending(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<String>,
) -> Response {
    told(app.core.sending(who.person, id).await)
}

/// How far an upload is, as JSON.
fn told(sending: Result<Sending, CoreError>) -> Response {
    answer(sending.and_then(|sending| json(&sending).map(Some)))
}

#[derive(Deserialize)]
pub(crate) struct At {
    /// Where in the file the piece begins.
    at: u64,
}

pub(crate) async fn piece(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<String>,
    Query(At { at }): Query<At>,
    body: Body,
) -> Response {
    let taken = async {
        let mut piece = app.core.open_piece(who.person, id).await?;
        // One that does not go on from what arrived is left, and told where to begin.
        if piece.received != at {
            return Ok(false);
        }
        let mut bytes = body.into_data_stream();
        while let Some(Ok(some)) = bytes.next().await {
            piece.write(&some).await?;
        }
        piece.close().await?;
        Ok::<_, CoreError>(true)
    };
    match taken.await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::CONFLICT.into_response(),
        Err(error) => refuse(&error),
    }
}

pub(crate) async fn done(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<String>,
) -> Response {
    let kept = app.core.finish_upload(who.person, id).await;
    answer(kept.and_then(|sent| json(&sent).map(Some)))
}

pub(crate) async fn cancel(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<String>,
) -> Response {
    match app.core.cancel_upload(who.person, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refuse(&error),
    }
}

fn json(made: &impl Serialize) -> Result<String, CoreError> {
    Ok(serde_json::to_string(made).map_err(io::Error::from)?)
}

/// The attachment as JSON, or nothing when the upload was cut.
async fn receive(
    app: &App,
    Sent { conversation, name }: Sent,
    by: PersonId,
    body: Body,
) -> Result<Option<String>, CoreError> {
    let mut upload = app.core.upload(conversation, &name, by).await?;
    if !take(&mut upload, body).await? {
        return Ok(None);
    }
    let attachment = app.core.attach(upload).await?;
    Ok(Some(json(&attachment)?))
}

#[derive(Deserialize)]
pub(crate) struct Asked {
    /// What the screen reads of a made file, not its bytes.
    read: Option<u8>,
    /// The longest side of the screen a photo is shown on.
    side: Option<u32>,
}

#[derive(Deserialize)]
pub(crate) struct Screen {
    side: Option<u32>,
}

/// A file opened to be given, and whether it is a smaller copy of a photo, which a browser keeps.
struct Given {
    file: File,
    bytes: i64,
    smaller: bool,
}

/// Opens what is to be given of the file at `path`: a photo asked for a screen of `side` as its
/// smaller copy, when there is one.
async fn given(
    app: &App,
    (id, extension): (&str, &str),
    side: Option<u32>,
    (path, bytes): (PathBuf, i64),
) -> Result<Given, CoreError> {
    if let Some(side) = side
        && let Some(copy) = app.core.sized_photo(id, &path, extension, side).await
    {
        let file = File::open(copy).await?;
        let bytes = i64::try_from(file.metadata().await?.len()).map_err(|_| CoreError::TooBig)?;
        return Ok(Given {
            file,
            bytes,
            smaller: true,
        });
    }
    let file = File::open(path).await?;
    Ok(Given {
        file,
        bytes,
        smaller: false,
    })
}

/// Gives it, and lets the browser keep a smaller copy for a while: going back to a photo is then
/// at once.
async fn handed(
    named: (&str, &str),
    kind: AttachmentKind,
    given: Given,
    range: Option<&HeaderValue>,
) -> Response {
    let mut response = serve(named, (kind, given.bytes), given.file, range).await;
    if given.smaller {
        let kept = HeaderValue::from_static("private, max-age=3600");
        response.headers_mut().insert(header::CACHE_CONTROL, kept);
    }
    response
}

/// The slides of a text as a PDF, a page each.
pub(crate) async fn slides(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<FileId>,
) -> Response {
    let sight = who.sight();
    match app.core.slides_pdf(who.person, sight, id).await {
        Ok((name, file)) => {
            let disposition = content_disposition("attachment", &name);
            let length = u64::try_from(file.len()).unwrap_or(0);
            let headers = kept_headers("application/pdf", disposition, length);
            (headers, file).into_response()
        }
        Err(error) => refuse(&error),
    }
}

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<AttachmentId>,
    Query(Asked { read, side }): Query<Asked>,
    headers: HeaderMap,
) -> Response {
    let opened = async {
        let read = read.is_some();
        let (attachment, path) = app.core.attachment(&who.person, id, read).await?;
        let kept = (attachment.id.as_str(), attachment.extension.as_str());
        let given = given(&app, kept, side, (path, attachment.bytes)).await?;
        Ok::<_, CoreError>((attachment, given))
    };
    match opened.await {
        Ok((attachment, given)) => {
            let named = (attachment.name.as_str(), attachment.extension.as_str());
            handed(named, attachment.kind, given, headers.get(header::RANGE)).await
        }
        Err(error) => refuse(&error),
    }
}

/// The page a request was made about.
pub(crate) async fn page_of_request(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<ApprovalId>,
) -> Response {
    match app.core.picture_of(&who.person, id).await {
        Ok(picture) => (
            [
                (header::CONTENT_TYPE, "image/jpeg"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            picture,
        )
            .into_response(),
        Err(error) => refuse(&error),
    }
}

/// The file of a document the person keeps.
pub(crate) async fn document(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<ItemId>,
    Query(Screen { side }): Query<Screen>,
    headers: HeaderMap,
) -> Response {
    let opened = async {
        let (document, path) = app.core.document(&who.person, who.sight(), id).await?;
        let kept = (document.item_id.as_str(), document.extension.as_str());
        let given = given(&app, kept, side, (path, document.bytes)).await?;
        Ok::<_, CoreError>((document, given))
    };
    match opened.await {
        Ok((document, given)) => {
            let named = (document.name.as_str(), document.extension.as_str());
            handed(named, document.kind, given, headers.get(header::RANGE)).await
        }
        Err(error) => refuse(&error),
    }
}

/// A conversation as a Markdown file, made while it goes.
pub(crate) async fn transcript(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<ConversationId>,
) -> Response {
    let transcript = match app.core.transcript(who.person, id).await {
        Ok(transcript) => transcript,
        Err(error) => return refuse(&error),
    };
    let disposition = content_disposition("attachment", &format!("{}.md", transcript.title));
    let pieces = stream::unfold(transcript, |mut transcript| async move {
        let piece = transcript.next().await.map_err(io::Error::other);
        piece.transpose().map(|piece| (piece, transcript))
    });
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/markdown; charset=utf-8"),
        ),
        (header::CONTENT_DISPOSITION, disposition),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(NOTHING_RUNS),
        ),
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ),
    ];
    (headers, Body::from_stream(pieces)).into_response()
}

/// What a file of the person is answered with: nothing in it runs, and only our page shows it.
pub(crate) fn kept_headers(
    content: &'static str,
    disposition: HeaderValue,
    length: u64,
) -> HeaderMap {
    let mut headers = kept_headers_unsized(content, disposition);
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    headers
}

/// For one made while it goes, whose length is not known.
pub(crate) fn kept_headers_unsized(content: &'static str, disposition: HeaderValue) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content));
    headers.insert(header::CONTENT_DISPOSITION, disposition);
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(NOTHING_RUNS),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers
}

async fn serve(
    (name, extension): (&str, &str),
    (kind, bytes): (AttachmentKind, i64),
    mut file: File,
    range: Option<&HeaderValue>,
) -> Response {
    // Only what cannot carry a script is shown in place.
    let played = video_type(extension).or_else(|| audio_type(extension));
    let (content, disposition) = match (kind, played) {
        (AttachmentKind::Image, _) => (image_type(extension), "inline"),
        (_, Some(played)) => (played, "inline"),
        (AttachmentKind::Text | AttachmentKind::Other, None) => {
            ("application/octet-stream", "attachment")
        }
    };
    let disposition = content_disposition(disposition, name);
    let whole = u64::try_from(bytes).unwrap_or(0);
    // A video or a sound is played from wherever it is asked.
    let part = played
        .and(range)
        .and_then(|range| ranged(range.to_str().ok()?, whole));
    let (status, first, length) = match part {
        Some((first, last)) => (StatusCode::PARTIAL_CONTENT, first, last - first + 1),
        None => (StatusCode::OK, 0, whole),
    };
    if first > 0 && file.seek(io::SeekFrom::Start(first)).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let mut headers = kept_headers(content, disposition, length);
    if played.is_some() {
        headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    }
    if part.is_some() {
        let told = format!("bytes {first}-{}/{whole}", first + length - 1);
        if let Ok(told) = HeaderValue::from_str(&told) {
            headers.insert(header::CONTENT_RANGE, told);
        }
    }
    (status, headers, read_out(file, length)).into_response()
}

/// The first `length` bytes of a file as the body of an answer, read while it goes.
pub(crate) fn read_out(file: File, length: u64) -> Body {
    Body::from_stream(stream::unfold(Some(file.take(length)), |file| async {
        let mut file = file?;
        let mut piece = vec![0; PIECE];
        match file.read(&mut piece).await {
            Ok(0) => None,
            Ok(read) => {
                piece.truncate(read);
                Some((Ok::<_, io::Error>(piece), Some(file)))
            }
            Err(error) => Some((Err(error), None)),
        }
    }))
}

/// The first and last byte of the one range asked, inside a file of `whole` bytes.
fn ranged(range: &str, whole: u64) -> Option<(u64, u64)> {
    let (from, to) = range.strip_prefix("bytes=")?.split_once('-')?;
    let end = whole.checked_sub(1)?;
    let (first, last) = match from.parse::<u64>() {
        Ok(first) => (first, to.parse().map_or(end, |last: u64| last.min(end))),
        // The last so many bytes.
        Err(_) if from.is_empty() => (whole.saturating_sub(to.parse().ok()?), end),
        Err(_) => return None,
    };
    (first <= last).then_some((first, last))
}

fn video_type(extension: &str) -> Option<&'static str> {
    match extension {
        "mp4" => Some("video/mp4"),
        "mov" => Some("video/quicktime"),
        "webm" => Some("video/webm"),
        _ => None,
    }
}

fn audio_type(extension: &str) -> Option<&'static str> {
    match extension {
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "ogg" => Some("audio/ogg"),
        "m4a" => Some("audio/mp4"),
        "flac" => Some("audio/flac"),
        _ => None,
    }
}

/// The kind of refusal the screen has words for is told by the status.
pub(crate) fn refuse(error: &CoreError) -> Response {
    let status = match error {
        CoreError::TooBig => StatusCode::PAYLOAD_TOO_LARGE,
        CoreError::Store(StoreError::Full) => StatusCode::CONFLICT,
        CoreError::Store(StoreError::NotFound(_) | StoreError::Removed) => StatusCode::NOT_FOUND,
        CoreError::Files(files) if files.kind() == io::ErrorKind::StorageFull => {
            StatusCode::INSUFFICIENT_STORAGE
        }
        CoreError::Voice(_) => StatusCode::SERVICE_UNAVAILABLE,
        _ => {
            tracing::error!(error = error as &dyn std::error::Error, "a file failed");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    };
    status.into_response()
}

pub(crate) fn image_type(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

/// Whether it is shown or kept, and under what name.
pub(crate) fn content_disposition(how: &str, name: &str) -> HeaderValue {
    let disposition = format!("{how}; filename*=UTF-8''{}", encoded(name));
    // Only letters, digits and `%` can be in the name, so the value is always valid.
    HeaderValue::from_str(&disposition).unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

/// A name as a header may carry it: every byte that is not a letter or a digit escaped.
fn encoded(name: &str) -> String {
    let mut encoded = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() {
            encoded.push(char::from(byte));
        } else {
            // Writing to a string never fails.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_stays_inside_the_file() {
        assert_eq!(ranged("bytes=0-", 10), Some((0, 9)));
        assert_eq!(ranged("bytes=4-99", 10), Some((4, 9)));
        assert_eq!(ranged("bytes=-3", 10), Some((7, 9)));
        assert_eq!(ranged("bytes=12-", 10), None);
        assert_eq!(ranged("bytes=0-", 0), None);
        assert_eq!(ranged("items=0-", 10), None);
    }

    #[test]
    fn a_name_cannot_end_the_header_nor_add_to_it() {
        assert_eq!(
            encoded("a b\".txt\r\nX:1;é"),
            "a%20b%22%2Etxt%0D%0AX%3A1%3B%C3%A9"
        );
    }
}
