//! The window of a bot at the site of a person, shown in a frame of that site and nowhere else: a
//! small page of this server that works with no script, with no cookie, no live channel and nothing
//! of the program. It says nothing of who is behind it but the name of the bot.

use std::{
    fmt::Write as _,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_core::{CoreError, Heard, LONGEST_SAID, Limit, Window};
use anarchy_store::{MessageId, SiteLine, Speaker, StoreError};
use axum::{
    Extension,
    body::Bytes,
    extract::{ConnectInfo, Path, RawQuery, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::{
    App,
    form_page::{self, escaped},
    public,
};

pub(crate) const WINDOWS: &str = "/s";
pub(crate) const STYLE: &str = "/s/window.css";
pub(crate) const SCRIPT: &str = "/s/window.js";
/// A message of a visitor and what surrounds it.
pub(crate) const LARGEST_SENT: usize = 16 * 1024;
/// What may be written from one address in ten minutes, whatever talk it is in.
const FROM_ONE: u32 = 30;
const SPAN: Duration = Duration::from_secs(10 * 60);
const LONGEST_VISIT: usize = 64;
/// What a page of a window that is not there may do: nothing but be styled.
const NOTHING_ELSE: &str =
    "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'";
/// The bodies of the bots, read from where the screen draws them.
const BOT: &str = include_str!("../../../web/src/ui/Bot.svelte");
/// The colours of the design system the window uses, with those of the bots.
const COLOURS: [&str; 14] = [
    "card",
    "field",
    "line",
    "outline",
    "ink",
    "muted",
    "strong",
    "on-strong",
    "blue",
    "orange",
    "green",
    "violet",
    "pink",
    "yellow",
];
const STYLE_RULES: &str = include_str!("site_window.css");
/// Keeps the talk of this browser and adds to it without loading the page again; the window works
/// without it too.
const SCRIPT_TEXT: &str = include_str!("site_window.js");

/// Who sent much lately.
pub(crate) struct Visitors(Limit);

impl Default for Visitors {
    fn default() -> Self {
        Self(Limit::within(FROM_ONE, SPAN))
    }
}

/// The words of the window, in the language of the browser of who visits.
struct Words {
    lang: &'static str,
    bot_here: &'static str,
    ask: &'static str,
    you: &'static str,
    a_person: &'static str,
    call: &'static str,
    write: &'static str,
    send: &'static str,
    called: &'static str,
    resting: &'static str,
    busy: &'static str,
    often: &'static str,
    failed: &'static str,
    gone: &'static str,
}

const PT: Words = Words {
    lang: "pt-BR",
    bot_here: "Bot deste site",
    ask: "Escreva sua pergunta.",
    you: "Você: ",
    a_person: "Uma pessoa",
    call: "Falar com uma pessoa",
    write: "Escreva aqui",
    send: "Enviar",
    called: "Uma pessoa foi acionada. A resposta aparece aqui.",
    resting: "Não é possível responder agora. Tente novamente mais tarde.",
    busy: "A mensagem anterior ainda está sendo respondida.",
    often: "Muitas mensagens em pouco tempo. Tente novamente mais tarde.",
    failed: "Não foi possível responder agora. Tente novamente.",
    gone: "Esta janela não está disponível.",
};

const ES: Words = Words {
    lang: "es",
    bot_here: "Bot de este sitio",
    ask: "Escribe tu pregunta.",
    you: "Tú: ",
    a_person: "Una persona",
    call: "Hablar con una persona",
    write: "Escribe aquí",
    send: "Enviar",
    called: "Se avisó a una persona. La respuesta aparece aquí.",
    resting: "No puedo responder ahora. Inténtalo más tarde.",
    busy: "El mensaje anterior todavía se está respondiendo.",
    often: "Demasiados mensajes en poco tiempo. Inténtalo más tarde.",
    failed: "No se pudo responder ahora. Inténtalo otra vez.",
    gone: "Esta ventana no está disponible.",
};

const EN: Words = Words {
    lang: "en",
    bot_here: "Bot of this site",
    ask: "Write your question.",
    you: "You: ",
    a_person: "A person",
    call: "Talk to a person",
    write: "Write here",
    send: "Send",
    called: "A person has been notified. The answer shows up here.",
    resting: "I cannot answer now. Try again later.",
    busy: "I am still answering what you wrote before.",
    often: "Too many messages in a short time. Try again later.",
    failed: "It could not be answered now. Try again.",
    gone: "This window is not available.",
};

fn words(headers: &HeaderMap) -> &'static Words {
    form_page::preferred(headers).pick(&PT, &ES, &EN)
}

/// What the page says below the talk, told by the query the browser was sent to.
fn told<'a>(words: &'a Words, query: Option<&str>) -> Option<&'a str> {
    match query? {
        "n=rest" => Some(words.resting),
        "n=busy" => Some(words.busy),
        "n=often" => Some(words.often),
        "n=failed" => Some(words.failed),
        "n=person" => Some(words.called),
        _ => None,
    }
}

/// A window is only for a frame of its site: opened as a page of its own, it is not there.
fn on_its_own(headers: &HeaderMap) -> bool {
    headers
        .get("sec-fetch-dest")
        .is_some_and(|dest| dest.as_bytes() == b"document")
}

/// What is sent must come from the window itself, not from a page of somewhere else.
fn from_elsewhere(app: &App, headers: &HeaderMap) -> bool {
    let named = |name| {
        headers
            .get(name)
            .and_then(|value: &HeaderValue| value.to_str().ok())
    };
    let other_site = named(header::HeaderName::from_static("sec-fetch-site"))
        .is_some_and(|site| site != "same-origin");
    let ours = app.access.web_address();
    let other_origin = named(header::ORIGIN)
        .is_some_and(|origin| origin != "null" && ours.as_deref() != Some(origin));
    other_site || other_origin
}

fn visit_fits(visit: &str) -> bool {
    (1..=LONGEST_VISIT).contains(&visit.len())
        && visit.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

pub(crate) async fn begin(
    State(app): State<Arc<App>>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    let visit = MessageId::random().to_string();
    shown(&app, &token, &visit, None, &headers).await
}

pub(crate) async fn show(
    State(app): State<Arc<App>>,
    Path((token, visit)): Path<(String, String)>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    shown(&app, &token, &visit, query.as_deref(), &headers).await
}

async fn shown(
    app: &App,
    token: &str,
    visit: &str,
    query: Option<&str>,
    headers: &HeaderMap,
) -> Response {
    let words = words(headers);
    if app.access.web_address().is_none() || !visit_fits(visit) || on_its_own(headers) {
        return gone(words);
    }
    let found = async {
        let window = app.core.window(token).await?;
        let talk = app.core.window_talk(token, visit).await?;
        Ok::<_, CoreError>((window, talk))
    };
    match found.await {
        Ok((window, talk)) => {
            let note = told(words, query);
            let html = page(words, &window, token, visit, &talk, note);
            sent(&window.desk.site, html)
        }
        Err(error) => missed(words, &error),
    }
}

type Peer = Option<Extension<ConnectInfo<SocketAddr>>>;

/// Whom a window sends this for, or the status that refuses it.
fn sender(app: &App, visit: &str, peer: Peer, headers: &HeaderMap) -> Result<String, StatusCode> {
    if app.access.web_address().is_none() || !visit_fits(visit) || on_its_own(headers) {
        return Err(StatusCode::NOT_FOUND);
    }
    if from_elsewhere(app, headers) {
        return Err(StatusCode::FORBIDDEN);
    }
    let peer = peer.map(|Extension(ConnectInfo(peer))| peer);
    Ok(form_page::address(peer, headers))
}

fn refused(status: StatusCode, words: &Words) -> Response {
    match status {
        StatusCode::NOT_FOUND => gone(words),
        status => status.into_response(),
    }
}

/// Sends the browser back to the talk, with what there is to say below it.
fn back(token: &str, visit: &str, note: &str) -> Response {
    let to = format!("{WINDOWS}/{token}/{visit}{note}");
    (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()
}

/// The words of who writes in a window, once their address may write once more. Or what they are
/// answered instead.
fn writer(
    app: &App,
    (token, visit): (&str, &str),
    peer: Peer,
    headers: &HeaderMap,
) -> Result<&'static Words, Response> {
    let words = words(headers);
    let from = sender(app, visit, peer, headers).map_err(|status| refused(status, words))?;
    match app.visitors.0.admit(&from, Instant::now()) {
        Ok(()) => Ok(words),
        Err(_) => Err(back(token, visit, "?n=often")),
    }
}

pub(crate) async fn say(
    State(app): State<Arc<App>>,
    Path((token, visit)): Path<(String, String)>,
    peer: Peer,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let words = match writer(&app, (&token, &visit), peer, &headers) {
        Ok(words) => words,
        Err(answer) => return answer,
    };
    let back = |note| back(&token, &visit, note);
    let Some(text) = typed(&headers, &body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match app.core.visitor_says(&token, &visit, &text).await {
        Ok(Heard::Answered) => back(""),
        Ok(Heard::Resting) => back("?n=rest"),
        Ok(Heard::Busy) => back("?n=busy"),
        // Empty, or longer than the field lets be written.
        Err(CoreError::Invalid(_)) => back(""),
        Err(error @ CoreError::Store(StoreError::NotFound(_))) => missed(words, &error),
        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not answer a visitor"
            );
            back("?n=failed")
        }
    }
}

pub(crate) async fn call(
    State(app): State<Arc<App>>,
    Path((token, visit)): Path<(String, String)>,
    peer: Peer,
    headers: HeaderMap,
) -> Response {
    let words = match writer(&app, (&token, &visit), peer, &headers) {
        Ok(words) => words,
        Err(answer) => return answer,
    };
    match app.core.visitor_wants_person(&token, &visit).await {
        Ok(()) => back(&token, &visit, "?n=person"),
        Err(error) => missed(words, &error),
    }
}

/// The text of the one field of the form.
fn typed(headers: &HeaderMap, body: &[u8]) -> Option<String> {
    let boundary = form_page::boundary(headers)?;
    let parts = form_page::parts(body, &boundary)?;
    let (_, text) = parts.into_iter().find(|(name, _)| name == "text")?;
    Some(String::from_utf8_lossy(text).into_owned())
}

pub(crate) async fn style() -> Response {
    let headers = [(header::CONTENT_TYPE, "text/css; charset=utf-8")];
    let sheet = format!("{}{STYLE_RULES}", form_page::themed(&COLOURS));
    (headers, sheet).into_response()
}

pub(crate) async fn script() -> Response {
    let headers = [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")];
    (headers, SCRIPT_TEXT).into_response()
}

/// The path of a body of bot, as the screen draws it.
fn body_of(shape: &str) -> &'static str {
    let after = BOT.split_once(&format!("\n    {shape}:"));
    after
        .and_then(|(_, rest)| rest.split('\'').nth(1))
        .unwrap_or_default()
}

/// The face of the bot, as it looks while it listens.
fn face(window: &Window) -> String {
    format!(
        "<svg viewBox=\"0 0 40 40\" width=\"40\" height=\"40\" aria-hidden=\"true\">\
         <path d=\"{}\" class=\"{}\"/>\
         <rect x=\"6.8\" y=\"12\" width=\"26.4\" height=\"14.4\" rx=\"7.2\" fill=\"#0b0c0e\"/>\
         <path d=\"M14.2 17.4v3.6M25.8 17.4v3.6\" stroke=\"#fff\" stroke-width=\"3.2\" \
         stroke-linecap=\"round\"/></svg>",
        body_of(window.shape),
        window.color,
    )
}

fn page(
    words: &Words,
    window: &Window,
    token: &str,
    visit: &str,
    talk: &[SiteLine],
    note: Option<&str>,
) -> String {
    let here = format!("{WINDOWS}/{token}/{visit}");
    let name = escaped(&window.name);
    // The script says these of what it adds itself.
    let mut body = format!(
        "<header>{}<div><h1>{name}</h1><p>{}</p></div></header>\n\
         <main id=\"talk\" aria-live=\"polite\" data-you=\"{}\" data-failed=\"{}\">\n",
        face(window),
        words.bot_here,
        words.you,
        words.failed,
    );
    if talk.is_empty() {
        let _ = writeln!(body, "<p class=\"hint\">{}</p>", words.ask);
    }
    for line in talk {
        let text = escaped(&line.text);
        // By when it was said, the script knows which lines it does not show yet.
        let at = line.at;
        let _ = match line.who {
            Speaker::Visitor => writeln!(
                body,
                "<p class=\"said mine\" data-at=\"{at}\"><span class=\"unseen\">{}</span>{text}</p>",
                words.you
            ),
            Speaker::Bot => writeln!(body, "<p class=\"said\" data-at=\"{at}\">{text}</p>"),
            Speaker::Person => writeln!(
                body,
                "<p class=\"said\" data-at=\"{at}\"><span class=\"who\">{}</span>{text}</p>",
                words.a_person
            ),
        };
    }
    if let Some(note) = note {
        let _ = writeln!(body, "<p class=\"hint\" role=\"status\">{note}</p>");
    }
    // Nobody is called to a talk in which nothing was written.
    if !talk.is_empty() {
        let _ = writeln!(
            body,
            "<form class=\"call\" method=\"post\" action=\"{here}/person\" \
             enctype=\"multipart/form-data\"><button>{}</button></form>",
            words.call
        );
    }
    body.push_str("</main>\n");
    let _ = writeln!(
        body,
        "<form class=\"say\" method=\"post\" action=\"{here}\" enctype=\"multipart/form-data\" \
         accept-charset=\"utf-8\">\
         <input name=\"text\" aria-label=\"{write}\" placeholder=\"{write}\" required \
         maxlength=\"{LONGEST_SAID}\" autocomplete=\"off\">\
         <button aria-label=\"{}\"><svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" \
         aria-hidden=\"true\"><path d=\"M12 19V5M6 11l6-6 6 6\" fill=\"none\" \
         stroke=\"currentColor\" stroke-width=\"2.4\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\"/></svg></button></form>",
        words.send,
        write = words.write,
    );
    document(words, &name, &body)
}

fn document(words: &Words, title: &str, body: &str) -> String {
    // The browser would otherwise say nothing of where a form of the window comes from.
    format!(
        "<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
         <meta name=\"robots\" content=\"noindex,nofollow\">\n\
         <meta name=\"referrer\" content=\"same-origin\">\n<title>{title}</title>\n\
         <link rel=\"stylesheet\" href=\"{STYLE}\">\n<script src=\"{SCRIPT}\" defer></script>\n\
         </head>\n<body>\n{body}</body>\n</html>\n",
        words.lang,
    )
}

/// A page that only a frame of `site` may show.
fn sent(site: &str, html: String) -> Response {
    // Only a host gets this far, so nothing of it can say more to the browser.
    let policy = format!(
        "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
         form-action 'self'; base-uri 'none'; frame-ancestors https://{site} http://{site}"
    );
    let mut response = kept_by_nobody(StatusCode::OK, html);
    if let Ok(policy) = HeaderValue::from_str(&policy) {
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    response
}

fn kept_by_nobody(status: StatusCode, html: String) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::VARY, "Accept-Language"),
    ];
    public::closed((status, headers, html).into_response(), NOTHING_ELSE)
}

/// One that does not exist, was turned off or is not for where it is asked from: all the same.
fn gone(words: &Words) -> Response {
    let body = format!("<main><p class=\"hint\">{}</p></main>\n", words.gone);
    kept_by_nobody(StatusCode::NOT_FOUND, document(words, words.gone, &body))
}

fn missed(words: &Words, error: &CoreError) -> Response {
    if !matches!(error, CoreError::Store(StoreError::NotFound(_))) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "could not show a window"
        );
    }
    gone(words)
}

#[cfg(test)]
mod tests {
    use anarchy_store::{AgentId, Desk, PersonId};

    use super::*;

    fn window() -> Window {
        Window {
            desk: Desk {
                agent: AgentId::random(),
                person: PersonId::owner(),
                live: true,
                site: "loja.example".to_owned(),
                document: None,
                daily_usd: 1.0,
                token: "t".to_owned(),
            },
            name: "<img src=x>".to_owned(),
            shape: "petals",
            color: "blue",
        }
    }

    #[test]
    fn nothing_written_becomes_part_of_the_page() {
        let talk = [SiteLine {
            who: Speaker::Visitor,
            text: "</p><script>alert(1)</script>".to_owned(),
            at: 0,
        }];
        let html = page(&PT, &window(), "t", "v", &talk, None);
        for raw in ["<script>alert", "<img src=x>", "</p><script"] {
            assert!(!html.contains(raw), "{raw}");
        }
    }

    #[test]
    fn every_shape_of_bot_is_drawn_from_the_screen() {
        for shape in ["petals", "arch", "clover", "leaf", "shield", "burst"] {
            assert!(body_of(shape).starts_with('M'), "{shape}");
        }
    }

    #[test]
    fn the_window_stays_far_under_twenty_kilobytes() {
        let page = page(&PT, &window(), "t", "v", &[], None);
        let style = form_page::themed(&COLOURS).len() + STYLE_RULES.len();
        let all = page.len() + style + SCRIPT_TEXT.len();
        assert!(all < 12 * 1024, "{all}");
    }

    #[test]
    fn the_style_takes_its_colours_from_the_design_system() {
        let sheet = form_page::themed(&COLOURS);
        for name in COLOURS {
            assert_eq!(sheet.matches(&format!("--{name}:")).count(), 2, "{name}");
        }
    }
}
