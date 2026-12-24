//! Signing in with codes through the whole server: the key a person gives never comes back, and a
//! sign-in that needs them is told once, however often it is tried.

use engine_lab::{FakeShop, Then};

use super::{
    notices::{PERSON, away_with, connected, typed},
    *,
};

/// How the notice of a sign-in that needs the person begins, in their chat.
const NEEDED: &str = "Precisa de você para entrar em um site";

/// Whether the saved password, as the last answer shows it, has a key and reads the e-mail.
fn second_step(frames: &[Value]) -> Result<(Value, Value)> {
    let shown = &frames.last().context("no reply")?["kept"]["sites"][0];
    Ok((shown["hasKey"].clone(), shown["byMail"].clone()))
}

#[tokio::test]
async fn a_sign_in_that_needs_the_person_is_told_once_and_the_key_never_comes_back() -> Result<()> {
    let chrome = anarchy_browser::find(None).context("this test needs Chrome")?;
    let (fake, mut team) = away_with(|config| config.browser = Some(chrome)).await?;
    let code = connected(&mut team.tab).await?;
    fake.hear("message", typed(PERSON, &code)).await?;
    let project = team.running.folders.root.path().join("project");
    let shop = FakeShop::start(&project, Then::Nothing).await?;
    let mut wanted = profile("Ivo", "claude");
    wanted["tools"]["browser"] = true.into();
    wanted["autonomy"] = "act".into();
    let ivo = new_id();
    team.tab.done(create_agent(&ivo, &wanted)).await?;

    let kept = json!({
        "type": "putSitePassword", "id": new_id(), "site": shop.site(), "user": FakeShop::USER,
        "password": "senha-antiga", "agentIds": [ivo], "codeKey": FakeShop::KEY, "byMail": true,
    });
    let mut unreadable = kept.clone();
    unreadable["codeKey"] = "not a key".into();
    team.tab.refused(unreadable).await?;
    let frames = team.tab.done(kept.clone()).await?;
    assert_eq!(second_step(&frames)?, (true.into(), true.into()));
    assert!(!json!(frames).to_string().contains(FakeShop::KEY));
    // Saved again with neither, both stay; an empty key takes it away.
    let mut again = kept.clone();
    let fields = again.as_object_mut().context("not an object")?;
    fields.retain(|name, _| name != "codeKey" && name != "byMail");
    let frames = team.tab.done(again.clone()).await?;
    assert_eq!(second_step(&frames)?, (true.into(), true.into()));
    again["codeKey"] = "".into();
    let frames = team.tab.done(again).await?;
    assert_eq!(second_step(&frames)?, (false.into(), true.into()));

    let open = json!({"url": shop.sign_in_page()});
    let uses = format!("all tool browser_open {open} && tool site_sign_in {{}}");
    team.tab.done(create(&new_id(), &ivo, &uses)).await?;
    let asked = |it: &Value| it["requests"][0]["approval"]["kind"] == "handover";
    let workspace = team.tab.workspace_where(asked).await?;
    let reason = &workspace["requests"][0]["approval"]["reason"];
    assert!(
        reason
            .as_str()
            .is_some_and(|why| why.contains("recusou a senha")),
        "{reason}"
    );
    let needed = |sent: &Value| {
        let text = sent["text"].as_str();
        text.is_some_and(|text| text.contains(NEEDED))
    };
    timeout(PATIENCE, async {
        while !fake.calls("sendMessage").iter().any(needed) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .context("the person was not told")?;

    // Tried again while the first is open: nothing new is asked nor told.
    let frames = team.tab.done(create(&new_id(), &ivo, &uses)).await?;
    team.tab.told(frames, "already asked").await?;
    let told = fake.calls("sendMessage");
    assert_eq!(
        told.iter().filter(|sent| needed(sent)).count(),
        1,
        "{told:?}"
    );
    assert_eq!(shop.passwords(), 1);
    team.running.server.shutdown().await;
    Ok(())
}
