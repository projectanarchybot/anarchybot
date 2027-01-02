//! A bucket of our own on this machine, which answers as a service that speaks S3 does: the tests
//! never ask a real one.

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use anyhow::Result;
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use crate::serving::{Serving, locked};

/// How many objects one answer of a list holds, so that a list takes more than one.
const PAGE: usize = 3;
const NAME: &str = "copies";

#[derive(Debug, Default)]
struct Kept {
    /// The size of each one. Its bytes are in `folder`, so that what is measured beside it does
    /// not count them in memory.
    objects: BTreeMap<String, usize>,
    folder: PathBuf,
    /// The buckets made besides the one it starts with, as a service makes them.
    buckets: Vec<String>,
    /// Every object written, as often as it was.
    written: Vec<String>,
    /// A write to an object ending so is refused, once.
    refusing: Option<String>,
}

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakeBucket {
    kept: Arc<Mutex<Kept>>,
    address: String,
    origin: String,
    _serving: Serving,
    _folder: TempDir,
}

impl FakeBucket {
    pub const ACCESS_KEY: &str = "AKEXAMPLE";
    pub const SECRET: &str = "not-a-real-secret";
    /// Where it says the buckets it makes are.
    pub const REGION: &str = "eu-central-1";

    /// # Errors
    ///
    /// Fails when nothing can listen on this machine.
    pub async fn start() -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let kept = Arc::new(Mutex::new(Kept {
            folder: folder.path().to_owned(),
            ..Kept::default()
        }));
        // A copy is sent in parts larger than what axum takes when nothing is said.
        let router = Router::new()
            .fallback(answer)
            .layer(DefaultBodyLimit::disable())
            .with_state(Arc::clone(&kept));
        let serving = Serving::start(router).await?;
        Ok(Self {
            address: format!("{}/{NAME}", serving.origin),
            origin: serving.origin.clone(),
            kept,
            _serving: serving,
            _folder: folder,
        })
    }

    /// The endpoint with the bucket after it.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The service itself, without a bucket.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// The buckets it was asked to make.
    #[must_use]
    pub fn buckets(&self) -> Vec<String> {
        locked(&self.kept).buckets.clone()
    }

    /// The names of what it holds.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        locked(&self.kept).objects.keys().cloned().collect()
    }

    /// How many times an object whose name ends so was written.
    #[must_use]
    pub fn writes(&self, ending: &str) -> usize {
        let kept = locked(&self.kept);
        kept.written
            .iter()
            .filter(|name| name.ends_with(ending))
            .count()
    }

    /// Refuses the next write of an object whose name ends so.
    pub fn refuse(&self, ending: &str) {
        locked(&self.kept).refusing = Some(ending.to_owned());
    }
}

async fn answer(
    State(kept): State<Arc<Mutex<Kept>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let header = |name: &str| {
        let value = headers.get(name).and_then(|value| value.to_str().ok());
        value.unwrap_or_default().to_owned()
    };
    // The signature itself is checked against the published example, where it is made.
    let signed = format!("AWS4-HMAC-SHA256 Credential={}/", FakeBucket::ACCESS_KEY);
    let hash: String = Sha256::digest(&body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if !header(header::AUTHORIZATION.as_str()).starts_with(&signed)
        || header("x-amz-content-sha256") != hash
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut kept = locked(&kept);
    let below = uri.path().strip_prefix(&format!("/{NAME}"));
    let Some(below) = below else {
        return service(&mut kept, &method, &uri);
    };
    let name = below.trim_start_matches('/').to_owned();
    match method {
        Method::GET if name.is_empty() => list(&kept, uri.query().unwrap_or_default()),
        Method::GET => match kept.objects.get(&name).map(|_| fs::read(kept.file(&name))) {
            Some(Ok(object)) => object.into_response(),
            Some(Err(_)) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        },
        Method::PUT => {
            let refused = kept
                .refusing
                .as_ref()
                .is_some_and(|end| name.ends_with(end));
            if refused {
                kept.refusing = None;
                return StatusCode::FORBIDDEN.into_response();
            }
            if fs::write(kept.file(&name), &body).is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            kept.written.push(name.clone());
            kept.objects.insert(name, body.len());
            StatusCode::OK.into_response()
        }
        Method::DELETE => {
            kept.objects.remove(&name);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

/// What is asked of the service about its buckets: which there are, a new one, and where one is.
fn service(kept: &mut Kept, method: &Method, uri: &Uri) -> Response {
    let bucket = uri.path().trim_start_matches('/');
    match *method {
        Method::GET if bucket.is_empty() => {
            let buckets: String = kept
                .buckets
                .iter()
                .map(|name| format!("<Bucket><Name>{name}</Name></Bucket>"))
                .collect();
            format!("<ListAllMyBucketsResult><Buckets>{buckets}</Buckets></ListAllMyBucketsResult>")
                .into_response()
        }
        Method::PUT if !bucket.is_empty() => {
            kept.buckets.push(bucket.to_owned());
            StatusCode::OK.into_response()
        }
        Method::GET if uri.query() == Some("location=") => {
            let region = FakeBucket::REGION;
            format!("<LocationConstraint>{region}</LocationConstraint>").into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

impl Kept {
    /// Where the bytes of an object are. Its name has folders of its own, which a file has not.
    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(name.replace('/', "_"))
    }
}

/// A page of the list, after the object the query says to go on from.
fn list(kept: &Kept, query: &str) -> Response {
    let after = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("continuation-token="))
        .map(|token| token.replace("%2F", "/"))
        .unwrap_or_default();
    let mut rest = kept.objects.iter().filter(|(name, _)| **name > after);
    let mut contents = String::new();
    let mut last = "";
    for (name, size) in rest.by_ref().take(PAGE) {
        contents.push_str(&format!(
            "<Contents><Key>{name}</Key><Size>{size}</Size></Contents>"
        ));
        last = name;
    }
    let more = match rest.next() {
        Some(_) => format!(
            "<IsTruncated>true</IsTruncated><NextContinuationToken>{last}</NextContinuationToken>"
        ),
        None => "<IsTruncated>false</IsTruncated>".to_owned(),
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">{more}{contents}\
         </ListBucketResult>"
    )
    .into_response()
}
