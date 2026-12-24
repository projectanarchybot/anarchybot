//! Passing a request of a browser on to a server, a piece at a time: what the preview and the
//! wall of the browser of the agents share.

use std::future::Future;

use hyper::{
    HeaderMap, Request, Response,
    body::{Body, Incoming},
    client::conn::http1,
    header::{self, HeaderValue},
    upgrade::OnUpgrade,
};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite, copy_bidirectional};

/// About one connection, not about what is sent.
const HOP_BY_HOP: [&str; 7] = [
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
];

/// Keeps what asks for another protocol: `Connection` and `Upgrade` go on only together.
pub fn drop_hop_by_hop(headers: &mut HeaderMap) {
    for name in HOP_BY_HOP {
        headers.remove(name);
    }
    if headers.contains_key(header::UPGRADE) {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
    } else {
        headers.remove(header::CONNECTION);
    }
}

/// Asks `request` over a connection already made. The connection goes on while the answer is read,
/// and until then or until `until` ends.
pub async fn send_over<S, B>(
    stream: S,
    request: Request<B>,
    until: impl Future<Output = ()> + Send + 'static,
) -> Option<Response<Incoming>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await.ok()?;
    tokio::spawn(async move {
        tokio::select! {
            // Failing means the server closed it, which whoever reads the answer learns.
            _ = connection.with_upgrades() => {}
            () = until => {}
        }
    });
    sender.send_request(request).await.ok()
}

/// Joins the two ends of a connection that changed protocols.
pub async fn bridge(from_browser: OnUpgrade, from_server: OnUpgrade) {
    if let (Ok(browser), Ok(server)) = tokio::join!(from_browser, from_server) {
        // Failing means one of the two ends closed.
        let _ = copy_bidirectional(&mut TokioIo::new(browser), &mut TokioIo::new(server)).await;
    }
}
