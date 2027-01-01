//! The line to the bridge, kept up while this computer is of an account or joining one, and what
//! serves its name while it has one.

use std::{path::Path, pin::pin, sync::Arc, time::Duration};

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

use super::{Owes, Service, Setup, chance, kept::Linked, lending, terminal, watch};
use crate::{
    App,
    access::Door,
    house, http,
    https::{self, CertificateSource, Certificates, Https, Step, Visitors},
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

/// Where the name of the account is reached, or nowhere once it has none: the server answers to
/// it, and links that have to work from outside are written with it.
pub(crate) fn reached_at(app: &App, origin: Option<String>) {
    app.access.set_account(origin);
    app.core.set_address(app.access.web_address());
}

/// The name of the account while it is served: its certificate, kept current, and who comes
/// straight to this computer. Dropped, all of it stops.
struct Served {
    name: String,
    /// Where the bridge takes the visitors of the name.
    port: u16,
    visitors: Visitors,
    certificates: Arc<Certificates>,
    /// Where someone may come straight to this computer.
    direct: Option<u16>,
    stop: CancellationToken,
}

impl Drop for Served {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Served {
    fn start(app: &Arc<App>, service: &Service, name: String, port: u16) -> Result<Self> {
        let stop = app.stop.child_token();
        let mut https = Https::new(&name, None)?;
        https.port = port;
        // It takes no port, so it is the same wherever the bridge is.
        https.dns = Some(app.anywhere.dns.clone());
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
        reached_at(app, Some(https.origin()));
        let router = http::router(Arc::clone(app)).layer(Extension(Door::Anywhere));
        let lent = Arc::clone(app);
        let visitors =
            Visitors::new(router, Arc::clone(&certificates), stop.clone()).lending(Arc::new(
                move |stream, session| Box::pin(lending::serve(Arc::clone(&lent), stream, session)),
            ));
        let direct = listen(app, &visitors, &service.ports, port);
        Ok(Self {
            name,
            port,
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

/// Listens for who comes straight to this computer, at the first of `ports` that can be had, the
/// one of the name before the others: an address of the internet published for the name is
/// reached there. Another program may have them all: then all come by the bridge.
fn listen(app: &App, visitors: &Visitors, ports: &[u16], name: u16) -> Option<u16> {
    let mut ports = ports.to_vec();
    ports.sort_by_key(|port| *port != name);
    for port in ports {
        match https::everywhere(port) {
            Ok(listeners) => {
                for listener in listeners {
                    let visitors = visitors.clone();
                    app.tasks
                        .spawn(async move { visitors.accept(listener).await });
                }
                return Some(port);
            }
            Err(error) => tracing::info!(%error, port, "nobody comes straight to this port"),
        }
    }
    None
}

/// Serves the name of the account, and stops serving one no longer ours.
fn follow(app: &Arc<App>, service: &Service, served: &mut Option<Served>) {
    let account = app.anywhere.account();
    let now = account.as_ref().map(|linked| (&linked.name, linked.port));
    if served.as_ref().map(|served| (&served.name, served.port)) == now {
        return;
    }
    *served = None;
    // What was asked of the DNS for the one before is over with it.
    app.anywhere.dns.over();
    reached_at(app, None);
    if let Some(Linked { name, port, .. }) = account {
        match Served::start(app, service, name, port) {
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
    app.tasks.spawn(
        stop.clone()
            .run_until_cancelled_owned(terminal::heed(Arc::clone(&app))),
    );
    let mut served = None;
    let mut failed = 0;
    // Which port of the bridge answered last, before a restart too.
    let last = app.anywhere.state().port;
    let mut bridge = last
        .and_then(|port| service.bridges.iter().position(|one| one.port == port))
        .unwrap_or(0);
    while !stop.is_cancelled() {
        follow(&app, service, &mut served);
        if !app.anywhere.wanted() {
            stop.run_until_cancelled(app.anywhere.asked.notified())
                .await;
            continue;
        }
        let began = Instant::now();
        let ended = keep(&app, service, &mut served, &mut bridge, &stop).await;
        app.anywhere.line_gone();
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

/// The connection to the bridge at the first of its ports that answers well, from the one at
/// `bridge` on, which is left pointing at it, and what only the connection exports, for the home
/// to sign.
async fn connect(
    service: &Service,
    bridge: &mut usize,
) -> Result<(TlsStream<TcpStream>, [u8; 32])> {
    let mut failed: Option<anyhow::Error> = None;
    for step in 0..service.bridges.len() {
        let at = (*bridge + step) % service.bridges.len();
        let opened = match timeout(CONNECT, open(service, &service.bridges[at].at)).await {
            Ok(opened) => opened,
            Err(late) => Err(late.into()),
        };
        match opened {
            Ok(opened) => {
                *bridge = at;
                return Ok(opened);
            }
            // A wrong clock is told, whatever the ports after answer.
            Err(error) => {
                if !failed.as_ref().is_some_and(of_the_clock) {
                    failed = Some(error);
                }
            }
        }
    }
    Err(failed.context("there is no bridge to reach")?)
}

/// One port of the bridge, with a good certificate and speaking the line.
async fn open(service: &Service, at: &str) -> Result<(TlsStream<TcpStream>, [u8; 32])> {
    let connection = TcpStream::connect(at).await?;
    let name = format!("bridge.{}", service.domain);
    let spoken = speak(connection, name, ALPN, service.root.as_deref()).await?;
    spoken.context("what answers there is no bridge")
}

/// TLS 1.3 with `name` over a connection just made, and what only its session exports. `None`
/// when what answers does not speak `protocol`.
pub(super) async fn speak(
    connection: TcpStream,
    name: String,
    protocol: &[u8],
    root: Option<&Path>,
) -> Result<Option<(TlsStream<TcpStream>, [u8; 32])>> {
    connection.set_nodelay(true)?;
    let mut config = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(https::trusted(root)?)
        .with_no_client_auth();
    config.alpn_protocols = vec![protocol.to_vec()];
    let connection = TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from(name)?, connection)
        .await?;
    let tls = connection.get_ref().1;
    if tls.alpn_protocol() != Some(protocol) {
        return Ok(None);
    }
    let session = tls.export_keying_material([0; 32], EXPORTER, None)?;
    Ok(Some((connection, session)))
}

/// One line, from its opening to its end.
async fn keep(
    app: &Arc<App>,
    service: &Service,
    served: &mut Option<Served>,
    bridge: &mut usize,
    stop: &CancellationToken,
) -> Result<()> {
    let identity = app.anywhere.identity()?;
    let (connection, session) = connect(service, bridge).await?;
    app.anywhere.answered_at(service.bridges[*bridge].port);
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
        certifying: None,
    };
    let mut steps = app.anywhere.dns.subscribe();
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
            Ok(()) = steps.changed() => {
                talk.certify(served);
                true
            }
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
    /// What the bridge was asked to join with.
    joining: Option<Join>,
    reach: Option<Message>,
    issuer: Option<String>,
    /// The value the bridge was asked to put in the DNS.
    certifying: Option<String>,
}

impl Talk<'_> {
    fn hear(&mut self, event: Event, served: &mut Option<Served>) -> Result<bool> {
        let anywhere = &self.app.anywhere;
        match event {
            Event::Said(Message::Welcome {
                name,
                label,
                port,
                ticket_key,
                time,
                account,
                servers,
                homes,
                from,
            }) => {
                let said = Linked {
                    name,
                    label,
                    ticket_key,
                    port,
                    account,
                    leaving: false,
                    homes_made: 0,
                };
                let invited = anywhere.invited();
                anywhere.state().lists = servers;
                // The version goes with where this computer is, to a service that lists them.
                self.reach = None;
                if !anywhere.welcomed(said, time)? {
                    // What there is to ask waits for the answer to this.
                    self.line.say(&Message::Leave {});
                    return Ok(true);
                }
                anywhere.computers(homes.as_deref(), from)?;
                if invited && let Some((label, site)) = anywhere.greeting() {
                    self.tell(&Setup::Joined { label, site });
                }
            }
            Event::Said(Message::Certifying { value }) => {
                anywhere.dns.published(&value);
                return Ok(true);
            }
            Event::Said(Message::Unlinked { time }) => anywhere.unlinked(time)?,
            Event::Said(
                said @ (Message::ServersAre { .. }
                | Message::Introduced { .. }
                | Message::Invited { .. }),
            ) => {
                // Nobody waits any more for one that comes late.
                let _ = anywhere.answers.send(said);
                return Ok(true);
            }
            Event::Said(Message::Refused { reason }) => {
                if anywhere.invited() {
                    self.tell(&Setup::Refused);
                }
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
            Owes::Join(join) if self.joining.as_ref() != Some(&join) => {
                self.line.say(&Message::Join(join.clone()));
                self.joining = Some(join);
                self.answer_terminal();
            }
            Owes::Join(_) => {}
            Owes::Nothing => {
                let asks = std::mem::take(&mut self.app.anywhere.state().outbox);
                for ask in asks {
                    self.line.say(&ask);
                }
                self.certify(served);
                self.look(served);
            }
            Owes::Goodbye => return false,
        }
        true
    }

    /// Where the terminal is told to go, once the bridge has its code.
    fn answer_terminal(&self) {
        let Some((url, code)) = self.app.anywhere.sent() else {
            return;
        };
        self.tell(&Setup::Join { url, code });
    }

    fn tell(&self, said: &Setup) {
        if let Err(error) = self.app.anywhere.tell_terminal(said) {
            tracing::warn!(error = %format!("{error:#}"), "the terminal was not answered");
        }
    }

    /// Asks the bridge for what the authority checks the name by, and says when it looked.
    fn certify(&mut self, served: &mut Option<Served>) {
        if !self.answered {
            return;
        }
        let step = self.app.anywhere.dns.subscribe().borrow().clone();
        match step {
            Step::Wanted(value) if self.certifying.as_ref() != Some(&value) => {
                let Some(name) = served.as_ref().map(|served| &served.name) else {
                    return;
                };
                let proof = self.identity.sign_certify(name, &value);
                // The account at the authority goes first: no name is certified without it.
                self.look(served);
                self.line.say(&Message::Certify {
                    value: value.clone(),
                    proof,
                });
                self.certifying = Some(value);
            }
            Step::Over if self.certifying.take().is_some() => {
                self.line.say(&Message::Certified {});
            }
            _ => {}
        }
    }

    /// Tells the bridge what changed of where this computer is, and the screens what changed of
    /// its certificate.
    fn look(&mut self, served: &mut Option<Served>) -> bool {
        let wanted = self.app.anywhere.wanted();
        let Some(served) = served.as_ref().filter(|_| self.answered) else {
            return wanted;
        };
        let house = served.direct.and_then(|_| house::address());
        // Published in the DNS of the name, it is reached at the port of the name alone.
        let internet = served.direct.filter(|port| *port == served.port);
        let reach = Message::Reach {
            house,
            house_port: served.direct.filter(|_| house.is_some()),
            internet: internet.and_then(|_| house::internet_address()),
            lends: self.app.anywhere.lends(),
            program: self
                .app
                .anywhere
                .lists_peers()
                .then(|| env!("CARGO_PKG_VERSION").to_owned()),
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
