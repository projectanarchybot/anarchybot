//! A bot signing in for the person through the whole server: the person writes the password in
//! the form of the request, it goes to the page, and nothing the bot or a tab gets says it.

use super::{
    browser::{asked_to_open, with_site},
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
