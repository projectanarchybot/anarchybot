//! The icon by the clock of this computer and the window of the program, kept by a small program
//! beside the server: what the server tells it, and what the card "O programa" chooses of it.

use std::{future::Future, sync::Arc};

use anarchy_desk::{
    Choice,
    talk::{self, Ask, Hello, Live},
};
use anarchy_platform::{
    local::{Line, Listener},
    program,
};
use serde::Serialize;
use tokio::{io::BufReader, sync::watch, task::spawn_blocking};
use tokio_util::sync::CancellationToken;

use crate::{App, desk::Refused, wire::Reason};

#[derive(Debug, Default)]
pub(crate) struct ByTheClock {
    /// Whether the desktop shows icons, once the program of the icon said it.
    shown: watch::Sender<Option<bool>>,
    /// The person asked to stop it all.
    quit: CancellationToken,
}

impl ByTheClock {
    pub(crate) fn quit(&self) {
        self.quit.cancel();
    }

    pub(crate) fn quit_asked(&self) -> impl Future<Output = ()> + 'static {
        self.quit.clone().cancelled_owned()
    }
}

/// What the card "O programa" says of the window and the icon.
#[derive(Debug, Serialize)]
pub(crate) struct Opening {
    window: bool,
    icon: bool,
    /// The desktop shows no icons by the clock.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unshown: bool,
    /// There is no browser here that opens a window of its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unopened: bool,
}

/// `None` where there is no window nor icon to choose: a server with no screen, or one this
/// program does not start.
pub(crate) fn opening(app: &App) -> Option<Opening> {
    app.autostart.as_ref()?;
    let seen = *app.clock.shown.borrow();
    // What runs under the services of the person may not know of the screen it has.
    if !program::has_screen() && seen.is_none() && !Choice::written(&app.data) {
        return None;
    }
    let Choice { window, icon } = Choice::read(&app.data);
    Some(Opening {
        window,
        icon,
        unshown: seen == Some(false),
        unopened: program::browser(None).is_none(),
    })
}

/// Keeps what was chosen and has the program of the icon follow it, starting one when needed.
pub(crate) async fn choose(app: &App, choice: Choice) -> Result<(), Refused> {
    let refused = |error: std::io::Error| {
        let why = "could not keep how the program opens";
        tracing::error!(%error, "{why}");
        Refused::As(Reason::Server, why)
    };
    let Some(autostart) = app.autostart.clone() else {
        let why = "this server has no window to choose";
        return Err(Refused::As(Reason::Invalid, why));
    };
    choice.write(&app.data).map_err(refused)?;
    if talk::ask(&app.data, &Ask::Look).await.is_none() && choice.icon {
        let data = app.data.clone();
        let launched = spawn_blocking(move || {
            anarchy_desk::launch(&autostart.program, &autostart.options, &data)
        });
        let launched = launched.await.unwrap_or_else(|stopped| Err(stopped.into()));
        launched.map_err(refused)?;
    }
    Ok(())
}

/// Tells the program of the icon what the bots are doing, each time it changes.
pub(crate) async fn tell(app: Arc<App>, stop: CancellationToken) {
    let mut listener = match Listener::listen(&app.data, talk::LIVE).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::warn!(%error, "the icon by the clock will not hear from this server");
            return;
        }
    };
    // One that outlived the server before this one learns that there is a server again.
    let data = app.data.clone();
    app.spawn(async move {
        talk::ask(&data, &Ask::Look).await;
    });
    while let Some(Ok(line)) = stop.run_until_cancelled(listener.accept()).await {
        // Not given up with the server: it still says that the person stopped it.
        app.tasks
            .spawn(follow(Arc::clone(&app), line, stop.clone()));
    }
}

async fn follow(app: Arc<App>, line: Line, stop: CancellationToken) {
    let (read, mut write) = tokio::io::split(line);
    let heard = Arc::clone(&app);
    app.spawn(async move {
        let mut read = BufReader::new(read);
        while let Some(Hello { shown }) = talk::hear(&mut read).await {
            heard.clock.shown.send_replace(Some(shown));
        }
    });
    let mut changes = app.hub.changes();
    let mut told = None;
    loop {
        let (working, waiting) = app.hub.busy();
        let live = Live {
            working,
            waiting,
            stopped: app.clock.quit.is_cancelled(),
        };
        if told != Some(live) {
            if talk::say(&mut write, &live).await.is_err() {
                return;
            }
            told = Some(live);
        }
        if live.stopped {
            return;
        }
        tokio::select! {
            biased;
            () = app.clock.quit.cancelled() => {}
            () = stop.cancelled() => return,
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}
