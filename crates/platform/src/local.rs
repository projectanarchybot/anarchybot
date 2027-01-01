//! A line between two programs of the same person on this computer, by a name in a data folder:
//! here, what both systems do with it. Nobody of another account can write into it.

use tokio::io::{AsyncRead, AsyncWrite};

pub use crate::system::local::{Listener, connect};

/// One end of a line.
pub trait Duplex: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Duplex for T {}

/// One end of a line, whatever it is made of on this system.
pub type Line = Box<dyn Duplex>;

#[cfg(test)]
mod tests {
    use std::{io, time::Duration};

    use anyhow::{Context, Result, ensure};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        time::sleep,
    };

    use super::*;

    /// Catches a line that two programs of one folder could both hold, or that stays taken after
    /// its holder is gone.
    #[tokio::test]
    async fn one_listens_at_a_time_and_hears_who_connects() -> Result<()> {
        let data = tempfile::tempdir()?;
        ensure!(connect(data.path(), "ask").await.is_err(), "nobody listens");
        let mut listener = Listener::listen(data.path(), "ask")
            .await
            .context("first")?;
        let second = Listener::listen(data.path(), "ask").await;
        ensure!(taken(&second), "a second one was told {second:?}");

        let (held, said) = tokio::join!(listener.accept(), async {
            let mut line = connect(data.path(), "ask").await.context("connect")?;
            line.write_all(b"word").await?;
            anyhow::Ok(line)
        });
        let mut heard = [0; 4];
        held.context("accept")?.read_exact(&mut heard).await?;
        drop(said?);

        ensure!(&heard == b"word");
        drop(listener);
        // Windows closes a pipe only once the runtime has had its turn.
        let mut again = Listener::listen(data.path(), "ask").await;
        for _ in 0..100 {
            if !taken(&again) {
                break;
            }
            sleep(Duration::from_millis(10)).await;
            again = Listener::listen(data.path(), "ask").await;
        }
        again.context("the name stayed taken")?;
        Ok(())
    }

    fn taken(listened: &io::Result<Listener>) -> bool {
        matches!(listened, Err(error) if error.kind() == io::ErrorKind::AddrInUse)
    }
}
