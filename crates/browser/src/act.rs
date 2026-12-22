//! What an agent does on a page. What it takes is judged here from the page as it is now, and
//! judged again as it is done: a field of the person is never typed in, whatever was allowed.

use std::{path::Path, time::Duration};

use anarchy_engine::{Deed, Needs};
use serde_json::{Value, json};
use tokio::time::{Instant, sleep, timeout};

use crate::{
    BrowserError,
    cdp::Cdp,
    dom::{Dom, Element},
    page::Page,
    read,
    tools::{Direction, Request},
};

const LONGEST_WAIT: u64 = 30;
const USUAL_WAIT: u64 = 10;
const DOWNLOAD_WITHIN: Duration = Duration::from_secs(60);
const LARGEST_DOWNLOAD: f64 = 100.0 * 1024.0 * 1024.0;
const DOWNLOADS: &str = "downloads";
const NO_MARK: &str = "There is no such mark on the page now. Read it again.";
pub(crate) const PERSONS: &str = "Nothing was done: passwords, codes and payments are typed by the \
    person, never by you. Hand the browser over to them.";
const COVERED: &str = "Nothing was pressed: something else is over it. Read the page again.";
const NOT_A_FIELD: &str = "Nothing was written: this is not a field of text.";

/// The focused element, through shadows and frames.
const FOCUSED: &str = "(() => { let e = document.activeElement; for (;;) { \
    const i = e?.shadowRoot?.activeElement ?? e?.contentDocument?.activeElement; \
    if (!i || i === e.contentDocument?.body) return e; e = i } })()";
/// The element a press at a point would reach, through shadows and frames.
const AT_POINT: &str = "((x, y) => { let e = document.elementFromPoint(x, y); for (;;) { \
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
const HIDE: &str = "function() { const before = this.style.visibility; \
    this.style.setProperty('visibility', 'hidden', 'important'); return before }";
const SHOW: &str = "function(before) { this.style.visibility = before }";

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
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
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
        (true, false) => Needs::Sends,
        (false, _) => Needs::Nothing,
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
        (true, false) => Needs::Sends,
        (false, _) => Needs::Nothing,
    }
}

async fn focused<'a>(page: &Page, dom: &'a Dom) -> Result<Option<Element<'a>>, BrowserError> {
    let node = page.node_of(FOCUSED.to_owned()).await?;
    Ok(node.and_then(|node| dom.element(node)))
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
                    intent.on = element.control().label();
                    let secret = secrets.contains(&element.backend());
                    intent.needs = match request {
                        Request::Click { .. } => pressing(element),
                        Request::Download { .. } => Needs::Sends,
                        _ if secret => Needs::Person,
                        Request::Type { submit: true, .. } if element.pays() => Needs::Person,
                        Request::Type { submit: true, .. } => Needs::Sends,
                        _ => Needs::Nothing,
                    };
                    if let Some(other) = leads_to(element, here) {
                        intent.site = Some(other);
                    }
                }
            }
        }
        Request::Press { key } => {
            intent.on.clone_from(key);
            intent.site = site_of(here);
            if let Some(page) = page {
                let (dom, _) = page.dom().await?;
                intent.needs = keying(focused(page, &dom).await?, key);
            }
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
                None => at_now(page, "Opened.", Some(1)).await?,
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
                None => at_now(page, "Pressed.", None).await?,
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
            let (dom, secrets) = page.dom().await?;
            let Some(element) = backend_of(r#ref).and_then(|at| dom.element(at)) else {
                return Ok((Done::failed(NO_MARK), None));
            };
            if secrets.contains(&element.backend()) {
                return Ok((Done::failed(PERSONS), None));
            }
            if element.name() != "SELECT" {
                return Ok((
                    Done::failed("This is not a list: press on it instead."),
                    None,
                ));
            }
            area = area_of(page, element.backend()).await?;
            let chosen = page
                .on_node(element.backend(), CHOOSE, json!(option))
                .await?;
            match chosen {
                Value::Bool(true) => {
                    page.settle().await;
                    at_now(page, "Chosen.", None).await?
                }
                options => Done {
                    page: Some(options.to_string()),
                    ..Done::failed("There is no such option. These there are:")
                },
            }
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
    if let Some(part) = part {
        outside.push('\n');
        outside.push_str(&read::part(&page.outline().await?, part));
    }
    Ok(Done {
        page: Some(outside),
        ..Done::said(ours)
    })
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

async fn area_of(page: &Page, backend: i64) -> Result<Option<Area>, BrowserError> {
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
    for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
        let button = if kind == "mouseMoved" { "none" } else { "left" };
        let event = json!({"type": kind, "x": x, "y": y, "button": button, "clickCount": 1});
        page.call("Input.dispatchMouseEvent", event).await?;
    }
    page.settle().await;
    Ok((None, Some(area)))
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
    let shows = format!("document.body?.innerText.includes({})", json!(text));
    let until = Instant::now() + patience;
    loop {
        if page.evaluate(shows.clone()).await?["value"] == true {
            return Ok(Done::said("It is on the page."));
        }
        if Instant::now() >= until {
            return Ok(Done::failed("It did not show."));
        }
        sleep(Duration::from_millis(200)).await;
    }
}

/// With every field of the person hidden, and every frame of another site, which may hold one.
async fn picture(page: &Page) -> Result<Done, BrowserError> {
    let (dom, secrets) = page.dom().await?;
    let frames = dom
        .elements()
        .filter(|one| one.name() == "IFRAME" && !one.has_document())
        .map(Element::backend);
    let mut hidden = Vec::new();
    for backend in secrets.iter().copied().chain(frames) {
        // Failing means it left the page, and is not in the picture either.
        if let Ok(before) = page.on_node(backend, HIDE, Value::Null).await {
            hidden.push((backend, before));
        }
    }
    let taken = page.picture().await;
    for (backend, before) in hidden {
        let _ = page.on_node(backend, SHOW, before).await;
    }
    Ok(Done {
        picture: Some(taken?),
        ..Done::said("The picture of the page.")
    })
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
                                return Done {
                                    page: Some(format!("{DOWNLOADS}/{name}")),
                                    ..Done::said("The file was kept:")
                                };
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
