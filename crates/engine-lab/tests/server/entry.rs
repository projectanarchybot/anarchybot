//! "Entrar com" over the whole way: a server of an account asks the site of the accounts, behind
//! the imitated bridge, and a browser goes out and comes back over HTTP.

use std::sync::Arc;

use anarchy_core::GooglePlaces;
use anarchy_store::MailServer;
use engine_lab::{FakeMail, FakeSignIn, PretendedEntry, SERVICE_CLIENT};
use tokio::time::{Instant, sleep};

use super::{
    anywhere::{DOMAIN, World},
    oauth::{header_of, split},
    *,
};

/// The world around a server of an account, with the site of the accounts answering in it.
pub(super) async fn served(provider: Arc<FakeSignIn>) -> Result<(World, Arc<PretendedEntry>)> {
    let world = World::new().await?;
    let leaf = world.authority.signer.leaf(DOMAIN, (2020, 2090))?;
    let entry = PretendedEntry::new(provider);
    world
        .bridge
        .serve_site(&leaf.certificate, &leaf.key, Arc::clone(&entry))?;
    Ok((world, entry))
}

/// Catches a server of an account that cannot reach our registration, sends the browser with
/// another one, or loses what comes back sealed.
#[tokio::test]
async fn a_server_of_an_account_enters_gmail_with_nothing_registered() -> Result<()> {
    let provider = Arc::new(FakeSignIn::start().await?);
    let mail = FakeMail::start().await?;
    provider.change(|ways| {
        ways.sends_issuer = Some("https://accounts.google.com".to_owned());
        ways.email = Some(FakeMail::USER.to_owned());
    });
    let (world, entry) = served(Arc::clone(&provider)).await?;
    let at = |port| MailServer {
        host: "127.0.0.1".to_owned(),
        port,
    };
    let places = GooglePlaces {
        accounts: provider.origin().to_owned(),
        tokens: provider.origin().to_owned(),
        imap: at(mail.imap_port),
        smtp: at(mail.smtp_port),
        caldav: provider.origin().to_owned(),
    };
    let (running, mut owner) = world.home(|config| config.google = Some(places)).await?;
    world.join(&mut owner).await?;

    // What is offered is read a moment after the account is had.
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let settings = owner.settings(json!({"type": "settings"})).await?;
        if settings["entry"]["providers"][0] == "google" {
            break;
        }
        ensure!(Instant::now() < until, "nothing is offered: {settings}");
        sleep(Duration::from_millis(200)).await;
    }

    let link = json!({"type": "linkService", "service": "google-gmail"});
    let mut frames = owner.done(link).await?;
    let reply = frames.pop().context("no reply")?;
    let path = reply["linked"]["path"].as_str().context("no path")?;
    let cookie = [("Cookie", running.cookie.as_str())];
    let sent = exchange(&running.host, "GET", path, &cookie, b"").await?;
    ensure!(sent.status == 303, "{}", sent.status);
    let given = header_of(&sent, "set-cookie")?;
    let flow = given.split(';').next().context("no cookie")?;
    let address = header_of(&sent, "location")?;
    let (host, path) = split(&address)?;
    assert!(
        path.contains(&format!("client_id={SERVICE_CLIENT}")),
        "{path}"
    );
    let allowed = exchange(host, "GET", path, &[], b"").await?;
    // Our service passes the query on to the server.
    let back = header_of(&allowed, "location")?;
    let query = back.split_once('?').context("no query")?.1;
    let back = format!("/oauth/return?{query}");
    let done = exchange(&running.host, "GET", &back, &[("Cookie", flow)], b"").await?;
    assert_eq!(done.status, 200, "{}", done.body);
    assert_eq!(entry.asked(), ["google Code"]);
    let settings = owner.settings(json!({"type": "settings"})).await?;
    assert_eq!(settings["google"]["account"], FakeMail::USER, "{settings}");
    let shown = settings.to_string();
    assert!(
        !shown.contains("access-") && !shown.contains("refresh-"),
        "{shown}"
    );
    running.server.shutdown().await;
    Ok(())
}
