//! The files of the screen, from inside the program or from the web folder, and nowhere else.

use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};

use crate::App;

/// Files in this folder carry a hash of their content in the name, so they never change.
const HASHED: &str = "assets/";

/// Every file with its name, in order. Empty when the program was built without the screen.
static INSIDE: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/screen.rs"));

/// Where the files come from.
#[derive(Debug)]
pub(crate) enum Screen {
    Inside,
    Folder(PathBuf),
}

impl Screen {
    /// From `folder` when one is given, or from inside the program.
    pub(crate) fn new(folder: Option<PathBuf>) -> Option<Self> {
        match folder {
            Some(folder) => Some(Self::Folder(folder)),
            None => (!INSIDE.is_empty()).then_some(Self::Inside),
        }
    }

    /// The name of a file that begins and ends so: a built one has a mark of its content in
    /// between.
    pub(crate) async fn called(&self, start: &str, end: &str) -> Option<String> {
        let fits = |name: &str| name.starts_with(start) && name.ends_with(end);
        match self {
            Self::Inside => INSIDE
                .iter()
                .find(|(name, _)| fits(name))
                .map(|(name, _)| (*name).to_owned()),
            Self::Folder(folder) => {
                let (within, _) = start.rsplit_once('/')?;
                let mut entries = tokio::fs::read_dir(folder.join(within)).await.ok()?;
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let name = format!("{within}/{}", entry.file_name().to_string_lossy());
                    if fits(&name) {
                        return Some(name);
                    }
                }
                None
            }
        }
    }

    async fn read(&self, name: &str) -> Option<Cow<'static, [u8]>> {
        match self {
            Self::Inside => {
                let at = INSIDE.binary_search_by_key(&name, |(name, _)| name).ok()?;
                Some(Cow::Borrowed(INSIDE[at].1))
            }
            Self::Folder(folder) => read(folder, name).await.ok().map(Cow::Owned),
        }
    }
}

pub(crate) async fn file(State(app): State<Arc<App>>, uri: Uri, asked: HeaderMap) -> Response {
    let Some(name) = name(uri.path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    named(&app, name, &asked).await
}

/// One file of the screen by its name.
pub(crate) async fn named(app: &App, name: &str, asked: &HeaderMap) -> Response {
    // The build leaves a compressed copy beside every file that gains from it.
    let packed = if takes_brotli(asked) {
        app.screen.read(&format!("{name}.br")).await
    } else {
        None
    };
    let is_packed = packed.is_some();
    let content = match packed {
        Some(content) => Some(content),
        None => app.screen.read(name).await,
    };
    let Some(content) = content else {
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
        (header::VARY, "Accept-Encoding"),
    ];
    let mut response = (headers, content).into_response();
    if is_packed {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static("br"));
    }
    response
}

/// Browsers only say so on connections they trust.
fn takes_brotli(asked: &HeaderMap) -> bool {
    asked
        .get(header::ACCEPT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.split(',').any(|one| one.trim() == "br"))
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
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "webp" => "image/webp",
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
