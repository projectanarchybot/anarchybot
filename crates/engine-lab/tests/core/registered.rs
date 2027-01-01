//! The services of the store that are entered with the registration of the house, against
//! pretended ones: the entry, a permission refused, and an entry that ends.

use std::collections::BTreeMap;

use anarchy_core::{
    GooglePlaces, Holder, LinkOutcome, Provider, Registering, Returned, Secret, Settings,
};
use anarchy_store::{
    BrowserId, ConnectorError, Engine, Language, MailServer, PersonId, ServiceLevel,
};
use anyhow::{Context, Result, bail};
use engine_lab::{FakeMail, FakeSignIn, Team};

use super::{converse_and_wait, fake, last_text, linking::changer};

const ORIGIN: &str = "http://127.0.0.1:4317";
const GOOGLE: &str = "https://accounts.google.com";
const CLIENT: [(&str, &str); 2] = [("clientId", "house"), ("clientSecret", "a-secret")];

/// Keeps a registration of the house, as who runs it does.
pub(super) async fn register(
    team: &Team,
    provider: Provider,
    values: &[(&str, &str)],
) -> Result<()> {
    let values: BTreeMap<_, _> = values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), Secret::new((*value).to_owned())))
        .collect();
    let new = Registering {
        provider,
        values,
        house: true,
        agents: Vec::new(),
        language: Language::En,
    };
    let owner = PersonId::owner();
    Ok(team.core.register(changer(&owner), new).await?)
}

struct Entering {
    team: Team,
    server: FakeSignIn,
    browser: BrowserId,
}

impl Entering {
    async fn start(server: FakeSignIn, adjust: impl FnOnce(&mut Settings)) -> Result<Self> {
        let team = Team::start_with(fake(), 4, adjust).await?;
        let browser = team.core.add_browser([7; 32], "test".to_owned()).await?;
        Ok(Self {
            team,
            server,
            browser,
        })
    }

    /// Links a service for the owner, and returns where the browser goes and what it holds.
    async fn leave_for(&self, key: &str) -> Result<(String, String)> {
        let owner = PersonId::owner();
        let browser = self.browser.clone();
        let linked = self
            .team
            .core
            .link_service(key, changer(&owner), false, browser, ORIGIN);
        let LinkOutcome::Visit { state, .. } = linked.await? else {
            bail!("{key} sends the browser nowhere");
        };
        let page = self.team.core.sign_in_page(&state, &self.browser);
        page.context("no page")
    }

    async fn finish(&self, back: &str, nonce: &str) -> Result<()> {
        let returned = Returned::read(back).context("no state")?;
        let finished = self
            .team
            .core
            .finish_sign_in(returned, Holder::Nonce(nonce));
        Ok(finished.await?)
    }

    /// The person allows what `key` asks.
    async fn enter(&self, key: &str) -> Result<String> {
        let (address, nonce) = self.leave_for(key).await?;
        let back = self.server.approve(&address)?;
        self.finish(&back, &nonce).await?;
        Ok(address)
    }
}

/// A Google and an e-mail pretended, of one account.
pub(crate) async fn google_with_mail(issuer: &str) -> Result<(FakeSignIn, FakeMail)> {
    let server = FakeSignIn::start().await?;
    let mail = FakeMail::start().await?;
    server.change(|ways| {
        ways.sends_issuer = Some(issuer.to_owned());
        ways.email = Some(FakeMail::USER.to_owned());
        // Every use renews the token, so that an end is seen at once.
        ways.lasts = 1;
    });
    Ok((server, mail))
}

/// A mail server pretended on this computer.
pub(crate) fn this_computer(port: u16) -> MailServer {
    MailServer {
        host: "127.0.0.1".to_owned(),
        port,
    }
}

/// How many messages of the owner can be read.
pub(crate) async fn inbox(team: &Team) -> Result<usize> {
    let list = team
        .core
        .mail_list(PersonId::owner(), None, false, false)
        .await?;
    Ok(list.messages.len())
}

#[tokio::test]
async fn gmail_is_entered_with_the_account_of_google_until_google_ends_it() -> Result<()> {
    let (server, mail) = google_with_mail(GOOGLE).await?;
    let origin = server.origin().to_owned();
    let places = GooglePlaces {
        accounts: origin.clone(),
        tokens: origin.clone(),
        imap: this_computer(mail.imap_port),
        smtp: this_computer(mail.smtp_port),
        caldav: origin,
    };
    let mut entering = Entering::start(server, |settings| settings.google = places).await?;
    let owner = PersonId::owner();
    register(&entering.team, Provider::Google, &CLIENT).await?;

    // Refused at Google, nothing is linked.
    let (address, nonce) = entering.leave_for("google-gmail").await?;
    let state = address.split("state=").nth(1).context("no state")?;
    let state = state.split('&').next().context("no state")?;
    let refused = format!("{ORIGIN}/oauth/return?state={state}&error=access_denied&iss={GOOGLE}");
    assert!(entering.finish(&refused, &nonce).await.is_err());
    let apps = entering.team.core.google_apps(&owner).await?;
    assert_eq!(apps.account, None);
    assert!(apps.mail.is_empty(), "{apps:?}");

    // Only what the app uses is asked for.
    let asked = entering.enter("google-gmail").await?;
    assert!(
        asked.contains("mail.google.com") && !asked.contains("calendar"),
        "{asked}"
    );
    let apps = entering.team.core.google_apps(&owner).await?;
    assert_eq!(apps.account.as_deref(), Some(FakeMail::USER));
    assert!(apps.mail.len() == 1 && apps.mail[0].signed_in, "{apps:?}");
    mail.arrives(
        "From: bia@example.com\nTo: ana@example.com\nSubject: oi\n\
         Date: Mon, 21 Dec 2026 10:00:00 +0000\n\noi\n",
    );
    assert_eq!(inbox(&entering.team).await?, 1);

    entering.server.change(|ways| ways.refuses_renewal = true);
    entering.team = entering.team.restart().await?;
    assert_eq!(inbox(&entering.team).await?, 0);
    Ok(())
}

#[tokio::test]
async fn github_and_slack_are_entered_where_they_document_until_they_end_it() -> Result<()> {
    for (key, provider, name, issuer) in [
        (
            "github",
            Provider::Github,
            "GitHub",
            Some("https://github.com/login/oauth"),
        ),
        ("slack", Provider::Slack, "Slack", None),
    ] {
        let server = FakeSignIn::start().await?;
        server.change(|ways| {
            ways.says_issuer = issuer.is_some();
            ways.sends_issuer = issuer.map(str::to_owned);
        });
        let address = server.address();
        let entering = Entering::start(server, |settings| {
            settings.store_address = Some(address);
        })
        .await?;
        let team = &entering.team;
        register(team, provider, &CLIENT).await?;
        let nina = team.agent("Nina", Engine::Claude).await?;

        let asked = entering.enter(key).await?;
        assert!(asked.contains("client_id=house"), "{asked}");
        let owner = PersonId::owner();
        let linked = team.core.connectors().await?;
        let one = linked.first().context("no connector")?;
        assert!(one.signed_in && one.error.is_none(), "{one:?}");
        let levels = vec![(nina.clone(), Some(ServiceLevel::Does))];
        team.core
            .set_service_levels(one.id.clone(), changer(&owner), levels)
            .await?;
        let say = format!(r#"tool {key}_say {{"text":"oi"}}"#);
        let id = converse_and_wait(team, &nina, &say).await?;
        assert_eq!(last_text(team, &id).await?, "ok: said oi", "{key}");

        entering.server.change(|ways| ways.refuses_renewal = true);
        entering.server.end_access();
        let id = converse_and_wait(team, &nina, &say).await?;
        let said = last_text(team, &id).await?;
        let gone = format!("error: The connector {name} is not signed in");
        assert!(said.starts_with(&gone), "{said}");
        let linked = team.core.connectors().await?;
        let error = linked.first().and_then(|one| one.error);
        assert_eq!(error, Some(ConnectorError::SignInAgain), "{key}");
    }
    Ok(())
}
