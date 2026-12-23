//! Teaching by showing: what the person does in the browser is written down by what each thing is,
//! its role, its name and the page it is on, never by where it is. What is typed in a field of
//! password, of code or of a card is never written, not even its length. Names and texts come from
//! the page: they are data, cleaned and cut, and never orders.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    BrowserError,
    act::{AT_POINT, FOCUSED, area_of, without_secrets},
    cookies,
    dom::{Dom, Element, Secret},
    hush::Known,
    page::{Input, MouseButton, MouseKind, Page},
};

/// What one showing holds.
const MOST_STEPS: usize = 100;
const LONGEST_NEAR: usize = 80;
const LONGEST_TEXT: usize = 500;
/// The words of the closest thing around that says more than the thing itself, which tells two
/// equal ones apart.
const NEAR: &str = "function() { const own = this.textContent.replace(/\\s+/g, ' ').trim(); \
    let at = this; for (let far = 0; far < 5 && at.parentElement; far++) { at = at.parentElement; \
    const text = at.textContent.replace(/\\s+/g, ' ').trim(); \
    if (text !== own) return text.slice(0, 80) } return '' }";
const VALUE: &str = "function() { if (this.tagName === 'SELECT') \
    return this.selectedOptions[0]?.label?.trim() ?? ''; return this.value ?? this.textContent }";

/// A thing of a page, by what it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub role: String,
    pub name: String,
    /// The page it was on, without what came after the path.
    pub url: String,
    pub near: String,
}

/// One thing the person did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Step {
    Open {
        url: String,
    },
    Click {
        target: Target,
        /// It sent a form with a password.
        signs_in: bool,
        /// It is of a notice, which may not be there again.
        passing: bool,
    },
    Type {
        target: Target,
        text: String,
    },
    Choose {
        target: Target,
        option: String,
    },
    /// The Enter key, where the focus was.
    Press {
        target: Option<Target>,
    },
    /// What the person does themselves each time: typing what is secret, or something inside what
    /// cannot be seen.
    Yours {
        target: Option<Target>,
    },
    Back,
}

/// A field being written in.
struct Typing {
    backend: i64,
    target: Target,
    secret: bool,
}

#[derive(Default)]
pub(crate) struct Recording {
    pub(crate) steps: Vec<Step>,
    typing: Option<Typing>,
}

fn role_of(element: Element<'_>) -> String {
    if let Some(role) = element.attribute("role") {
        return role.to_ascii_lowercase();
    }
    let name = element.name().to_ascii_lowercase();
    match element.attribute("type") {
        Some(kind) if name == "input" => format!("{name}:{}", kind.to_ascii_lowercase()),
        _ => name,
    }
}

/// Words of a page in one line, without what may not be said, and cut.
fn clean(text: &str, known: &Known, longest: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = known.scrub(&line);
    line.chars()
        .filter(|one| !one.is_control())
        .take(longest)
        .collect()
}

/// The address of the page, without what comes after the path.
async fn address(page: &Page) -> Result<String, BrowserError> {
    let url = without_secrets(&page.place().await?.url);
    let end = url.find(['?', '#']).unwrap_or(url.len());
    Ok(url[..end].to_owned())
}

async fn near(page: &Page, backend: i64) -> String {
    let said = page.on_node(backend, NEAR, Value::Null).await;
    let said = said.ok().and_then(|one| one.as_str().map(str::to_owned));
    clean(&said.unwrap_or_default(), &page.known(), LONGEST_NEAR)
}

async fn target_of(page: &Page, element: Element<'_>) -> Result<Target, BrowserError> {
    Ok(Target {
        role: role_of(element),
        name: element.label_without(&page.known()),
        url: address(page).await?,
        near: near(page, element.backend()).await,
    })
}

/// Whether a press on it sends a form that has a password.
fn signs_in(dom: &Dom, element: Element<'_>) -> bool {
    let Some(form) = element.form().filter(|_| element.sends()) else {
        return false;
    };
    dom.elements()
        .any(|one| one.is_within(form) && one.secret() == Some(Secret::Private))
}

/// The thing a step is about on the page as it is now, when exactly one thing is it.
pub(crate) async fn find(page: &Page, target: &Target) -> Result<Option<i64>, BrowserError> {
    if address(page).await? != target.url {
        return Ok(None);
    }
    let (dom, _) = page.dom().await?;
    let known = page.known();
    let mut found = Vec::new();
    for element in dom.elements() {
        let is_it = element.control().backend() == element.backend()
            && role_of(element) == target.role
            && element.label_without(&known) == target.name;
        if is_it && area_of(page, element.backend()).await?.is_some() {
            found.push(element.backend());
        }
    }
    if found.len() > 1 {
        let mut alike = Vec::new();
        for backend in found {
            if near(page, backend).await == target.near {
                alike.push(backend);
            }
        }
        found = alike;
    }
    Ok(found.first().copied().filter(|_| found.len() == 1))
}

impl Recording {
    /// Begins where the page is.
    pub(crate) async fn begin(page: &Page) -> Result<Self, BrowserError> {
        let mut recording = Self::default();
        let url = without_secrets(&page.place().await?.url);
        if !url.is_empty() {
            recording.steps.push(Step::Open { url });
        }
        Ok(recording)
    }

    pub(crate) fn push(&mut self, step: Step) {
        if self.steps.len() < MOST_STEPS && self.steps.last() != Some(&step) {
            self.steps.push(step);
        }
    }

    /// Writes down what an input is about to do, before the page takes it.
    pub(crate) async fn before(&mut self, page: &Page, input: &Input) -> Result<(), BrowserError> {
        match input {
            Input::Mouse {
                kind: MouseKind::Down,
                button: MouseButton::Left,
                x,
                y,
                ..
            } => self.pressed(page, *x, *y).await,
            Input::Key {
                down: true, key, ..
            } => match key.as_str() {
                "Enter" => {
                    let target = self.focused(page).await?.map(|typing| typing.target);
                    self.flush(page).await?;
                    self.push(Step::Press { target });
                    Ok(())
                }
                "Tab" => self.flush(page).await,
                "Shift" | "Control" | "Alt" | "Meta" | "Escape" => Ok(()),
                _ => self.typed(page).await,
            },
            Input::Text { .. } => self.typed(page).await,
            _ => Ok(()),
        }
    }

    async fn pressed(&mut self, page: &Page, x: f64, y: f64) -> Result<(), BrowserError> {
        self.flush(page).await?;
        let hit = page.node_of(format!("{AT_POINT}({x}, {y})")).await?;
        let seen = page.evaluate("document.visibilityState + ' ' + innerWidth + ' ' + location.href + ' ' + document.body?.innerHTML.slice(0, 120)".into()).await;
        tracing::warn!(?hit, ?seen, "PROBE at");
        let Some(hit) = hit else {
            return Ok(());
        };
        let (dom, _) = page.dom().await?;
        let Some(element) = dom.element(hit).map(Element::control) else {
            tracing::warn!("PROBE not in the tree");
            return Ok(());
        };
        tracing::warn!(
            name = element.name(),
            typed = element.is_typed_in(),
            "PROBE element"
        );
        match element.name() {
            "HTML" | "BODY" => {}
            // Another site's, which cannot be looked into.
            "IFRAME" => self.push(Step::Yours { target: None }),
            // A list is chosen from with keys too: what it says at the end is what counts.
            "SELECT" => {
                self.typing = Some(Typing {
                    backend: element.backend(),
                    target: target_of(page, element).await?,
                    secret: false,
                });
            }
            // A field is written down once something is typed in it.
            _ if element.is_typed_in() => {}
            _ => {
                let target = target_of(page, element).await?;
                let passing = cookies::is_in_notice(page, element.backend()).await;
                let signs_in = signs_in(&dom, element);
                self.push(Step::Click {
                    target,
                    signs_in,
                    passing,
                });
            }
        }
        Ok(())
    }

    /// The field with the focus, if it is one that is typed in.
    async fn focused(&self, page: &Page) -> Result<Option<Typing>, BrowserError> {
        let Some(backend) = page.node_of(FOCUSED.to_owned()).await? else {
            return Ok(None);
        };
        let (dom, secrets) = page.dom().await?;
        let Some(element) = dom.element(backend).filter(|one| one.is_typed_in()) else {
            return Ok(None);
        };
        Ok(Some(Typing {
            backend,
            target: target_of(page, element).await?,
            secret: secrets.contains(&backend),
        }))
    }

    async fn typed(&mut self, page: &Page) -> Result<(), BrowserError> {
        let backend = page.node_of(FOCUSED.to_owned()).await?;
        if self.typing.as_ref().map(|typing| typing.backend) != backend {
            self.flush(page).await?;
            self.typing = self.focused(page).await?;
        }
        Ok(())
    }

    /// Writes down what was typed in the field left.
    pub(crate) async fn flush(&mut self, page: &Page) -> Result<(), BrowserError> {
        let Some(typing) = self.typing.take() else {
            return Ok(());
        };
        let target = typing.target;
        if typing.secret {
            self.push(Step::Yours {
                target: Some(target),
            });
            return Ok(());
        }
        // One gone with its page has nothing left to say.
        let Ok(value) = page.on_node(typing.backend, VALUE, json!(null)).await else {
            return Ok(());
        };
        let value = value.as_str().unwrap_or_default();
        let value: String = page
            .known()
            .scrub(value)
            .chars()
            .take(LONGEST_TEXT)
            .collect();
        self.push(match target.role.as_str() {
            "select" => Step::Choose {
                target,
                option: value,
            },
            _ => Step::Type {
                target,
                text: value,
            },
        });
        Ok(())
    }
}
