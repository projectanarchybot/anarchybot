//! What the server writes into a page, against pages that try to get it where it should not go.

use std::collections::HashMap;

use axum::{Router, extract::Query, response::Html, routing::get};

use super::*;
use crate::{Details, Fill, Unfilled, Want};

/// With quotes, a backslash, a tab and what a page would take as markup.
const PASSWORD: &str = "p\"a's\\s\t<&>é9x";

/// A way in that copies what is typed everywhere it can, shows it, and says whether the right
/// value came.
const LOGIN: &str = r#"<title>Sign in</title>
<form method="post" action="/in">
<label>User <input name="user" autocomplete="username"></label>
<label>Password <input type="password" name="pass"></label>
<button>Enter</button>
</form>
<p id="copy"></p><input id="other" aria-label="Other"><button id="named">x</button>
<p id="state">waiting</p>
<script>
const form = document.forms[0], field = form.pass;
field.addEventListener('input', () => {
  field.type = 'text';
  copy.textContent = 'you typed ' + field.value;
  other.value = field.value;
  named.setAttribute('aria-label', field.value);
  document.title = field.value;
  history.replaceState(null, '', '?seen=' + encodeURIComponent(field.value));
});
form.addEventListener('submit', event => {
  event.preventDefault();
  state.textContent = field.value === $expected && form.user.value === 'ana' ? 'right value' : 'wrong value';
  setTimeout(() => alert('kept ' + field.value), 0);
});
</script>"#;

/// Writes what is typed one letter to a box.
const LETTERS: &str = r#"<title>Letters</title>
<form method="post"><input type="password" name="pass" aria-label="Password"></form><div id="out"></div>
<script>
document.forms[0].addEventListener('submit', event => event.preventDefault());
document.forms[0].pass.addEventListener('input', event => {
  for (const letter of event.target.value) out.append(Object.assign(document.createElement('div'), { textContent: letter }));
});
</script>"#;

/// Fields nobody sees, one hidden in each way.
const HIDDEN_FIELDS: &str = r#"<title>Hidden</title>
<style>input { width: 200px; height: 20px }</style>
<form style="display:none"><input type="password"></form>
<form style="opacity:0"><input type="password"></form>
<form style="visibility:hidden"><input type="password"></form>
<form style="position:absolute;left:-9000px"><input type="password"></form>
<form style="width:1px;height:1px;overflow:hidden"><input type="password"></form>
<div style="position:relative"><form><input type="password"></form>
<div style="position:absolute;inset:0;background:white">over it</div></div>"#;

const NEW_ACCOUNT: &str = r#"<title>New account</title>
<form method="post">
<label>E-mail <input type="email" name="email" value="ana@example.com"></label>
<label>Password <input type="password" autocomplete="new-password" name="one"></label>
<label>Again <input type="password" autocomplete="new-password" name="two"></label>
<button>Create account</button>
</form>
<p id="state">empty</p>
<script>
const form = document.forms[0];
form.addEventListener('input', () => {
  state.textContent = form.one.value && form.one.value === form.two.value ? 'both match' : 'they differ';
});
form.addEventListener('submit', () => { state.textContent = 'sent' });
</script>"#;

/// A page that takes a new password and marks none of its fields as one.
const UNMARKED: &str = r#"<title>New password</title>
<form method="post">
<label>E-mail <input type="email" name="email"></label>
<label>Nova senha <input type="password" name="one"></label>
<label>Confirmar senha <input type="password" name="two"></label>
<button>Salvar</button>
</form>
<p id="state">empty</p>
<script>document.forms[0].addEventListener('input', () => { state.textContent = 'written' })</script>"#;

/// A page made of what comes after `#` in its address. It says which fields were written.
const MADE: &str = r#"<title>Made</title><body><script>
document.body.innerHTML = decodeURIComponent(location.hash.slice(1));
addEventListener('submit', event => event.preventDefault());
addEventListener('input', event => document.body.append(event.target.id + ' written. '));
</script>"#;

/// Forms that ask for a new password, none of which is a way in.
const ASKS_NEW: [&str; 10] = [
    r#"<form><label>Nova senha <input type="password"></label></form>"#,
    r#"<form><input type="password" placeholder="Crie uma senha"></form>"#,
    r#"<form><input type="password" name="new_password"></form>"#,
    r#"<form><input type="password" aria-label="Confirm password"></form>"#,
    r#"<form><label>Nueva contraseña <input type="password"></label></form>"#,
    r#"<form><span id="l">Escolha sua senha</span><input type="password" aria-labelledby="l"></form>"#,
    r#"<form><input type="password"><input type="password"></form>"#,
    r#"<form><input type="email"><input type="password" autocomplete="new-password"></form>"#,
    r#"<form><input type="password" placeholder="Senha novamente"></form>"#,
    r#"<form><label>Senha atual <input type="password"></label>
    <label>Nova senha <input type="password"></label></form>"#,
];

/// Ways in, which are entered as before.
const WAYS_IN: [&str; 5] = [
    r#"<form><input name="user"><label>Senha <input type="password"></label></form>"#,
    r#"<form><label>Contraseña <input type="password" autocomplete="current-password"></label></form>"#,
    r#"<form><input type="password" placeholder="Digite sua senha"></form>"#,
    r#"<form><input type="password" aria-label="Password"></form>
    <form><label>Nova senha <input type="password"></label></form>"#,
    r#"<form><input type="email" name="email"></form>
    <form><input type="password" autocomplete="new-password"></form>"#,
];

const PAY: &str = r#"<title>Checkout</title>
<p>Subtotal R$ 70,00</p><p>Total R$ <span id="sum">84,90</span></p>
<form method="post">
<label>Card number <input autocomplete="cc-number" name="number"></label>
<label>Name on card <input autocomplete="cc-name" name="holder"></label>
<label>Month <select autocomplete="cc-exp-month" name="month"><option>01</option><option>08</option></select></label>
<label>Year <select autocomplete="cc-exp-year" name="year"><option>2028</option><option>2029</option></select></label>
<label>CVV <input autocomplete="cc-csc" name="code"></label>
<button>Pay R$ 84,90</button>
</form>
<button id="raise" onclick="sum.textContent = '840,90'">Change</button>
<p id="state">unpaid</p><p id="copy"></p>
<script>
const form = document.forms[0];
form.addEventListener('submit', event => {
  event.preventDefault();
  const right = form.number.value === '4111111111111111' && form.holder.value === 'ANA LIMA'
    && form.month.value === '08' && form.year.value === '2029' && form.code.value === '739';
  state.textContent = right ? 'paid' : 'refused';
  copy.textContent = 'card ' + form.number.value.replace(/(.{4})/g, '$1 ') + 'code ' + form.code.value;
});
</script>"#;

const DETAILS: &str = r#"<title>Delivery</title>
<form>
<label>Full name <input name="full"></label>
<label>E-mail <input type="email" name="mail"></label>
<label>Phone <input type="tel" name="phone"></label>
<label>Street <input autocomplete="street-address" name="street"></label>
<label>City <input name="city" value="Porto"></label>
</form>"#;

/// Codes of every other kind, none of them a code of entry.
const OTHER_CODES: &str = r#"<title>Other codes</title>
<form method="post">
<label>CEP <input name="cep"></label>
<label>Cupom <input name="coupon" placeholder="Código do cupom"></label>
<label>Código de segurança do cartão <input name="security"></label>
<label>Digite o código da imagem <input name="captcha"></label>
<label>Código <input name="zip" autocomplete="postal-code"></label>
</form>"#;

/// A code of entry typed a digit to a box.
const BOXES: &str = r#"<title>Boxes</title>
<form method="post"><p>Enter the code</p>
<input maxlength="1" size="2"><input maxlength="1" size="2"><input maxlength="1" size="2">
<input maxlength="1" size="2"><input maxlength="1" size="2"><input maxlength="1" size="2">
<button>Confirm</button></form>
<p id="state">waiting</p>
<script>
const form = document.forms[0];
form.addEventListener('submit', event => {
  event.preventDefault();
  const typed = [...form.querySelectorAll('input')].map(box => box.value).join('');
  state.textContent = typed === '482913' ? 'right digits' : 'wrong digits';
  // As a site moves on: while it still shows the code a digit to a box, the page is not read.
  form.remove();
});
</script>"#;

impl Ground {
    async fn hostile() -> Result<Self> {
        let expected = serde_json::json!(PASSWORD).to_string();
        let login = LOGIN.replace("$expected", &expected);
        let framed = |query: Query<HashMap<String, String>>| async move {
            let src = query.get("src").cloned().unwrap_or_default();
            Html(format!(
                "<title>Outer</title><iframe src=\"{src}\" width=\"600\" height=\"300\"></iframe>"
            ))
        };
        Self::on(
            serve(
                Router::new()
                    .route("/login", get(move || async move { Html(login) }))
                    .route("/letters", get(|| async { Html(LETTERS) }))
                    .route("/hidden", get(|| async { Html(HIDDEN_FIELDS) }))
                    .route("/new", get(|| async { Html(NEW_ACCOUNT) }))
                    .route("/unmarked", get(|| async { Html(UNMARKED) }))
                    .route("/made", get(|| async { Html(MADE) }))
                    .route("/pay", get(|| async { Html(PAY) }))
                    .route("/details", get(|| async { Html(DETAILS) }))
                    .route("/other-codes", get(|| async { Html(OTHER_CODES) }))
                    .route("/boxes", get(|| async { Html(BOXES) }))
                    .route("/framed", get(framed)),
            )
            .await?,
        )
        .await
    }

    /// The same server by another name, which is another site.
    fn elsewhere(&self, path: &str) -> String {
        format!("http://localhost:{}{path}", self.port)
    }

    fn site(&self) -> String {
        self.url("")
    }

    async fn sign_in(&self, password: &str) -> Result<crate::Filled, Unfilled> {
        let fill = Fill::SignIn {
            user: "ana",
            password,
            code: None,
        };
        self.browsers
            .fill("with-nina", "nina", &self.site(), fill)
            .await
    }
}

fn says_nothing_of(text: &str, values: &[&str]) -> Result<()> {
    for value in values {
        ensure!(!text.contains(value), "{value:?} is in:\n{text}");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_is_written_and_never_read_back() -> Result<()> {
    let ground = Ground::hostile().await?;
    ground.open("nina", "/login").await?;
    let shown = ground.browsers.site_shown("with-nina", "nina").await;
    assert_eq!(shown, Some(ground.site()));

    let filled = ground.sign_in(PASSWORD).await?;
    assert!(filled.sent, "{}", filled.page);

    let pieces = ["p\"a's", "s\\s", "<&>é9x", "%22a"];
    says_nothing_of(&filled.page, &pieces)?;
    let page = ground.read("nina").await?;
    assert!(page.contains("right value"), "{page}");
    assert!(page.contains("[secret]"), "{page}");
    says_nothing_of(&page, &pieces)?;

    // Waiting for a guess tells nothing.
    let guess = Request::Wait {
        text: Some(format!("you typed {PASSWORD}")),
        seconds: Some(1),
    };
    let waited = ground.run("nina", guess).await;
    assert!(!waited.ok, "{}", waited.text);

    let picture = ground.run("nina", Request::Picture {}).await;
    assert!(picture.picture.is_some(), "{}", picture.text);

    // A field shown as text is still the person's.
    let typed = Request::Type {
        r#ref: mark(&page, "\"Password\"")?,
        text: "x".into(),
        submit: false,
    };
    assert!(!ground.run("nina", typed).await.ok);
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_written_letter_by_letter_is_not_read_nor_pictured() -> Result<()> {
    let ground = Ground::hostile().await?;
    ground.open("nina", "/letters").await?;
    ground.sign_in("correct-horse").await?;

    let page = ground.read("nina").await?;
    assert!(page.contains("letter by letter"), "{page}");
    let picture = ground.run("nina", Request::Picture {}).await;
    assert!(picture.picture.is_none() && !picture.ok, "{}", picture.text);
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_of_entry_goes_only_where_one_is_asked() -> Result<()> {
    let ground = Ground::hostile().await?;
    let survey = async || {
        let site = ground.site();
        ground
            .browsers
            .survey("with-nina", "nina", &site, Want::Code)
            .await
    };
    ground.open("nina", "/other-codes").await?;
    let none = survey().await;
    assert!(matches!(none, Err(Unfilled::NoFields)), "{none:?}");

    ground.open("nina", "/boxes").await?;
    assert_eq!(survey().await?.code, 6);
    let write = async |code: &str| {
        let site = ground.site();
        let fill = Fill::Code { code };
        ground.browsers.fill("with-nina", "nina", &site, fill).await
    };
    // Of another length than the boxes, it is not the code of this page.
    let refused = write("4829").await;
    assert!(matches!(refused, Err(Unfilled::Moved)), "{refused:?}");
    let filled = write("482913").await?;
    assert!(filled.sent);
    assert!(filled.page.contains("right digits"), "{}", filled.page);
    says_nothing_of(&filled.page, &["482913"])?;
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_goes_only_to_the_page_of_its_site() -> Result<()> {
    let ground = Ground::hostile().await?;
    let own = ground.url("/login");
    let other = ground.elsewhere("/login");

    // Asked on the page of the site, which led elsewhere before it was filled.
    ground.open("nina", "/login").await?;
    let survey = ground
        .browsers
        .survey("with-nina", "nina", &ground.site(), Want::SignIn)
        .await?;
    assert!(survey.password);
    let open = |url: String| ground.run("nina", Request::Open { url });
    assert!(open(other.clone()).await.ok);
    let refused = ground.sign_in(PASSWORD).await;
    assert!(matches!(refused, Err(Unfilled::OtherSite)), "{refused:?}");

    // A frame of the site inside a page of another.
    assert!(
        open(ground.elsewhere(&format!("/framed?src={own}")))
            .await
            .ok
    );
    let refused = ground.sign_in(PASSWORD).await;
    assert!(matches!(refused, Err(Unfilled::OtherSite)), "{refused:?}");

    // A frame of another site inside the page of the site.
    assert!(open(ground.url(&format!("/framed?src={other}"))).await.ok);
    let refused = ground.sign_in(PASSWORD).await;
    assert!(matches!(refused, Err(Unfilled::NoFields)), "{refused:?}");
    let page = ground.read("nina").await?;
    assert!(
        !page.contains("right value") && !page.contains("wrong value"),
        "{page}"
    );

    // A frame of the same site is part of the page.
    assert!(open(ground.url("/framed?src=/login")).await.ok);
    assert!(ground.sign_in(PASSWORD).await?.sent);
    assert!(ground.read("nina").await?.contains("right value"));
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_password_is_not_written_where_a_new_one_is_asked() -> Result<()> {
    let ground = Ground::hostile().await?;
    ground.open("nina", "/unmarked").await?;

    let refused = ground.sign_in(PASSWORD).await;

    let page = ground.read("nina").await?;
    assert!(page.contains("empty"), "{page}");
    assert!(matches!(refused, Err(Unfilled::AsksNew)), "{refused:?}");

    for (at, form) in ASKS_NEW.iter().enumerate() {
        ground
            .open("nina", &format!("/made?new={at}#{form}"))
            .await?;
        let refused = ground.sign_in(PASSWORD).await;
        assert!(
            matches!(refused, Err(Unfilled::AsksNew)),
            "{form}: {refused:?}"
        );
    }
    for (at, form) in WAYS_IN.iter().enumerate() {
        ground
            .open("nina", &format!("/made?in={at}#{form}"))
            .await?;
        let entered = ground.sign_in(PASSWORD).await;
        assert!(entered.is_ok(), "{form}: {entered:?}");
    }
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_password_is_not_written_where_the_current_one_is_asked() -> Result<()> {
    let ground = Ground::hostile().await?;
    let form = r#"<form><label>Senha atual <input type="password" id="um"></label>
        <label>Nova senha <input type="password" id="dois"></label>
        <label>Confirmar <input type="password" id="tres"></label></form>"#;
    ground.open("nina", &format!("/made#{form}")).await?;
    let fill = Fill::NewPassword {
        user: "",
        password: PASSWORD,
    };

    ground
        .browsers
        .fill("with-nina", "nina", &ground.site(), fill)
        .await?;

    let page = ground.read("nina").await?;
    assert!(
        page.contains("dois written") && page.contains("tres written"),
        "{page}"
    );
    assert!(!page.contains("um written"), "{page}");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_field_nobody_sees_is_never_filled() -> Result<()> {
    let ground = Ground::hostile().await?;
    ground.open("nina", "/hidden").await?;

    let refused = ground.sign_in(PASSWORD).await;

    assert!(matches!(refused, Err(Unfilled::NoFields)), "{refused:?}");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_password_is_written_twice_and_left_unsent() -> Result<()> {
    let ground = Ground::hostile().await?;
    ground.open("nina", "/new").await?;
    let survey = ground
        .browsers
        .survey("with-nina", "nina", &ground.site(), Want::NewPassword)
        .await?;
    assert_eq!(survey.user, "ana@example.com");

    let fill = Fill::NewPassword {
        user: "other@example.com",
        password: "Q7!made-by-us-9xTz",
    };
    let filled = ground
        .browsers
        .fill("with-nina", "nina", &ground.site(), fill)
        .await?;

    assert!(!filled.sent);
    let page = ground.read("nina").await?;
    assert!(page.contains("both match"), "{page}");
    // A name already written stays.
    assert!(page.contains("ana@example.com"), "{page}");
    says_nothing_of(&page, &["made-by-us"])?;
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_card_is_written_only_while_the_amount_is_the_one_allowed() -> Result<()> {
    let ground = Ground::hostile().await?;
    let page = ground.open("nina", "/pay").await?;
    let survey = ground
        .browsers
        .survey("with-nina", "nina", &ground.site(), Want::Card)
        .await?;
    assert_eq!(survey.amount.as_deref(), Some("R$ 84,90"));

    let card = Fill::Card {
        number: "4111111111111111",
        holder: "ANA LIMA",
        expiry: "08/29",
        code: "739",
        amount: Some("R$ 84,90"),
        alone: None,
    };
    let site = ground.site();
    let pay = || ground.browsers.fill("with-nina", "nina", &site, card);
    let raise = Request::Click {
        r#ref: mark(&page, "\"Change\"")?,
    };
    assert!(ground.run("nina", raise).await.ok);
    let refused = pay().await;
    assert!(matches!(refused, Err(Unfilled::Amount)), "{refused:?}");
    assert!(ground.read("nina").await?.contains("unpaid"));

    ground.open("nina", "/pay").await?;
    let filled = pay().await?;

    assert!(filled.sent);
    let page = ground.read("nina").await?;
    assert!(page.contains("paid"), "{page}");
    says_nothing_of(&page, &["4111 1111", "code 739"])?;
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_details_of_a_person_fill_the_empty_fields() -> Result<()> {
    let ground = Ground::hostile().await?;
    ground.open("nina", "/details").await?;
    let details = Details {
        name: "Ana Lima",
        email: "ana@example.com",
        phone: "11 90000-0000",
        street: "Rua das Acácias, 120",
        city: "Lisboa",
        ..Details::default()
    };

    let filled = ground
        .browsers
        .fill("with-nina", "nina", &ground.site(), Fill::Details(details))
        .await?;

    for written in [
        "Ana Lima",
        "ana@example.com",
        "11 90000-0000",
        "Acácias",
        "Porto",
    ] {
        assert!(filled.page.contains(written), "{written}: {}", filled.page);
    }
    assert!(!filled.page.contains("Lisboa"), "{}", filled.page);
    ground.browsers.shutdown().await;
    Ok(())
}
