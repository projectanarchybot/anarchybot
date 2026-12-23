//! A service of ours on this machine, for the tests that need one to be asked.

use std::net::Ipv4Addr;

use anyhow::Result;
use axum::Router;
use tokio::{net::TcpListener, task::JoinHandle};

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct Serving {
    pub origin: String,
    task: JoinHandle<()>,
}

impl Drop for Serving {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Serving {
    /// # Errors
    ///
    /// Fails when nothing can listen on this machine.
    pub async fn start(router: Router) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let origin = format!("http://{}", listener.local_addr()?);
        let task = tokio::spawn(async move {
            // Ends only when aborted.
            let _ = axum::serve(listener, router).await;
        });
        Ok(Self { origin, task })
    }
}
