//! The one way bytes come in and go out over HTTP. The rest goes through the socket.

use std::{fmt::Write as _, io, sync::Arc};

use anarchy_core::{CoreError, LARGEST_FILE, Upload, Who};
use anarchy_store::{
    ApprovalId, AttachmentId, AttachmentKind, ConversationId, ItemId, PersonId, StoreError,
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
use tokio::{fs::File, io::AsyncReadExt};

use crate::App;

/// How much of a file is read at a time.
const PIECE: usize = 64 * 1024;
/// What a file from the person may do when a browser opens it: nothing.
const NOTHING_RUNS: &str = "default-src 'none'; sandbox";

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
    if too_big(&headers) {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    answer(receive(&app, sent, who.person, body).await)
}

#[derive(Deserialize)]
pub(crate) struct Named {
    name: String,
}

/// A file the person keeps as a document, outside any conversation.
pub(crate) async fn keep_document(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(Named { name }): Query<Named>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if too_big(&headers) {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let kept = async {
        let mut upload = app.core.upload_document(&name, who.person).await?;
        if !take(&mut upload, body).await? {
            return Ok(None);
        }
        let item = app.core.keep_upload(upload).await?;
        Ok(Some(json(&item)?))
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

/// Whether what is announced is more than one file may weigh.
pub(crate) fn too_big(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|length| length.to_str().ok()?.parse::<u64>().ok())
        .is_some_and(|length| length > LARGEST_FILE)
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
}

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<AttachmentId>,
    Query(Asked { read }): Query<Asked>,
) -> Response {
    let opened = async {
        let read = read.is_some();
        let (attachment, path) = app.core.attachment(&who.person, id, read).await?;
        let file = File::open(path).await?;
        Ok::<_, CoreError>((attachment, file))
    };
    match opened.await {
        Ok((attachment, file)) => serve(
            (&attachment.name, &attachment.extension),
            (attachment.kind, attachment.bytes),
            file,
        ),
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
) -> Response {
    let opened = async {
        let (document, path) = app.core.document(who.sight(), id).await?;
        let file = File::open(path).await?;
        Ok::<_, CoreError>((document, file))
    };
    match opened.await {
        Ok((document, file)) => serve(
            (&document.name, &document.extension),
            (document.kind, document.bytes),
            file,
        ),
        Err(error) => refuse(&error),
    }
}

fn serve(
    (name, extension): (&str, &str),
    (kind, bytes): (AttachmentKind, i64),
    file: File,
) -> Response {
    // Only what cannot carry a script is shown in place.
    let (kind, disposition) = match kind {
        AttachmentKind::Image => (image_type(extension), "inline"),
        AttachmentKind::Text | AttachmentKind::Other => ("application/octet-stream", "attachment"),
    };
    let disposition = format!("{disposition}; filename*=UTF-8''{}", encoded(name));
    // Only letters, digits and `%` can be in the name, so the value is always valid.
    let disposition = HeaderValue::from_str(&disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static(kind)),
        (header::CONTENT_DISPOSITION, disposition),
        (header::CONTENT_LENGTH, HeaderValue::from(bytes)),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(NOTHING_RUNS),
        ),
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ),
    ];
    let pieces = stream::unfold(Some(file), |file| async {
        let mut file = file?;
        let mut piece = vec![0; PIECE];
        match file.read(&mut piece).await {
            Ok(0) => None,
            Ok(read) => {
                piece.truncate(read);
                Some((Ok(piece), Some(file)))
            }
            Err(error) => Some((Err(error), None)),
        }
    });
    (headers, Body::from_stream(pieces)).into_response()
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

fn image_type(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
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
    fn a_name_cannot_end_the_header_nor_add_to_it() {
        assert_eq!(
            encoded("a b\".txt\r\nX:1;é"),
            "a%20b%22%2Etxt%0D%0AX%3A1%3B%C3%A9"
        );
    }
}
