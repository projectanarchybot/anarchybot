//! What an agent does on a page. What it takes is judged here from the page as it is now, and
//! judged again as it is done: a field of the person is never typed in, whatever was allowed.

use std::{path::Path, sync::atomic::Ordering, time::Duration};

use anarchy_engine::{Deed, LastPress, Needs};
use serde_json::{Value, json};
use tokio::time::{Instant, sleep, timeout};

use crate::{
    BrowserError,
    cdp::Cdp,
    cookies,
    dom::{Dom, Element},
    forbidden::forbidden,
    given::Wanted,
    last,
    page::Page,
    read,
    sites::after_scheme,
    surface::Surface,
    tools::{Direction, Field, Request},
    use_of::Paid,
    video,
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
const PROOF: &str = "Nothing was done: a proof of being human is the person's to do, never \
    yours. Look for the same thing another way first; failing that, hand the browser over to them \
    with `proof` true.";
/// Said where a page asks for a proof, and nowhere else: what every turn carries does not grow.
const ANOTHER_WAY: &str = " This page asks for a proof of being human. Before you call the \
    person, get the same information another way, in this order: a service already linked, or \
    one of the store that is open or that offer_service can offer; the tab the person gave from \
    their own browser; another site that has it. Never this same site by another address. Call \
    the person at once (browser_hand_over with proof) only if the task can be done nowhere else, \
    such as their account or their booking here, or once the other ways failed. Say in your \
    answer where you got it.";
const COVERED: &str = "Nothing was pressed: something else is over it. Read the page again.";
const NOT_A_FIELD: &str = "Nothing was written: this is not a field of text.";
const NOT_A_LIST: &str = "This is not a list: press on it instead.";
const LAST: &str = "Nothing was done: this form ends by a button the person says yes to. Write \
    without `submit`, then press that button with browser_click, or Enter with browser_press.";
const NOT_A_LINK: &str = "Nothing was pressed: this is a button that sends or buys, not a link \
    to a file. Press it with browser_click.";
const NOT_SHOWN: &str = "It is not on the screen. Read the page again.";
const SUM_CHANGED: &str = "Nothing was pressed: what there is to pay changed just before. Read the \
    page again.";
const NO_BEFORE: &str = "There is no page before this one.";
const HAS_VIDEO: &str = " This page has a video: browser_video gives what is said in it.";
/// How wide the picture a bot is given is: it costs the bot by its size.
pub(crate) const BOT_WIDTH: f64 = 1024.0;
const PICTURED: &str = "The picture of the page.";
const NO_PICTURE: &str = "No picture was taken: the person is looking at another tab. Read the \
    page instead.";
const NO_FILES: &str = "Files are not downloaded from the person's tab. Open the address in your \
    own browser.";
const ONLY_THIS_SITE: &str = "In the person's tab only pages of the site it is on are opened. \
    Another site would take the tab from you.";

/// Why the given tab did not do what was asked, when it did not.
fn refused_by(answer: Value) -> Option<Done> {
    if answer["done"] == true {
        return None;
    }
    Some(Done::failed(match answer["why"].as_str() {
        Some("covered") => COVERED,
        Some("hidden") => NOT_SHOWN,
        Some("secret") => PERSONS,
        Some("field") => NOT_A_FIELD,
        Some("back") => NO_BEFORE,
        Some("gone") => NO_MARK,
        _ => "It was not done in the person's tab.",
    }))
}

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
    /// Of a video without captions, whose words are still to be written.
    pub sound: Option<Box<video::Sound>>,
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
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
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

async fn focused<'a>(page: Surface<'_>, dom: &'a Dom) -> Result<Option<Element<'a>>, BrowserError> {
    let node = page.focused().await?;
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
    page: Option<Surface<'_>>,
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
        Request::Read { .. } | Request::Picture {} | Request::Back {} | Request::Video { .. } => {
            intent.on = shown(here)
        }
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
                        intent.last = Some(Box::new(page.last(button).await?));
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
                    intent.last = Some(Box::new(page.last(button).await?));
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
    on: Surface<'_>,
    request: &Request,
    folder: &Path,
    paid: Option<&Paid>,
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
            open(on, url).await?
        }
        Request::Read { part } => at_now(on, "The page now:", Some(*part)).await?,
        // Of the bot's own browser: a tab that was given is never handed over.
        Request::HandOver { .. } => {
            at_now(
                on,
                "The person gave the browser back. The page now:",
                Some(1),
            )
            .await?
        }
        Request::Back {} => back(on).await?,
        Request::Scroll { direction } => scroll(on, *direction).await?,
        Request::Wait { text, seconds } => wait(on, text.as_deref(), *seconds).await?,
        Request::Picture {} => picture(on, BOT_WIDTH).await?,
        Request::Click { r#ref } => {
            let (done, at) = click(on, r#ref, false, paid).await?;
            area = at;
            match done {
                None => {
                    if let Surface::Own(page) = on {
                        cookies::refuse(page).await?;
                    }
                    at_now(on, "Pressed.", None).await?
                }
                Some(refusal) => refusal,
            }
        }
        Request::Download { r#ref } => match on {
            Surface::Own(page) => {
                let (done, at) = download(page, r#ref, folder).await?;
                area = at;
                done
            }
            Surface::Given(_) => Done::failed(NO_FILES),
        },
        Request::Type {
            r#ref,
            text,
            submit,
        } => {
            let (done, at) = type_in(on, r#ref, text, *submit).await?;
            area = at;
            done
        }
        Request::Choose { r#ref, option } => {
            let (done, at) = choose(on, r#ref, option).await?;
            area = at;
            done
        }
        Request::Fill { fields } => {
            let (done, at) = fill(on, fields).await?;
            area = at;
            done
        }
        Request::Press { key } => press(on, key).await?,
        Request::Video { from, language } => video::words(on, *from, language).await?,
    };
    Ok((done, area))
}

async fn open(on: Surface<'_>, url: &str) -> Result<Done, BrowserError> {
    match on {
        Surface::Own(page) => {
            if let Some(why) = page.go(url).await? {
                return Ok(Done::failed(format!("The page did not open: {why}.")));
            }
            cookies::refuse(page).await?;
        }
        // Another site would end what the person gave.
        Surface::Given(tab) => {
            if site_of(url).as_deref() != Some(tab.site()) || forbidden(url) {
                return Ok(Done::failed(ONLY_THIS_SITE));
            }
            let opened = Wanted::Open {
                url: url.to_owned(),
            };
            if let Some(refusal) = refused_by(tab.ask(opened).await?) {
                return Ok(refusal);
            }
        }
    }
    at_now(on, "Opened.", Some(1)).await
}

async fn back(on: Surface<'_>) -> Result<Done, BrowserError> {
    match on {
        Surface::Own(page) => {
            let Some(entry) = page.entry(-1).await? else {
                return Ok(Done::failed(NO_BEFORE));
            };
            page.call("Page.navigateToHistoryEntry", json!({"entryId": entry}))
                .await?;
            page.settle().await;
        }
        Surface::Given(tab) => {
            if let Some(refusal) = refused_by(tab.ask(Wanted::Back).await?) {
                return Ok(refusal);
            }
        }
    }
    at_now(on, "Went back.", None).await
}

async fn scroll(on: Surface<'_>, direction: Direction) -> Result<Done, BrowserError> {
    match on {
        Surface::Own(page) => {
            let size = page.size();
            let by = f64::from(size.height) * 0.8;
            let by = if direction == Direction::Up { -by } else { by };
            let wheel = json!({
                "type": "mouseWheel", "x": size.width / 2, "y": size.height / 2,
                "deltaX": 0, "deltaY": by,
            });
            page.call("Input.dispatchMouseEvent", wheel).await?;
            page.settle().await;
        }
        Surface::Given(tab) => {
            let down = direction == Direction::Down;
            if let Some(refusal) = refused_by(tab.ask(Wanted::Scroll { down }).await?) {
                return Ok(refusal);
            }
        }
    }
    Ok(Done::said("Scrolled."))
}

/// Where the page is, with its reading when asked.
pub(crate) async fn at_now(
    on: Surface<'_>,
    ours: &str,
    part: Option<usize>,
) -> Result<Done, BrowserError> {
    let seen = on.reading(part.is_some()).await?;
    let mut outside = format!(
        "Address: {}\nTitle: {}",
        without_secrets(&seen.url),
        seen.title
    );
    for said in seen.said {
        outside.push_str("\nThe page showed a dialog: ");
        outside.push_str(&said);
    }
    // Dialogs and titles are words of the page too.
    let mut outside = on.known().scrub(&outside).into_owned();
    if let (Some(part), Some(outline)) = (part, seen.outline) {
        outside.push('\n');
        outside.push_str(&read::part(&outline, part));
    }
    let mut ours = ours.to_owned();
    if seen.video {
        ours.push_str(HAS_VIDEO);
    }
    if seen.proof {
        ours.push_str(ANOTHER_WAY);
    }
    Ok(Done {
        page: Some(outside),
        ..Done::said(ours)
    })
}

/// Where the page is and what it shows, as a tool reads it.
pub(crate) async fn reading(page: &Page) -> Result<String, BrowserError> {
    let done = at_now(Surface::Own(page), "", Some(1)).await?;
    Ok(done.page.unwrap_or_default())
}

/// An address with the values of what reads as a password or a code taken out: a form may send
/// them in the address.
#[must_use]
pub fn without_secrets(url: &str) -> String {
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
    on: Surface<'_>,
    mark: &str,
    sends_allowed: bool,
    paid: Option<&Paid>,
) -> Result<(Option<Done>, Option<Area>), BrowserError> {
    let (dom, _) = on.dom().await?;
    let Some(element) = backend_of(mark).and_then(|at| dom.element(at)) else {
        return Ok((Some(Done::failed(NO_MARK)), None));
    };
    if element.is_proof_box() {
        return Ok((Some(Done::failed(PROOF)), None));
    }
    if !sends_allowed && pressing(element) == Needs::Person {
        return Ok((Some(Done::failed(PERSONS)), None));
    }
    let page = match on {
        Surface::Own(page) => page,
        // The extension looks at what is over it, and presses.
        Surface::Given(tab) => {
            let node = element.backend();
            return Ok((refused_by(tab.ask(Wanted::Click { node }).await?), None));
        }
    };
    let Some(area) = area_of(page, element.backend()).await? else {
        return Ok((Some(Done::failed(NOT_SHOWN)), None));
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
    if let Some(paid) = paid {
        let (_, _, bill) = last::looked(page, element).await?;
        if bill.as_ref() != Some(&paid.bill) {
            return Ok((Some(Done::failed(SUM_CHANGED)), Some(area)));
        }
        paid.pressed.store(true, Ordering::Release);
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
    on: Surface<'_>,
    mark: &str,
    option: &str,
) -> Result<(Done, Option<Area>), BrowserError> {
    let (dom, secrets) = on.dom().await?;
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
    let (area, chosen) = match on {
        Surface::Own(page) => {
            let area = area_of(page, backend).await?;
            let chosen = page.on_node(backend, CHOOSE, json!(option)).await?;
            if chosen == true {
                page.settle().await;
            }
            (area, chosen)
        }
        Surface::Given(tab) => {
            let chosen = Wanted::Choose {
                node: backend,
                option: option.to_owned(),
            };
            let mut answer = tab.ask(chosen).await?;
            let options = answer["options"].take();
            if options.is_array() {
                (None, options)
            } else if let Some(refusal) = refused_by(answer) {
                return Ok((refusal, None));
            } else {
                (None, Value::Bool(true))
            }
        }
    };
    let done = match chosen {
        Value::Bool(true) => at_now(on, "Chosen.", None).await?,
        options => Done {
            page: Some(on.known().scrub(&options.to_string()).into_owned()),
            ..Done::failed("There is no such option. These there are:")
        },
    };
    Ok((done, area))
}

/// Fills the fields one after the other, up to the first that fails.
async fn fill(on: Surface<'_>, fields: &[Field]) -> Result<(Done, Option<Area>), BrowserError> {
    if fields.len() > MOST_FIELDS {
        return Ok((Done::failed("Too many fields at once."), None));
    }
    let mut area = None;
    for (filled, field) in fields.iter().enumerate() {
        let (done, at) = fill_one(on, field).await?;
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
    Ok((at_now(on, "Filled.", None).await?, area))
}

async fn fill_one(on: Surface<'_>, field: &Field) -> Result<(Done, Option<Area>), BrowserError> {
    if let Some(text) = &field.text {
        return type_in(on, &field.r#ref, text, false).await;
    }
    if let Some(option) = &field.option {
        return choose(on, &field.r#ref, option).await;
    }
    let (Some(wanted), Some(backend)) = (field.check, backend_of(&field.r#ref)) else {
        return Ok((Done::failed(NO_MARK), None));
    };
    let checked = match on {
        Surface::Own(page) => page.on_node(backend, IS_BOX, Value::Null).await.ok(),
        Surface::Given(_) => on.dom().await?.0.element(backend).and_then(is_checked),
    };
    let Some(Value::Bool(checked)) = checked else {
        let not = "This is not a box to check.";
        return Ok((Done::failed(not), None));
    };
    if checked == wanted {
        return Ok((Done::said("Checked."), None));
    }
    let (refused, area) = click(on, &field.r#ref, false, None).await?;
    Ok((refused.unwrap_or_else(|| Done::said("Checked.")), area))
}

/// Whether a box is checked, of the given tab, whose nodes say so among their attributes.
fn is_checked(element: Element<'_>) -> Option<Value> {
    let kind = element.attribute("type")?;
    let is_box = kind.eq_ignore_ascii_case("checkbox") || kind.eq_ignore_ascii_case("radio");
    is_box.then(|| element.attribute("checked").is_some().into())
}

async fn type_in(
    on: Surface<'_>,
    mark: &str,
    text: &str,
    submit: bool,
) -> Result<(Done, Option<Area>), BrowserError> {
    let (dom, secrets) = on.dom().await?;
    let Some(element) = backend_of(mark).and_then(|at| dom.element(at)) else {
        return Ok((Done::failed(NO_MARK), None));
    };
    let backend = element.backend();
    if element.is_proof_box() {
        return Ok((Done::failed(PROOF), None));
    }
    if secrets.contains(&backend) || (submit && element.pays()) {
        return Ok((Done::failed(PERSONS), None));
    }
    if submit && element.last_by_enter().is_some() {
        return Ok((Done::failed(LAST), None));
    }
    let page = match on {
        Surface::Own(page) => page,
        // The extension looks at the field again before writing in it.
        Surface::Given(tab) => {
            let written = Wanted::Type {
                node: backend,
                text: text.to_owned(),
                submit,
            };
            let done = match refused_by(tab.ask(written).await?) {
                Some(refusal) => refusal,
                None => at_now(on, "Written.", None).await?,
            };
            return Ok((done, None));
        }
    };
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
    let Some(now) = focused(on, &dom).await? else {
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
    Ok((at_now(on, "Written.", None).await?, area))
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

async fn press(on: Surface<'_>, name: &str) -> Result<Done, BrowserError> {
    if key_code(name).is_none() {
        return Ok(Done::failed(
            "There is no such key. Write text with browser_type.",
        ));
    }
    let (dom, secrets) = on.dom().await?;
    let now = focused(on, &dom).await?;
    let leaves = matches!(name, "Tab" | "Escape");
    if !leaves && now.is_some_and(Element::is_proof_box) {
        return Ok(Done::failed(PROOF));
    }
    let secret = now.is_some_and(|now| secrets.contains(&now.backend()));
    if keying(now, name) == Needs::Person || (secret && !leaves) {
        return Ok(Done::failed(PERSONS));
    }
    match on {
        Surface::Own(page) => {
            key(page, name).await?;
            page.settle().await;
        }
        Surface::Given(tab) => {
            let pressed = Wanted::Press {
                key: name.to_owned(),
            };
            if let Some(refusal) = refused_by(tab.ask(pressed).await?) {
                return Ok(refusal);
            }
        }
    }
    at_now(on, "Pressed.", None).await
}

async fn wait(
    on: Surface<'_>,
    text: Option<&str>,
    seconds: Option<u64>,
) -> Result<Done, BrowserError> {
    let patience = Duration::from_secs(seconds.unwrap_or(USUAL_WAIT).min(LONGEST_WAIT));
    let Some(text) = text else {
        sleep(patience).await;
        return Ok(Done::said("Waited."));
    };
    let until = Instant::now() + patience;
    loop {
        match on.shows(text).await {
            Ok(true) => return Ok(Done::said("It is on the page.")),
            // A page giving its place to another refuses what is asked of it: it is asked again.
            Ok(false) | Err(BrowserError::Refused(_)) => {}
            Err(why) => return Err(why),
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
pub(crate) async fn picture(on: Surface<'_>, width: f64) -> Result<Done, BrowserError> {
    let (dom, secrets, trees) = on.with_trees().await?;
    let frames = dom
        .elements()
        .filter(|one| one.name() == "IFRAME" && !one.has_document())
        .map(Element::backend);
    let mut hide: Vec<_> = secrets.iter().copied().chain(frames).collect();
    let known = on.known();
    if !known.is_empty() {
        let Some(holders) = read::holders(&trees, &secrets, &known) else {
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
    let page = match on {
        Surface::Own(page) => page,
        Surface::Given(tab) => {
            let mut answer = tab.ask(Wanted::Picture { hide }).await?;
            let Value::String(data) = answer["data"].take() else {
                return Ok(Done::failed(NO_PICTURE));
            };
            return Ok(Done {
                picture: Some(data),
                ..Done::said(PICTURED)
            });
        }
    };
    let mut hidden = Vec::new();
    let mut shown = false;
    // One that left the page is not in the picture either.
    for backend in hide.into_iter().filter(|&one| dom.element(one).is_some()) {
        match unsee(page, backend).await {
            Ok(unseen) => hidden.push(unseen),
            Err(_) => shown = true,
        }
    }
    let taken = page.picture(width).await;
    for unseen in hidden {
        shown |= !unseen.still(page).await;
        unseen.restore(page).await;
    }
    if shown && !known.is_empty() {
        return Ok(Done::failed(WITHHELD));
    }
    Ok(Done {
        picture: Some(taken?),
        ..Done::said(PICTURED)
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
    let (refusal, area) = click(Surface::Own(page), mark, true, None).await?;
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
