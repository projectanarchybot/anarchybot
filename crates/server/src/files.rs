//! The files of the screen, from the web folder and nowhere else.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    extract::State,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
};

use crate::App;

/// Files in this folder carry a hash of their content in the name, so they never change.
const HASHED: &str = "assets/";

pub(crate) async fn file(State(app): State<Arc<App>>, uri: Uri) -> Response {
    let Some(name) = name(uri.path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(content) = read(&app.web, name).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cache = if name.starts_with(HASHED) {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let headers = [
        (header::CONTENT_TYPE, content_type(name)),
        (header::CACHE_CONTROL, cache),
    ];
    (headers, content).into_response()
}

/// The file a path asks for. Only plain names: nothing hidden, nothing that leaves the folder and
/// nothing encoded.
fn name(path: &str) -> Option<&str> {
    let name = match path.strip_prefix('/')? {
        "" => "index.html",
        name => name,
    };
    let is_plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    };
    name.split('/').all(is_plain).then_some(name)
}

async fn read(folder: &Path, name: &str) -> std::io::Result<Vec<u8>> {
    let folder = tokio::fs::canonicalize(folder).await?;
    let file: PathBuf = tokio::fs::canonicalize(folder.join(name)).await?;
    // A link inside the folder may point anywhere.
    if !file.starts_with(&folder) {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    tokio::fs::read(file).await
}

fn content_type(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_are_files() {
        assert_eq!(name("/"), Some("index.html"));
        assert_eq!(name("/assets/index-a1.js"), Some("assets/index-a1.js"));
        for path in [
            "/../secret",
            "/assets/../../secret",
            "/.env",
            "//etc/passwd",
            "/assets/",
            "/%2e%2e/secret",
            "/a\\b",
        ] {
            assert_eq!(name(path), None, "{path}");
        }
    }
}
