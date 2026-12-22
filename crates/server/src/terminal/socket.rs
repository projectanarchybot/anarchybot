//! The socket of one terminal, apart from the one of the conversations, so that a noisy command
//! never delays them. Bytes go in and out as binary frames; a text frame says how many bytes of
//! output the browser already showed.

use std::{sync::Arc, time::Duration};

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use tokio::time::{Instant, interval_at, timeout};

use super::{Terminal, screen::Watching};

pub(crate) async fn serve(socket: WebSocket, terminal: Arc<Terminal>, ping_every: Duration) {
    let (mut sink, mut stream) = socket.split();
    let mut watching: Watching = terminal.watch();
    let window = watching.window();
    let to_browser = async {
        let mut ping = interval_at(Instant::now() + ping_every, ping_every);
        loop {
            let message = tokio::select! {
                output = watching.out.recv() => match output {
                    Some(output) => Message::Binary(output),
                    None => break,
                },
                _ = ping.tick() => Message::Ping(Default::default()),
            };
            if sink.send(message).await.is_err() {
                return;
            }
        }
        // Failing means the connection already fell.
        let _ = sink.close().await;
    };
    let from_browser = async {
        // A browser that answers no ping is gone.
        let silence = ping_every * 5 / 2;
        while let Ok(Some(Ok(message))) = timeout(silence, stream.next()).await {
            match message {
                Message::Binary(typed) => {
                    if terminal.input().send(typed.into()).await.is_err() {
                        break;
                    }
                }
                Message::Text(showed) => {
                    let Ok(bytes) = showed.parse() else {
                        break;
                    };
                    window.showed(bytes);
                }
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Close(_) => break,
            }
        }
    };
    // Ended from outside, it is dropped where it is: nothing more goes in or out.
    tokio::select! {
        () = to_browser => {}
        () = from_browser => {}
        () = terminal.stopped().cancelled() => {}
    }
}
