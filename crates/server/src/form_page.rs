//! The page of the form of a flow, for whoever has its link: no cookie, no live channel and
//! nothing of the program. The server writes it whole, so that it works on an old phone, with a
//! screen reader and with no script. It never says who is behind it: not the person, not a bot and
//! not the program.

use std::{
    fmt::Write as _,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_core::{
    Closed, CoreError, Filled, LARGEST_PICTURE, LONGEST_LONG, LONGEST_NUMBER, LONGEST_SHORT, Limit,
    MOST_PICTURES, OpenForm, Submitted, Who, Wrong,
};
use anarchy_store::{FlowId, FormPlan, Language, ProjectId, Question, QuestionKind, StoreError};
use axum::{
    Extension,
    body::{Body, to_bytes},
    extract::{ConnectInfo, Path, RawQuery, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use tokio::{sync::Semaphore, time::timeout};

use crate::{App, public};

pub(crate) const FORMS: &str = "/f";
pub(crate) const STYLE: &str = "/f/form.css";
pub(crate) const SCRIPT: &str = "/f/form.js";
/// Where who entered sees a form as whoever has its link will.
pub(crate) const PREVIEW: &str = "/form-preview/";
/// What a page of a form may load and do: its own style, script and font, and send to itself.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; \
     base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
/// What may be sent from one address in an hour.
const AN_HOUR_FROM_ONE: u32 = 10;
/// How many are read at once: each may hold its pictures in memory.
const READ_AT_ONCE: usize = 4;
/// The pictures and, beside them, what was typed.
const LARGEST_SENT: usize = MOST_PICTURES * LARGEST_PICTURE + 256 * 1024;
/// A slow phone takes long to send three pictures, but not forever.
const SENDING: Duration = Duration::from_secs(120);
const MOST_PARTS: usize = 40;
const LONGEST_PART_HEAD: usize = 1024;
/// A boundary of a browser is far shorter.
const LONGEST_BOUNDARY: usize = 200;
/// The values of the design system, read from where the screen reads them.
const TOKENS: &str = include_str!("../../../web/src/app.css");
/// The colours the style below uses.
const COLOURS: [&str; 11] = [
    "window",
    "field",
    "outline",
    "ink",
    "muted",
    "strong",
    "on-strong",
    "thumb",
    "blue",
    "red-ink",
    "red-soft",
];
const STYLE_RULES: &str = include_str!("form_page.css");
/// Names the picture chosen where the field of files is hidden. Without it the field is shown.
const SCRIPT_TEXT: &str = "document.documentElement.className='js';\
document.addEventListener('change',function(e){var i=e.target;\
if(i.type==='file'&&i.files&&i.files[0])i.parentNode.querySelector('span').textContent=i.files[0].name})\n";
/// The camera of the icons of the program, which this page does not load.
const CAMERA: &str = "<svg viewBox=\"0 0 40 40\" fill=\"currentColor\" aria-hidden=\"true\">\
<path d=\"M12.8 6.4Q14 3.6 17 3.6L23 3.6Q26 3.6 27.2 6.4L28.8 10.2Q29.6 12 27.6 12L12.4 12Q10.4 12 11.2 10.2Z\"/>\
<path fill-rule=\"evenodd\" d=\"M11.5 8.5H28.5A9 9 0 0 1 37.5 17.5V26.5A9 9 0 0 1 28.5 35.5H11.5A9 9 0 0 1 2.5 26.5V17.5A9 9 0 0 1 11.5 8.5Z\
M20 13.8A8.2 8.2 0 0 1 20 30.2A8.2 8.2 0 0 1 20 13.8Z\"/><circle cx=\"22.8\" cy=\"19.2\" r=\"2.1\"/></svg>";

/// What the public forms share: who sent much lately and how many are being read.
pub(crate) struct Letterbox {
    by_address: Limit,
    reading: Semaphore,
}

impl Default for Letterbox {
    fn default() -> Self {
        Self {
            by_address: Limit::within(AN_HOUR_FROM_ONE, Duration::from_secs(60 * 60)),
            reading: Semaphore::new(READ_AT_ONCE),
        }
    }
}

/// The words of the page, in the language of who visits.
struct Words {
    lang: &'static str,
    optional: &'static str,
    send: &'static str,
    preview: &'static str,
    check: &'static str,
    changed: &'static str,
    missing: &'static str,
    too_long: &'static str,
    number: &'static str,
    day: &'static str,
    day_as: &'static str,
    choice: &'static str,
    picture: &'static str,
    too_big: &'static str,
    received: &'static str,
    resting: &'static str,
    full: &'static str,
    often: &'static str,
    busy: &'static str,
    failed: &'static str,
    gone: &'static str,
}

const PT: Words = Words {
    lang: "pt-BR",
    optional: ", se quiser",
    send: "Enviar",
    preview: "É assim que quem abre o link vê. Daqui nada é enviado.",
    check: "Verifique o que está marcado e envie novamente.",
    changed: "O formulário mudou durante o preenchimento. Verifique e envie novamente.",
    missing: "Falta responder.",
    too_long: "O texto é longo demais.",
    number: "Informe apenas um número.",
    day: "Escreva o dia assim: 31/12/2026.",
    day_as: "dd/mm/aaaa",
    choice: "Escolha uma das opções.",
    picture: "O arquivo precisa ser uma foto.",
    too_big: "A foto passa de 5 MB.",
    received: "Enviado com sucesso.",
    resting: "Este formulário não está recebendo agora. Tente novamente mais tarde.",
    full: "Este formulário atingiu o limite de hoje. Tente novamente amanhã.",
    often: "Muitos envios em pouco tempo. Tente novamente mais tarde.",
    busy: "Há muitos envios no momento. Tente novamente em instantes.",
    failed: "Não foi possível receber agora. Tente novamente.",
    gone: "Este endereço não existe.",
};

const ES: Words = Words {
    lang: "es",
    optional: ", si quieres",
    send: "Enviar",
    preview: "Así lo ve quien abre el enlace. Desde aquí no se envía nada.",
    check: "Revisa lo marcado y envíalo otra vez.",
    changed: "El formulario cambió mientras lo llenabas. Revísalo y envíalo otra vez.",
    missing: "Falta responder.",
    too_long: "El texto es demasiado largo.",
    number: "Escribe solo un número.",
    day: "Escribe el día así: 31/12/2026.",
    day_as: "dd/mm/aaaa",
    choice: "Elige una de las opciones.",
    picture: "El archivo tiene que ser una foto.",
    too_big: "La foto pasa de 5 MB.",
    received: "Enviado correctamente.",
    resting: "Este formulario no está recibiendo ahora. Inténtalo más tarde.",
    full: "Este formulario ya recibió todo lo que podía hoy. Inténtalo mañana.",
    often: "Demasiados envíos en poco tiempo. Inténtalo más tarde.",
    busy: "Hay muchos envíos en este momento. Inténtalo en unos instantes.",
    failed: "No se pudo recibir ahora. Inténtalo otra vez.",
    gone: "Esta dirección no existe.",
};

const EN: Words = Words {
    lang: "en",
    optional: ", if you like",
    send: "Send",
    preview: "This is what whoever opens the link sees. Nothing is sent from here.",
    check: "Check what is marked and send again.",
    changed: "The form changed while you were filling it. Check it and send again.",
    missing: "This needs an answer.",
    too_long: "The text is too long.",
    number: "Write a number only.",
    day: "Write the day like this: 12/31/2026.",
    day_as: "mm/dd/yyyy",
    choice: "Choose one of the options.",
    picture: "The file has to be a picture.",
    too_big: "The picture is over 5 MB.",
    received: "Done, it arrived.",
    resting: "This form is not receiving now. Try again later.",
    full: "This form already received all it could today. Try again tomorrow.",
    often: "Too much was sent in a short time. Try again later.",
    busy: "Many are sending now. Try again in a moment.",
    failed: "It could not be received now. Try again.",
    gone: "This address does not exist.",
};

/// The first of the three languages a browser asks for, else English.
pub(crate) fn preferred(headers: &HeaderMap) -> Language {
    let asked = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let first = asked.split(',').find_map(|one| {
        let tag = one.trim().to_ascii_lowercase();
        [
            ("pt", Language::Pt),
            ("es", Language::Es),
            ("en", Language::En),
        ]
        .into_iter()
        .find_map(|(spoken, language)| tag.starts_with(spoken).then_some(language))
    });
    first.unwrap_or(Language::En)
}

fn words(headers: &HeaderMap) -> &'static Words {
    preferred(headers).pick(&PT, &ES, &EN)
}

pub(crate) async fn show(
    State(app): State<Arc<App>>,
    Path(token): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let words = words(&headers);
    let form = match opened(&app, &token, words).await {
        Ok(form) => form,
        Err(response) => return response,
    };
    // Where the browser is sent once it sent, so that reloading does not send again.
    if query.as_deref() == Some("ok") {
        return note(StatusCode::OK, words, &form.plan.title, words.received);
    }
    if let Some(why) = form.closed {
        return resting(StatusCode::OK, words, &form.plan.title, why);
    }
    let filling = Filling {
        plan: &form.plan,
        stamp: &form.stamp,
        typed: &[],
        wrong: &[],
        alert: None,
    };
    sent(StatusCode::OK, form_page(words, &filling, false))
}

pub(crate) async fn send(
    State(app): State<Arc<App>>,
    Path(token): Path<String>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let words = words(&headers);
    // Nothing is read of who sends to a form that does not take anything.
    let form = match opened(&app, &token, words).await {
        Ok(form) => form,
        Err(response) => return response,
    };
    let title = &form.plan.title;
    let say = |status, text| note(status, words, title, text);
    if let Some(why) = form.closed {
        return resting(StatusCode::SERVICE_UNAVAILABLE, words, title, why);
    }
    let peer = peer.map(|Extension(ConnectInfo(peer))| peer);
    let letterbox = &app.letterbox;
    if let Err(wait) = letterbox
        .by_address
        .admit(&address(peer, &headers), Instant::now())
    {
        let mut response = say(StatusCode::TOO_MANY_REQUESTS, words.often);
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(wait.as_secs() + 1));
        return response;
    }
    let Ok(_place) = letterbox.reading.try_acquire() else {
        return say(StatusCode::SERVICE_UNAVAILABLE, words.busy);
    };
    let Some(boundary) = boundary(&headers) else {
        return say(StatusCode::UNSUPPORTED_MEDIA_TYPE, words.failed);
    };
    let Ok(body) = timeout(SENDING, to_bytes(body, LARGEST_SENT)).await else {
        return say(StatusCode::REQUEST_TIMEOUT, words.failed);
    };
    let Ok(body) = body else {
        return say(StatusCode::PAYLOAD_TOO_LARGE, words.too_big);
    };
    let month_first = words.lang == EN.lang;
    let Some(filled) = read(&form.plan, &body, &boundary, month_first) else {
        return say(StatusCode::BAD_REQUEST, words.failed);
    };
    drop(body);
    let again = |status, wrong: &[(usize, Wrong)], alert| {
        let filling = Filling {
            plan: &form.plan,
            stamp: &form.stamp,
            typed: &filled.answers,
            wrong,
            alert: Some(alert),
        };
        sent(status, form_page(words, &filling, false))
    };
    match app.core.fill_form(&token, &filled).await {
        Ok(Submitted::Received) => {
            (StatusCode::SEE_OTHER, [(header::LOCATION, "?ok")]).into_response()
        }
        Ok(Submitted::Wrong(wrong)) => again(StatusCode::UNPROCESSABLE_ENTITY, &wrong, words.check),
        // What it asks now is read again, so that it is shown as it is.
        Ok(Submitted::Changed) => match opened(&app, &token, words).await {
            Ok(form) => {
                let filling = Filling {
                    plan: &form.plan,
                    stamp: &form.stamp,
                    typed: &[],
                    wrong: &[],
                    alert: Some(words.changed),
                };
                sent(StatusCode::CONFLICT, form_page(words, &filling, false))
            }
            Err(response) => response,
        },
        Ok(Submitted::Closed(why)) => resting(StatusCode::SERVICE_UNAVAILABLE, words, title, why),
        Err(CoreError::Store(StoreError::NotFound(_))) => gone(words),
        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not take what a form sent"
            );
            say(StatusCode::INTERNAL_SERVER_ERROR, words.failed)
        }
    }
}

/// The form a link opens, or the answer for one that opens nothing.
async fn opened(app: &App, token: &str, words: &Words) -> Result<OpenForm, Response> {
    if app.access.web_address().is_none() {
        return Err(gone(words));
    }
    app.core
        .open_form(token)
        .await
        .map_err(|error| match error {
            CoreError::Store(StoreError::NotFound(_)) => gone(words),
            error => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not open a form"
                );
                note(StatusCode::INTERNAL_SERVER_ERROR, words, "", words.failed)
            }
        })
}

/// The form of a flow as whoever has its link will see it, for who entered.
pub(crate) async fn preview(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path((project_id, flow_id)): Path<(ProjectId, FlowId)>,
    headers: HeaderMap,
) -> Response {
    let words = words(&headers);
    let found = async {
        let flows = app.core.flows_shown(project_id, &who.person).await?;
        if !flows.iter().any(|flow| flow.id == flow_id) {
            return Ok(None);
        }
        app.core.flow_form(flow_id).await
    };
    match found.await {
        Ok(Some(form)) => {
            let filling = Filling {
                plan: &form.plan,
                stamp: "",
                typed: &[],
                wrong: &[],
                alert: None,
            };
            sent(StatusCode::OK, form_page(words, &filling, true))
        }
        Ok(None) => gone(words),
        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not show a form"
            );
            note(StatusCode::INTERNAL_SERVER_ERROR, words, "", words.failed)
        }
    }
}

pub(crate) async fn style(State(app): State<Arc<App>>) -> Response {
    let font = app
        .screen
        .called("assets/geist-latin-wght-normal-", ".woff2")
        .await;
    let headers = [(header::CONTENT_TYPE, "text/css; charset=utf-8")];
    (headers, sheet(font.as_deref())).into_response()
}

pub(crate) async fn script() -> Response {
    let headers = [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")];
    (headers, SCRIPT_TEXT).into_response()
}

/// The style of the page: the colours of the design system, light and dark, and the rules.
fn sheet(font: Option<&str>) -> String {
    let face = font.map_or_else(String::new, |font| {
        format!(
            "@font-face{{font-family:Geist;src:url(/{font}) format('woff2');\
             font-weight:100 900;font-display:swap}}\n"
        )
    });
    format!("{face}{}{STYLE_RULES}", themed(&COLOURS))
}

/// The colours named, light and dark as the design system writes them, for a page of the server.
pub(crate) fn themed(colours: &[&str]) -> String {
    let mut light = String::new();
    let mut dark = String::new();
    let block = TOKENS
        .lines()
        .skip_while(|line| line.trim() != ".always-dark {")
        .take_while(|line| line.trim() != "}");
    for line in block {
        let Some((name, value)) = line.trim().split_once(": light-dark(") else {
            continue;
        };
        let pair = value
            .strip_suffix(");")
            .and_then(|pair| pair.split_once(", "));
        if let (Some(name), Some((one, other))) = (name.strip_prefix("--"), pair)
            && colours.contains(&name)
        {
            // Writing to a string cannot fail.
            let _ = write!(light, "--{name}:{one};");
            let _ = write!(dark, "--{name}:{other};");
        }
    }
    format!(
        ":root{{color-scheme:light dark;{light}}}\n\
         @media (prefers-color-scheme:dark){{:root{{{dark}}}}}\n"
    )
}

pub(crate) fn escaped(text: &str) -> String {
    text.chars().fold(String::new(), |mut all, one| {
        match one {
            '&' => all.push_str("&amp;"),
            '<' => all.push_str("&lt;"),
            '>' => all.push_str("&gt;"),
            '"' => all.push_str("&quot;"),
            '\'' => all.push_str("&#39;"),
            one => all.push(one),
        }
        all
    })
}

fn document(words: &Words, title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
         <meta name=\"robots\" content=\"noindex,nofollow\">\n<title>{}</title>\n\
         <link rel=\"stylesheet\" href=\"{STYLE}\">\n<script src=\"{SCRIPT}\"></script>\n\
         </head>\n<body>\n<main>\n{body}</main>\n</body>\n</html>\n",
        words.lang,
        escaped(title),
    )
}

/// A page with one thing to say.
fn note(status: StatusCode, words: &Words, title: &str, text: &str) -> Response {
    let heading = if title.is_empty() {
        String::new()
    } else {
        format!("<h1>{}</h1>\n", escaped(title))
    };
    let body = format!(
        "{heading}<p class=\"note\" role=\"status\">{}</p>\n",
        escaped(text)
    );
    let name = if title.is_empty() { text } else { title };
    sent(status, document(words, name, &body))
}

/// One that does not exist, was turned off or was given another link: all the same.
fn gone(words: &Words) -> Response {
    note(StatusCode::NOT_FOUND, words, "", words.gone)
}

fn resting(status: StatusCode, words: &Words, title: &str, why: Closed) -> Response {
    let text = match why {
        Closed::Full => words.full,
        // Nothing is said of money, or of who is behind the page.
        Closed::Spent | Closed::Unable => words.resting,
    };
    note(status, words, title, text)
}

/// A form with what was typed in it and what is wrong.
struct Filling<'a> {
    plan: &'a FormPlan,
    stamp: &'a str,
    typed: &'a [String],
    wrong: &'a [(usize, Wrong)],
    alert: Option<&'a str>,
}

fn form_page(words: &Words, filling: &Filling<'_>, preview: bool) -> String {
    let plan = filling.plan;
    let mut body = format!("<h1>{}</h1>\n", escaped(&plan.title));
    if !plan.line.is_empty() {
        let _ = writeln!(body, "<p class=\"line\">{}</p>", escaped(&plan.line));
    }
    if preview {
        let _ = writeln!(body, "<p class=\"line\">{}</p>", words.preview);
    }
    if let Some(alert) = filling.alert {
        let _ = writeln!(body, "<p class=\"alert\" role=\"alert\">{alert}</p>");
    }
    // Without a way to send it, a preview keeps what is typed.
    body.push_str(if preview {
        "<form>\n"
    } else {
        "<form method=\"post\" enctype=\"multipart/form-data\" accept-charset=\"utf-8\">\n"
    });
    let _ = writeln!(
        body,
        "<input type=\"hidden\" name=\"stamp\" value=\"{}\">",
        escaped(filling.stamp)
    );
    for (at, question) in plan.questions.iter().enumerate() {
        let wrong = filling.wrong.iter().find(|(of, _)| *of == at);
        let typed = filling.typed.get(at).map_or("", String::as_str);
        field(
            &mut body,
            words,
            at,
            question,
            typed,
            wrong.map(|(_, why)| *why),
        );
    }
    let disabled = if preview { " disabled" } else { "" };
    let _ = writeln!(body, "<button{disabled}>{}</button>\n</form>", words.send);
    document(words, &plan.title, &body)
}

fn field(
    body: &mut String,
    words: &Words,
    at: usize,
    question: &Question,
    typed: &str,
    wrong: Option<Wrong>,
) {
    let name = format!("q{at}");
    let mut label = escaped(&question.label);
    if !question.required {
        label.push_str(words.optional);
    }
    let mut marks = String::new();
    if question.required {
        marks.push_str(" required");
    }
    if wrong.is_some() {
        let _ = write!(marks, " aria-invalid=\"true\" aria-describedby=\"e{at}\"");
    }
    let value = escaped(typed);
    body.push_str("<div class=\"field\">\n");
    match question.kind {
        QuestionKind::Short | QuestionKind::Number | QuestionKind::Day => {
            let kind = match question.kind {
                QuestionKind::Short => format!("type=\"text\" maxlength=\"{LONGEST_SHORT}\""),
                QuestionKind::Number => {
                    format!("type=\"text\" inputmode=\"decimal\" maxlength=\"{LONGEST_NUMBER}\"")
                }
                // Where there is no field of days the day is typed, as the grey text shows.
                _ => format!("type=\"date\" placeholder=\"{}\"", words.day_as),
            };
            let _ = writeln!(
                body,
                "<label for=\"{name}\">{label}</label>\n\
                 <input id=\"{name}\" name=\"{name}\" {kind} value=\"{value}\"{marks}>"
            );
        }
        QuestionKind::Long => {
            let _ = writeln!(
                body,
                "<label for=\"{name}\">{label}</label>\n\
                 <textarea id=\"{name}\" name=\"{name}\" rows=\"4\" \
                 maxlength=\"{LONGEST_LONG}\"{marks}>\n{value}</textarea>"
            );
        }
        QuestionKind::Choice => {
            let described = if wrong.is_some() {
                format!(" aria-describedby=\"e{at}\"")
            } else {
                String::new()
            };
            let _ = writeln!(
                body,
                "<fieldset{described}>\n<legend>{label}</legend>\n<div class=\"choices\">"
            );
            let required = if question.required { " required" } else { "" };
            for option in &question.options {
                let checked = if option == typed { " checked" } else { "" };
                let option = escaped(option);
                let _ = writeln!(
                    body,
                    "<label><input type=\"radio\" name=\"{name}\" value=\"{option}\"{checked}\
                     {required}><span>{option}</span></label>"
                );
            }
            body.push_str("</div>\n</fieldset>\n");
        }
        QuestionKind::Picture => {
            let _ = writeln!(
                body,
                "<label class=\"photo\">{CAMERA}<span>{label}</span>\n\
                 <input type=\"file\" name=\"{name}\" \
                 accept=\"image/png,image/jpeg,image/webp,image/gif\"{marks}></label>"
            );
        }
    }
    if let Some(wrong) = wrong {
        let why = match wrong {
            Wrong::Missing => words.missing,
            Wrong::TooLong => words.too_long,
            Wrong::Number => words.number,
            Wrong::Day => words.day,
            Wrong::Choice => words.choice,
            Wrong::Picture => words.picture,
            Wrong::TooBig => words.too_big,
        };
        let _ = writeln!(body, "<p class=\"wrong\" id=\"e{at}\">{why}</p>");
    }
    body.push_str("</div>\n");
}

fn sent(status: StatusCode, html: String) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (HeaderName::from_static("x-frame-options"), "DENY"),
        (header::VARY, "Accept-Language"),
    ];
    public::closed((status, headers, html).into_response(), POLICY)
}

/// Who sends, as far as the server knows: what stands in front of it on this machine says whom it
/// carries.
pub(crate) fn address(peer: Option<SocketAddr>, headers: &HeaderMap) -> String {
    let peer = peer.map(|peer| peer.ip().to_canonical());
    let carried = peer
        .filter(IpAddr::is_loopback)
        .and_then(|_| headers.get("x-forwarded-for"))
        .and_then(|value| value.to_str().ok())
        // The last one was written by what is nearest; the others, by whoever sends.
        .and_then(|value| value.rsplit(',').next())
        .and_then(|one| one.trim().parse::<IpAddr>().ok());
    match carried.or(peer) {
        // Whoever has one address of the sixth kind has a whole network of them.
        Some(IpAddr::V6(one)) => {
            let [a, b, c, d, ..] = one.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}")
        }
        Some(one) => one.to_string(),
        None => String::new(),
    }
}

pub(crate) fn boundary(headers: &HeaderMap) -> Option<String> {
    let kind = headers.get(header::CONTENT_TYPE)?.to_str().ok()?;
    let rest = kind.strip_prefix("multipart/form-data;")?;
    let boundary = rest
        .split(';')
        .find_map(|one| one.trim().strip_prefix("boundary="))?
        .trim_matches('"');
    (1..=LONGEST_BOUNDARY)
        .contains(&boundary.len())
        .then(|| boundary.to_owned())
}

fn find(all: &[u8], wanted: &[u8]) -> Option<usize> {
    let first = *wanted.first()?;
    let mut from = 0;
    while let Some(at) = all.get(from..)?.iter().position(|one| *one == first) {
        let at = from + at;
        if all[at..].starts_with(wanted) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

/// The parts of what a browser sends of a form, each with its name and its bytes. `None` for what
/// is not one, cut short or made of too many.
pub(crate) fn parts<'a>(body: &'a [u8], boundary: &str) -> Option<Vec<(String, &'a [u8])>> {
    let mark = format!("\r\n--{boundary}");
    let mark = mark.as_bytes();
    // The first mark has no line before it.
    let mut rest = body.strip_prefix(&mark[2..])?;
    let mut parts = Vec::new();
    while !rest.starts_with(b"--") {
        rest = rest.strip_prefix(b"\r\n")?;
        let ends = find(&rest[..rest.len().min(LONGEST_PART_HEAD)], b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&rest[..ends]);
        // The name of the field comes before that of a file, which whoever sends chooses.
        let name = head
            .split_once("; name=\"")?
            .1
            .split_once('"')?
            .0
            .to_owned();
        let content = &rest[ends + 4..];
        let end = find(content, mark)?;
        parts.push((name, &content[..end]));
        if parts.len() > MOST_PARTS {
            return None;
        }
        rest = &content[end + mark.len()..];
    }
    Some(parts)
}

/// What was sent for the questions of a form, with the stamp of the page it was typed in. What is
/// sent for nothing that is asked is left out.
fn read(plan: &FormPlan, body: &[u8], boundary: &str, month_first: bool) -> Option<Filled> {
    let mut filled = Filled {
        answers: vec![String::new(); plan.questions.len()],
        month_first,
        ..Filled::default()
    };
    for (name, content) in parts(body, boundary)? {
        if name == "stamp" {
            filled.stamp = String::from_utf8_lossy(content).into_owned();
            continue;
        }
        let at = name
            .strip_prefix('q')
            .and_then(|at| at.parse::<usize>().ok());
        let Some((at, question)) = at.and_then(|at| Some((at, plan.questions.get(at)?))) else {
            continue;
        };
        if question.kind == QuestionKind::Picture {
            if !content.is_empty() {
                filled.pictures.push((at, content.to_vec()));
            }
        } else {
            filled.answers[at] = String::from_utf8_lossy(content).into_owned();
        }
    }
    Some(filled)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    fn question(label: &str, kind: QuestionKind) -> Question {
        Question {
            label: label.to_owned(),
            kind,
            required: true,
            options: vec!["<b>".to_owned(), "\"two\"".to_owned()],
        }
    }

    fn plan() -> FormPlan {
        FormPlan {
            title: "<script>alert(1)</script>".to_owned(),
            line: "a & b".to_owned(),
            questions: vec![
                question("\"><img>", QuestionKind::Short),
                question("Long", QuestionKind::Long),
                question("Which", QuestionKind::Choice),
                question("Photo", QuestionKind::Picture),
            ],
            per_day: 20,
        }
    }

    fn body(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut body = String::new();
        for (head, content) in parts {
            let _ = writeln!(
                body,
                "--edge\r\nContent-Disposition: form-data; {head}\r\n\r\n{content}\r"
            );
        }
        body.push_str("--edge--\r\n");
        body.into_bytes()
    }

    #[test]
    fn what_a_browser_sends_is_read_and_the_rest_is_not() -> Result<()> {
        let sent = body(&[
            ("name=\"stamp\"", "seen"),
            ("name=\"q0\"", "Bia\r\n--not the edge"),
            (
                "name=\"q3\"; filename=\"; name=\"q0\"\"\r\nContent-Type: image/png",
                "bytes",
            ),
            ("name=\"q9\"", "nobody asked"),
            ("name=\"other\"", "nobody asked"),
        ]);
        let filled = read(&plan(), &sent, "edge", false).context("not read")?;
        assert_eq!(filled.stamp, "seen");
        assert_eq!(filled.answers, ["Bia\r\n--not the edge", "", "", ""]);
        assert_eq!(filled.pictures, [(3, b"bytes".to_vec())]);

        for wrong in [
            &b""[..],
            b"--edge",
            b"--edge\r\nx",
            &sent[..sent.len() - 12],
        ] {
            ensure!(parts(wrong, "edge").is_none(), "{wrong:?}");
        }
        let many = vec![("name=\"q0\"", "a"); MOST_PARTS + 1];
        ensure!(parts(&body(&many), "edge").is_none(), "too many");
        Ok(())
    }

    #[test]
    fn nothing_written_in_a_form_becomes_part_of_the_page() {
        let plan = plan();
        let typed = ["\"><script>".to_owned(), "</textarea><script>".to_owned()];
        let filling = Filling {
            plan: &plan,
            stamp: "s",
            typed: &typed,
            wrong: &[(0, Wrong::TooLong)],
            alert: None,
        };
        let html = form_page(&PT, &filling, false);
        for raw in [
            "<script>alert",
            "<img>",
            "<b>",
            "\"><script>",
            "</textarea><script>",
        ] {
            assert!(!html.contains(raw), "{raw}");
        }
        assert!(html.contains("aria-describedby=\"e0\""));
        assert!(!form_page(&EN, &filling, true).contains("method="));
    }

    #[test]
    fn the_style_takes_its_colours_from_the_design_system() {
        let sheet = sheet(Some("assets/geist.woff2"));
        for name in COLOURS {
            assert_eq!(sheet.matches(&format!("--{name}:")).count(), 2, "{name}");
        }
    }

    #[test]
    fn the_address_is_the_one_the_proxy_of_this_machine_carries() -> Result<()> {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "1.2.3.4, 5.6.7.8".parse()?);
        let near: SocketAddr = "127.0.0.1:1".parse()?;
        let far: SocketAddr = "9.9.9.9:1".parse()?;
        assert_eq!(address(Some(near), &headers), "5.6.7.8");
        assert_eq!(address(Some(far), &headers), "9.9.9.9");
        let six: SocketAddr = "[2001:db8:1:2:3:4:5:6]:1".parse()?;
        assert_eq!(address(Some(six), &HeaderMap::new()), "2001:db8:1:2");
        Ok(())
    }
}
