//! "Entrar com": a person enters a service by our one registration, with nothing registered in
//! this server, against a pretended service of accounts and pretended providers.

use std::sync::Arc;

use anarchy_core::{
    GooglePlaces, Holder, LinkOutcome, MicrosoftPlaces, Provider, Returned, Settings,
};
use anarchy_store::{BrowserId, ConnectorError, Engine, MailServer, PersonId, ServiceLevel};
use anyhow::{Context, Result, bail};
use engine_lab::{FakeMail, FakeSignIn, PretendedEntry, SERVICE_RETURN, Team};

use super::{converse_and_wait, fake, last_text, linking::changer, registered::register};

const ORIGIN: &str = "http://127.0.0.1:4317";

struct Through {
    team: Team,
    server: Arc<FakeSignIn>,
    service: Arc<PretendedEntry>,
    browser: BrowserId,
}

impl Through {
    async fn start(server: FakeSignIn, adjust: impl FnOnce(&mut Settings)) -> Result<Self> {
        let server = Arc::new(server);
        let service = PretendedEntry::new(Arc::clone(&server));
        let central = Arc::clone(&service);
        let team = Team::start_with(fake(), 4, |settings| {
            settings.central = Some(central);
            adjust(settings);
        })
        .await?;
        let browser = team.core.add_browser([7; 32], "test".to_owned()).await?;
        Ok(Self {
            team,
            server,
            service,
            browser,
        })
    }

    /// The person touches "Entrar" and allows, and comes back. Returns where the browser went.
    async fn enter(&self, key: &str) -> Result<String> {
        let owner = PersonId::owner();
        let browser = self.browser.clone();
        let core = &self.team.core;
        let linked = core.link_service(key, changer(&owner), false, browser, ORIGIN);
        let LinkOutcome::Visit { state, .. } = linked.await? else {
            bail!("{key} sends the browser nowhere");
        };
        let page = core.sign_in_page(&state, &self.browser);
        let (address, nonce) = page.context("no page")?;
        // Our service passes on to this server what the provider brought back to it.
        let back = self.server.approve(&address)?;
        let returned = Returned::read(&back).context("no state")?;
        core.finish_sign_in(returned, Holder::Nonce(&nonce)).await?;
        Ok(address)
    }
}

/// Where the pretended provider and e-mail are.
fn places(server: &FakeSignIn, mail: &FakeMail) -> impl FnOnce(&mut Settings) {
    let at = |port| MailServer {
        host: "127.0.0.1".to_owned(),
        port,
    };
    let origin = server.origin().to_owned();
    let (imap, smtp) = (at(mail.imap_port), at(mail.smtp_port));
    move |settings| {
        settings.google = GooglePlaces {
            accounts: origin.clone(),
            tokens: origin.clone(),
            imap: imap.clone(),
            smtp: smtp.clone(),
            caldav: origin.clone(),
        };
        settings.microsoft = MicrosoftPlaces {
            accounts: origin,
            imap,
            smtp,
        };
    }
}

async fn inbox(team: &Team) -> Result<usize> {
    let owner = PersonId::owner();
    let list = team.core.mail_list(owner, None, false, false).await?;
    Ok(list.messages.len())
}

const LETTER: &str = "From: bia@example.com\nTo: ana@example.com\nSubject: oi\n\
     Date: Mon, 21 Dec 2026 10:00:00 +0000\n\noi\n";

/// Catches the button asking the house for a registration, or sending the browser with another
/// address than the one of our service.
#[tokio::test]
async fn gmail_is_entered_by_our_registration_and_renewed_by_our_service() -> Result<()> {
    let server = FakeSignIn::start().await?;
    let mail = FakeMail::start().await?;
    server.change(|ways| {
        ways.sends_issuer = Some("https://accounts.google.com".to_owned());
        ways.email = Some(FakeMail::USER.to_owned());
        ways.lasts = 1;
    });
    let adjust = places(&server, &mail);
    let through = Through::start(server, adjust).await?;

    let asked = through.enter("google-gmail").await?;
    assert!(asked.contains("client_id=ours"), "{asked}");
    assert!(asked.contains("state=signed-by-the-server-0"), "{asked}");
    let redirect = SERVICE_RETURN.replace(':', "%3A").replace('/', "%2F");
    assert!(asked.contains(&redirect), "{asked}");
    mail.arrives(LETTER);
    assert_eq!(inbox(&through.team).await?, 1);
    let told = through.service.asked();
    assert_eq!(told.first().map(String::as_str), Some("google Code"));
    assert!(told.iter().any(|one| one == "google Refresh"), "{told:?}");
    Ok(())
}

/// Catches our service being asked for what only the server may see of a Microsoft account.
#[tokio::test]
async fn outlook_is_entered_without_the_access_passing_through_our_service() -> Result<()> {
    let server = FakeSignIn::start().await?;
    let mail = FakeMail::start().await?;
    server.change(|ways| {
        ways.says_issuer = false;
        ways.email = Some(FakeMail::USER.to_owned());
    });
    let adjust = places(&server, &mail);
    let through = Through::start(server, adjust).await?;

    let asked = through.enter("microsoft-mail").await?;
    assert!(asked.contains("IMAP.AccessAsUser.All"), "{asked}");
    mail.arrives(LETTER);
    assert_eq!(inbox(&through.team).await?, 1);
    assert_eq!(through.service.asked(), Vec::<String>::new());
    Ok(())
}

/// Catches two bots renewing at once, a service that is out ending what is linked, and leaving
/// without taking the token back.
#[tokio::test]
async fn github_goes_through_our_service_until_the_person_leaves() -> Result<()> {
    let server = FakeSignIn::start().await?;
    server.change(|ways| ways.sends_issuer = Some("https://github.com/login/oauth".to_owned()));
    let address = server.address();
    let through = Through::start(server, |settings| settings.store_address = Some(address)).await?;
    let team = &through.team;
    let owner = PersonId::owner();
    let nina = team.agent("Nina", Engine::Claude).await?;
    let tobias = team.agent("Tobias", Engine::Claude).await?;

    through.enter("github").await?;
    let linked = team.core.connectors().await?;
    let id = linked.first().context("no connector")?.id.clone();
    let levels = [&nina, &tobias].map(|bot| (bot.clone(), Some(ServiceLevel::Does)));
    let levels = levels.to_vec();
    team.core
        .set_service_levels(id.clone(), changer(&owner), levels)
        .await?;
    let say = r#"tool github_say {"text":"oi"}"#;

    // Out of the air: the tokens stay, and the next use tries again.
    through.service.go_out(true);
    through.server.end_access();
    converse_and_wait(team, &nina, say).await?;
    let linked = team.core.connectors().await?;
    let error = linked.first().and_then(|one| one.error);
    assert_ne!(error, Some(ConnectorError::SignInAgain));
    through.service.go_out(false);

    let (one, other) = tokio::join!(
        converse_and_wait(team, &nina, say),
        converse_and_wait(team, &tobias, say),
    );
    assert_eq!(last_text(team, &one?).await?, "ok: said oi");
    assert_eq!(last_text(team, &other?).await?, "ok: said oi");
    let renewals = through.service.asked();
    let renewals = renewals.iter().filter(|one| *one == "github Refresh");
    assert_eq!(renewals.count(), 1);

    team.core.sign_out(id).await?;
    let told = through.service.asked();
    assert_eq!(told.last().map(String::as_str), Some("github Revoke"));

    // The registration the house made itself comes first.
    let values = [("clientId", "house"), ("clientSecret", "a-secret")];
    register(team, Provider::Github, &values).await?;
    let browser = through.browser.clone();
    let linked = team
        .core
        .link_service("github", changer(&owner), false, browser, ORIGIN);
    let LinkOutcome::Visit { state, .. } = linked.await? else {
        bail!("github sends the browser nowhere");
    };
    let (address, _) = team
        .core
        .sign_in_page(&state, &through.browser)
        .context("no page")?;
    assert!(address.contains("client_id=house"), "{address}");
    Ok(())
}
