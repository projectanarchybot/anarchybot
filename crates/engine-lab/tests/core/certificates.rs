//! A digital certificate from end to end: kept, asked for by a bot, said yes to once. What the
//! browser then does with it is tried with the browser itself; here no site is reached.

use anarchy_core::{CertificateProblem, PutCertificate, Secret};
use anarchy_store::{Answer, CertificateId, PersonId, StepKind};
use anyhow::{Context, Result, ensure};
use axum::{Router, response::Html, routing::get};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use engine_lab::Serving;
use p12_keystore::{Certificate, KeyStore, KeyStoreEntry, PrivateKey, PrivateKeyChain};
use rcgen::{CertificateParams, DnType, KeyPair, date_time_ymd};
use serde_json::json;

use super::*;

const PASSWORD: &str = "a made-up password";
const SITE: &str = "https://certificado.exemplo.com";

/// A file of a certificate made here, of nobody, good until the year given.
fn file(until: i32) -> Result<Secret> {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::new(Vec::new())?;
    params
        .distinguished_name
        .push(DnType::CommonName, "MARINA EXEMPLO:00000000000");
    params.not_after = date_time_ymd(until, 1, 1);
    let certificate = params.self_signed(&key)?;
    let chain = PrivateKeyChain::new(
        vec![1],
        PrivateKey::from_der(&key.serialize_der())?,
        [Certificate::from_der(certificate.der())?],
    );
    let mut kept = KeyStore::new();
    kept.add_entry("one", KeyStoreEntry::PrivateKeyChain(chain));
    let written = kept.writer(PASSWORD).write()?;
    Ok(Secret::new(STANDARD.encode(written)))
}

async fn send(team: &Team, agent: &AgentId, until: i32, password: &str) -> Result<Sent> {
    let id = CertificateId::random();
    let put = PutCertificate {
        id: id.clone(),
        file: Some(file(until)?),
        password: Some(Secret::new(password.to_owned())),
        agent_ids: vec![agent.clone()],
    };
    let problem = team.core.put_certificate(PersonId::owner(), put).await?;
    Ok((id, problem))
}

type Sent = (CertificateId, Option<CertificateProblem>);

#[tokio::test]
async fn a_file_that_cannot_be_used_is_not_kept() -> Result<()> {
    let (team, nina) = browsing_team(|_| {}).await?;
    let wrong = send(&team, &nina, 2090, "another").await?;
    assert_eq!(wrong.1, Some(CertificateProblem::WrongPassword));
    let over = send(&team, &nina, 2020, PASSWORD).await?;
    assert_eq!(over.1, Some(CertificateProblem::Expired));
    let kept = team.core.kept_for_pages(PersonId::owner()).await?;
    assert!(kept.certificates.is_empty(), "{:?}", kept.certificates);
    team.core.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn one_yes_is_one_entry_and_a_no_is_none() -> Result<()> {
    let (team, nina) = browsing_team(|_| {}).await?;
    let sent = send(&team, &nina, 2090, PASSWORD).await?;
    assert_eq!(sent.1, None);
    let page = Router::new().route("/", get(|| async { Html("<title>Login</title>") }));
    let serving = Serving::start(page).await?;
    let open = json!({"url": serving.origin.replace("127.0.0.1", "localhost")});
    let ask = json!({"address": SITE, "why": "Baixar o informe de rendimentos"});
    // Asked twice in the same answer: the first yes does not stand for the second.
    let uses = format!(
        "all tool browser_open {open} && tool site_certificate {ask} && tool site_certificate {ask}"
    );
    let mut events = team.core.watch();
    let conversation = team.converse(&[&nina], &uses).await?;

    let first = next_request(&mut events).await?.context("not asked")?;
    assert_eq!(first.kind, StepKind::Certificate);
    assert_eq!(
        first.command.as_deref(),
        Some("certificado.exemplo.com\nMARINA EXEMPLO · e-CPF")
    );
    assert_eq!(
        first.reason.as_deref(),
        Some("Baixar o informe de rendimentos")
    );
    assert!(first.each_time);
    // No yes that stands for those after it.
    ensure!(
        team.core
            .answer(first.id.clone(), Answer::Always)
            .await
            .is_err()
    );
    team.core.answer(first.id, Answer::Once).await?;

    let second = next_request(&mut events)
        .await?
        .context("not asked again")?;
    team.core.answer(second.id, Answer::Refuse).await?;
    assert!(next_request(&mut events).await?.is_none());

    let kept = team.core.kept_for_pages(PersonId::owner()).await?;
    let used = kept.certificates.first().and_then(|one| one.used.as_ref());
    let used = used.context("no use noted")?;
    assert_eq!(
        (used.site.as_str(), used.bot.as_deref()),
        (SITE, Some("Nina"))
    );
    // Neither the key nor the password is told to the bot.
    let said = last_text(&team, &conversation).await?;
    ensure!(!said.contains(PASSWORD), "{said}");
    team.core.shutdown().await;
    Ok(())
}
