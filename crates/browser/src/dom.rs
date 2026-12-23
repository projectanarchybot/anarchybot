//! The tree of the page as the browser keeps it, read through the protocol and never through a
//! script of the page, so that a page cannot say that a field of password is not one.

use std::collections::HashMap;

use serde_json::Value;

use crate::hush::Known;

/// What a field is called when the person has to type in it themselves.
const SECRET_WORDS: &[&str] = &[
    "password",
    "passwd",
    "senha",
    "contraseña",
    "one-time",
    "onetime",
    "one time code",
    "2fa",
    "mfa",
    "verification code",
    "verification_code",
    "verificationcode",
    "código de verificação",
    "codigo de verificacao",
    "security code",
    "securitycode",
    "código de segurança",
    "codigo de seguranca",
];
const PAYMENT_WORDS: &[&str] = &[
    "cvv",
    "cvc",
    "card number",
    "cardnumber",
    "card_number",
    "card-number",
    "ccnumber",
    "número do cartão",
    "numero do cartao",
    "número de tarjeta",
];
/// Whole words only: they are part of many others.
const SECRET_ALONE: &[&str] = &["pin", "otp"];
/// A button that says one of these sends something, whether or not it is in a form.
const SENDING_WORDS: &[&str] = &[
    "send",
    "submit",
    "buy",
    "pay",
    "delete",
    "remove",
    "confirm",
    "publish",
    "post",
    "order",
    "checkout",
    "subscribe",
    "transfer",
    "enviar",
    "comprar",
    "pagar",
    "excluir",
    "apagar",
    "remover",
    "confirmar",
    "publicar",
    "finalizar",
    "assinar",
    "transferir",
];
/// With the words above, what a last button says: it books, signs or closes something.
const BOOKING_WORDS: &[&str] = &[
    "book",
    "reserve",
    "purchase",
    "sign",
    "schedule",
    "register",
    "finish",
    "complete",
    "reservar",
    "agendar",
    "contratar",
    "encomendar",
    "concluir",
    "inscrever",
];
/// Getting in and out of a site sends nothing of what the person decides.
const SIGNING_IN: &[&str] = &["sign in", "sign out", "sign-in", "sign-out", "log in"];
/// Longer than this is a text that happens to say one of the words.
const LONGEST_BUTTON: usize = 40;
/// The characters of a label that are kept.
const LONGEST_LABEL: usize = 60;
/// The characters of a label that are read before it is taken as long enough.
const LONG_ENOUGH: usize = 500;

#[derive(Debug, Default)]
struct Node {
    backend: i64,
    /// As the document writes it: `INPUT`, `#text`.
    name: String,
    attributes: HashMap<String, String>,
    text: String,
    parent: Option<usize>,
    children: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Secret {
    /// A password or a code.
    Private,
    /// A number of a card, or what goes with it.
    Payment,
}

#[derive(Debug, Default)]
pub(crate) struct Dom {
    nodes: Vec<Node>,
    at: HashMap<i64, usize>,
}

/// An element of the tree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Element<'a> {
    dom: &'a Dom,
    index: usize,
}

impl Dom {
    /// From the answer to `DOM.getDocument` with the whole depth and pierced.
    pub(crate) fn read(root: &Value) -> Self {
        let mut dom = Self::default();
        let mut waiting = vec![(root, None)];
        while let Some((node, parent)) = waiting.pop() {
            let index = dom.nodes.len();
            let backend = node["backendNodeId"].as_i64().unwrap_or_default();
            let attributes = node["attributes"]
                .as_array()
                .map_or_else(HashMap::new, |all| {
                    all.chunks(2)
                        .filter_map(|pair| {
                            let name = pair.first()?.as_str()?.to_ascii_lowercase();
                            Some((name, pair.get(1)?.as_str()?.to_owned()))
                        })
                        .collect()
                });
            dom.nodes.push(Node {
                backend,
                name: node["nodeName"]
                    .as_str()
                    .unwrap_or_default()
                    .to_ascii_uppercase(),
                attributes,
                text: node["nodeValue"].as_str().unwrap_or_default().to_owned(),
                parent,
                children: Vec::new(),
            });
            dom.at.insert(backend, index);
            if let Some(parent) = parent {
                dom.nodes[parent].children.push(index);
            }
            let inner = ["children", "shadowRoots"]
                .into_iter()
                .filter_map(|key| node[key].as_array())
                .flatten()
                .chain(Some(&node["contentDocument"]).filter(|inside| inside.is_object()));
            // Taken from the end, so put in backwards to keep the order of the page.
            let mut inner: Vec<_> = inner.map(|child| (child, Some(index))).collect();
            inner.reverse();
            waiting.extend(inner);
        }
        dom
    }

    pub(crate) fn element(&self, backend: i64) -> Option<Element<'_>> {
        let index = *self.at.get(&backend)?;
        Some(Element { dom: self, index })
    }

    pub(crate) fn elements(&self) -> impl Iterator<Item = Element<'_>> {
        (0..self.nodes.len()).map(|index| Element { dom: self, index })
    }
}

impl<'a> Element<'a> {
    fn node(self) -> &'a Node {
        &self.dom.nodes[self.index]
    }

    pub(crate) fn backend(self) -> i64 {
        self.node().backend
    }

    pub(crate) fn name(self) -> &'a str {
        &self.node().name
    }

    /// Whether the document inside a frame is in this tree: not for one of another site.
    pub(crate) fn has_document(self) -> bool {
        self.descendants()
            .any(|one| one.name() == "#DOCUMENT" && one.index != self.index)
    }

    pub(crate) fn attribute(self, name: &str) -> Option<&'a str> {
        self.node().attributes.get(name).map(String::as_str)
    }

    /// Itself, then what holds it, up to the document.
    pub(crate) fn and_ancestors(self) -> impl Iterator<Item = Element<'a>> {
        std::iter::successors(Some(self), |one| {
            one.node().parent.map(|index| Element {
                dom: one.dom,
                index,
            })
        })
    }

    fn descendants(self) -> impl Iterator<Item = Element<'a>> {
        let mut waiting = vec![self.index];
        std::iter::from_fn(move || {
            let index = waiting.pop()?;
            waiting.extend(self.dom.nodes[index].children.iter().rev());
            Some(Element {
                dom: self.dom,
                index,
            })
        })
    }

    fn text(self) -> String {
        let mut text = String::new();
        for part in self.descendants().filter(|part| part.name() == "#TEXT") {
            let holder = part.node().parent.map(|index| &self.dom.nodes[index].name);
            if holder.is_some_and(|name| name == "SCRIPT" || name == "STYLE") {
                continue;
            }
            for word in part.node().text.split_whitespace() {
                if text.len() > LONG_ENOUGH {
                    return text;
                }
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(word);
            }
        }
        text
    }

    /// The text of the `label` that names it.
    fn labelled(self) -> Option<String> {
        let inside = self.and_ancestors().find(|one| one.name() == "LABEL");
        let named = self.attribute("id").and_then(|id| {
            self.dom
                .elements()
                .find(|one| one.name() == "LABEL" && one.attribute("for") == Some(id))
        });
        named.or(inside).map(Element::text)
    }

    /// What a person would call it.
    pub(crate) fn label(self) -> String {
        cut(&self.whole_label())
    }

    /// The label with what may not be said taken out before it is cut.
    pub(crate) fn label_without(self, known: &Known) -> String {
        cut(&known.scrub(&self.whole_label()))
    }

    fn whole_label(self) -> String {
        let attribute = |name| self.attribute(name).map(str::to_owned);
        let is_field = matches!(self.name(), "INPUT" | "TEXTAREA" | "SELECT");
        let text = || (!is_field).then(|| self.text());
        let button_value = || {
            matches!(self.attribute("type"), Some("submit" | "button" | "reset"))
                .then(|| attribute("value"))
                .flatten()
        };
        [
            attribute("aria-label"),
            text(),
            button_value(),
            is_field.then(|| self.labelled()).flatten(),
            attribute("placeholder"),
            attribute("title"),
            attribute("alt"),
            attribute("name"),
        ]
        .into_iter()
        .flatten()
        .find(|label| !label.trim().is_empty())
        .unwrap_or_else(|| self.name().to_ascii_lowercase())
    }

    fn is_typed_in(self) -> bool {
        let editable = matches!(self.attribute("contenteditable"), Some("" | "true"));
        let kind = self
            .attribute("type")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let pressed = matches!(
            kind.as_str(),
            "submit" | "button" | "reset" | "checkbox" | "radio" | "image" | "file" | "hidden"
        );
        match self.name() {
            "TEXTAREA" | "SELECT" => true,
            "INPUT" => !pressed,
            _ => editable,
        }
    }

    /// Whether only the person types here.
    pub(crate) fn secret(self) -> Option<Secret> {
        if !self.is_typed_in() {
            return None;
        }
        let autocomplete = self
            .attribute("autocomplete")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let tokens = || autocomplete.split_whitespace();
        if tokens().any(|token| token.starts_with("cc-")) {
            return Some(Secret::Payment);
        }
        let password = self
            .attribute("type")
            .is_some_and(|kind| kind.eq_ignore_ascii_case("password"));
        let asked = tokens()
            .any(|token| matches!(token, "one-time-code" | "current-password" | "new-password"));
        if password || asked {
            return Some(Secret::Private);
        }
        let mut described = String::new();
        for name in ["name", "id", "placeholder", "aria-label", "title"] {
            described.push_str(self.attribute(name).unwrap_or_default());
            described.push('\n');
        }
        described.push_str(&self.labelled().unwrap_or_default());
        let described = described.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| described.contains(word));
        if has(PAYMENT_WORDS) {
            Some(Secret::Payment)
        } else if has(SECRET_WORDS) || has_word(&described, SECRET_ALONE) {
            Some(Secret::Private)
        } else {
            None
        }
    }

    /// What a press on it would act on: the button or link around it.
    pub(crate) fn control(self) -> Self {
        self.and_ancestors()
            .find(|one| {
                matches!(
                    one.name(),
                    "BUTTON" | "A" | "INPUT" | "SELECT" | "TEXTAREA" | "LABEL"
                ) || one.attribute("role") == Some("button")
            })
            .unwrap_or(self)
    }

    pub(crate) fn form(self) -> Option<Self> {
        let named = self.attribute("form").and_then(|id| {
            self.dom
                .elements()
                .find(|one| one.name() == "FORM" && one.attribute("id") == Some(id))
        });
        named.or_else(|| self.and_ancestors().find(|one| one.name() == "FORM"))
    }

    /// Whether a press sends a form, or says that it sends something.
    pub(crate) fn sends(self) -> bool {
        let control = self.control();
        let kind = control.attribute("type").map(str::to_ascii_lowercase);
        let kind = kind.as_deref();
        let submits = match control.name() {
            "BUTTON" => !matches!(kind, Some("button" | "reset")),
            "INPUT" => matches!(kind, Some("submit" | "image")),
            _ => false,
        };
        let is_button = matches!(control.name(), "BUTTON" | "INPUT")
            || control.attribute("role") == Some("button");
        (submits && control.form().is_some())
            || (is_button && has_word(&control.label().to_lowercase(), SENDING_WORDS))
    }

    /// Whether a press is the last of something: a button that says it sends, buys, books,
    /// signs or takes away. A link that goes somewhere only shows another page.
    pub(crate) fn is_last(self) -> bool {
        let control = self.control();
        let kind = control.attribute("type").map(str::to_ascii_lowercase);
        let goes = control.name() == "A"
            && control.attribute("onclick").is_none()
            && control.attribute("role") != Some("button")
            && control
                .attribute("href")
                .is_some_and(|to| !to.starts_with('#') && !to.starts_with("javascript:"));
        let chooses = matches!(control.name(), "SELECT" | "TEXTAREA" | "LABEL")
            || control.name() == "INPUT"
                && !matches!(kind.as_deref(), Some("submit" | "button" | "image"));
        if goes || chooses {
            return false;
        }
        let label = control.whole_label().to_lowercase();
        label.chars().count() <= LONGEST_BUTTON
            && !SIGNING_IN.iter().any(|one| label.contains(one))
            && (has_word(&label, SENDING_WORDS) || has_word(&label, BOOKING_WORDS))
    }

    /// The button a key would press in the form of this field, when it has one.
    pub(crate) fn default_button(self) -> Option<Self> {
        self.form()?.descendants().find(|one| {
            let kind = one.attribute("type").map(str::to_ascii_lowercase);
            match one.name() {
                "BUTTON" => !matches!(kind.as_deref(), Some("button" | "reset")),
                "INPUT" => matches!(kind.as_deref(), Some("submit" | "image")),
                _ => false,
            }
        })
    }

    /// Whether what is sent from here is a payment.
    pub(crate) fn pays(self) -> bool {
        self.control().form().is_some_and(|form| {
            form.descendants()
                .any(|field| field.secret() == Some(Secret::Payment))
        })
    }

    pub(crate) fn is_within(self, other: Self) -> bool {
        self.and_ancestors().any(|one| one.index == other.index)
    }
}

fn cut(label: &str) -> String {
    label.chars().take(LONGEST_LABEL).collect()
}

fn has_word(text: &str, words: &[&str]) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| words.contains(&word))
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    pub(crate) fn element(
        backend: i64,
        name: &str,
        attributes: &[&str],
        children: Vec<Value>,
    ) -> Value {
        json!({"backendNodeId": backend, "nodeName": name, "attributes": attributes, "children": children})
    }

    #[test]
    fn passwords_codes_and_cards_are_the_persons() {
        let input = |backend, attributes: &[&str]| element(backend, "INPUT", attributes, vec![]);
        let text =
            json!({"backendNodeId": 90, "nodeName": "#text", "nodeValue": "Código de verificação"});
        let root = element(
            1,
            "#document",
            &[],
            vec![
                input(2, &["type", "Password"]),
                input(3, &["autocomplete", "one-time-code"]),
                input(4, &["autocomplete", "shipping cc-number"]),
                input(5, &["name", "cvv"]),
                input(6, &["id", "otp"]),
                element(7, "LABEL", &[], vec![text, input(8, &["type", "text"])]),
                input(9, &["name", "shipping_city"]),
                input(10, &["type", "submit", "value", "Mudar senha"]),
                element(11, "A", &["href", "/password"], vec![]),
            ],
        );
        let dom = Dom::read(&root);
        let secret = |backend| dom.element(backend).and_then(Element::secret);

        for backend in [2, 3, 6, 8] {
            assert_eq!(secret(backend), Some(Secret::Private), "{backend}");
        }
        for backend in [4, 5] {
            assert_eq!(secret(backend), Some(Secret::Payment), "{backend}");
        }
        for backend in [9, 10, 11] {
            assert_eq!(secret(backend), None, "{backend}");
        }
    }

    #[test]
    fn a_last_button_is_told_from_a_step_and_from_a_link() {
        let said = |backend, name: &str, attributes: &[&str], text: &str| {
            let text =
                json!({"backendNodeId": backend + 100, "nodeName": "#text", "nodeValue": text});
            element(backend, name, attributes, vec![text])
        };
        let root = element(
            1,
            "#document",
            &[],
            vec![
                said(2, "BUTTON", &[], "Reservar"),
                said(3, "BUTTON", &[], "Continuar"),
                said(4, "A", &["href", "/reservar"], "Reservar"),
                said(5, "A", &["href", "#"], "Book now"),
                said(6, "BUTTON", &[], "Sign in"),
                said(7, "DIV", &["role", "button"], "Confirmar pedido"),
                said(8, "LABEL", &[], "Enviar novidades"),
            ],
        );
        let dom = Dom::read(&root);
        let last = |backend| dom.element(backend).is_some_and(Element::is_last);

        assert!(last(2) && last(5) && last(7));
        for backend in [3, 4, 6, 8] {
            assert!(!last(backend), "{backend}");
        }
    }

    #[test]
    fn a_press_that_sends_is_told_from_one_that_does_not() {
        let text = json!({"backendNodeId": 90, "nodeName": "#text", "nodeValue": " Pagar  agora "});
        let button = |backend, attributes: &[&str]| element(backend, "BUTTON", attributes, vec![]);
        let root = element(
            1,
            "#document",
            &[],
            vec![
                element(
                    2,
                    "FORM",
                    &[],
                    vec![
                        button(3, &[]),
                        button(4, &["type", "button"]),
                        element(5, "INPUT", &["autocomplete", "cc-csc"], vec![]),
                    ],
                ),
                element(6, "BUTTON", &["type", "button"], vec![text]),
                button(7, &["aria-label", "Abrir menu"]),
            ],
        );
        let dom = Dom::read(&root);
        let sends = |backend| dom.element(backend).is_some_and(Element::sends);

        assert!(sends(3) && sends(6));
        assert!(!sends(4) && !sends(7));
        assert!(dom.element(3).is_some_and(Element::pays));
        assert_eq!(
            dom.element(6).map(Element::label).as_deref(),
            Some("Pagar agora")
        );
    }
}
