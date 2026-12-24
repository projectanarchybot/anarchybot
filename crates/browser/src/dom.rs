//! The tree of the page as the browser keeps it, read through the protocol and never through a
//! script of the page, so that a page cannot say that a field of password is not one.

use std::collections::HashMap;

use serde_json::Value;

use crate::{forbidden::RULES, hush::Known};

/// A button that says one of these sends something, whether or not it is in a form.
const SENDING_WORDS: &[&str] = &[
    "send",
    "submit",
    "apply",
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
/// The whole text of a button that only goes to the next step, looks for something or gets in or
/// out of a site. A form sent by any other is a last button.
const STEPS: &[&str] = &[
    "continuar",
    "continue",
    "próximo",
    "proximo",
    "next",
    "avançar",
    "avancar",
    "voltar",
    "back",
    "previous",
    "buscar",
    "search",
    "pesquisar",
    "procurar",
    "find",
    "filtrar",
    "filter",
    "aplicar filtro",
    "aplicar filtros",
    "apply filter",
    "apply filters",
    "entrar",
    "acessar",
    "login",
    "log in",
    "sign in",
    "fazer login",
    "sair",
    "logout",
    "log out",
    "sign out",
    "adicionar ao carrinho",
    "adicionar à sacola",
    "add to cart",
    "add to basket",
    "calcular",
    "calculate",
];
/// A field of a form that asks for one of these is of the person, not of a search.
const PERSON_WORDS: &[&str] = &[
    "name",
    "nome",
    "sobrenome",
    "email",
    "mail",
    "phone",
    "telefone",
    "celular",
    "whatsapp",
    "cpf",
    "address",
    "endereço",
    "endereco",
    "cep",
    "zip",
];
/// The names pages give to the field of a search.
const SEARCH_NAMES: &[&str] = &["q", "query", "search", "s", "busca", "pesquisa"];
/// Getting in and out of a site sends nothing of what the person decides.
const SIGNING_IN: &[&str] = &["sign in", "sign out", "sign-in", "sign-out", "log in"];
/// Longer than this is a text that happens to say one of the words.
const LONGEST_BUTTON: usize = 40;
/// The classes of the widgets that hold a proof of being human, and the words of their boxes.
const PROOF_WIDGETS: &[&str] = &["g-recaptcha", "h-captcha", "cf-turnstile", "captcha"];
const PROOF_NAMES: &[&str] = &["captcha", "turnstile"];
const PROOF_WORDS: &[&str] = &["not a robot", "não sou um robô"];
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
            let text = |key: &str| node[key].as_str().unwrap_or_default();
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
            let said = text("nodeValue").to_owned();
            dom.add(backend, text("nodeName"), attributes, said, parent);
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

    /// Adds one node of a tree told as a list, each after the one that holds it. One that names a
    /// holder not yet there hangs from nothing.
    pub(crate) fn add(
        &mut self,
        backend: i64,
        name: &str,
        attributes: HashMap<String, String>,
        text: String,
        parent: Option<usize>,
    ) {
        let index = self.nodes.len();
        let parent = parent.filter(|parent| *parent < index);
        self.nodes.push(Node {
            backend,
            name: name.to_ascii_uppercase(),
            attributes,
            text,
            parent,
            children: Vec::new(),
        });
        self.at.insert(backend, index);
        if let Some(parent) = parent {
            self.nodes[parent].children.push(index);
        }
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
        self.said()
            .unwrap_or_else(|| self.name().to_ascii_lowercase())
    }

    /// What it says of itself, when it says anything.
    pub(crate) fn said(self) -> Option<String> {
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
    }

    pub(crate) fn is_typed_in(self) -> bool {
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
        let has = |words: &[String]| words.iter().any(|word| described.contains(word));
        if has(&RULES.payment) {
            Some(Secret::Payment)
        } else if has(&RULES.secret) || has_word(&described, &RULES.alone) {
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

    /// Whether it is a control that sends the form it is in.
    pub(crate) fn submits(self) -> bool {
        let kind = self.attribute("type").map(str::to_ascii_lowercase);
        match self.name() {
            "BUTTON" => !matches!(kind.as_deref(), Some("button" | "reset")),
            "INPUT" => matches!(kind.as_deref(), Some("submit" | "image")),
            _ => false,
        }
    }

    /// What a person reads or hears of a button: not the names only the page uses.
    fn given_name(self) -> Option<String> {
        let own = |name| self.attribute(name).map(str::to_owned);
        let held = || {
            self.descendants()
                .find_map(|one| one.attribute("aria-label").or_else(|| one.attribute("alt")))
                .map(str::to_owned)
        };
        [
            own("aria-label"),
            Some(self.text()),
            own("value"),
            own("title"),
            own("alt"),
        ]
        .into_iter()
        .flatten()
        .find(|name| !name.trim().is_empty())
        .or_else(held)
    }

    /// What the person is asked to say yes to. A form with no button has no name to give.
    pub(crate) fn asked_as(self, known: &Known) -> String {
        let field = self.is_typed_in() && !self.submits();
        let name = (!field).then(|| self.given_name()).flatten();
        name.map_or_else(|| "OK".to_owned(), |name| cut(&known.scrub(&name)))
    }

    /// Whether sending this form only looks for something: it is not posted, and asks for
    /// nothing of the person. One that does not say how it is sent is often sent by a script, so
    /// it must also be told by its fields that it is a search.
    fn is_search(self, button: Option<Self>) -> bool {
        let method = button
            .and_then(|button| button.attribute("formmethod"))
            .or_else(|| self.attribute("method"))
            .map(str::to_ascii_lowercase);
        let any = |is: fn(Self) -> bool| {
            self.dom.elements().any(|field| {
                matches!(field.name(), "INPUT" | "SELECT" | "TEXTAREA")
                    && field.form().is_some_and(|form| form.index == self.index)
                    && is(field)
            })
        };
        match method.as_deref() {
            Some("post") => false,
            Some("dialog") => true,
            Some("get") => !any(Self::is_of_the_person),
            _ => {
                let named = self.attribute("role") == Some("search") || any(Self::is_for_searching);
                named && !any(Self::is_of_the_person)
            }
        }
    }

    fn is_for_searching(self) -> bool {
        let is = |name, words: &[&str]| {
            self.attribute(name)
                .is_some_and(|value| words.iter().any(|word| value.eq_ignore_ascii_case(word)))
        };
        is("type", &["search"]) || is("name", SEARCH_NAMES) || is("id", SEARCH_NAMES)
    }

    fn is_of_the_person(self) -> bool {
        let kind = self.attribute("type").map(str::to_ascii_lowercase);
        if matches!(kind.as_deref(), Some("hidden" | "submit" | "button")) {
            return false;
        }
        let filled_as = self.attribute("autocomplete").unwrap_or_default();
        let described = [
            self.attribute("name"),
            self.attribute("id"),
            self.attribute("aria-label"),
            self.labelled().as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
        self.name() == "TEXTAREA"
            || self.secret().is_some()
            || matches!(kind.as_deref(), Some("email" | "tel" | "password"))
            || !matches!(filled_as, "" | "on" | "off")
            || has_word(&described, PERSON_WORDS)
    }

    /// Whether a press sends a form, or says that it sends something.
    pub(crate) fn sends(self) -> bool {
        let control = self.control();
        let is_button = matches!(control.name(), "BUTTON" | "INPUT")
            || control.attribute("role") == Some("button");
        (control.submits() && control.form().is_some())
            || (is_button && has_word(&control.label().to_lowercase(), SENDING_WORDS))
    }

    /// Whether a press is the last of something: what sends a form and is no known step or
    /// search, or a button that says it sends, buys, books, signs or takes away. A link that
    /// goes somewhere only shows another page.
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
        let form = control.form().filter(|_| control.submits());
        let label = match form {
            Some(_) => control.given_name().unwrap_or_default(),
            None => control.whole_label(),
        }
        .to_lowercase();
        let words: Vec<_> = label
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        if STEPS.contains(&words.join(" ").as_str()) {
            return false;
        }
        let says = label.chars().count() <= LONGEST_BUTTON
            && !SIGNING_IN.iter().any(|one| label.contains(one))
            && (has_word(&label, SENDING_WORDS) || has_word(&label, BOOKING_WORDS));
        says || form.is_some_and(|form| !form.is_search(Some(control)))
    }

    /// The button a key would press in the form of this field, when it has one.
    fn default_button(self) -> Option<Self> {
        let form = self.form()?;
        // In the order of the document, one outside the form that names it included.
        let document = Element {
            dom: self.dom,
            index: 0,
        };
        document
            .descendants()
            .find(|one| one.submits() && one.form().is_some_and(|of| of.index == form.index))
    }

    /// What Enter on a field would press that is asked about: the button of its form, or the
    /// field itself where the form has none.
    pub(crate) fn last_by_enter(self) -> Option<Self> {
        let kind = self.attribute("type").map(str::to_ascii_lowercase);
        let field = match self.name() {
            "SELECT" => true,
            "INPUT" => !matches!(
                kind.as_deref(),
                Some("submit" | "image" | "button" | "reset" | "file")
            ),
            _ => false,
        };
        let form = self.form().filter(|_| field)?;
        match self.default_button() {
            Some(button) => button.is_last().then_some(button),
            None => (!form.is_search(None)).then_some(self),
        }
    }

    /// Whether what is sent from here is a payment.
    pub(crate) fn pays(self) -> bool {
        self.control().form().is_some_and(|form| {
            form.descendants()
                .any(|field| field.secret() == Some(Secret::Payment))
        })
    }

    /// Whether it is what a proof of being human is done with: a box or a field that names itself
    /// one, or that the widget of one holds. A button is none: forms are sent by buttons that
    /// carry such a name.
    pub(crate) fn is_proof_box(self) -> bool {
        let control = self.control();
        let kind = control.attribute("type").map(str::to_ascii_lowercase);
        let filled = matches!(control.name(), "INPUT" | "TEXTAREA" | "LABEL")
            && !matches!(
                kind.as_deref(),
                Some("submit" | "button" | "image" | "reset")
            );
        if !filled && self.attribute("role") != Some("checkbox") {
            return false;
        }
        let names = ["id", "name", "class", "aria-label"]
            .iter()
            .filter_map(|name| control.attribute(name))
            .map(str::to_ascii_lowercase)
            .any(|value| PROOF_NAMES.iter().any(|one| value.contains(one)));
        let held = self.and_ancestors().any(|one| {
            one.attribute("class").is_some_and(|classes| {
                classes
                    .split_whitespace()
                    .any(|class| PROOF_WIDGETS.contains(&class))
            })
        });
        let label = self.label().to_lowercase();
        names || held || PROOF_WORDS.iter().any(|words| label.contains(words))
    }

    pub(crate) fn is_within(self, other: Self) -> bool {
        self.and_ancestors().any(|one| one.index == other.index)
    }
}

fn cut(label: &str) -> String {
    label.chars().take(LONGEST_LABEL).collect()
}

fn has_word(text: &str, words: &[impl AsRef<str>]) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| words.iter().any(|one| one.as_ref() == word))
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use crate::hush::Hush;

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
    fn a_form_sent_by_what_is_no_known_step_is_a_last_button() {
        let said = |backend, attributes: &[&str], text: &str| {
            let text =
                json!({"backendNodeId": backend + 100, "nodeName": "#text", "nodeValue": text});
            element(backend, "BUTTON", attributes, vec![text])
        };
        let bare = |backend, attributes: &[&str]| element(backend, "BUTTON", attributes, vec![]);
        let field = |backend, attributes: &[&str]| element(backend, "INPUT", attributes, vec![]);
        let form =
            |backend, attributes: &[&str], children| element(backend, "FORM", attributes, children);
        let root = element(
            1,
            "#document",
            &[],
            vec![
                form(
                    2,
                    &["method", "POST"],
                    vec![
                        field(3, &["name", "room"]),
                        said(4, &[], "Quero este"),
                        bare(5, &["name", "search"]),
                        bare(6, &["aria-label", "Buscar"]),
                        bare(7, &["title", "Filtrar"]),
                        said(8, &[], "Continuar"),
                        said(9, &[], "Continuar e pagar"),
                        said(10, &[], "Quero continuar recebendo as novidades da pousada"),
                        said(11, &[], "Apply"),
                        said(12, &["type", "button"], "Quero este"),
                        said(13, &[], "Apply filters"),
                        said(14, &[], "Adicionar ao carrinho"),
                    ],
                ),
                form(
                    20,
                    &[],
                    vec![
                        field(21, &["name", "q"]),
                        said(22, &[], "Quero este"),
                        said(23, &[], "Reservar"),
                    ],
                ),
                form(
                    30,
                    &["method", "get"],
                    vec![field(31, &["type", "email"]), said(32, &[], "Quero este")],
                ),
                form(40, &["method", "post"], vec![field(41, &["name", "code"])]),
                form(50, &[], vec![field(51, &["type", "search"])]),
                form(
                    52,
                    &[],
                    vec![field(53, &["name", "room"]), said(54, &[], "Quero este")],
                ),
                form(
                    55,
                    &["method", "get"],
                    vec![field(56, &["name", "room"]), said(57, &[], "Quero este")],
                ),
                said(60, &[], "Quero este"),
            ],
        );
        let dom = Dom::read(&root);
        let of = |backend| dom.element(backend);

        for backend in [4, 5, 9, 10, 11, 23, 32, 54] {
            assert!(of(backend).is_some_and(Element::is_last), "{backend}");
        }
        for backend in [6, 7, 8, 12, 13, 14, 22, 57, 60] {
            assert!(!of(backend).is_some_and(Element::is_last), "{backend}");
        }
        let entered = |backend| {
            of(backend)
                .and_then(Element::last_by_enter)
                .map(Element::backend)
        };
        assert_eq!(entered(3), Some(4));
        assert_eq!(entered(41), Some(41));
        assert_eq!(entered(21), None);
        assert_eq!(entered(51), None);
        assert_eq!(
            of(5)
                .map(|one| one.asked_as(&Hush::default().known(&[])))
                .as_deref(),
            Some("OK")
        );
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
