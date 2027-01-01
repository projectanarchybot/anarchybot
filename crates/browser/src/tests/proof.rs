//! A proof of being human, imitated on pages of our own: the person does it, the program notices.

use std::time::Instant;

use tokio::task::JoinHandle;

use std::io::Write;

use super::{person::pointer, *};
use crate::{MouseKind, Seen, Viewer, proof::Looking};

/// The box to mark, at the corner, so that where to press it is known.
const BOX: &str = "<input type=\"checkbox\" class=\"captcha\" aria-label=\"I am not a robot\" \
    style=\"position:fixed;left:0;top:0;width:100px;height:100px;margin:0\"";

/// Marked, it goes on to another page.
fn going() -> String {
    format!("<title>Check</title>{BOX} onclick=\"location.href = '/in'\">")
}

/// Marked, it leaves what was proven and the form waits for its button.
fn waiting() -> String {
    format!(
        "<title>Form</title><form action=\"/in\" style=\"margin-top:120px\"><button>Send</button>\
         <div class=\"g-recaptcha\">{BOX} onclick=\"answer.value = 'proven'\"></div>\
         <textarea id=\"answer\" name=\"g-recaptcha-response\" hidden></textarea></form>"
    )
}

/// Marked, it asks again.
fn again() -> String {
    format!("<title>Again</title>{BOX} onclick=\"location.reload()\">")
}

/// The box in a frame of another site, which tells the page what was proven.
const FRAMING: &str = "<title>Framed</title><body style=\"margin:0\">\
    <iframe title=\"captcha\" style=\"border:0;width:300px;height:100px;display:block\"></iframe>\
    <input type=\"hidden\" name=\"cf-turnstile-response\" id=\"answer\">\
    <script>addEventListener('message', e => answer.value = e.data);\
    document.querySelector('iframe').src = 'http://localhost:' + location.port + '/widget'</script>";

/// A small box far below what shows of the page.
const LOW: &str = "<title>Low</title><div style=\"height:3000px\"></div>\
    <input type=\"checkbox\" class=\"captcha\" style=\"width:22px;height:22px;margin:0\">\
    <div style=\"height:3000px\"></div>";

fn widget() -> String {
    format!("<body style=\"margin:0\">{BOX} onclick=\"parent.postMessage('proven', '*')\">")
}

async fn proofs() -> Result<Ground> {
    let router = Router::new()
        .route("/low", get(|| async { Html(LOW) }))
        .route("/going", get(|| async { Html(going()) }))
        .route("/waiting", get(|| async { Html(waiting()) }))
        .route("/again", get(|| async { Html(again()) }))
        .route("/framed", get(|| async { Html(FRAMING) }))
        .route("/widget", get(|| async { Html(widget()) }))
        .route(
            "/in",
            get(|| async { Html("<title>In</title><p>Welcome</p>") }),
        );
    Ground::on(serve(router).await?).await
}

/// The program waiting for the person to pass the proof of the page.
fn waiting_to_pass(ground: &Ground) -> JoinHandle<Option<String>> {
    let browsers = Arc::clone(&ground.browsers);
    tokio::spawn(async move { browsers.passed_proof("with-nina").await })
}

/// The bot at a proof, the program waiting for it and the person looking.
async fn called(ground: &Ground, path: &str) -> Result<(JoinHandle<Option<String>>, Viewer)> {
    ground.open("nina", path).await?;
    let watching = waiting_to_pass(ground);
    let mut viewer = ground.browsers.watch("with-nina", true, "ana");
    viewer.next().await;
    // The program sees the page as it is before anybody touches it.
    sleep(Duration::from_millis(500)).await;
    Ok((watching, viewer))
}

async fn mouse(viewer: &mut Viewer, kind: MouseKind) -> Result<()> {
    Ok(viewer.input(pointer(kind, 50.0, 50.0)).await?)
}

/// The person takes it and marks the box.
async fn mark_box(viewer: &mut Viewer) -> Result<()> {
    viewer.take_over();
    mouse(viewer, MouseKind::Down).await?;
    mouse(viewer, MouseKind::Up).await
}

fn held(ground: &Ground) -> bool {
    ground.browsers.window("with-nina").is_held()
}

/// Gives the program time to notice, which it must not.
async fn not_noticed(watching: &JoinHandle<Option<String>>) -> Result<()> {
    sleep(Duration::from_secs(7)).await;
    ensure!(!watching.is_finished(), "given back");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn once_the_person_passed_it_the_browser_goes_back_by_itself() -> Result<()> {
    let ground = proofs().await?;
    for path in ["/going", "/waiting", "/framed"] {
        let (watching, mut viewer) = called(&ground, path).await?;
        let began = Instant::now();
        mark_box(&mut viewer).await?;

        let by = timeout(Duration::from_secs(20), watching)
            .await
            .with_context(|| format!("not noticed on {path}"))??;

        assert_eq!(by.as_deref(), Some("ana"), "{path}");
        assert!(!held(&ground), "{path}");
        // Not from their hands: three seconds without a touch.
        assert!(began.elapsed() >= Duration::from_secs(3), "{path}");
    }
    // The form was not sent for them.
    let page = ground.read("nina").await?;
    assert!(page.contains("Framed"), "{page}");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn while_the_person_moves_nothing_is_taken_from_them() -> Result<()> {
    let ground = proofs().await?;
    let (watching, mut viewer) = called(&ground, "/waiting").await?;
    mark_box(&mut viewer).await?;

    for _ in 0..6 {
        sleep(Duration::from_secs(1)).await;
        mouse(&mut viewer, MouseKind::Move).await?;
        ensure!(!watching.is_finished() && held(&ground), "taken from them");
    }
    timeout(Duration::from_secs(20), watching).await??;
    assert!(ground.read("nina").await?.contains("Send"), "sent for them");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn one_that_comes_back_is_left_to_the_person_who_may_give_it_back() -> Result<()> {
    let ground = proofs().await?;
    let (watching, mut viewer) = called(&ground, "/again").await?;

    // Nobody comes: it waits.
    not_noticed(&watching).await?;
    mark_box(&mut viewer).await?;
    not_noticed(&watching).await?;
    assert!(held(&ground));

    viewer.give_back();
    assert!(!held(&ground));
    watching.abort();
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bot_cannot_touch_the_proof_it_asked_the_person_for() -> Result<()> {
    let ground = proofs().await?;
    ground.open("nina", "/waiting").await?;
    let page = ground.read("nina").await?;
    let tick = mark(&page, "\"I am not a robot\"")?;
    let click = Request::Click {
        r#ref: tick.clone(),
    };
    // Never its to press, called for or not.
    let pressed = ground.run("nina", click.clone()).await;
    assert!(
        !pressed.ok && pressed.text.contains("proof of being human"),
        "{}",
        pressed.text
    );

    let watching = waiting_to_pass(&ground);
    sleep(Duration::from_millis(500)).await;
    let away = Request::Open {
        url: ground.url("/in"),
    };
    for request in [
        click,
        Request::Press { key: "Tab".into() },
        Request::Picture {},
        Request::Back {},
        away.clone(),
    ] {
        let done = ground.run("nina", request.clone()).await;
        assert!(!done.ok, "{request:?}: {}", done.text);
    }
    assert!(ground.read("nina").await?.contains("Send"));
    watching.abort();
    assert!(watching.await.is_err());
    assert!(ground.run("nina", away).await.ok, "held for ever");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn who_takes_it_is_taken_to_the_box() -> Result<()> {
    let ground = proofs().await?;
    let (watching, mut viewer) = called(&ground, "/low").await?;

    viewer.take_over();
    let at = timeout(Duration::from_secs(20), async {
        loop {
            if let Seen::View(view) = viewer.next().await
                && let Some(at) = view.proof
            {
                break (at, view.size);
            }
        }
    })
    .await
    .context("the box was not told")?;

    let (at, size) = at;
    assert!(!at.framed, "{at:?}");
    assert!(
        at.area.y >= 0.0 && at.area.y + at.area.height <= f64::from(size.height),
        "out of what shows: {at:?} of {size:?}"
    );
    watching.abort();
    ground.browsers.shutdown().await;
    Ok(())
}

/// Whether the page read is one that asks to look for another way first.
async fn told_to_look_elsewhere(ground: &Ground) -> Result<bool> {
    let done = ground.run("nina", Request::Read { part: 1 }).await;
    ensure!(done.ok, "did not read: {}", done.text);
    Ok(done.text.contains("another way"))
}

#[tokio::test(flavor = "multi_thread")]
async fn another_site_is_opened_beside_the_page_the_person_was_called_to() -> Result<()> {
    let ground = proofs().await?;
    ground.open("nina", "/waiting").await?;
    assert!(told_to_look_elsewhere(&ground).await?);

    let watching = waiting_to_pass(&ground);
    sleep(Duration::from_millis(500)).await;
    let elsewhere = |path: &str| Request::Open {
        url: format!("http://localhost:{}{path}", ground.port),
    };
    let done = ground.run("nina", elsewhere("/in")).await;
    assert!(done.ok, "{}", done.text);
    assert!(ground.read("nina").await?.contains("Welcome"));
    assert!(!told_to_look_elsewhere(&ground).await?);
    let theirs = ground.browsers.window("with-nina").shown();
    let theirs = theirs.context("no page")?.page.place().await?;
    assert!(theirs.url.ends_with("/waiting"), "{}", theirs.url);

    // Another way that asks for a proof too: nobody is called a second time.
    assert!(ground.run("nina", elsewhere("/going")).await.ok);
    assert!(told_to_look_elsewhere(&ground).await?);
    let again = Request::HandOver {
        task: "Mark the box".to_owned(),
        proof: true,
    };
    let done = ground.run("nina", again).await;
    assert!(!done.ok && done.text.contains("one call"), "{}", done.text);
    // Nor is the same site reached by the address it already has.
    let same = Request::Open {
        url: ground.url("/in"),
    };
    assert!(!ground.run("nina", same).await.ok);

    watching.abort();
    assert!(watching.await.is_err());
    // Proved or given up, the bot is back on the page it left.
    assert!(ground.read("nina").await?.contains("Send"));
    ground.browsers.shutdown().await;
    Ok(())
}

/// What watching costs while the person has the browser: one look a second, at most.
#[tokio::test(flavor = "multi_thread")]
async fn a_look_at_a_page_is_cheap() -> Result<()> {
    let ground = proofs().await?;
    ground.open("nina", "/framed").await?;
    let window = ground.browsers.window("with-nina");
    let shown = window.shown().context("no page")?;
    let mut looking = Looking::new(&shown.page);
    looking.look(false).await.context("nothing seen")?;

    let looks = 100;
    let began = Instant::now();
    for _ in 0..looks {
        looking.look(false).await.context("nothing seen")?;
    }
    let each = began.elapsed() / looks;

    // Straight to the stream, which the harness of the tests does not hold: read in the log.
    writeln!(std::io::stderr(), "one look at a proof: {each:?}")?;
    assert!(each < Duration::from_millis(100), "{each:?}");
    ground.browsers.shutdown().await;
    Ok(())
}
