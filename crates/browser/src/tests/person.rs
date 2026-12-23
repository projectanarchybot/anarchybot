//! What the person does in the browser while they have it: tabs, showing how something is done,
//! copying. And what is done for them: notices about cookies and profiles.

use serde_json::json;

use super::*;
use crate::{Input, MouseButton, MouseKind, Step, Target, Viewer, page::Page, window::View};

const SHOP: &str = r#"<title>Shop</title>
<label>Name <input id="name"></label>
<label>Password <input type="password" id="pass"></label>
<ul><li>Bread <button onclick="said.textContent = 'bread'">Add</button></li>
<li>Milk <button onclick="said.textContent = 'milk'">Add</button></li></ul>
<iframe src="/inside" style="border: 0; height: 80px"></iframe>
<p id="said"></p>
<a href="/next" target="_blank">Other window</a>"#;

const INSIDE: &str = r#"<button onclick="parent.said.textContent = 'inside'">Inside</button>"#;

/// Notes that it was stopped.
const STILL: &str = "<title>Still</title><script>\
    document.addEventListener('freeze', () => document.body.dataset.froze = 'yes')</script>";

/// A notice with both ways out, which says which one was taken.
const NOTICE: &str = r#"<title>Notice</title><p id="said">nothing</p>
<div id="cookie-banner">We use cookies.
<button onclick="said.textContent = 'accepted'">Accept all</button>
<button onclick="said.textContent = 'refused'">Reject all</button></div>"#;

const ONLY_ACCEPT: &str = r#"<title>Notice</title><p id="said">nothing</p>
<div id="cookie-banner">We use cookies.
<button onclick="said.textContent = 'accepted'">Accept all</button></div>"#;

const KEEPS: &str = "<title>Keeps</title><script>\
    document.cookie = 'who=nina; max-age=600'</script><p>kept</p>";

const SHOWS: &str = "<title>Shows</title><p id=\"said\"></p><script>\
    said.textContent = 'cookies: ' + document.cookie</script>";

const VISIBILITY: &str = "document.visibilityState";

async fn shop() -> Result<Ground> {
    let router = Router::new()
        .route("/", get(|| async { Html(SHOP) }))
        .route("/inside", get(|| async { Html(INSIDE) }))
        .route(
            "/next",
            get(|| async { Html("<title>Next</title><p>Second page</p>") }),
        )
        .route("/still", get(|| async { Html(STILL) }))
        .route("/notice", get(|| async { Html(NOTICE) }))
        .route("/accept", get(|| async { Html(ONLY_ACCEPT) }))
        .route("/keeps", get(|| async { Html(KEEPS) }))
        .route("/shows", get(|| async { Html(SHOWS) }));
    Ground::on(serve(router).await?).await
}

/// The person, looking at the browser of `nina`, which already has a page.
async fn looking(ground: &Ground) -> Viewer {
    let mut viewer = ground.browsers.watch("with-nina", true, "owner");
    viewer.next().await;
    viewer
}

fn page_of(ground: &Ground) -> Result<Arc<Page>> {
    let window = ground.browsers.window("with-nina");
    Ok(window.shown().context("no page")?.page)
}

async fn view_of(ground: &Ground) -> View {
    ground.browsers.window("with-nina").view(None).await
}

async fn run_script(ground: &Ground, script: &str) -> Result<String> {
    let found = page_of(ground)?.evaluate(script.to_owned()).await?;
    Ok(found["value"].as_str().unwrap_or_default().to_owned())
}

/// Presses, as the person, on the middle of the last of `path`, each inside the frame before it.
async fn press(ground: &Ground, viewer: &mut Viewer, path: &[&str]) -> Result<()> {
    let script = format!(
        "(() => {{ let at = document, x = 0, y = 0, r; \
         for (const one of {}) {{ const found = at.querySelector(one); \
         r = found.getBoundingClientRect(); x += r.x; y += r.y; at = found.contentDocument }} \
         return `${{x + r.width / 2}} ${{y + r.height / 2}}` }})()",
        serde_json::to_string(path)?
    );
    let said = run_script(ground, &script).await?;
    let (x, y) = said.split_once(' ').context("no place")?;
    let (x, y) = (x.parse()?, y.parse()?);
    for kind in [MouseKind::Down, MouseKind::Up] {
        viewer
            .input(Input::Mouse {
                kind,
                x,
                y,
                button: MouseButton::Left,
                dx: 0.0,
                dy: 0.0,
                count: 1,
                modifiers: 0,
            })
            .await?;
    }
    sleep(Duration::from_millis(200)).await;
    Ok(())
}

/// The mark a taught step has on the page as it is now.
async fn found(ground: &Ground, target: &Target) -> Result<Option<String>> {
    let using = ground.using("nina", Request::Read { part: 1 });
    Ok(ground.browsers.locate(&using, target, false).await?)
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_shown_is_noted_by_what_each_thing_is() -> Result<()> {
    let ground = shop().await?;
    ground.open("nina", "/").await?;
    let mut viewer = looking(&ground).await;
    viewer.teach().await?;

    let milk = "li:nth-child(2) button";
    press(&ground, &mut viewer, &[milk]).await?;
    for (field, written) in [("#name", "Ana"), ("#pass", "hunter2")] {
        press(&ground, &mut viewer, &[field]).await?;
        let text = written.to_owned();
        viewer.input(Input::Text { text }).await?;
    }
    press(&ground, &mut viewer, &["iframe", "button"]).await?;
    let steps = viewer.taught().await?;

    assert!(!serde_json::to_string(&steps)?.contains("hunter2"));
    let [
        Step::Open { .. },
        Step::Click { target: added, .. },
        Step::Type { text, .. },
        Step::Yours { .. },
        Step::Click { target: inside, .. },
    ] = steps.as_slice()
    else {
        bail!("{steps:#?}");
    };
    assert_eq!(text, "Ana");
    assert!(added.near.contains("Milk"), "{added:?}");
    assert_eq!(inside.name, "Inside");
    assert!(found(&ground, inside).await?.is_some());

    // The order changed: the same one is found, by what it is.
    let before = found(&ground, added).await?.context("not found")?;
    run_script(
        &ground,
        "document.querySelector('ul').append(document.querySelector('li'))",
    )
    .await?;
    assert_eq!(
        found(&ground, added).await?.as_deref(),
        Some(before.as_str())
    );
    // Two that nothing tells apart: none of them.
    run_script(
        &ground,
        "for (const one of document.querySelectorAll('li')) one.firstChild.data = 'Milk '",
    )
    .await?;
    assert_eq!(found(&ground, added).await?, None);
    // The words changed.
    run_script(
        &ground,
        "for (const one of document.querySelectorAll('li button')) one.textContent = 'Buy'",
    )
    .await?;
    assert_eq!(found(&ground, added).await?, None);
    // Another page.
    viewer.go(&ground.url("/next")).await?;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(found(&ground, inside).await?, None);
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn tabs_are_listed_frozen_when_unseen_and_the_bot_keeps_its_own() -> Result<()> {
    let ground = shop().await?;
    ground.open("nina", "/").await?;
    let mut viewer = looking(&ground).await;

    assert!(viewer.new_tab().await?);
    viewer.next().await;
    viewer.go(&ground.url("/still")).await?;
    sleep(Duration::from_secs(1)).await;
    // A third: the second is seen by nobody and is not the one the bot works in.
    assert!(viewer.new_tab().await?);
    viewer.next().await;
    sleep(Duration::from_millis(500)).await;
    let tabs = view_of(&ground).await.tabs;
    let shown: Vec<_> = tabs.iter().map(|tab| tab.shown).collect();
    assert_eq!(shown, [false, false, true]);
    assert_eq!(tabs[1].title, "Still");

    // It was stopped, and is going again once it is shown.
    viewer.switch_tab(&tabs[1].id).await?;
    sleep(Duration::from_millis(500)).await;
    let froze = "document.body.dataset.froze ?? 'no'";
    assert_eq!(run_script(&ground, froze).await?, "yes");
    assert_eq!(run_script(&ground, VISIBILITY).await?, "visible");
    viewer.close_tab(&tabs[1].id).await?;
    assert_eq!(view_of(&ground).await.tabs.len(), 2);

    for _ in 2..8 {
        assert!(viewer.new_tab().await?);
    }
    assert!(!viewer.new_tab().await?);

    // The bot goes on where it was.
    viewer.give_back();
    assert!(ground.read("nina").await?.contains("Other window"));
    assert!(view_of(&ground).await.tabs[0].shown);
    ground.browsers.shutdown().await;
    Ok(())
}

/// A turn that ends with nobody looking stops all of it: whoever comes next finds it going.
#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_rested_goes_on_for_the_bot_and_for_the_person() -> Result<()> {
    let ground = shop().await?;
    let page = ground.open("nina", "/").await?;
    let window = ground.browsers.window("with-nina");

    window.rest("nina");
    sleep(Duration::from_millis(500)).await;
    let add = Request::Click {
        r#ref: mark(&page, "\"Add\"")?,
    };
    let done = ground.run("nina", add).await;
    let said = run_script(&ground, "said.textContent").await?;
    assert_eq!(said, "bread", "{}: {:?}", done.text, done.page);
    assert_eq!(run_script(&ground, VISIBILITY).await?, "visible");

    window.rest("nina");
    sleep(Duration::from_millis(500)).await;
    let mut viewer = looking(&ground).await;
    viewer.take_over();
    press(&ground, &mut viewer, &["li:nth-child(2) button"]).await?;
    assert_eq!(run_script(&ground, "said.textContent").await?, "milk");
    assert_eq!(run_script(&ground, VISIBILITY).await?, "visible");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_the_page_opens_joins_and_closes_back_to_where_it_came_from() -> Result<()> {
    let ground = shop().await?;
    let page = ground.open("nina", "/").await?;
    let other = Request::Click {
        r#ref: mark(&page, "\"Other window\"")?,
    };
    assert!(ground.run("nina", other).await.ok);
    let waited = Request::Wait {
        text: Some("Second page".into()),
        seconds: Some(10),
    };
    assert!(ground.run("nina", waited).await.ok);

    let viewer = looking(&ground).await;
    let tabs = view_of(&ground).await.tabs;
    assert_eq!(tabs.len(), 2);
    viewer.close_tab(&tabs[1].id).await?;
    viewer.give_back();
    assert!(ground.read("nina").await?.contains("Other window"));
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_person_who_has_it_copies_and_never_a_secret() -> Result<()> {
    let ground = shop().await?;
    ground.open("nina", "/").await?;
    let viewer = looking(&ground).await;
    let select = |id: &str, value: &str| {
        format!(
            "(() => {{ const at = document.querySelector('{id}'); at.value = '{value}'; \
             at.focus(); at.select(); return '' }})()"
        )
    };

    run_script(&ground, &select("#name", "Ana")).await?;
    assert_eq!(viewer.copy().await?, "", "not taken over");
    viewer.take_over();
    assert_eq!(viewer.copy().await?, "Ana");
    run_script(&ground, &select("#pass", "hunter2")).await?;
    assert_eq!(viewer.copy().await?, "");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notice_about_cookies_is_refused_and_never_accepted() -> Result<()> {
    let ground = shop().await?;
    let page = ground.open("nina", "/notice").await?;
    assert!(page.contains("refused"), "{page}");
    let page = ground.open("nina", "/accept").await?;
    assert!(page.contains("nothing"), "{page}");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn bots_of_one_profile_share_its_cookies_and_a_private_one_is_not_shown() -> Result<()> {
    let ground = shop().await?;
    let profile = Profile {
        shared: Some("p-work".into()),
        only: Some("owner".into()),
        proxy: None,
    };
    let with = |agent: &str, path: &str| Use {
        profile: profile.clone(),
        ..ground.using(
            agent,
            Request::Open {
                url: ground.url(path),
            },
        )
    };

    assert!(ground.allowed(with("nina", "/keeps")).await.ok);
    let (nina, bruno) = tokio::join!(
        ground.allowed(with("nina", "/shows")),
        ground.allowed(with("bruno", "/shows"))
    );
    for done in [nina, bruno] {
        let page = done.page.context("no reading")?;
        assert!(page.contains("who=nina"), "{page}");
    }
    // Apart from the profile each bot has for itself.
    let page = ground.open("caio", "/shows").await?;
    assert!(!page.contains("who=nina"), "{page}");

    let window = ground.browsers.window("with-nina");
    assert!(window.view(Some("owner")).await.open);
    let other = window.view(Some("someone")).await;
    assert!(!other.open && other.agent.is_none() && other.tabs.is_empty());
    ground.browsers.shutdown().await;
    Ok(())
}

/// Temporary: the flow of the screen, several times over, with and without the window shown anew.
fn pixels(jpeg: &[u8]) -> Option<(u16, u16)> {
    let at = jpeg
        .windows(2)
        .position(|two| two[0] == 0xff && (two[1] == 0xc0 || two[1] == 0xc2))?;
    let number = |from: usize| Some(u16::from_be_bytes([*jpeg.get(from)?, *jpeg.get(from + 1)?]));
    Some((number(at + 7)?, number(at + 5)?))
}

#[tokio::test(flavor = "multi_thread")]
async fn probe_waking() -> Result<()> {
    let ground = shop().await?;
    ground.open("nina", "/").await?;
    let window = ground.browsers.window("with-nina");
    let mut report = String::new();
    for (round, rested) in [6000, 6000, 700, 6000, 6000, 700, 6000, 6000]
        .into_iter()
        .enumerate()
    {
        let shown_anew = round % 2 == 1;
        window.rest("nina");
        sleep(Duration::from_millis(rested)).await;
        let mut viewer = looking(&ground).await;
        let page = page_of(&ground)?;
        if shown_anew {
            let found = page.call("Browser.getWindowForTarget", json!({})).await?;
            for state in ["minimized", "normal"] {
                let bounds = json!({"windowId": found["windowId"],
                    "bounds": {"windowState": state}});
                page.call("Browser.setWindowBounds", bounds).await?;
            }
        }
        let width = 690 + u32::try_from(round)?;
        viewer
            .resize(crate::page::Size {
                width,
                height: 500,
                scale: 1.0,
            })
            .await;
        let mut last = None;
        let mut frames = 0;
        while let Ok(seen) = timeout(Duration::from_secs(2), viewer.next()).await {
            if let Seen::Frame(frame) = seen {
                viewer.received(&frame);
                last = pixels(&frame.jpeg);
                frames += 1;
            }
        }
        let started = tokio::time::Instant::now();
        let moved = json!({"type": "mouseMoved", "x": 5, "y": 5});
        let moved = timeout(
            Duration::from_secs(5),
            page.call("Input.dispatchMouseEvent", moved),
        )
        .await;
        let seen = run_script(&ground, "document.visibilityState + ' ' + innerWidth").await?;
        report += &format!(
            "\nround {round} rested={rested} anew={shown_anew}: {seen} frames={frames} \
             last={last:?} moved={} in {:?}",
            moved.is_ok(),
            started.elapsed()
        );
    }
    bail!("{report}")
}
