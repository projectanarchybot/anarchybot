//! The files of e-mail as bytes, and a message as it was made. All of the person who asks, and
//! all of it from outside: nothing here runs.

use std::sync::Arc;

use anarchy_core::Who;
use anarchy_store::MailDraftId;
use axum::{
    Extension,
    body::Body,
    extract::{Query, State},
    http::{HeaderMap, HeaderName, HeaderValue, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    App,
    attachments::{content_disposition, image_type, keep_sent, kept_headers, refuse},
};

/// A frame where nothing runs and nothing of ours is reached: only the message, its own styles
/// and the pictures that came inside it.
const ORIGINAL: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; \
    sandbox; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";
/// The same, with pictures from the web, which tell who sent them that the message was opened.
const ORIGINAL_WITH_PICTURES: &str = "default-src 'none'; style-src 'unsafe-inline'; \
    img-src data: https:; sandbox; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";

#[derive(Deserialize)]
pub(crate) struct Put {
    draft: MailDraftId,
    name: String,
}

/// A file from this device, put with a draft.
pub(crate) async fn attach(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(Put { draft, name }): Query<Put>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let upload = app.core.upload_document(&name, who.person.clone());
    let keep = |upload| app.core.attach_to_mail(who.person, draft, upload);
    keep_sent(&app, &headers, body, upload, keep).await
}

#[derive(Deserialize)]
pub(crate) struct Came {
    id: String,
    part: String,
    /// What the screen reads of it, not its bytes.
    read: Option<u8>,
}

/// A file that came with a message, asked of the e-mail server now.
pub(crate) async fn file(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(Came { id, part, read }): Query<Came>,
) -> Response {
    if read.is_some() {
        return match app.core.mail_file_words(who.person, &id, &part).await {
            Ok(words) => words.into_response(),
            Err(error) => refuse(&error),
        };
    }
    let (name, bytes) = match app.core.mail_file(who.person, &id, &part).await {
        Ok(found) => found,
        Err(error) => return refuse(&error),
    };
    let extension = name.rsplit_once('.').map_or("", |(_, one)| one);
    // Only a picture is shown in place.
    let content = image_type(&extension.to_ascii_lowercase().replace("jpeg", "jpg"));
    let how = match content {
        "application/octet-stream" => "attachment",
        _ => "inline",
    };
    let disposition = content_disposition(how, &name);
    let headers = kept_headers(content, disposition, bytes.len() as u64);
    (headers, bytes).into_response()
}

#[derive(Deserialize)]
pub(crate) struct Made {
    id: String,
    pictures: Option<u8>,
    /// What stands where a picture was not loaded, in the words of the screen.
    #[serde(default)]
    label: String,
}

/// A message as it was made, for a frame of the page.
pub(crate) async fn original(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(Made {
        id,
        pictures,
        label,
    }): Query<Made>,
) -> Response {
    let pictures = pictures.is_some();
    let page = app.core.mail_original(who.person, &id, pictures, &label);
    let page = match page.await {
        Ok(page) => page,
        Err(error) => return refuse(&error),
    };
    let policy = match pictures {
        true => ORIGINAL_WITH_PICTURES,
        false => ORIGINAL,
    };
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_SECURITY_POLICY, policy),
    ];
    let mut response = (headers, page).into_response();
    // No name is looked up before someone asks for what is at it.
    response.headers_mut().insert(
        HeaderName::from_static("x-dns-prefetch-control"),
        HeaderValue::from_static("off"),
    );
    response
}
