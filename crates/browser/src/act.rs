//! What an agent does on a page. What it takes is judged here from the page as it is now, and
//! judged again as it is done: a field of the person is never typed in, whatever was allowed.

use std::{path::Path, time::Duration};

use anarchy_engine::{Deed, LastPress, Needs};
use serde_json::{Value, json};
use tokio::time::{Instant, sleep, timeout};

use crate::{
    BrowserError,
    cdp::Cdp,
    cookies,
    dom::{Dom, Element},
    last,
    page::Page,
    read,
    sites::after_scheme,
    tools::{Direction, Field, Request},
};

const LONGEST_WAIT: u64 = 30;
const MOST_FIELDS: usize = 30;
const USUAL_WAIT: u64 = 10;
const DOWNLOAD_WITHIN: Duration = Duration::from_secs(60);
const LARGEST_DOWNLOAD: f64 = 100.0 * 1024.0 * 1024.0;
const DOWNLOADS: &str = "downloads";
const NO_MARK: &str = "There is no such mark on the page now. Read it again.";
pub(crate) const PERSONS: &str = "Nothing was done: passwords, codes and payments are typed by the \
    person, never by you. Hand the browser over to them.";
const COVERED: &str = "Nothing was pressed: something else is over it. Read the page again.";
const NOT_A_FIELD: &str = "Nothing was written: this is not a field of text.";
const NOT_A_LIST: &str = "This is not a list: press on it instead.";
const LAST: &str = "Nothing was done: this form ends by a button the person says yes to. Write \
    without `submit`, then press that button with browser_click, or Enter with browser_press.";
const NOT_A_LINK: &str = "Nothing was pressed: this is a button that sends or buys, not a link \
    to a file. Press it with browser_click.";

/// The focused element, through shadows and frames.
pub(crate) const FOCUSED: &str = "(() => { let e = document.activeElement; for (;;) { \
    const i = e?.shadowRoot?.activeElement ?? e?.contentDocument?.activeElement; \
    if (!i || i === e.contentDocument?.body) return e; e = i } })()";
/// The element a press at a point would reach, through shadows and frames.
pub(crate) const AT_POINT: &str = "((x, y) => { let e = document.elementFromPoint(x, y); for (;;) { \
    let i = e?.shadowRoot?.elementFromPoint(x, y); \
    if ((!i || i === e) && e?.contentDocument) { const r = e.getBoundingClientRect(); \
    x -= r.x; y -= r.y; i = e.contentDocument.elementFromPoint(x, y) } \
    if (!i || i === e) return e; e = i } })";
const SELECT_ALL: &str = "function() { if (this.select) this.select(); \
    else this.ownerDocument.execCommand('selectAll') }";
const CHOOSE: &str = "function(wanted) { const options = [...this.options]; \
    const found = options.find(o => o.label.trim() === wanted || o.value === wanted); \
    if (!found) return options.slice(0, 30).map(o => o.label.trim()); this.value = found.value; \
    for (const type of ['input', 'change']) this.dispatchEvent(new Event(type, { bubbles: true })); \
    return true }";
const IS_BOX: &str = "function() { return this.type === 'checkbox' || this.type === 'radio' \
    ? this.checked : null }";
/// Added after what an element has, to leave it out of a picture whatever is inside it.
const UNSEEN: &str = ";transition:none!important;animation:none!important;\
    opacity:0!important;visibility:hidden!important";
const WITHHELD: &str = "No picture was taken: it could show a kept value. Read the page instead.";

/// What a use of a tool would do to this page.
#[derive(Debug, Clone)]
pub struct Intent {
    pub deed: Deed,
    /// What it is done to, in few words.
    pub on: String,
    /// The page it is done on, or the address to open.
    pub at: String,
    pub needs: Needs,
    /// The site that it opens or acts on.
    pub(crate) site: Option<String>,
    /// Of a press that needs [`Needs::Confirm`].
    pub last: Option<Box<LastPress>>,
}

/// What an agent is answered: our words, and apart from them what a page says, which is data from
/// outside.
#[derive(Debug, Default)]
pub struct Done {
    pub text: String,
    pub page: Option<String>,
    pub picture: Option<String>,
    pub ok: bool,
}

impl Done {
    pub(crate) fn said(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ok: true,
            ..Self::default()
        }
    }

    pub(crate) fn failed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

/// A rectangle of the page, where something was done.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn backend_of(mark: &str) -> Option<i64> {
    mark.trim().trim_start_matches('e').parse().ok()
}

/// The host and port of a web address, which is what is allowed once for a conversation.
pub(crate) fn site_of(url: &str) -> Option<String> {
    let authority = after_scheme(url)?.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// An address as the person reads it: without the scheme, cut.
pub(crate) fn shown(url: &str) -> String {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    bare.trim_end_matches('/').chars().take(80).collect()
}

/// Where a link leads, when that is another site.
fn leads_to(element: Element<'_>, here: &str) -> Option<String> {
    let link = element.and_ancestors().find(|one| one.name() == "A")?;
    let href = link.attribute("href")?;
    let href = match href.strip_prefix("//") {
        Some(rest) => &format!("https://{rest}"),
        None => href,
    };
    site_of(href).filter(|site| Some(site) != site_of(here).as_ref())
}

/// What it takes to press on an element: nothing, or what pressing it sends.
fn pressing(element: Element<'_>) -> Needs {
    match (element.sends(), element.pays()) {
        (true, true) => Needs::Person,
        _ if element.is_last() => Needs::Confirm,
        (true, false) => Needs::Sends,
        (false, _) => Needs::Nothing,
    }
}

/// The last button a key would press where the focus is.
fn keyed<'a>(focused: Element<'a>, key: &str) -> Option<Element<'a>> {
    let itself = || Some(focused).filter(|one| one.is_last());
    match key {
        "Enter" => focused.last_by_enter().or_else(itself),
        "Space" => itself(),
        _ => None,
    }
}

/// What it takes to press a key where the focus is.
fn keying(focused: Option<Element<'_>>, key: &str) -> Needs {
    if matches!(key, "Tab" | "Escape") {
        return Needs::Nothing;
    }
    let Some(focused) = focused else {
        return Needs::Nothing;
    };
    // What is inside another site cannot be looked at, and may be a field of a card.
    if focused.secret().is_some() || focused.name() == "IFRAME" {
        return Needs::Person;
    }
    let submits = match key {
        "Enter" => focused.sends() || (focused.name() == "INPUT" && focused.form().is_some()),
        "Space" => focused.sends(),
        _ => false,
    };
    match (submits, focused.pays()) {
        (true, true) => Needs::Person,
        _ if keyed(focused, key).is_some() => Needs::Confirm,
        (true, false) => Needs::Sends,
        (false, _) => Needs::Nothing,
    }
}

async fn focused<'a>(page: &Page, dom: &'a Dom) -> Result<Option<Element<'a>>, BrowserError> {
    let node = page.node_of(FOCUSED.to_owned()).await?;
    Ok(node.and_then(|node| dom.element(node)))
}

/// Where on the page a use is about to act, when it acts on one thing of it.
pub(crate) async fn target(page: &Page, request: &Request) -> Result<Option<Area>, BrowserError> {
    let mark = match request {
        Request::Click { r#ref }
        | Request::Type { r#ref, .. }
        | Request::Choose { r#ref, .. }
        | Request::Download { r#ref } => r#ref,
        Request::Fill { fields } => match fields.first() {
            Some(field) => &field.r#ref,
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    match backend_of(mark) {
        Some(backend) => area_of(page, backend).await,
        None => Ok(None),
    }
}

/// What a use would do. `here` is the address of the page, empty when there is none.
pub(crate) async fn intend(
    page: Option<&Page>,
    here: &str,
    request: &Request,
) -> Result<Intent, BrowserError> {
    let mut intent = Intent {
        deed: request.deed(),
        on: String::new(),
        at: here.to_owned(),
        needs: Needs::Nothing,
        site: None,
        last: None,
    };
    match request {
        Request::Open { url } => {
            intent.on = shown(url);
            intent.at.clone_from(url);
            intent.site = site_of(url);
        }
        Request::HandOver { .. } => {
            intent.on = shown(here);
            // Without a page there is nothing to hand over, and nobody is asked.
            if page.is_some() {
                intent.needs = Needs::Person;
            }
        }
        Request::Read { .. } | Request::Picture {} | Request::Back {} => intent.on = shown(here),
        Request::Scroll { direction } => {
            intent.on = match direction {
                Direction::Up => "↑",
                Direction::Down => "↓",
            }
            .to_owned();
        }
        Request::Wait { text, seconds } => {
            intent.on = text.clone().unwrap_or_else(|| {
                format!("{} s", seconds.unwrap_or(USUAL_WAIT).min(LONGEST_WAIT))
            });
        }
        Request::Click { r#ref }
        | Request::Type { r#ref, .. }
        | Request::Choose { r#ref, .. }
        | Request::Download { r#ref } => {
            intent.on.clone_from(r#ref);
            intent.site = site_of(here);
            if let Some(page) = page {
                let (dom, secrets) = page.dom().await?;
                if let Some(element) = backend_of(r#ref).and_then(|at| dom.element(at)) {
                    intent.on = element.control().label_without(&page.known());
                    let secret = secrets.contains(&element.backend());
                    // Writing and sending at once is refused when what it would send is the
                    // last of something, so nothing is asked about it.
                    let lasts = element.last_by_enter().is_some();
                    intent.needs = match request {
                        Request::Click { .. } => pressing(element),
                        Request::Download { .. } => Needs::Sends,
                        _ if secret => Needs::Person,
                        Request::Type { submit: true, .. } if element.pays() => Needs::Person,
                        Request::Type { submit: true, .. } if lasts => Needs::Nothing,
                        Request::Type { submit: true, .. } => Needs::Sends,
                        _ => Needs::Nothing,
                    };
                    if let Some(other) = leads_to(element, here) {
                        intent.site = Some(other);
                    }
                    if intent.needs == Needs::Confirm {
                        let button = element.control();
                        intent.on = button.asked_as(&page.known());
                        intent.last = Some(Box::new(last::read(page, button).await?));
                    }
                }
            }
        }
        Request::Fill { fields } => {
            intent.on = fields.len().to_string();
            intent.site = site_of(here);
            if let Some(page) = page {
                let (dom, secrets) = page.dom().await?;
                let known = page.known();
                let mut names = Vec::new();
                for field in fields.iter().take(MOST_FIELDS) {
                    if let Some(element) = backend_of(&field.r#ref).and_then(|at| dom.element(at)) {
                        names.push(element.control().label_without(&known));
                        if secrets.contains(&element.backend()) {
                            intent.needs = Needs::Person;
                        }
                    }
                }
                if !names.is_empty() {
                    intent.on = shown(&names.join(", "));
                }
            }
        }
        Request::Press { key } => {
            intent.on.clone_from(key);
            intent.site = site_of(here);
            if let Some(page) = page {
                let (dom, _) = page.dom().await?;
                let now = focused(page, &dom).await?;
                intent.needs = keying(now, key);
                if intent.needs == Needs::Confirm
                    && let Some(button) = now.and_then(|now| keyed(now, key))
                {
                    intent.on = button.asked_as(&page.known());
                    intent.last = Some(Box::new(last::read(page, button).await?));
                }
            }
        }
    }
    if let Some(page) = page {
        let known = page.known();
        if !known.is_empty() {
            intent.on = known.scrub(&intent.on).into_owned();
            intent.at = known.scrub(&intent.at).into_owned();
        }
    }
    Ok(intent)
}

/// What is done on a page, and where on it.
pub(crate) async fn perform(
    page: &Page,
    request: &Request,
    folder: &Path,
) -> Result<(Done, Option<Area>), BrowserError> {
    let mut area = None;
    let done = match request {
        Request::Open { url } => {
            if site_of(url).is_none() {
                return Ok((
                    Done::failed("Only http and https addresses are opened."),
                    None,
                ));
            }
            match page.go(url).await? {
                Some(why) => Done::failed(format!("The page did not open: {why}.")),
                None => {
                    cookies::refuse(page).await?;
                    at_now(page, "Opened.", Some(1)).await?
                }
            }
        }
        Request::Read { part } => at_now(page, "The page now:", Some(*part)).await?,
        Request::HandOver { .. } => {
            at_now(
                page,
                "The person gave the browser back. The page now:",
                Some(1),
            )
            .await?
        }
        Request::Back {} => {
            if let Some(entry) = page.entry(-1).await? {
                page.call("Page.navigateToHistoryEntry", json!({"entryId": entry}))
                    .await?;
                page.settle().await;
                at_now(page, "Went back.", None).await?
            } else {
                Done::failed("There is no page before this one.")
            }
        }
        Request::Scroll { direction } => {
            let size = page.size();
            let by = f64::from(size.height) * 0.8;
            let by = if *direction == Direction::Up { -by } else { by };
            let wheel = json!({
                "type": "mouseWheel", "x": size.width / 2, "y": size.height / 2,
                "deltaX": 0, "deltaY": by,
            });
            page.call("Input.dispatchMouseEvent", wheel).await?;
            page.settle().await;
            Done::said("Scrolled.")
        }
        Request::Wait { text, seconds } => wait(page, text.as_deref(), *seconds).await?,
        Request::Picture {} => picture(page).await?,
        Request::Click { r#ref } => {
            let (done, at) = click(page, r#ref, false).await?;
            area = at;
            match done {
                None => {
                    cookies::refuse(page).await?;
                    at_now(page, "Pressed.", None).await?
                }
                Some(refusal) => refusal,
            }
        }
        Request::Download { r#ref } => {
            let (done, at) = download(page, r#ref, folder).await?;
            area = at;
            done
        }
        Request::Type {
            r#ref,
            text,
            submit,
        } => {
            let (done, at) = type_in(page, r#ref, text, *submit).await?;
            area = at;
            done
        }
        Request::Choose { r#ref, option } => {
            let (done, at) = choose(page, r#ref, option).await?;
            area = at;
            done
        }
        Request::Fill { fields } => {
            let (done, at) = fill(page, fields).await?;
            area = at;
            done
        }
        Request::Press { key } => press(page, key).await?,
    };
    Ok((done, area))
}

/// Where the page is, with its reading when asked.
async fn at_now(page: &Page, ours: &str, part: Option<usize>) -> Result<Done, BrowserError> {
    let place = page.place().await?;
    let mut outside = format!(
        "Address: {}\nTitle: {}",
        without_secrets(&place.url),
        place.title
    );
    for said in page.take_said() {
        outside.push_str("\nThe page showed a dialog: ");
        outside.push_str(&said);
    }
    // Dialogs and titles are words of the page too.
    let mut outside = page.known().scrub(&outside).into_owned();
    if let Some(part) = part {
        outside.push('\n');
        outside.push_str(&read::part(&page.outline().await?, part));
    }
    Ok(Done {
        page: Some(outside),
        ..Done::said(ours)
    })
}

/// Where the page is and what it shows, as a tool reads it.
pub(crate) async fn reading(page: &Page) -> Result<String, BrowserError> {
    Ok(at_now(page, "", Some(1)).await?.page.unwrap_or_default())
}

/// An address with the values of what reads as a password or a code taken out: a form may send
/// them in the address.
pub(crate) fn without_secrets(url: &str) -> String {
    let Some((start, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let query: Vec<_> = query
        .split('&')
        .map(|pair| {
            let name = pair
                .split('=')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let secret = [
                "pass", "senha", "secret", "token", "otp", "code", "cvv", "card",
            ]
            .iter()
            .any(|word| name.contains(word));
            if secret && pair.contains('=') {
                format!("{name}=…")
            } else {
                pair.to_owned()
            }
        })
        .collect();
    format!("{start}?{}", query.join("&"))
}

pub(crate) async fn area_of(page: &Page, backend: i64) -> Result<Option<Area>, BrowserError> {
    // Failing means it is not drawn.
    let node = json!({"backendNodeId": backend});
    let _ = page.call("DOM.scrollIntoViewIfNeeded", node.clone()).await;
    let Ok(quads) = page.call("DOM.getContentQuads", node).await else {
        return Ok(None);
    };
    let Some(quad) = quads["quads"][0].as_array() else {
        return Ok(None);
    };
    let points: Vec<_> = quad.iter().filter_map(Value::as_f64).collect();
    let span = |from: usize| {
        let values = points.iter().skip(from).step_by(2).copied();
        let low = values.clone().fold(f64::INFINITY, f64::min);
        (low, values.fold(f64::NEG_INFINITY, f64::max) - low)
    };
    let ((x, width), (y, height)) = (span(0), span(1));
    Ok(Some(Area {
        x,
        y,
        width,
        height,
    }))
}

/// Presses on what has this mark. `None` when it did.
async fn click(
    page: &Page,
    mark: &str,
    sends_allowed: bool,
) -> Result<(Option<Done>, Option<Area>), BrowserError> {
    let (dom, _) = page.dom().await?;
    let Some(element) = backend_of(mark).and_then(|at| dom.element(at)) else {
        return Ok((Some(Done::failed(NO_MARK)), None));
    };
    if !sends_allowed && pressing(element) == Needs::Person {
        return Ok((Some(Done::failed(PERSONS)), None));
    }
    let Some(area) = area_of(page, element.backend()).await? else {
        return Ok((
            Some(Done::failed(
                "It is not on the screen. Read the page again.",
            )),
            None,
        ));
    };
    let (x, y) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
    let hit = page.node_of(format!("{AT_POINT}({x}, {y})")).await?;
    let hit = hit.and_then(|hit| dom.element(hit));
    let reached = hit.is_some_and(|hit| {
        hit.is_within(element) || element.is_within(hit.control()) || element.is_within(hit)
    });
    if !reached {
        return Ok((Some(Done::failed(COVERED)), Some(area)));
    }
    // The move is not waited for: it is answered only with the next picture the page draws, and
    // the press goes after it anyway.
    let over = json!({"type": "mouseMoved", "x": x, "y": y, "button": "none"});
    page.tell("Input.dispatchMouseEvent", over)?;
    for kind in ["mousePressed", "mouseReleased"] {
        let event = json!({"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1});
        page.call("Input.dispatchMouseEvent", event).await?;
    }
    page.settle().await;
    Ok((None, Some(area)))
}

async fn choose(
    page: &Page,
    mark: &str,
    option: &str,
) -> Result<(Done, Option<Area>), BrowserError> {
    let (dom, secrets) = page.dom().await?;
    let found = backend_of(mark).and_then(|at| dom.element(at));
    let (backend, refusal) = match found {
        None => (0, Some(NO_MARK)),
        Some(one) if secrets.contains(&one.backend()) => (0, Some(PERSONS)),
        Some(one) if one.name() != "SELECT" => (0, Some(NOT_A_LIST)),
        Some(one) => (one.backend(), None),
    };
    if let Some(why) = refusal {
        return Ok((Done::failed(why), None));
    }
    let area = area_of(page, backend).await?;
    let chosen = page.on_node(backend, CHOOSE, json!(option)).await?;
    let done = match chosen {
        Value::Bool(true) => {
            page.settle().await;
            at_now(page, "Chosen.", None).await?
        }
        options => Done {
            page: Some(page.known().scrub(&options.to_string()).into_owned()),
            ..Done::failed("There is no such option. These there are:")
        },
    };
    Ok((done, area))
}

/// Fills the fields one after the other, up to the first that fails.
async fn fill(page: &Page, fields: &[Field]) -> Result<(Done, Option<Area>), BrowserError> {
    if fields.len() > MOST_FIELDS {
        return Ok((Done::failed("Too many fields at once."), None));
    }
    let mut area = None;
    for (filled, field) in fields.iter().enumerate() {
        let (done, at) = fill_one(page, field).await?;
        area = at.or(area);
        if !done.ok {
            let why = format!(
                "{filled} of {} fields were filled. {}",
                fields.len(),
                done.text
            );
            let failed = Done {
                page: done.page,
                ..Done::failed(why)
            };
            return Ok((failed, area));
        }
    }
    Ok((at_now(page, "Filled.", None).await?, area))
}

async fn fill_one(page: &Page, field: &Field) -> Result<(Done, Option<Area>), BrowserError> {
    if let Some(text) = &field.text {
        return type_in(page, &field.r#ref, text, false).await;
    }
    if let Some(option) = &field.option {
        return choose(page, &field.r#ref, option).await;
    }
    let (Some(wanted), Some(backend)) = (field.check, backend_of(&field.r#ref)) else {
        return Ok((Done::failed(NO_MARK), None));
    };
    let Ok(Value::Bool(checked)) = page.on_node(backend, IS_BOX, Value::Null).await else {
        let not = "This is not a box to check.";
        return Ok((Done::failed(not), None));
    };
    if checked == wanted {
        return Ok((Done::said("Checked."), None));
    }
    let (refused, area) = click(page, &field.r#ref, false).await?;
    Ok((refused.unwrap_or_else(|| Done::said("Checked.")), area))
}

async fn type_in(
    page: &Page,
    mark: &str,
    text: &str,
    submit: bool,
) -> Result<(Done, Option<Area>), BrowserError> {
    let (dom, secrets) = page.dom().await?;
    let Some(element) = backend_of(mark).and_then(|at| dom.element(at)) else {
        return Ok((Done::failed(NO_MARK), None));
    };
    let backend = element.backend();
    if secrets.contains(&backend) || (submit && element.pays()) {
        return Ok((Done::failed(PERSONS), None));
    }
    if submit && element.last_by_enter().is_some() {
        return Ok((Done::failed(LAST), None));
    }
    let area = area_of(page, backend).await?;
    if page
        .call("DOM.focus", json!({"backendNodeId": backend}))
        .await
        .is_err()
    {
        return Ok((Done::failed(NOT_A_FIELD), area));
    }
    page.on_node(backend, SELECT_ALL, Value::Null).await?;
    // Looked at again: what a page does on focus may move it, or change the field.
    let (dom, secrets) = page.dom().await?;
    let Some(now) = focused(page, &dom).await? else {
        return Ok((Done::failed(NOT_A_FIELD), area));
    };
    if secrets.contains(&now.backend()) {
        return Ok((Done::failed(PERSONS), area));
    }
    if now.backend() != backend {
        return Ok((Done::failed(NOT_A_FIELD), area));
    }
    page.call("Input.insertText", json!({"text": text})).await?;
    if submit {
        key(page, "Enter").await?;
    }
    page.settle().await;
    Ok((at_now(page, "Written.", None).await?, area))
}

/// The code Windows gives a key, which pages still ask for.
fn key_code(key: &str) -> Option<u32> {
    Some(match key {
        "Backspace" => 8,
        "Tab" => 9,
        "Enter" => 13,
        "Escape" => 27,
        "Space" => 32,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "Delete" => 46,
        _ => return None,
    })
}

async fn key(page: &Page, name: &str) -> Result<(), BrowserError> {
    let code = key_code(name).unwrap_or_default();
    let written = if name == "Space" { " " } else { name };
    page.key(true, written, name, code, 0).await?;
    page.key(false, written, name, code, 0).await
}

async fn press(page: &Page, name: &str) -> Result<Done, BrowserError> {
    if key_code(name).is_none() {
        return Ok(Done::failed(
            "There is no such key. Write text with browser_type.",
        ));
    }
    let (dom, secrets) = page.dom().await?;
    let now = focused(page, &dom).await?;
    let secret = now.is_some_and(|now| secrets.contains(&now.backend()));
    if keying(now, name) == Needs::Person || (secret && !matches!(name, "Tab" | "Escape")) {
        return Ok(Done::failed(PERSONS));
    }
    key(page, name).await?;
    page.settle().await;
    at_now(page, "Pressed.", None).await
}

async fn wait(page: &Page, text: Option<&str>, seconds: Option<u64>) -> Result<Done, BrowserError> {
    let patience = Duration::from_secs(seconds.unwrap_or(USUAL_WAIT).min(LONGEST_WAIT));
    let Some(text) = text else {
        sleep(patience).await;
        return Ok(Done::said("Waited."));
    };
    // Where something was written for the person, the text is looked for after it is taken out:
    // otherwise waiting for a guess would tell whether it is right.
    let kept_out = !page.known().is_empty();
    let shows = if kept_out {
        "document.body?.innerText".to_owned()
    } else {
        format!("document.body?.innerText.includes({})", json!(text))
    };
    let until = Instant::now() + patience;
    loop {
        let value = &page.evaluate(shows.clone()).await?["value"];
        let found = if kept_out {
            value
                .as_str()
                .is_some_and(|shown| page.known().scrub(shown).contains(text))
        } else {
            *value == true
        };
        if found {
            return Ok(Done::said("It is on the page."));
        }
        if Instant::now() >= until {
            return Ok(Done::failed("It did not show."));
        }
        sleep(Duration::from_millis(200)).await;
    }
}

/// With every field of the person hidden, every frame of another site, which may hold one, and
/// every place that says a kept value. Done through the protocol, which no script of the page
/// stands in the way of, and checked after: a picture that could show one is not given.
pub(crate) async fn picture(page: &Page) -> Result<Done, BrowserError> {
    let (dom, secrets) = page.dom().await?;
    let frames = dom
        .elements()
        .filter(|one| one.name() == "IFRAME" && !one.has_document())
        .map(Element::backend);
    let mut hide: Vec<_> = secrets.iter().copied().chain(frames).collect();
    let known = page.known();
    if !known.is_empty() {
        let Some(holders) = read::holders(&page.trees().await?, &secrets, &known) else {
            return Ok(Done::failed(WITHHELD));
        };
        for holder in holders {
            let element = dom.element(holder).and_then(|found| {
                found
                    .and_ancestors()
                    .find(|one| !one.name().starts_with('#'))
            });
            let Some(element) = element else {
                return Ok(Done::failed(WITHHELD));
            };
            hide.push(element.backend());
        }
    }
    let mut hidden = Vec::new();
    let mut shown = false;
    // One that left the page is not in the picture either.
    for backend in hide.into_iter().filter(|&one| dom.element(one).is_some()) {
        match unsee(page, backend).await {
            Ok(unseen) => hidden.push(unseen),
            Err(_) => shown = true,
        }
    }
    let taken = page.picture().await;
    for unseen in hidden {
        shown |= !unseen.still(page).await;
        unseen.restore(page).await;
    }
    if shown && !known.is_empty() {
        return Ok(Done::failed(WITHHELD));
    }
    Ok(Done {
        picture: Some(taken?),
        ..Done::said("The picture of the page.")
    })
}

/// An element left out of a picture, and the style it had.
struct Unseen {
    node: Value,
    before: Option<String>,
    set: String,
}

async fn style_of(page: &Page, node: &Value) -> Result<Option<String>, BrowserError> {
    let answered = page
        .call("DOM.getAttributes", json!({"nodeId": node}))
        .await?;
    let attributes = answered["attributes"].as_array().into_iter().flatten();
    let pairs: Vec<_> = attributes.collect();
    Ok(pairs
        .chunks(2)
        .find(|pair| pair[0] == "style")
        .and_then(|pair| pair.get(1)?.as_str().map(str::to_owned)))
}

async fn unsee(page: &Page, backend: i64) -> Result<Unseen, BrowserError> {
    let mut pushed = page
        .call(
            "DOM.pushNodesByBackendIdsToFrontend",
            json!({"backendNodeIds": [backend]}),
        )
        .await?;
    let node = pushed["nodeIds"][0].take();
    let before = style_of(page, &node).await?;
    let set = format!("{}{UNSEEN}", before.as_deref().unwrap_or_default());
    let style = json!({"nodeId": node, "name": "style", "value": set});
    page.call("DOM.setAttributeValue", style).await?;
    Ok(Unseen { node, before, set })
}

impl Unseen {
    /// Whether the page left it as it was set.
    async fn still(&self, page: &Page) -> bool {
        let style = style_of(page, &self.node).await;
        // The browser may write the style anew, so what is looked for is what hides it.
        style.is_ok_and(|style| style.as_deref() == Some(&self.set))
    }

    async fn restore(self, page: &Page) {
        // Failing means it left the page.
        let _ = match self.before {
            Some(before) => {
                let style = json!({"nodeId": self.node, "name": "style", "value": before});
                page.call("DOM.setAttributeValue", style).await
            }
            None => {
                let style = json!({"nodeId": self.node, "name": "style"});
                page.call("DOM.removeAttribute", style).await
            }
        };
    }
}

/// Refuses files again once dropped, also when the person takes over halfway: a page could leave
/// some there by itself.
struct NoMoreDownloads<'a>(&'a Cdp);

impl Drop for NoMoreDownloads<'_> {
    fn drop(&mut self) {
        let refused = json!({"behavior": "deny"});
        self.0.tell(None, "Browser.setDownloadBehavior", refused);
    }
}

/// What is said of a file that came, which goes if it holds a value written for the person: the
/// bot reads the files of its folder.
async fn kept_file(page: &Page, into: &Path, name: &str) -> Done {
    let known = page.known();
    if !known.is_empty() {
        let file = into.join(name);
        let holds = match tokio::fs::read(&file).await {
            Ok(bytes) => known.is_in_bytes(&bytes),
            Err(_) => true,
        };
        if holds {
            // Failing means it was not there to be read.
            let _ = tokio::fs::remove_file(&file).await;
            return Done::failed("The file holds a kept value, so it was not kept.");
        }
    }
    Done {
        page: Some(format!("{DOWNLOADS}/{}", known.scrub(name))),
        ..Done::said("The file was kept:")
    }
}

/// Presses on a link to a file and waits for the file, into the downloads of the folder.
async fn download(
    page: &Page,
    mark: &str,
    folder: &Path,
) -> Result<(Done, Option<Area>), BrowserError> {
    let into = folder.join(DOWNLOADS);
    // One that is a link elsewhere would take the file out of the folder.
    let is_link = tokio::fs::symlink_metadata(&into)
        .await
        .is_ok_and(|found| found.is_symlink());
    if is_link {
        return Ok((
            Done::failed("The downloads folder is a link, and is not used."),
            None,
        ));
    }
    let (dom, _) = page.dom().await?;
    let pressed = backend_of(mark).and_then(|at| dom.element(at));
    if pressed.is_some_and(Element::is_last) {
        return Ok((Done::failed(NOT_A_LINK), None));
    }
    let mut events = page.cdp.events();
    let _closing = NoMoreDownloads(&page.cdp);
    let kept = json!({"behavior": "allow", "downloadPath": into, "eventsEnabled": true});
    page.cdp
        .call(None, "Browser.setDownloadBehavior", kept)
        .await?;
    let (refusal, area) = click(page, mark, true).await?;
    let done = match refusal {
        Some(refusal) => refusal,
        None => timeout(DOWNLOAD_WITHIN, async {
            let mut name = String::new();
            loop {
                let Ok(event) = events.recv().await else {
                    return Done::failed("The download was lost.");
                };
                match event.method.as_str() {
                    "Browser.downloadWillBegin" => {
                        let file = event.params["suggestedFilename"].as_str();
                        name = file.unwrap_or_default().to_owned();
                    }
                    "Browser.downloadProgress" => {
                        let large = |key: &str| {
                            event.params[key].as_f64().unwrap_or_default() > LARGEST_DOWNLOAD
                        };
                        if large("totalBytes") || large("receivedBytes") {
                            let guid = json!({"guid": event.params["guid"]});
                            page.cdp.tell(None, "Browser.cancelDownload", guid);
                            return Done::failed("The file is larger than 100 MB.");
                        }
                        match event.params["state"].as_str() {
                            Some("completed") => {
                                return kept_file(page, &into, &name).await;
                            }
                            Some("canceled") => return Done::failed("The download stopped."),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        })
        .await
        .unwrap_or_else(|_| Done::failed("No file came.")),
    };
    Ok((done, area))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_its_host_and_port() {
        assert_eq!(
            site_of("https://Loja.example/a?b"),
            Some("loja.example".into())
        );
        assert_eq!(
            site_of("http://ana@localhost:5173"),
            Some("localhost:5173".into())
        );
        for other in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "chrome://gpu",
            "loja",
            "",
        ] {
            assert_eq!(site_of(other), None, "{other}");
        }
        assert_eq!(
            shown("https://loja.example/pedidos/"),
            "loja.example/pedidos"
        );
    }

    #[test]
    fn an_address_tells_no_password() {
        assert_eq!(
            without_secrets("https://a.example/in?user=ana&password=x1&otp_code=9"),
            "https://a.example/in?user=ana&password=…&otp_code=…"
        );
    }
}
