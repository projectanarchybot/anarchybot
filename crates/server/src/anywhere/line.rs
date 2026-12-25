//! The line to the bridge, kept up while this computer is of an account or joining one, and what
//! serves its name while it has one.

use std::{pin::pin, sync::Arc, time::Duration};

use anarchy_line::{
    ALPN, EXPORTER, Event, Identity, Join, Limits, Line, Message, Purpose, Stream, VERSION,
};
use anarchy_tools::{Http, provider};
use anyhow::{Context, Result, bail};
use axum::Extension;
use rustls::{CertificateError, ClientConfig, pki_types::ServerName};
use tokio::{
    net::TcpStream,
    time::{Instant, interval, sleep, timeout},
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_util::sync::CancellationToken;

use super::{Owes, Service, chance, watch};
use crate::{
    App,
    access::Door,
    house, http,
    https::{self, CertificateSource, Certificates, Https, Visitors},
};

const LIMITS: Limits = Limits {
    streams: 128,
    window: 256 * 1024,
    ping_every: Some(Duration::from_secs(45)),
    silence: Duration::from_secs(100),
};
/// To reach the bridge, and then to hear who this home is to it.
const CONNECT: Duration = Duration::from_secs(15);
/// How often the certificate and the addresses of this computer are looked at.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(5);
const LONGEST_WAIT: Duration = Duration::from_secs(5 * 60);
/// A line that lasted this long was well, and the waits begin again.
const LASTED: Duration = Duration::from_secs(60);
/// For what is open in the line to end when it is let go.
const GOODBYE: Duration = Duration::from_secs(2);

/// Has the screens told how the account is, and who waits at the door.
pub(crate) fn changed(app: &App) {
    app.anywhere.bump();
    app.hub.mark_changed();
}

/// The name of the account while it is served: its certificate, kept current, and who comes
/// straight to this computer. Dropped, all of it stops.
struct Served {
    name: String,
    visitors: Visitors,
    certificates: Arc<Certificates>,
    /// Someone may come straight to this computer.
    direct: bool,
    stop: CancellationToken,
}

impl Drop for Served {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Served {
    fn start(app: &Arc<App>, service: &Service, name: String) -> Result<Self> {
        let stop = app.stop.child_token();
        let mut https = Https::new(&name, None)?;
        https.certificate = CertificateSource::Authority {
            directory: service.authority.clone(),
            root: service.root.clone(),
        };
        https.retry = service.certificate_retry;
        https.settle = service.settle;
        // Beside the key of this home, which lasts as long as its name.
        https.record = Some(app.anywhere.folder.clone());
        let folder = app.anywhere.folder.join(https::FOLDER);
        let (certificates, keeping) = https::current(&https, folder, stop.clone())?;
        app.tasks.spawn(keeping);
        // A service to test with is on this machine, where the guard of the web does not go.
        let http = match service.root {
            Some(_) => Http::new(),
            None => Http::public(),
        }?;
        let watching = watch::run(
            Arc::clone(app),
            name.clone(),
            service.log.clone(),
            service.watch,
            http,
        );
        app.tasks
            .spawn(stop.clone().run_until_cancelled_owned(watching));
        app.access.set_account(Some(https.origin()));
        let router = http::router(Arc::clone(app)).layer(Extension(Door::Anywhere));
        let visitors = Visitors::new(router, Arc::clone(&certificates), stop.clone());
        // Another program may have the port: then all come by the bridge.
        let listeners = https::everywhere(service.port)
            .inspect_err(|error| tracing::info!(%error, "nobody comes straight to this computer"))
            .unwrap_or_default();
        let direct = !listeners.is_empty();
        for listener in listeners {
            let visitors = visitors.clone();
            app.tasks
                .spawn(async move { visitors.accept(listener).await });
        }
        Ok(Self {
            name,
            visitors,
            certificates,
            direct,
            stop,
        })
    }

    fn visit(&self, app: &App, stream: Stream, visitor: std::net::SocketAddr) {
        // Refused, the connection is reset as it is dropped.
        if let Some(place) = self.visitors.admit(visitor.ip()) {
            let visitors = self.visitors.clone();
            app.tasks.spawn(visitors.receive(stream, visitor, place));
        }
    }
}

/// Serves the name of the account, and stops serving one no longer ours.
fn follow(app: &Arc<App>, service: &Service, served: &mut Option<Served>) {
    let name = app.anywhere.name();
    if served.as_ref().map(|served| &served.name) == name.as_ref() {
        return;
    }
    *served = None;
    app.access.set_account(None);
    if let Some(name) = name {
        match Served::start(app, service, name) {
            Ok(started) => *served = Some(started),
            Err(error) => tracing::warn!(error = %format!("{error:#}"), "the name is not served"),
        }
    }
}

/// Keeps the line, until `stop`.
pub(crate) async fn run(app: Arc<App>, stop: CancellationToken) {
    let Some(service) = &app.anywhere.service else {
        return;
    };
    let mut served = None;
    let mut failed = 0;
    while !stop.is_cancelled() {
        follow(&app, service, &mut served);
        if !app.anywhere.wanted() {
            stop.run_until_cancelled(app.anywhere.asked.notified())
                .await;
            continue;
        }
        let began = Instant::now();
        let ended = keep(&app, service, &mut served, &stop).await;
        if began.elapsed() >= LASTED {
            failed = 0;
        }
        if stop.is_cancelled() || !app.anywhere.wanted() {
            continue;
        }
        let error = ended.err();
        if let Some(error) = &error {
            tracing::warn!(error = %format!("{error:#}"), "the bridge is not reached");
        }
        app.anywhere
            .fell(error.is_some_and(|error| of_the_clock(&error)));
        changed(&app);
        let wait = wait(service.retry, failed);
        failed += 1;
        tokio::select! {
            () = sleep(wait) => {}
            () = app.anywhere.asked.notified() => {}
            () = stop.cancelled() => {}
        }
    }
}

/// Twice as long after each failure, each wait shortened by chance so that the homes of a bridge
/// that comes back do not all come at once.
fn wait(first: Duration, failed: u32) -> Duration {
    let whole = first.saturating_mul(1 << failed.min(16)).min(LONGEST_WAIT);
    whole - chance(whole / 2)
}

/// The certificate of the bridge looked out of date, which a wrong clock makes of a good one.
fn of_the_clock(error: &anyhow::Error) -> bool {
    let cause = error
        .downcast_ref::<std::io::Error>()
        .and_then(|error| error.get_ref()?.downcast_ref::<rustls::Error>());
    matches!(
        cause,
        Some(rustls::Error::InvalidCertificate(
            CertificateError::Expired
                | CertificateError::NotValidYet
                | CertificateError::ExpiredContext { .. }
                | CertificateError::NotValidYetContext { .. }
        ))
    )
}

/// The connection to the bridge, and what only it exports, for the home to sign.
async fn connect(service: &Service) -> Result<(TlsStream<TcpStream>, [u8; 32])> {
    let connection = TcpStream::connect(&service.bridge).await?;
    connection.set_nodelay(true)?;
    let mut config = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(https::trusted(service.root.as_deref())?)
        .with_no_client_auth();
    config.alpn_protocols = vec![ALPN.to_vec()];
    let name = ServerName::try_from(format!("bridge.{}", service.domain))?;
    let connection = TlsConnector::from(Arc::new(config))
        .connect(name, connection)
        .await?;
    let session = connection
        .get_ref()
        .1
        .export_keying_material([0; 32], EXPORTER, None)?;
    Ok((connection, session))
}

/// One line, from its opening to its end.
async fn keep(
    app: &Arc<App>,
    service: &Service,
    served: &mut Option<Served>,
    stop: &CancellationToken,
) -> Result<()> {
    let identity = app.anywhere.identity()?;
    let (connection, session) = timeout(CONNECT, connect(service)).await??;
    let (line, mut events, driving) = anarchy_line::run(connection, LIMITS);
    let mut driving = pin!(driving);
    line.say(&Message::Hello {
        version: VERSION,
        key: identity.public(),
        proof: identity.sign(Purpose::Hello, &session),
    });
    let mut talk = Talk {
        app,
        service,
        line: &line,
        identity,
        answered: false,
        joining: None,
        reach: None,
        issuer: None,
    };
    let mut look = interval(LOOK_EVERY);
    let mut first = pin!(sleep(CONNECT));
    loop {
        let go_on = tokio::select! {
            ended = &mut driving => {
                // What it said before closing counts.
                while let Ok(event) = events.try_recv() {
                    talk.hear(event, served)?;
                }
                return ended.context("the line fell");
            }
            Some(event) = events.recv() => talk.hear(event, served)?,
            () = app.anywhere.asked.notified() => talk.pay(served),
            _ = look.tick() => talk.look(served),
            () = &mut first, if !talk.answered => bail!("the bridge did not answer"),
            () = stop.cancelled() => false,
        };
        if !go_on {
            line.close();
            // What is still open after a while is cut with the line.
            let _ = timeout(GOODBYE, driving).await;
            return Ok(());
        }
    }
}

/// What is said on one line. Its methods answer whether the line is still wanted.
struct Talk<'a> {
    app: &'a Arc<App>,
    service: &'a Service,
    line: &'a Line,
    identity: Identity,
    /// The bridge said who this home is to it.
    answered: bool,
    joining: Option<String>,
    reach: Option<Message>,
    issuer: Option<String>,
}

impl Talk<'_> {
    fn hear(&mut self, event: Event, served: &mut Option<Served>) -> Result<bool> {
        let anywhere = &self.app.anywhere;
        match event {
            Event::Said(Message::Welcome {
                name,
                label,
                ticket_key,
                time,
                ..
            }) => {
                anywhere.welcomed(name, label, ticket_key, time)?;
            }
            Event::Said(Message::Unlinked { time }) => anywhere.unlinked(time)?,
            Event::Said(Message::Refused { reason }) => {
                anywhere.refused(reason);
                changed(self.app);
                bail!("the bridge refused: {reason:?}");
            }
            Event::Said(_) => return Ok(true),
            Event::Opened(stream, visitor) => {
                if let Some(served) = served {
                    served.visit(self.app, stream, visitor);
                }
                return Ok(true);
            }
        }
        self.answered = true;
        let wanted = self.pay(served);
        changed(self.app);
        Ok(wanted)
    }

    /// Says what the home has yet to say, once the bridge said who it is.
    fn pay(&mut self, served: &mut Option<Served>) -> bool {
        follow(self.app, self.service, served);
        if !self.answered {
            return true;
        }
        match self.app.anywhere.owes() {
            Owes::Leave => {
                self.line.say(&Message::Leave {});
            }
            Owes::Join(code) if self.joining.as_ref() != Some(&code) => {
                let asked = Join::Code { code: code.clone() };
                self.line.say(&Message::Join(asked));
                self.joining = Some(code);
            }
            Owes::Join(_) => {}
            Owes::Nothing => {
                self.look(served);
            }
            Owes::Goodbye => return false,
        }
        true
    }

    /// Tells the bridge what changed of where this computer is, and the screens what changed of
    /// its certificate.
    fn look(&mut self, served: &mut Option<Served>) -> bool {
        let wanted = self.app.anywhere.wanted();
        let Some(served) = served.as_ref().filter(|_| self.answered) else {
            return wanted;
        };
        let reach = Message::Reach {
            house: served.direct.then(house::address).flatten(),
            house_port: None,
            internet: served.direct.then(house::internet_address).flatten(),
        };
        if self.reach.as_ref() != Some(&reach) {
            self.line.say(&reach);
            self.reach = Some(reach);
        }
        let account = served.certificates.account();
        if let Some(account) = account.filter(|account| self.issuer.as_ref() != Some(account)) {
            self.line.say(&Message::Issuer {
                proof: self.identity.sign(Purpose::Issuer, account.as_bytes()),
                account: account.clone(),
            });
            self.issuer = Some(account);
        }
        if self.app.anywhere.certificate(served.certificates.report()) {
            changed(self.app);
        }
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waits_grow_and_stop_growing() {
        let first = Duration::from_secs(1);
        for (failed, whole) in [(0, 1), (1, 2), (3, 8), (9, 300), (40, 300)] {
            let whole = Duration::from_secs(whole);
            let waited = wait(first, failed);
            assert!(
                waited >= whole / 2 && waited <= whole,
                "{failed}: {waited:?}"
            );
        }
    }
}
