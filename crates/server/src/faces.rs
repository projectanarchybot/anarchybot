//! The photo of a person, for who is of the house.

use std::sync::Arc;

use anarchy_core::picture_type;
use anarchy_store::PersonId;
use axum::{
    extract::{Path, Query, State},
    response::Response,
};
use serde::Deserialize;

use crate::{App, backgrounds::kept_for_good};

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
