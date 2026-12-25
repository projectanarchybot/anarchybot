//! A bot signing in for the person through the whole server: the person writes the password in
//! the form of the request, it goes to the page, and nothing the bot or a tab gets says it.

use engine_lab::install_fake;

use super::{
    browser::{asked_to_open, with_site, with_site_set},
    *,
};

const PASSWORD: &str = "s3cr\"et 'pass\\word";

const PAGE: &str = r#"<title>Sign in</title>
<form method="post">
<input name="user" autocomplete="username" aria-label="User">
<input type="password" name="pass" aria-label="Password">
<button>Enter</button>
</form>
<p id="state">waiting</p>
<script>
const form = document.forms[0];
form.addEventListener('submit', event => {
  event.preventDefault();
  state.textContent = 'signed in as ' + form.user.value + ' with ' + form.pass.value;
});
</script>"#;

impl Tab {
    /// Everything that came, from `frames` to the first that says this, as one text.
    pub(super) async fn told(&mut self, mut frames: Vec<Value>, said: &str) -> Result<String> {
        while !frames.iter().any(|frame| frame.to_string().contains(said)) {
            frames.push(self.next().await?);
        }
        Ok(serde_json::to_string(&frames)?)
    }
}

#[tokio::test]
async fn a_password_goes_to_the_page_and_nowhere_else() -> Result<()> {
    let (running, _site, url) = with_site(PAGE).await?;
    let mut tab = running.tab().await?;

    let (agent, conversation, workspace) = asked_to_open(&mut tab, &url).await?;
    let opening = workspace["requests"][0]["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": opening, "answer": "once"}))
        .await?;
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await?;

    tab.done(send(&conversation, "tool site_sign_in {}"))
        .await?;
    let asked = |it: &Value| it["requests"][0]["approval"]["kind"] == "signIn";
    let workspace = tab.workspace_where(asked).await?;
    let request = workspace["requests"][0]["approval"]["id"].clone();

    // A yes alone, from anywhere, writes nothing.
    for answer in ["once", "always"] {
        let yes = json!({"type": "answer", "approvalId": request, "answer": answer});
        tab.refused(yes).await?;
    }
    let written = json!({
        "type": "writeSignIn", "approvalId": request, "user": "ana",
        "password": PASSWORD, "keep": true,
    });
    let frames = tab.done(written).await?;
    let told = tab.told(frames, "signed in as ana").await?;
    assert!(!told.contains("s3cr"), "{told}");

    let frames = tab.done(json!({"type": "keptForPages"})).await?;
    let kept = &frames.last().context("no reply")?["kept"]["sites"][0];
    assert_eq!(kept["user"], "ana");
    assert_eq!(kept["agentIds"], json!([agent]));
    assert!(
        !frames
            .iter()
            .any(|frame| frame.to_string().contains("s3cr"))
    );

    // The next time it is written without asking, on the page opened again.
    let again = format!(
        "all tool browser_open {} && tool site_sign_in {{}}",
        json!({"url": url})
    );
    let frames = tab.done(send(&conversation, &again)).await?;
    let told = tab.told(frames, "Filled in and sent.").await?;
    assert!(!told.contains("s3cr"), "{told}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_password_vault_fills_only_on_the_site_its_item_names() -> Result<()> {
    let programs = tempfile::tempdir()?;
    let fake = Path::new(env!("CARGO_BIN_EXE_fake-vault"));
    install_fake(fake, programs.path(), "op")?;
    let items = programs.path().join("items.json");
    let of = |url: &str| json!([{"url": url, "user": "ana", "password": PASSWORD}]).to_string();
    fs::write(&items, of("https://other.example.com"))?;
    let folder = programs.path().to_owned();
    let (running, _site, url) =
        with_site_set(PAGE, |config| config.vault_programs = Some(folder)).await?;
    let mut tab = running.tab().await?;
    let (agent, conversation, workspace) = asked_to_open(&mut tab, &url).await?;
    let opening = workspace["requests"][0]["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": opening, "answer": "once"}))
        .await?;
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await?;
    let register = json!({
        "type": "register", "provider": "onepassword", "values": {"token": "ops_good"},
        "house": false, "agents": [agent], "language": "en",
    });
    tab.done(register).await?;

    // The only item is of another site: the person is asked, as without a vault.
    let sign_in = send(&conversation, "tool site_sign_in {}");
    tab.done(sign_in).await?;
    let asked = |it: &Value| it["requests"][0]["approval"]["kind"] == "signIn";
    let workspace = tab.workspace_where(asked).await?;
    let request = workspace["requests"][0]["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": request, "answer": "refuse"}))
        .await?;
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await?;

    // One of this site is written without asking, and nobody is told what it is.
    fs::write(&items, of(&url))?;
    let frames = tab
        .done(send(&conversation, "tool site_sign_in {}"))
        .await?;
    let told = tab.told(frames, "signed in as ana").await?;
    assert!(!told.contains("s3cr"), "{told}");
    running.server.shutdown().await;
    Ok(())
}
