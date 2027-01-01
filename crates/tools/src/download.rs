//! A large file from an address written into the program, or given by its maker: goes on where it
//! was cut when its size is known, never grows past what is expected and, when a sum is given, is
//! only there once it is right.

use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use http_body_util::{BodyExt, Full};
use hyper::{Request, StatusCode, body::Incoming, header};
use sha2::{Digest, Sha256, Sha512};
use tokio::{
    fs::{self, File},
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::{Address, Http, http::read_body};

const REDIRECTS: usize = 5;
const PIECE: usize = 64 * 1024;
/// How long [`read`] waits.
const LOOK: Duration = Duration::from_secs(20);
/// What one whose size nobody said may weigh.
const MOST_UNTOLD: u64 = 2 * 1000 * 1000 * 1000;

#[derive(Debug, Clone, Copy)]
pub struct Wanted<'a> {
    pub address: &'a str,
    /// Without it, a download that was cut starts again.
    pub bytes: Option<u64>,
    /// In hexadecimal, the SHA-256 or the SHA-512: which one its length says.
    pub sum: Option<&'a str>,
}

/// The sum being made, of the kind of the one expected.
enum Summing {
    Short(Sha256),
    Long(Sha512),
}

impl Summing {
    fn of(expected: Option<&str>) -> Self {
        if expected.is_some_and(|sum| sum.len() == 128) {
            Self::Long(Sha512::new())
        } else {
            Self::Short(Sha256::new())
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            Self::Short(sum) => sum.update(data),
            Self::Long(sum) => sum.update(data),
        }
    }

    fn hex(self) -> String {
        let bytes = match self {
            Self::Short(sum) => sum.finalize().to_vec(),
            Self::Long(sum) => sum.finalize().to_vec(),
        };
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("the download did not come through")]
    Network,
    #[error("there is nothing at this address")]
    Missing,
    #[error("what was downloaded is not what was expected")]
    Checksum,
    #[error("the download was cancelled")]
    Cancelled,
    #[error(transparent)]
    Write(#[from] io::Error),
}

/// Leaves the file at `into`, adding to `done` each byte of it that is there. What a cut
/// download left beside it is continued from.
///
/// # Errors
///
/// Fails when it does not arrive whole and right, or cannot be written.
pub async fn download(
    http: &Http,
    wanted: Wanted<'_>,
    into: &Path,
    done: &AtomicU64,
    cancel: &CancellationToken,
) -> Result<(), DownloadError> {
    if let Some(bytes) = wanted.bytes
        && fs::metadata(into)
            .await
            .is_ok_and(|file| file.len() == bytes)
    {
        done.fetch_add(bytes, Ordering::Relaxed);
        return Ok(());
    }
    let mut part = into.as_os_str().to_owned();
    part.push(".part");
    let part = Path::new(&part);
    let (mut sum, mut have) = summed(part, wanted.sum).await?;
    let most = wanted.bytes.unwrap_or(MOST_UNTOLD);
    if wanted.bytes.is_none() || have > most {
        (sum, have) = (Summing::of(wanted.sum), 0);
    }
    if wanted.bytes.is_none_or(|bytes| have < bytes) {
        let arrives = async {
            let (status, mut body) = open(http, wanted.address, have).await?;
            // A server that does not go on from a point sends the whole again.
            if status != StatusCode::PARTIAL_CONTENT {
                (sum, have) = (Summing::of(wanted.sum), 0);
            }
            let mut file = File::options()
                .create(true)
                .write(true)
                .append(have > 0)
                .truncate(have == 0)
                .open(part)
                .await?;
            done.fetch_add(have, Ordering::Relaxed);
            while let Some(frame) = body.frame().await {
                let frame = frame.map_err(|_| DownloadError::Network)?;
                let Some(data) = frame.data_ref() else {
                    continue;
                };
                have += data.len() as u64;
                if have > most {
                    return Err(DownloadError::Checksum);
                }
                sum.update(data);
                file.write_all(data).await?;
                done.fetch_add(data.len() as u64, Ordering::Relaxed);
            }
            file.flush().await?;
            Ok(())
        };
        tokio::select! {
            () = cancel.cancelled() => return Err(DownloadError::Cancelled),
            arrived = arrives => arrived?,
        }
    } else {
        done.fetch_add(have, Ordering::Relaxed);
    }
    if wanted.bytes.is_some_and(|bytes| have < bytes) {
        return Err(DownloadError::Network);
    }
    if let Some(expected) = wanted.sum
        && sum.hex() != expected
    {
        fs::remove_file(part).await?;
        return Err(DownloadError::Checksum);
    }
    fs::rename(part, into).await?;
    Ok(())
}

/// What an address answers, when it is no more than `limit` bytes.
///
/// # Errors
///
/// Fails when it does not answer, or answers more.
pub async fn read(http: &Http, address: &str, limit: usize) -> Result<Vec<u8>, DownloadError> {
    let answered = async {
        let (_, body) = open(http, address, 0).await?;
        match read_body(body, limit).await {
            Ok((read, false)) => Ok(read),
            _ => Err(DownloadError::Network),
        }
    };
    timeout(LOOK, answered)
        .await
        .map_err(|_| DownloadError::Network)?
}

/// The sum of what is already there, to be continued.
async fn summed(part: &Path, expected: Option<&str>) -> io::Result<(Summing, u64)> {
    let mut sum = Summing::of(expected);
    let mut have = 0;
    let mut file = match File::open(part).await {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((sum, have)),
        Err(error) => return Err(error),
    };
    let mut piece = vec![0; PIECE];
    loop {
        let read = file.read(&mut piece).await?;
        if read == 0 {
            return Ok((sum, have));
        }
        sum.update(&piece[..read]);
        have += read as u64;
    }
}

/// The answer at an address, following where it points. Nothing is sent that could be taken
/// elsewhere, and only encrypted addresses, or ones of this machine, are asked.
async fn open(
    http: &Http,
    address: &str,
    from: u64,
) -> Result<(StatusCode, Incoming), DownloadError> {
    let mut address = Address::parse(address).map_err(|_| DownloadError::Network)?;
    for _ in 0..=REDIRECTS {
        if !address.is_private() || address.is_metadata() {
            return Err(DownloadError::Network);
        }
        let mut request = Request::builder()
            .uri(address.uri())
            .header(header::USER_AGENT, "anarchy");
        if from > 0 {
            request = request.header(header::RANGE, format!("bytes={from}-"));
        }
        let request = request
            .body(Full::default())
            .map_err(|_| DownloadError::Network)?;
        let response = http
            .send(request)
            .await
            .map_err(|_| DownloadError::Network)?;
        let status = response.status();
        if status.is_redirection() {
            let to = response.headers().get(header::LOCATION);
            let to = to.and_then(|to| address.resolve(to.to_str().ok()?));
            address = to.ok_or(DownloadError::Network)?;
            continue;
        }
        return match status {
            StatusCode::OK | StatusCode::PARTIAL_CONTENT => Ok((status, response.into_body())),
            StatusCode::NOT_FOUND => Err(DownloadError::Missing),
            _ => Err(DownloadError::Network),
        };
    }
    Err(DownloadError::Network)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use tokio::net::TcpListener;

    use super::*;

    const WHOLE: &[u8] = b"the whole of what is downloaded";

    /// Serves [`WHOLE`] once, from where the request asks, and says what was asked.
    async fn serve() -> Result<(String, tokio::task::JoinHandle<io::Result<String>>)> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}/file", listener.local_addr()?);
        let asked = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await?;
            let mut request = vec![0; 2048];
            let read = stream.read(&mut request).await?;
            let request = String::from_utf8_lossy(&request[..read]).to_lowercase();
            let from = request
                .split("range: bytes=")
                .nth(1)
                .and_then(|rest| rest.split('-').next()?.parse::<usize>().ok());
            let status = if from.is_some() { 206 } else { 200 };
            let body = &WHOLE[from.unwrap_or_default()..];
            let head = format!(
                "HTTP/1.1 {status} OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).await?;
            stream.write_all(body).await?;
            stream.shutdown().await?;
            Ok(request)
        });
        Ok((address, asked))
    }

    fn sum() -> String {
        Sha256::digest(WHOLE)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// What the download answered, and how many bytes it says are there.
    async fn get(
        address: &str,
        expected: &str,
        into: &Path,
    ) -> Result<(Result<(), DownloadError>, u64)> {
        let wanted = Wanted {
            address,
            bytes: Some(WHOLE.len() as u64),
            sum: Some(expected),
        };
        let done = AtomicU64::new(0);
        let cancel = CancellationToken::new();
        let got = download(&Http::new()?, wanted, into, &done, &cancel).await;
        Ok((got, done.into_inner()))
    }

    #[tokio::test]
    async fn goes_on_where_it_was_cut() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let into = folder.path().join("file");
        fs::write(folder.path().join("file.part"), &WHOLE[..10]).await?;
        let (address, asked) = serve().await?;
        let (got, done) = get(&address, &sum(), &into).await?;
        got?;
        assert!(asked.await??.contains("range: bytes=10-"));
        assert_eq!(done, WHOLE.len() as u64);
        assert_eq!(fs::read(&into).await?, WHOLE);
        Ok(())
    }

    #[tokio::test]
    async fn nothing_is_left_of_what_is_not_what_was_expected() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let into = folder.path().join("file");
        let (address, _asked) = serve().await?;
        let (got, _) = get(&address, &"0".repeat(64), &into).await?;
        assert!(matches!(got, Err(DownloadError::Checksum)));
        let mut left = fs::read_dir(folder.path()).await?;
        assert!(left.next_entry().await.context("the folder")?.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn a_maker_that_gives_the_long_sum_is_checked_by_it() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let into = folder.path().join("file");
        let (address, _asked) = serve().await?;
        let (got, _) = get(&address, &"0".repeat(128), &into).await?;
        assert!(matches!(got, Err(DownloadError::Checksum)));

        let long: String = Sha512::digest(WHOLE)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        fs::write(folder.path().join("file.part"), &WHOLE[..10]).await?;
        let (address, _asked) = serve().await?;
        let (got, _) = get(&address, &long, &into).await?;
        got?;
        assert_eq!(fs::read(&into).await?, WHOLE);
        Ok(())
    }

    #[tokio::test]
    async fn without_a_size_or_a_sum_it_is_taken_whole() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let into = folder.path().join("file");
        fs::write(folder.path().join("file.part"), "left over").await?;
        let (address, asked) = serve().await?;
        let wanted = Wanted {
            address: &address,
            bytes: None,
            sum: None,
        };
        let done = AtomicU64::new(0);
        let cancel = CancellationToken::new();
        download(&Http::new()?, wanted, &into, &done, &cancel).await?;
        assert!(!asked.await??.contains("range"));
        assert_eq!(fs::read(&into).await?, WHOLE);
        Ok(())
    }

    #[tokio::test]
    async fn only_encrypted_or_of_this_machine() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let into = folder.path().join("file");
        let (got, _) = get("http://example.com/file", &sum(), &into).await?;
        assert!(matches!(got, Err(DownloadError::Network)));
        Ok(())
    }
}
