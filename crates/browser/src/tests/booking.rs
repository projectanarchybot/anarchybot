//! The last button of a booking: what is asked, and what changes between the yes and the press.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anarchy_engine::{LastPress, Needs};
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    response::Html,
    routing::{get, post},
};

use super::{Ground, mark, serve};
use crate::{Paid, Request, Use};

/// The second of two pages of a booking: the first one was sent with "Continuar".
const DATES: &str = r#"<title>Room</title>
<form action="/guests" method="post">
<label>Datas <input name="dates"></label>
<button>Continuar</button>
</form>"#;

const GUESTS: &str = r#"<title>Guests</title>
<form action="/booked" method="post">
<input type="hidden" name="offer" value="a">
<label>Pessoas <input name="people"></label>
<label>Senha <input type="password" name="secret" value="hunter2"></label>
<p>Total: <span id="total">R$ 1.480,00</span></p>
<button>Reservar</button>
</form>
<button type="button" onclick="total.textContent = 'R$ 1.780,00'">Raise</button>"#;

async fn site() -> Result<u16> {
    serve(
        Router::new()
            .route("/", get(|| async { Html(DATES) }))
            .route("/guests", post(|| async { Html(GUESTS) }))
            .route(
                "/booked",
                post(|| async { Html("<title>Done</title><p>Booked</p>") }),
            )
            .route(
                "/door",
                get(|| async { Html("<title>Sign in</title><input type=\"password\">") }),
            ),
    )
    .await
}

/// What the person is asked about, and the use it was asked for.
async fn asked(ground: &Ground, reference: String) -> Result<(Use, String, LastPress)> {
    let using = ground.using("nina", Request::Click { r#ref: reference });
    let intent = ground.browsers.inspect(&using).await;
    ensure!(intent.needs == Needs::Confirm, "{:?}", intent.needs);
    let last = intent.last.context("nothing to ask about")?;
    Ok((using, intent.at, *last))
}

/// The first page of the form, which goes without asking about its button, and the second.
async fn at_the_last_page(ground: &Ground) -> Result<String> {
    let page = ground.open("nina", "/").await?;
    let typed = Request::Type {
        r#ref: mark(&page, "\"Datas\"")?,
        text: "12 a 16 de fevereiro".into(),
        submit: false,
    };
    assert!(ground.run("nina", typed).await.ok);
    let on = Request::Click {
        r#ref: mark(&page, "\"Continuar\"")?,
    };
    let using = ground.using("nina", on.clone());
    assert_eq!(ground.browsers.inspect(&using).await.needs, Needs::Sends);
    assert!(ground.run("nina", on).await.ok);
    let page = ground.read("nina").await?;
    let typed = Request::Type {
        r#ref: mark(&page, "\"Pessoas\"")?,
        text: "2 adultos".into(),
        submit: false,
    };
    assert!(ground.run("nina", typed).await.ok);
    ground.read("nina").await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_price_that_changed_after_the_yes_is_asked_again() -> Result<()> {
    let ground = Ground::on(site().await?).await?;
    let page = at_the_last_page(&ground).await?;
    let button = mark(&page, "\"Reservar\"")?;
    let (using, at, last) = asked(&ground, button.clone()).await?;
    assert_eq!(last.total.as_deref(), Some("R$ 1.480,00"));
    assert_eq!(last.rows, [("Pessoas".to_owned(), "2 adultos".to_owned())]);
    assert!(last.picture.is_some_and(|jpeg| jpeg.starts_with("/9j/")));

    let raise = Request::Click {
        r#ref: mark(&page, "\"Raise\"")?,
    };
    assert!(ground.run("nina", raise).await.ok);
    let done = ground
        .browsers
        .act(using, Needs::Confirm, &at, Some(&last.stamp))
        .await;
    assert!(
        !done.ok && done.text.contains("changed since"),
        "{}",
        done.text
    );
    assert!(!ground.read("nina").await?.contains("Booked"));

    // Asked again about what the page holds now, it goes.
    let (using, at, last) = asked(&ground, button).await?;
    assert_eq!(last.total.as_deref(), Some("R$ 1.780,00"));
    let done = ground
        .browsers
        .act(using, Needs::Confirm, &at, Some(&last.stamp))
        .await;
    assert!(done.ok, "{}", done.text);
    assert!(ground.read("nina").await?.contains("Booked"));
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_press_that_pays_with_no_yes_goes_only_for_the_sum_that_was_read() -> Result<()> {
    let ground = Ground::on(site().await?).await?;
    let page = at_the_last_page(&ground).await?;
    let button = mark(&page, "\"Reservar\"")?;
    let paid = |using: Use, last: &LastPress| -> Result<(Use, Arc<AtomicBool>)> {
        let bill = last.bill.clone().context("no sum was read")?;
        let pressed = Arc::<AtomicBool>::default();
        let paid = Paid {
            bill,
            pressed: Arc::clone(&pressed),
        };
        Ok((
            Use {
                paid: Some(paid),
                ..using
            },
            pressed,
        ))
    };

    let (using, at, last) = asked(&ground, button.clone()).await?;
    let (using, pressed) = paid(using, &last)?;
    assert_eq!(last.bill.as_ref().map(|bill| bill.cents), Some(148_000));
    let raise = Request::Click {
        r#ref: mark(&page, "\"Raise\"")?,
    };
    assert!(ground.run("nina", raise).await.ok);
    let done = ground
        .browsers
        .act(using, Needs::Confirm, &at, Some(&last.stamp))
        .await;
    assert!(!done.ok, "{}", done.text);
    assert!(!pressed.load(Ordering::Acquire));
    assert!(!ground.read("nina").await?.contains("Booked"));

    let (using, at, last) = asked(&ground, button).await?;
    let (using, pressed) = paid(using, &last)?;
    let done = ground
        .browsers
        .act(using, Needs::Confirm, &at, Some(&last.stamp))
        .await;
    assert!(done.ok, "{}", done.text);
    assert!(pressed.load(Ordering::Acquire));
    assert!(ground.read("nina").await?.contains("Booked"));
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_does_not_go_around_the_last_button() -> Result<()> {
    let ground = Ground::on(site().await?).await?;
    let page = at_the_last_page(&ground).await?;
    let written = Request::Type {
        r#ref: mark(&page, "\"Pessoas\"")?,
        text: "3 adultos".into(),
        submit: true,
    };
    let done = ground.run("nina", written).await;
    assert!(
        !done.ok && done.text.contains("browser_click"),
        "{}",
        done.text
    );
    let using = ground.using(
        "nina",
        Request::Press {
            key: "Enter".into(),
        },
    );
    assert_eq!(ground.browsers.inspect(&using).await.needs, Needs::Confirm);
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_in_the_middle_or_a_closed_browser_presses_nothing() -> Result<()> {
    let ground = Ground::on(site().await?).await?;
    let page = at_the_last_page(&ground).await?;
    let (using, at, last) = asked(&ground, mark(&page, "\"Reservar\"")?).await?;
    // The site asks who it is before the person answers.
    ground.open("nina", "/door").await?;
    let done = ground
        .browsers
        .act(using, Needs::Confirm, &at, Some(&last.stamp))
        .await;
    assert!(!done.ok, "{}", done.text);

    let page = at_the_last_page(&ground).await?;
    let (using, at, last) = asked(&ground, mark(&page, "\"Reservar\"")?).await?;
    ground.browsers.shutdown().await;
    let done = ground
        .browsers
        .act(using, Needs::Confirm, &at, Some(&last.stamp))
        .await;
    assert!(!done.ok, "{}", done.text);
    Ok(())
}
