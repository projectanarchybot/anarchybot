//! The photos of the people and of the groups, for who is of the house.

use std::sync::Arc;

use anarchy_core::{CoreError, picture_type};
use anarchy_store::{ConversationId, PersonId};
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;

use crate::{App, access::Who, backgrounds::kept_for_good};

#[derive(Deserialize)]
pub(crate) struct Kept {
    taken: i64,
}

pub(crate) async fn photo(
    State(app): State<Arc<App>>,
    Path(person): Path<PersonId>,
    Query(Kept { taken }): Query<Kept>,
) -> Response {
    kept_for_good(app.core.face_photo(person, taken).await, picture_type)
}

/// The picture of a group, for who sees the group.
pub(crate) async fn of_group(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(conversation): Path<ConversationId>,
) -> Response {
    if app.core.reach(&who.person, &conversation).await.is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    kept_for_good(app.core.group_photo(conversation).await, picture_type)
}

/// A photo as a tab sends it, in base64.
pub(crate) fn sent_photo(photo: &str) -> Result<Vec<u8>, CoreError> {
    STANDARD
        .decode(photo)
        .map_err(|_| CoreError::Invalid("this is not a photo the screen made"))
}
