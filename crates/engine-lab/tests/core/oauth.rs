//! Signing in to a connector, from end to end, against an authorization server of our own.

use std::time::Duration;

use anarchy_core::{CoreError, Holder, Returned, Secret, SignInStep, TypedClient};
use anarchy_store::{AgentId, Autonomy, BrowserId, ConnectorError, ConnectorId, Engine};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{FakeSignIn, Team};
use serde_json::{Value, json};

use super::{connectors::agent_using, converse_and_wait, fake, last_text};

const ORIGIN: &str = "http://127.0.0.1:4317";
const SAY: &str = r#"tool crm_say {"text":"oi"}"#;
const SAID: &str = "ok: said oi";

struct Signing {
    team: Team,
    server: FakeSignIn,
    connector: ConnectorId,
    browser: BrowserId,
}

impl Signing {
    /// A connector that asks to be signed in to.
    async fn start() -> Result<Self> {
        Self::with(|_| {}).await
    }

    async fn with(adjust: impl FnOnce(&mut anarchy_core::Settings)) -> Result<Self> {
        let server = FakeSignIn::start().await?;
        let team = Team::start_with(fake(), 4, adjust).await?;
        let connector = ConnectorId::random();
        team.core
            .put_connector(connector.clone(), "Crm", &server.address(), None, true)
            .await?;
        let browser = team.core.add_browser([7; 32], "test".to_owned()).await?;
        Ok(Self {
            team,
            server,
            connector,
            browser,
        })
    }

    /// The error, the number of tools and whether it holds tokens.
    async fn state(&self) -> Result<(Option<ConnectorError>, Option<u32>, bool)> {
        let kept = self.team.core.connectors().await?;
        let one = kept.first().context("no connector")?;
        Ok((one.error, one.tools, one.signed_in))
    }

    async fn begin(&self, typed: Option<TypedClient>) -> Result<SignInStep, CoreError> {
        let id = self.connector.clone();
        let browser = self.browser.clone();
        self.team
            .core
            .begin_sign_in(id, browser, ORIGIN, typed)
            .await
    }

    /// The address of the authorization server and the value the browser got on the way there.
    async fn leave_for(&self) -> Result<(String, String)> {
        let SignInStep::Visit { state, host } = self.begin(None).await? else {
            bail!("no client");
        };
        ensure!(host == "127.0.0.1", "{host}");
        let page = self.team.core.sign_in_page(&state, &self.browser);
        page.context("no page")
    }

    async fn finish(&self, back: &str, holder: Holder<'_>) -> Result<(), CoreError> {
        let returned = Returned::read(back).ok_or(CoreError::Invalid("no state"))?;
        self.team.core.finish_sign_in(returned, holder).await
    }

    async fn sign_in(&self) -> Result<()> {
        let (address, nonce) = self.leave_for().await?;
        let back = self.server.approve(&address)?;
        self.finish(&back, Holder::Nonce(&nonce)).await?;
        Ok(())
    }

    /// One who uses the connector without asking.
    async fn agent(&self) -> Result<AgentId> {
        agent_using(&self.team, Engine::Claude, Autonomy::Act, &self.connector).await
    }

    /// How many times a refresh token was used.
    fn renewals(&self) -> usize {
        self.server.deeds(|deeds| {
            let refreshing = deeds.tokens.iter().filter(|form| {
                form.get("grant_type")
                    .is_some_and(|one| one == "refresh_token")
            });
            refreshing.count()
        })
    }
}

#[tokio::test]
async fn the_whole_way_registers_and_the_agent_uses_the_tools_without_seeing_a_token() -> Result<()>
{
    let signing = Signing::start().await?;
    assert_eq!(
        signing.state().await?,
        (Some(ConnectorError::SignIn), None, false)
    );

    signing.sign_in().await?;

    assert_eq!(signing.state().await?, (None, Some(2), true));
    let server = &signing.server;
    let registered = server.deeds(|deeds| deeds.registrations.clone());
    assert_eq!(registered.len(), 1);
    assert_eq!(registered[0]["application_type"], "native");
    assert_eq!(
        registered[0]["redirect_uris"],
        json!([format!("{ORIGIN}/oauth/return")])
    );
    let exchanged = server.deeds(|deeds| deeds.tokens[0].clone());
    assert_eq!(exchanged["resource"], server.address());
    let nina = signing.agent().await?;
    let id = converse_and_wait(&signing.team, &nina, SAY).await?;
    assert_eq!(last_text(&signing.team, &id).await?, SAID);
    let bearers = server.deeds(|deeds| deeds.bearers.clone());
    assert!(bearers.iter().any(|one| one.starts_with("Bearer access-")));
    let shown = format!("{:?}", signing.team.core.connectors().await?);
    assert!(
        !shown.contains("access-") && !shown.contains("refresh-"),
        "{shown}"
    );
    Ok(())
}

#[tokio::test]
async fn a_service_that_only_sends_back_to_its_computer_says_so_to_who_is_elsewhere() -> Result<()>
{
    let signing = Signing::start().await?;
    signing.server.change(|ways| ways.only_this_computer = true);

    let (id, browser) = (signing.connector.clone(), signing.browser.clone());
    let elsewhere = signing
        .team
        .core
        .begin_sign_in(id, browser, "http://192.168.0.10:4317", None)
        .await?;
    assert_eq!(elsewhere, SignInStep::AtTheComputer);

    // At the computer of the server it goes on as always.
    let here = signing.begin(None).await?;
    assert!(matches!(here, SignInStep::Visit { .. }), "{here:?}");
    Ok(())
}

#[tokio::test]
async fn without_registration_the_person_types_a_client() -> Result<()> {
    let signing = Signing::start().await?;
    signing.server.change(|ways| ways.registers = false);

    let step = signing.begin(None).await?;
    let redirect = format!("{ORIGIN}/oauth/return");
    assert_eq!(step, SignInStep::NeedsClient { redirect });
    let typed = TypedClient {
        id: "by-hand".to_owned(),
        secret: Some(Secret::new("a-secret".to_owned())),
    };
    let SignInStep::Visit { state, .. } = signing.begin(Some(typed)).await? else {
        bail!("no page to go to");
    };
    let (address, nonce) = signing
        .team
        .core
        .sign_in_page(&state, &signing.browser)
        .context("no page")?;
    assert!(address.contains("client_id=by-hand"), "{address}");
    let back = signing.server.approve(&address)?;
    signing.finish(&back, Holder::Nonce(&nonce)).await?;

    assert_eq!(signing.state().await?, (None, Some(2), true));
    assert!(signing.server.deeds(|deeds| deeds.registrations.is_empty()));
    let exchanged = signing.server.deeds(|deeds| deeds.tokens[0].clone());
    assert_eq!(exchanged["client_secret"], "a-secret");
    Ok(())
}

#[tokio::test]
async fn a_state_is_taken_once_and_only_from_whoever_began() -> Result<()> {
    let signing = Signing::start().await?;
    let (address, nonce) = signing.leave_for().await?;
    let back = signing.server.approve(&address)?;
    let stranger = signing
        .team
        .core
        .add_browser([8; 32], "other".to_owned())
        .await?;

    for holder in [Holder::Nonce("of another"), Holder::Browser(&stranger)] {
        assert!(signing.finish(&back, holder).await.is_err(), "{holder:?}");
    }
    let unknown = back.replace("state=", "state=x");
    assert!(
        signing
            .finish(&unknown, Holder::Nonce(&nonce))
            .await
            .is_err()
    );
    assert_eq!(signing.server.deeds(|deeds| deeds.tokens.len()), 0);

    signing.finish(&back, Holder::Nonce(&nonce)).await?;
    let again = signing.finish(&back, Holder::Nonce(&nonce)).await;

    assert!(matches!(again, Err(CoreError::Invalid(_))), "{again:?}");
    assert_eq!(signing.server.deeds(|deeds| deeds.tokens.len()), 1);
    Ok(())
}

#[tokio::test]
async fn a_sign_in_waited_for_too_long_is_over() -> Result<()> {
    let signing = Signing::with(|settings| settings.sign_in_lasts = Duration::ZERO).await?;
    let SignInStep::Visit { state, .. } = signing.begin(None).await? else {
        bail!("no page to go to");
    };

    assert_eq!(
        signing.team.core.sign_in_page(&state, &signing.browser),
        None
    );
    let back = format!("{ORIGIN}/oauth/return?code=c&state={state}");
    let done = signing
        .finish(&back, Holder::Browser(&signing.browser))
        .await;
    assert!(matches!(done, Err(CoreError::Invalid(_))), "{done:?}");
    Ok(())
}

#[tokio::test]
async fn an_answer_that_names_another_server_or_none_never_uses_the_code() -> Result<()> {
    let signing = Signing::start().await?;
    signing
        .server
        .change(|ways| ways.sends_issuer = Some("https://attacker.example".to_owned()));
    let (address, nonce) = signing.leave_for().await?;
    let back = signing.server.approve(&address)?;
    let done = signing.finish(&back, Holder::Nonce(&nonce)).await;
    assert!(matches!(done, Err(CoreError::Invalid(_))), "{done:?}");

    signing.server.change(|ways| ways.sends_issuer = None);
    let (address, nonce) = signing.leave_for().await?;
    let back = signing.server.approve(&address)?;
    let without = back.split("&iss=").next().context("no address")?;
    let done = signing.finish(without, Holder::Nonce(&nonce)).await;
    assert!(matches!(done, Err(CoreError::Invalid(_))), "{done:?}");

    assert_eq!(signing.server.deeds(|deeds| deeds.tokens.len()), 0);
    assert!(!signing.state().await?.2);
    Ok(())
}

#[tokio::test]
async fn documents_that_ask_for_what_they_may_not_are_refused() -> Result<()> {
    const RESOURCE: &str = "/.well-known/oauth-protected-resource/mcp";
    const SERVER: &str = "/.well-known/oauth-authorization-server/auth";
    let signing = Signing::start().await?;
    let origin = signing.server.origin().to_owned();
    let issuer = signing.server.issuer();
    let resource = |resource: &str, server: &str| json!({"resource": resource, "authorization_servers": [server]});
    let server = |field: &str, value: &str| {
        let mut document = json!({
            "issuer": issuer,
            "authorization_endpoint": format!("{origin}/authorize"),
            "token_endpoint": format!("{origin}/token"),
            "registration_endpoint": format!("{origin}/register"),
            "code_challenge_methods_supported": ["S256"],
        });
        document[field] = json!(value);
        document
    };
    let own = signing.server.address();
    let cases: Vec<(&str, Value)> = vec![
        (RESOURCE, resource("https://other.example.com/mcp", &issuer)),
        (RESOURCE, resource(&own, "https://10.0.0.1/auth")),
        (RESOURCE, resource(&own, "http://auth.example.com")),
        (RESOURCE, resource(&own, "http://169.254.169.254/latest")),
        (RESOURCE, resource(&own, "file:///etc/passwd")),
        (RESOURCE, resource(&own, &format!("{origin}/elsewhere"))),
        (RESOURCE, json!({"resource": "x".repeat(100_000)})),
        (SERVER, server("issuer", "https://honest.example.com")),
        (
            SERVER,
            server("token_endpoint", "http://evil.example.com/token"),
        ),
        (
            SERVER,
            server("authorization_endpoint", "javascript:alert(1)"),
        ),
        (
            SERVER,
            server("registration_endpoint", "https://192.168.0.1/r"),
        ),
        (
            SERVER,
            server("revocation_endpoint", "https://[fd00:ec2::254]/"),
        ),
        (SERVER, server("code_challenge_methods_supported", "plain")),
    ];
    for (path, document) in cases {
        let what = format!("{path} {document}");
        let documents = [(path.to_owned(), document)].into();
        signing.server.change(|ways| ways.documents = documents);
        let done = signing.begin(None).await;
        assert!(done.is_err(), "{what}: {done:?}");
    }
    assert!(signing.server.deeds(|deeds| deeds.registrations.is_empty()));
    Ok(())
}

#[tokio::test]
async fn a_token_near_its_end_is_renewed_before_it_is_used() -> Result<()> {
    let signing = Signing::start().await?;
    signing.server.change(|ways| ways.lasts = 30);

    signing.sign_in().await?;

    assert!(signing.renewals() >= 1);
    assert_eq!(signing.state().await?, (None, Some(2), true));
    Ok(())
}

#[tokio::test]
async fn two_turns_at_once_renew_once_and_the_new_refresh_token_is_kept() -> Result<()> {
    let mut signing = Signing::start().await?;
    signing.sign_in().await?;
    let nina = signing.agent().await?;
    let ivo = signing
        .team
        .agent_with("Ivo", Engine::Codex, |profile| {
            profile.autonomy = Autonomy::Act;
            profile.tools.connectors = vec![signing.connector.clone()];
        })
        .await?;
    signing.server.end_access();
    signing
        .server
        .change(|ways| ways.slow = Duration::from_millis(500));

    let (one, two) = tokio::try_join!(
        converse_and_wait(&signing.team, &nina, SAY),
        converse_and_wait(&signing.team, &ivo, SAY),
    )?;

    assert_eq!(last_text(&signing.team, &one).await?, SAID);
    assert_eq!(last_text(&signing.team, &two).await?, SAID);
    assert_eq!(signing.renewals(), 1);

    // The one that rotated is what the next renewal and the next run of the server use.
    signing.server.change(|ways| ways.slow = Duration::ZERO);
    signing.team = signing.team.restart().await?;
    signing.server.end_access();
    let id = converse_and_wait(&signing.team, &nina, SAY).await?;
    assert_eq!(last_text(&signing.team, &id).await?, SAID);
    assert_eq!(signing.renewals(), 2);
    Ok(())
}

#[tokio::test]
async fn a_renewal_refused_is_told_to_the_agent_and_the_turn_goes_on() -> Result<()> {
    let signing = Signing::start().await?;
    signing.sign_in().await?;
    let nina = signing.agent().await?;
    signing.server.change(|ways| ways.refuses_renewal = true);
    signing.server.end_access();

    let id = converse_and_wait(&signing.team, &nina, SAY).await?;

    let said = last_text(&signing.team, &id).await?;
    assert!(
        said.starts_with("error: The connector Crm is not signed in"),
        "{said}"
    );
    assert_eq!(
        signing.state().await?,
        (Some(ConnectorError::SignInAgain), None, false)
    );
    let id = converse_and_wait(&signing.team, &nina, "tools").await?;
    assert!(!last_text(&signing.team, &id).await?.contains("crm_say"));
    Ok(())
}

#[tokio::test]
async fn leaving_takes_the_tokens_back_and_keeps_the_client() -> Result<()> {
    let signing = Signing::start().await?;
    signing.sign_in().await?;

    signing
        .team
        .core
        .sign_out(signing.connector.clone())
        .await?;

    assert_eq!(
        signing.state().await?,
        (Some(ConnectorError::SignIn), None, false)
    );
    let revoked = signing.server.deeds(|deeds| deeds.revoked.clone());
    assert!(revoked[0].starts_with("refresh-"), "{revoked:?}");
    assert!(revoked[1].starts_with("access-"), "{revoked:?}");

    signing.sign_in().await?;
    assert_eq!(signing.server.deeds(|deeds| deeds.registrations.len()), 1);
    Ok(())
}

#[tokio::test]
async fn a_connector_at_another_address_signs_in_again_and_gets_no_token() -> Result<()> {
    let signing = Signing::start().await?;
    signing.sign_in().await?;
    let asked = signing.server.deeds(|deeds| deeds.bearers.len());
    let moved = format!("{}/other", signing.server.origin());

    signing
        .team
        .core
        .put_connector(signing.connector.clone(), "Crm", &moved, None, true)
        .await?;

    assert_eq!(
        signing.state().await?,
        (Some(ConnectorError::SignIn), None, false)
    );
    let after = signing
        .server
        .deeds(|deeds| deeds.bearers[asked..].to_vec());
    assert!(
        !after.is_empty() && after.iter().all(String::is_empty),
        "{after:?}"
    );
    assert!(!signing.server.deeds(|deeds| deeds.revoked.is_empty()));
    Ok(())
}
