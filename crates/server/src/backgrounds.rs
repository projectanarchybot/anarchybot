//! The photo a person gave for the background of their menu: taken and given to them alone.

use std::sync::Arc;

use anarchy_core::Who;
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

/// Each photo has an address of its own, so that the browser keeps it, and nothing between does.
pub(crate) async fn photo(State(app): State<Arc<App>>, Extension(who): Extension<Who>) -> Response {
    match app.core.background_photo(who.person).await {
        Ok(Some(photo)) => {
            let headers = [
                (header::CONTENT_TYPE, "image/webp"),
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
