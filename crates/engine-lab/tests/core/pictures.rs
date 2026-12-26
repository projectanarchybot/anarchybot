//! A picture of the web in an answer: brought by the server, and only that.

use anarchy_store::{AttachmentKind, PersonId};
use anyhow::{Context, Result};
use engine_lab::FakePage;
use serde_json::json;

use super::{items::tool, waits::watching, *};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0";

/// What the bot asked for, and the files left in the conversation.
async fn asked(team: &Team, nina: &AgentId, url: &str) -> Result<ConversationId> {
    let input = json!({"url": url, "title": "Farol"});
    converse_and_wait(team, nina, &tool("picture_show", &input)).await
}

async fn files(team: &Team, id: &ConversationId) -> Result<usize> {
    Ok(open(team, id).await?.attachments.len())
}

#[tokio::test]
async fn a_picture_is_kept_with_the_conversation_and_where_it_came_from() -> Result<()> {
    let (team, nina, page) = watching().await?;
    page.answer(200, &[("content-type", "image/png")], PNG)?;
    let id = asked(&team, &nina, page.origin()).await?;

    let shown = open(&team, &id).await?.attachments;
    let [picture] = &shown[..] else {
        anyhow::bail!("{shown:?}: {}", last_text(&team, &id).await?);
    };
    assert_eq!(picture.kind, AttachmentKind::Image);
    assert_eq!(picture.name, "Farol.png");
    let made = picture.made.as_ref().context("not of an answer")?;
    assert_eq!(made.sources[0].url, page.origin());
    let (_, path) = team
        .core
        .attachment(&PersonId::owner(), picture.id.clone(), false)
        .await?;
    assert_eq!(std::fs::read(path)?, PNG);
    Ok(())
}

#[tokio::test]
async fn what_is_not_a_picture_is_not_kept_whatever_it_says_it_is() -> Result<()> {
    let (team, nina, page) = watching().await?;
    for body in [
        &b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>"[..],
        b"<!doctype html><script>alert(1)</script>",
    ] {
        page.answer(200, &[("content-type", "image/png")], body)?;
        let id = asked(&team, &nina, page.origin()).await?;
        assert_eq!(files(&team, &id).await?, 0);
    }
    Ok(())
}

#[tokio::test]
async fn an_address_of_the_house_is_never_reached_also_after_a_redirect() -> Result<()> {
    let (team, nina, page) = watching().await?;
    let other = FakePage::start().await?;
    other.answer(200, &[], PNG)?;
    for to in [
        // Another port of this machine, which the test did not open the way to.
        other.origin(),
        "http://127.0.0.1:9/a.png",
        "http://192.168.1.1/a.png",
        "http://localhost/a.png",
        "http://169.254.169.254/latest",
    ] {
        let id = asked(&team, &nina, to).await?;
        assert_eq!(files(&team, &id).await?, 0, "{to}");
    }
    for to in [
        "http://169.254.169.254/a.png",
        "http://metadata.google.internal/a.png",
    ] {
        page.answer(302, &[("location", to)], b"")?;
        let id = asked(&team, &nina, page.origin()).await?;
        assert_eq!(files(&team, &id).await?, 0, "redirected to {to}");
    }
    Ok(())
}

#[tokio::test]
async fn a_picture_too_heavy_is_not_kept() -> Result<()> {
    let (team, nina, page) = watching().await?;
    let mut heavy = PNG.to_vec();
    heavy.resize(5 * 1024 * 1024 + 1, 0);
    page.answer(200, &[], &heavy)?;
    let id = asked(&team, &nina, page.origin()).await?;
    assert_eq!(files(&team, &id).await?, 0);
    Ok(())
}
