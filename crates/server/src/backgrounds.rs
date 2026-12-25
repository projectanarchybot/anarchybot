//! The photo a person gave for the background of their menu: taken and given to them alone.

use std::sync::Arc;

use anarchy_core::{CoreError, Who};
use axum::{
    body::Bytes,
    extract::{Extension, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{App, attachments::refuse};

/// What the screen worked out of the photo.
#[derive(Deserialize)]
pub(crate) struct Taken {
    color: String,
}

pub(crate) async fn keep(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Query(Taken { color }): Query<Taken>,
    photo: Bytes,
) -> Response {
    let kept = app
        .core
        .keep_background_photo(who.person, photo.into(), color);
    match kept.await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refuse(&error),
    }
}

pub(crate) async fn photo(State(app): State<Arc<App>>, Extension(who): Extension<Who>) -> Response {
    let photo = app.core.background_photo(who.person).await;
    kept_for_good(photo, |_| "image/webp")
}

/// Each photo has an address of its own, so that the browser keeps it, and nothing between does.
pub(crate) fn kept_for_good(
    photo: Result<Option<Vec<u8>>, CoreError>,
    kind: impl FnOnce(&[u8]) -> &'static str,
) -> Response {
    match photo {
        Ok(Some(photo)) => {
            let headers = [
                (header::CONTENT_TYPE, kind(&photo)),
                (
                    header::CACHE_CONTROL,
                    "private, max-age=31536000, immutable",
                ),
            ];
            (headers, photo).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => refuse(&error),
    }
}
