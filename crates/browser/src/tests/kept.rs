//! Fields that hide themselves as another kind, and the sites a folder stays signed in to.

use axum::http::HeaderMap;

use super::*;
use crate::Want;

/// Passwords asked in fields of text, hidden by a style of the page.
const MASKED: &str = r#"<title>Masked</title>
<style>.hide { -webkit-text-security: disc }</style>
<form method="post">
<label>User <input name="user"></label>
<label>Word <input type="text" class="hide" name="word" value="zq81kaVx"></label>
<button>Enter</button>
</form>"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_field_that_hides_itself_is_a_field_of_password() -> Result<()> {
    let router = Router::new().route("/masked", get(|| async { Html(MASKED) }));
    let ground = Ground::on(serve(router).await?).await?;
    let page = ground.open("nina", "/masked").await?;
    ensure!(!page.contains("zq81kaVx"), "{page}");
    let typed = Request::Type {
        r#ref: mark(&page, "\"Word\"")?,
        text: "x".into(),
        submit: false,
    };
    let using = ground.using("nina", typed);
    let needs = ground.browsers.inspect(&using).await.needs;
    ensure!(needs == Needs::Person, "{needs:?}");
    let site = ground.url("");
    let seen = ground
        .browsers
        .survey("with-nina", "nina", &site, Want::SignIn)
        .await?;
    ensure!(seen.password);
    ground.browsers.shutdown().await;
    Ok(())
}

/// Catches a site left in the list after it was left, and a way in lost that was not.
#[tokio::test(flavor = "multi_thread")]
async fn a_site_is_left_with_the_browser_closed() -> Result<()> {
    let enter = || async {
        let cookie = "sid=1; HttpOnly; Path=/; Max-Age=864000";
        ([(header::SET_COOKIE, cookie)], Html("<p>welcome</p>"))
    };
    let who = |headers: HeaderMap| async move {
        let inside = headers.contains_key(header::COOKIE);
        Html(if inside {
            "<p>inside</p>"
        } else {
            "<p>outside</p>"
        })
    };
    let router = Router::new()
        .route("/enter", get(enter))
        .route("/who", get(who));
    let ground = Ground::on(serve(router).await?).await?;
    ground.open("nina", "/enter").await?;
    ground.browsers.close("nina").await;
    let signed = ground.browsers.take_signed().await;
    let sites: Vec<_> = signed.iter().flat_map(|one| &one.sites).collect();
    ensure!(sites == ["127.0.0.1"], "{signed:?}");

    ground.browsers.leave("nina", Some("127.0.0.1")).await?;
    let signed = ground.browsers.take_signed().await;
    let none = signed.iter().all(|one| one.sites.is_empty());
    ensure!(none, "{signed:?}");
    let page = ground.open("nina", "/who").await?;
    ensure!(page.contains("outside"), "{page}");
    ground.browsers.shutdown().await;
    Ok(())
}
