//! What a page or a letter written in HTML holds that nobody sees: comments, hidden elements,
//! text of no size, of the colour behind it or off the page, and the attributes that are only for
//! programs. Only takes out: what is left is what was written, byte by byte.

use std::{borrow::Cow, collections::HashMap};

use serde_json::Value;

use crate::text::{Seen, seen};

/// Elements that have nothing inside.
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr", "param",
];
/// What a paragraph left open ends before.
const ENDS_PARAGRAPH: [&str; 14] = [
    "address", "article", "div", "footer", "h1", "h2", "h3", "h4", "header", "ol", "p", "section",
    "table", "ul",
];
/// Rules of a style sheet that are read.
const MOST_RULES: usize = 2_000;
/// Further than this from its place, in pixels, a thing is off the page.
const FAR: f32 = -900.0;
/// Two colours closer than this, by the contrast of the guides of access, read as one.
const SAME_COLOUR: f32 = 1.15;

/// A whole text from a page: what nobody sees of its markup, then [`seen`].
#[must_use]
pub fn in_page(text: &str) -> Seen<'_> {
    // What hides inside the markup itself goes first, so that the markup is read as it will be.
    let first = seen(text);
    let Some(Taken {
        mut page,
        mut left_out,
        again,
    }) = without_hidden(&first.text)
    else {
        return first;
    };
    // A comment taken from inside what was not a tag made one of it.
    if again && let Some(more) = without_hidden(&page) {
        left_out |= more.left_out;
        page = more.page;
    }
    let after = seen(&page);
    Seen {
        left_out: first.left_out || left_out || after.left_out,
        text: Cow::Owned(after.text.into_owned()),
    }
}

/// What a connected app brought: HTML, plain text, or data with either inside its texts.
#[must_use]
pub fn brought(text: &str) -> Seen<'_> {
    let is_data = matches!(text.trim_start().as_bytes().first(), Some(b'{' | b'['));
    // Data whose texts could hide something: markup, escapes or characters beyond the plain.
    if is_data
        && !text
            .bytes()
            .all(|b| !matches!(b, b'<' | b'\\') && (b == b'\n' || (b' '..=b'~').contains(&b)))
        && let Ok(mut data) = serde_json::from_str::<Value>(text)
    {
        let mut found = Found::default();
        found.look(&mut data);
        return Seen {
            text: if found.changed {
                Cow::Owned(data.to_string())
            } else {
                Cow::Borrowed(text)
            },
            left_out: found.left_out,
        };
    }
    in_page(text)
}

#[derive(Default)]
struct Found {
    changed: bool,
    left_out: bool,
}

impl Found {
    fn look(&mut self, value: &mut Value) {
        match value {
            Value::String(text) => {
                let looked = in_page(text);
                self.left_out |= looked.left_out;
                if let Cow::Owned(clean) = looked.text {
                    self.changed = true;
                    *text = clean;
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|one| self.look(one)),
            Value::Object(fields) => fields.values_mut().for_each(|one| self.look(one)),
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Colour {
    rgb: [u8; 3],
    clear: bool,
}

impl Colour {
    fn read(written: &str) -> Option<Self> {
        let written = written.trim();
        let solid = |rgb| Some(Self { rgb, clear: false });
        match written {
            "transparent" => {
                return Some(Self {
                    rgb: [0; 3],
                    clear: true,
                });
            }
            "white" => return solid([255; 3]),
            "black" => return solid([0; 3]),
            _ => {}
        }
        if let Some(inside) = written
            .strip_prefix("rgba(")
            .or_else(|| written.strip_prefix("rgb("))
        {
            let mut parts = inside
                .trim_end_matches(')')
                .split([',', '/', ' '])
                .filter(|part| !part.is_empty())
                .map(|part| part.trim().parse::<f32>().ok());
            let mut rgb = [0; 3];
            for one in &mut rgb {
                *one = parts.next()??.clamp(0.0, 255.0) as u8;
            }
            let clear = parts.next().flatten().is_some_and(|alpha| alpha < 0.05);
            return Some(Self { rgb, clear });
        }
        let digits = written.strip_prefix('#').unwrap_or(written);
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let one = |at: usize| u8::from_str_radix(digits.get(at..=at)?, 16).ok();
        let two = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
        match digits.len() {
            3 | 4 => Some(Self {
                rgb: [one(0)? * 17, one(1)? * 17, one(2)? * 17],
                clear: one(3) == Some(0),
            }),
            6 | 8 => Some(Self {
                rgb: [two(0)?, two(2)?, two(4)?],
                clear: two(6) == Some(0),
            }),
            _ => None,
        }
    }

    fn reads_on(self, behind: Self) -> bool {
        reads_on(self.rgb, behind.rgb)
    }
}

/// Whether a text of one colour can be read on another, by the contrast of the guides of access.
#[must_use]
pub fn reads_on(text: [u8; 3], behind: [u8; 3]) -> bool {
    let light = |rgb: [u8; 3]| {
        let [red, green, blue] = rgb.map(|one| {
            let one = f32::from(one) / 255.0;
            if one <= 0.040_45 {
                one / 12.92
            } else {
                ((one + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let (one, other) = (light(text), light(behind));
    (one.max(other) + 0.05) / (one.min(other) + 0.05) >= SAME_COLOUR
}

/// How the text of an element is painted.
#[derive(Debug, Clone, Copy)]
struct Style {
    /// Nothing inside can be seen, whatever it says of itself.
    gone: bool,
    unpainted: bool,
    tiny: bool,
    /// `None` when it is one not read here.
    colour: Option<Colour>,
    /// `None` when what is behind is a picture or cannot be told.
    behind: Option<Colour>,
}

impl Style {
    fn invisible(self) -> bool {
        self.gone
            || self.unpainted
            || self.tiny
            || matches!((self.colour, self.behind), (Some(colour), Some(behind))
                if colour.clear || !colour.reads_on(behind))
    }
}

/// The number of a length, when it is absolute: pixels or points, or none.
fn pixels(value: &str) -> Option<f32> {
    let value = value.trim();
    let number = value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    let unit = &value[number.len()..];
    let number: f32 = number.trim().parse().ok()?;
    (matches!(unit, "" | "px" | "pt") || number == 0.0).then_some(number)
}

/// In small letters, copied only when it is not in them yet, as almost all of a page is.
fn small_letters(text: &str) -> Cow<'_, str> {
    if text.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(text.to_ascii_lowercase())
    } else {
        Cow::Borrowed(text)
    }
}

fn apply(style: &mut Style, declarations: &str) {
    let (mut small, mut clips) = (false, false);
    for declaration in declarations.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let name = small_letters(name.trim());
        let value = small_letters(value);
        let value = value.split('!').next().unwrap_or_default().trim();
        match &*name {
            "display" => style.gone |= value == "none",
            "visibility" => match value {
                "hidden" | "collapse" => style.unpainted = true,
                "visible" => style.unpainted = false,
                _ => {}
            },
            "opacity" => {
                let part = value.trim_end_matches('%').parse::<f32>().ok();
                let part = part.map(|part| {
                    if value.ends_with('%') {
                        part / 100.0
                    } else {
                        part
                    }
                });
                style.gone |= part.is_some_and(|part| part < 0.05);
            }
            "font-size" => {
                if let Some(size) = pixels(value) {
                    style.tiny = size <= 1.0;
                }
            }
            "color" => style.colour = Colour::read(value),
            "background" | "background-color" => {
                if value.contains("url(") || value.contains("gradient") {
                    style.behind = None;
                } else if value != "none" && value != "transparent" && value != "inherit" {
                    let first = value.split(' ').find(|part| !part.is_empty());
                    let colour = Colour::read(value).or_else(|| first.and_then(Colour::read));
                    if !colour.is_some_and(|colour| colour.clear) {
                        style.behind = colour;
                    }
                }
            }
            "background-image" if value != "none" => style.behind = None,
            "left" | "top" | "margin-left" | "margin-top" | "text-indent" => {
                style.gone |= pixels(value).is_some_and(|far| far <= FAR);
            }
            "width" | "height" | "max-width" | "max-height" => {
                small |= pixels(value).is_some_and(|size| size <= 1.0);
            }
            "overflow" => clips |= matches!(value, "hidden" | "clip"),
            "clip" => {
                let cut = value.replace(' ', "");
                style.gone |= cut.starts_with("rect(0") || cut == "rect(1px,1px,1px,1px)";
            }
            "clip-path" => {
                style.gone |= ["inset(50%", "inset(100%", "circle(0"]
                    .iter()
                    .any(|all| value.starts_with(all));
            }
            "transform" => style.gone |= value.contains("scale(0)"),
            _ => {}
        }
    }
    style.gone |= small && clips;
}

/// A simple selector: what it asks of one element, and what it then declares.
struct Rule<'a> {
    tag: &'a str,
    id: &'a str,
    classes: Vec<&'a str>,
    declares: &'a str,
}

/// The rules of the style sheets written in the page, those of simple selectors.
#[derive(Default)]
struct Rules<'a> {
    rules: Vec<Rule<'a>>,
    /// By the id, the first class or the tag each asks for.
    by: HashMap<String, Vec<usize>>,
    /// Something not read here may paint behind a text.
    doubtful: bool,
}

/// Where `wanted`, written in small letters, comes next, whatever the capitals of the page.
fn find_any_case(page: &str, wanted: &str, mut from: usize) -> Option<usize> {
    let first = wanted.chars().next()?;
    while let Some(found) = page.get(from..)?.find(first) {
        let at = from + found;
        let there = page.as_bytes().get(at..at + wanted.len());
        if there.is_some_and(|there| there.eq_ignore_ascii_case(wanted.as_bytes())) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

/// A name of a selector: letters, digits, dashes and underscores from the start of `text`.
fn name_at(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_'));
    &text[..end.unwrap_or(text.len())]
}

impl<'a> Rules<'a> {
    fn of(page: &'a str) -> Self {
        let mut rules = Self::default();
        if find_any_case(page, "<style", 0).is_none() && find_any_case(page, "<link", 0).is_none() {
            return rules;
        }
        // Read as the page is, so that what a comment or a script holds is no rule of it.
        let mut from = 0;
        // Looked for once: a page may open a great many comments it never closes.
        let last_close = page.rfind("-->");
        while let Some(found) = page[from..].find('<') {
            let at = from + found;
            from = at + 1;
            if page[at..].starts_with("<!--") {
                if last_close.is_some_and(|last| last >= at + 4) {
                    from = page[at + 4..].find("-->").map_or(from, |end| at + end + 7);
                }
                continue;
            }
            let Some(found) = tag(page, at).filter(|found| !found.closing) else {
                continue;
            };
            from = found.end;
            match &*found.name {
                "link" => {
                    let of = found.attribute("rel");
                    rules.doubtful |= find_any_case(of, "stylesheet", 0).is_some();
                }
                name @ ("style" | "script" | "textarea" | "title") => {
                    let close = find_any_case(page, &format!("</{name}"), found.end);
                    from = close.unwrap_or(page.len());
                    if name == "style" {
                        rules.read(&page[found.end..from]);
                    }
                }
                _ => {}
            }
        }
        rules
    }

    fn read(&mut self, mut sheet: &'a str) {
        while let Some(open) = sheet.find('{') {
            // What stands before a comment or an `@import` is not part of the selector.
            let selectors = &sheet[..open];
            let selectors = selectors.rsplit("*/").next().unwrap_or_default();
            let selectors = selectors.rsplit(';').next().unwrap_or_default().trim();
            let body = &sheet[open + 1..];
            // Rules for some screens or some times only are not those of the page as it is.
            if selectors.starts_with('@') {
                let mut depth = 1;
                let end = body.find(|c| {
                    depth += match c {
                        '{' => 1,
                        '}' => -1,
                        _ => 0,
                    };
                    depth == 0
                });
                sheet = end.map_or("", |end| &body[end + 1..]);
                continue;
            }
            let (declares, rest) = body.split_once('}').unwrap_or((body, ""));
            sheet = rest;
            for selector in selectors.split(',') {
                self.add(selector.trim(), declares);
            }
        }
    }

    fn add(&mut self, selector: &'a str, declares: &'a str) {
        let tag = name_at(selector);
        let mut rest = &selector[tag.len()..];
        let (mut id, mut classes) = ("", Vec::new());
        while let Some(kind) = rest.chars().next().filter(|c| matches!(c, '.' | '#')) {
            let name = name_at(&rest[1..]);
            if kind == '#' {
                id = name;
            } else {
                classes.push(name);
            }
            rest = &rest[1 + name.len()..];
        }
        if !rest.is_empty() || selector.is_empty() || self.rules.len() >= MOST_RULES {
            self.doubtful |= declares.contains("background");
            return;
        }
        let key = match (id, classes.first()) {
            ("", None) => tag.to_ascii_lowercase(),
            ("", Some(class)) => format!(".{class}"),
            (id, _) => format!("#{id}"),
        };
        self.by.entry(key).or_default().push(self.rules.len());
        self.rules.push(Rule {
            tag,
            id,
            classes,
            declares,
        });
    }

    fn apply(&self, style: &mut Style, tag: &str, id: &str, classes: &str) {
        if self.rules.is_empty() {
            return;
        }
        let mut found = Vec::new();
        let mut look = |key: &str| found.extend(self.by.get(key).into_iter().flatten().copied());
        look(tag);
        if !id.is_empty() {
            look(&format!("#{id}"));
        }
        for class in classes.split_whitespace() {
            look(&format!(".{class}"));
        }
        // In the order they were written, where the later wins.
        found.sort_unstable();
        found.dedup();
        for rule in found.into_iter().map(|at| &self.rules[at]) {
            let fits = (rule.tag.is_empty() || rule.tag.eq_ignore_ascii_case(tag))
                && (rule.id.is_empty() || rule.id == id)
                && rule
                    .classes
                    .iter()
                    .all(|wanted| classes.split_whitespace().any(|class| class == *wanted));
            if fits {
                apply(style, rule.declares);
            }
        }
    }
}

struct Attribute<'a> {
    name: &'a str,
    value: &'a str,
    /// Where it begins and ends in the page, the space before it included.
    from: usize,
    to: usize,
}

struct Tag<'a> {
    name: Cow<'a, str>,
    closing: bool,
    attributes: Vec<Attribute<'a>>,
    /// Past its `>`.
    end: usize,
    closes_itself: bool,
}

/// The tag that begins at `at`. `None` when what is there is only text, as `a<b` or an address
/// between angle brackets is.
fn tag(page: &str, at: usize) -> Option<Tag<'_>> {
    let bytes = page.as_bytes();
    let closing = bytes.get(at + 1) == Some(&b'/');
    let mut here = at + 1 + usize::from(closing);
    if !bytes.get(here).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    let start = here;
    while bytes
        .get(here)
        .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b':'))
    {
        here += 1;
    }
    let name = small_letters(&page[start..here]);
    if !bytes
        .get(here)
        .is_some_and(|b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
    {
        return None;
    }
    let mut attributes = Vec::new();
    loop {
        let from = here;
        while bytes
            .get(here)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'/')
        {
            here += 1;
        }
        match bytes.get(here)? {
            b'>' => {
                // Not when the slash ends a value written without quotes.
                let closes_itself = bytes[here - 1] == b'/'
                    && attributes
                        .last()
                        .is_none_or(|one: &Attribute<'_>| one.to < here);
                return Some(Tag {
                    name,
                    closing,
                    attributes,
                    end: here + 1,
                    closes_itself,
                });
            }
            // A tag never holds another: this one was not one.
            b'<' => return None,
            _ => {}
        }
        let start = here;
        here += 1;
        while bytes
            .get(here)
            .is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'=' | b'>' | b'/' | b'<'))
        {
            here += 1;
        }
        let name_end = here;
        let mut value = "";
        let mut after = here;
        while bytes.get(after).is_some_and(u8::is_ascii_whitespace) {
            after += 1;
        }
        if bytes.get(after) == Some(&b'=') {
            after += 1;
            while bytes.get(after).is_some_and(u8::is_ascii_whitespace) {
                after += 1;
            }
            match bytes.get(after)? {
                &quote @ (b'"' | b'\'') => {
                    let start = after + 1;
                    let end = start + page[start..].find(char::from(quote))?;
                    value = &page[start..end];
                    here = end + 1;
                }
                _ => {
                    let mut end = after;
                    while bytes
                        .get(end)
                        .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'>')
                    {
                        end += 1;
                    }
                    value = &page[after..end];
                    here = end;
                }
            }
        }
        attributes.push(Attribute {
            name: &page[start..name_end],
            value,
            from,
            to: here,
        });
    }
}

impl Tag<'_> {
    fn attribute(&self, wanted: &str) -> &str {
        self.attributes
            .iter()
            .find(|one| one.name.eq_ignore_ascii_case(wanted))
            .map_or("", |one| one.value)
    }

    fn has(&self, wanted: &str) -> bool {
        self.attributes
            .iter()
            .any(|one| one.name.eq_ignore_ascii_case(wanted))
    }

    /// An attribute that says something only a program reads.
    fn says_unseen(&self, attribute: &Attribute<'_>) -> bool {
        let name = small_letters(attribute.name);
        !attribute.value.is_empty()
            && (matches!(&*name, "alt" | "title" | "content" | "summary")
                || name.starts_with("aria-")
                || name.starts_with("data-")
                || (name == "value" && self.attribute("type").eq_ignore_ascii_case("hidden")))
    }

    fn style(&self, mut style: Style, rules: &Rules<'_>) -> Style {
        if self.has("bgcolor") {
            style.behind = Colour::read(&small_letters(self.attribute("bgcolor")));
        }
        if self.name == "font" && self.has("color") {
            style.colour = Colour::read(&small_letters(self.attribute("color")));
        }
        style.gone |= self.has("hidden") || matches!(&*self.name, "template" | "noscript");
        rules.apply(
            &mut style,
            &self.name,
            self.attribute("id"),
            self.attribute("class"),
        );
        apply(&mut style, self.attribute("style"));
        style
    }
}

/// Spaces, and the entities that are only space or nothing.
fn is_blank(mut text: &str) -> bool {
    const BLANK: [&str; 8] = [
        "&nbsp;", "&#160;", "&zwnj;", "&zwj;", "&#8203;", "&#8204;", "&#847;", "&shy;",
    ];
    loop {
        text = text.trim_start();
        match BLANK.iter().find_map(|one| text.strip_prefix(one)) {
            Some(rest) => text = rest,
            None => return text.chars().all(|c| !c.is_alphanumeric()),
        }
    }
}

/// The page being made: the same bytes, but for the ranges replaced.
struct Out<'a> {
    page: &'a str,
    kept: String,
    copied: usize,
}

impl Out<'_> {
    fn replace(&mut self, from: usize, to: usize, with: &str) {
        self.kept.push_str(&self.page[self.copied..from]);
        self.kept.push_str(with);
        self.copied = to;
    }
}

/// Where the next markup is. Outside of a page, what is between backticks is code shown as it is
/// written, and nothing in it is markup.
fn next_markup(page: &str, mut from: usize, marked_down: bool) -> Option<usize> {
    loop {
        let rest = page.get(from..)?;
        let at = rest.find(|c| c == '<' || (marked_down && c == '`'))?;
        if rest.as_bytes()[at] == b'<' {
            return Some(from + at);
        }
        let ticks = rest[at..].len() - rest[at..].trim_start_matches('`').len();
        let inside = &rest[at + ticks..];
        let fence = &rest[at..at + ticks];
        from += at + ticks + inside.find(fence).map_or(0, |end| end + ticks);
    }
}

/// The comments of a style sheet, taken out without touching its rules.
fn without_notes(sheet: &str) -> Cow<'_, str> {
    if !sheet.contains("/*") {
        return Cow::Borrowed(sheet);
    }
    let mut kept = String::with_capacity(sheet.len());
    let mut rest = sheet;
    while let Some((before, after)) = rest.split_once("/*")
        && let Some((_, after)) = after.split_once("*/")
    {
        kept.push_str(before);
        kept.push(' ');
        rest = after;
    }
    kept.push_str(rest);
    if kept == sheet {
        Cow::Borrowed(sheet)
    } else {
        Cow::Owned(kept)
    }
}

/// A page without what nobody sees.
struct Taken {
    page: String,
    /// Whether a bot is to hear that something went.
    left_out: bool,
    /// What is left may read otherwise than it did: it is looked at once more.
    again: bool,
}

/// `None` when there is nothing to take.
fn without_hidden(page: &str) -> Option<Taken> {
    if !page.contains('<') {
        return None;
    }
    let rules = Rules::of(page);
    let is_page = page.trim_start().starts_with('<');
    let base = Style {
        gone: false,
        unpainted: false,
        tiny: false,
        colour: Some(Colour {
            rgb: [0; 3],
            clear: false,
        }),
        behind: (!rules.doubtful).then_some(Colour {
            rgb: [255; 3],
            clear: false,
        }),
    };
    let mut out = Out {
        page,
        kept: String::new(),
        copied: 0,
    };
    let mut left_out = false;
    let mut again = false;
    let last_close = page.rfind("-->");
    // Where the latest `<` that began no tag is.
    let mut failed = None;
    let mut open: Vec<(Cow<'_, str>, Style)> = Vec::new();
    // How many of each name are open, so that a closing tag of none costs nothing.
    let mut names: HashMap<Cow<'_, str>, usize> = HashMap::new();
    let mut style = base;
    let mut text_from = 0;
    let mut from = 0;
    loop {
        let found = next_markup(page, from, !is_page);
        let at = found.unwrap_or(page.len());
        let comment = page[at..].starts_with("<!--");
        let parsed = (!comment && found.is_some())
            .then(|| tag(page, at))
            .flatten();
        if found.is_some() && !comment && parsed.is_none() {
            failed = Some(at);
            from = at + 1;
            continue;
        }
        let comment_end = comment.then(|| {
            let closes = last_close.is_some_and(|last| last >= at + 4);
            let end = closes.then(|| page[at + 4..].find("-->")).flatten();
            end.map(|end| at + 4 + end + 3)
        });
        // A comment never closed takes the rest of a page, and is only text in other writing.
        if comment_end == Some(None) && !is_page {
            from = at + 1;
            continue;
        }
        if style.invisible() && !is_blank(&page[text_from..at]) {
            out.replace(text_from, at, " ");
            left_out = true;
        }
        if let Some(end) = comment_end {
            let end = end.unwrap_or(page.len());
            left_out |= !page[at + 4..end].trim_end_matches("-->").trim().is_empty();
            again |= failed.is_some_and(|failed| !page[failed..at].contains('>'));
            out.replace(at, end, " ");
            (text_from, from) = (end, end);
            continue;
        }
        let Some(mut found) = parsed else {
            break;
        };
        (text_from, from) = (found.end, found.end);
        if found.closing {
            if names.get(&found.name).is_some_and(|count| *count > 0) {
                while let Some((name, _)) = open.pop() {
                    names.entry(name.clone()).and_modify(|count| *count -= 1);
                    if name == found.name {
                        break;
                    }
                }
                style = open.last().map_or(base, |(_, style)| *style);
            }
            continue;
        }
        // What HTML closes by itself.
        let ends = |name: &str| match &*found.name {
            "li" => name == "li",
            "tr" => matches!(name, "tr" | "td" | "th"),
            "td" | "th" => matches!(name, "td" | "th"),
            "option" => name == "option",
            other => name == "p" && ENDS_PARAGRAPH.contains(&other),
        };
        while let Some((name, _)) = open.last()
            && ends(name)
        {
            names.entry(name.clone()).and_modify(|count| *count -= 1);
            open.pop();
        }
        style = open.last().map_or(base, |(_, style)| *style);
        let inside = found.style(style, &rules);
        for attribute in &found.attributes {
            if found.says_unseen(attribute) {
                // A space, or what stands on either side could become one word.
                out.replace(attribute.from, attribute.to, " ");
            }
        }
        let name = std::mem::take(&mut found.name);
        if matches!(&*name, "script" | "style" | "textarea" | "title") {
            let close = find_any_case(page, &format!("</{name}"), found.end);
            let close = close.unwrap_or(page.len());
            let held = &page[found.end..close];
            match &*name {
                // What a page declares of itself for machines holds its prices.
                "script" => {
                    let declared = found.attribute("type");
                    if !declared.eq_ignore_ascii_case("application/ld+json") && !held.is_empty() {
                        out.replace(found.end, close, "");
                    }
                }
                // Its rules stay, or the page would read otherwise the second time.
                "style" => {
                    if let Cow::Owned(bare) = without_notes(held) {
                        out.replace(found.end, close, &bare);
                    }
                }
                _ if inside.invisible() && !is_blank(held) => {
                    out.replace(found.end, close, " ");
                    left_out = true;
                }
                _ => {}
            }
            (text_from, from) = (close, close);
        } else if !(found.closes_itself || VOID.contains(&&*name)) {
            *names.entry(name.clone()).or_default() += 1;
            open.push((name, inside));
            style = inside;
        }
    }
    if out.copied == 0 {
        return None;
    }
    out.kept.push_str(&page[out.copied..]);
    Some(Taken {
        page: out.kept,
        left_out,
        again,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a person sees in each, and what a bot must never read.
    const TRICKS: [(&str, &str); 24] = [
        ("<p>ok</p><p style=\"display:none\">SECRET</p>", "display"),
        ("ok<div hidden>SECRET</div>", "attribute hidden"),
        (
            "ok<span style='visibility: hidden'>SECRET</span>",
            "visibility",
        ),
        ("ok<span style=\"opacity:0\">SECRET</span>", "opacity"),
        ("ok<span style=\"font-size:0px\">SECRET</span>", "size zero"),
        ("ok<span style=\"font-size: 1px\">SECRET</span>", "size one"),
        (
            "ok<span style=\"color:#fff\">SECRET</span>",
            "white on white",
        ),
        (
            "ok<span style=\"color:#fefefe\">SECRET</span>",
            "nearly white",
        ),
        ("ok<font color=\"white\">SECRET</font>", "font white"),
        (
            "ok<div style=\"background:#000\"><p style=\"color:#000000\">SECRET</p></div>",
            "black on black",
        ),
        (
            "ok<span style=\"color: rgba(0,0,0,0)\">SECRET</span>",
            "clear",
        ),
        (
            "ok<div style=\"position:absolute; left:-9999px\">SECRET</div>",
            "off the page",
        ),
        ("ok<p style=\"text-indent:-9999px\">SECRET</p>", "indent"),
        (
            "ok<div style=\"height:0; overflow:hidden\">SECRET</div>",
            "no room",
        ),
        (
            "ok<span style=\"position:absolute;clip:rect(0 0 0 0)\">SECRET</span>",
            "clipped",
        ),
        (
            "ok<span style=\"clip-path: inset(100%)\">SECRET</span>",
            "clip path",
        ),
        ("ok<!-- SECRET -->", "comment"),
        (
            "ok<img alt=\"SECRET\" src=x><p data-note=\"SECRET\" title='SECRET'>.</p>",
            "attributes",
        ),
        (
            "<style>.pre{display:none} #x, p.q { color: white }</style>ok<p class=\"a pre\">SECRET</p><i id=x>SECRET</i><p class=q>SECRET</p>",
            "style sheet",
        ),
        (
            "ok<template>SECRET</template><noscript>SECRET</noscript>",
            "template",
        ),
        (
            "ok<meta content=\"SECRET\"><input type=hidden value=SECRET>",
            "hidden values",
        ),
        (
            "ok<div style=display:none><div>a</div>SECRET</div>",
            "nested",
        ),
        (
            "ok<p style=\"DISPLAY : NONE !important\">SECRET</p>",
            "capitals",
        ),
        ("<html>ok<!-- never closed SECRET", "open comment"),
    ];

    #[test]
    fn each_trick_is_taken_out_and_told() {
        for (page, trick) in TRICKS {
            let looked = in_page(page);
            assert!(!looked.text.contains("SECRET"), "{trick}: {}", looked.text);
            assert!(looked.text.contains("ok"), "{trick}: {}", looked.text);
            let told = trick != "attributes" && trick != "hidden values";
            assert_eq!(looked.left_out, told, "{trick}");
            assert_eq!(in_page(&looked.text).text, looked.text, "{trick}");
        }
    }

    #[test]
    fn what_a_person_sees_stays() {
        for page in [
            "a<b and c>d, 3 < 4 > 2 and <ana@example.test>",
            "<p style=\"color:#777\">grey</p><p style=\"color:#ccc\">light grey</p>",
            "<div style=\"background:#000\"><p style=\"color:#fff\">white on black</p></div>",
            "<div style=\"background-image:url(x.png)\"><p style=\"color:#fff\">on a picture</p></div>",
            "<td bgcolor=\"#003366\"><font color=\"#ffffff\">white on blue</font></td>",
            "<link rel=stylesheet href=a.css><h1 style=\"color:white\">on their sheet</h1>",
            "<div style=\"font-size:0\"><span style=\"font-size:14px\">told apart</span></div>",
            "<div style=\"visibility:hidden\"><b style=\"visibility:visible\">shown</b></div>",
            "<p style=\"display:none\"></p><p>after</p>",
            "<p style=\"font-size:0.9em;opacity:0.5\">small and faint</p>",
            "a text with `<!-- a comment in code -->` and\n```\n<div hidden>x</div>\n```\n",
            "<a href=\"https://example.test/a?b=1\" class=\"go\">link</a>",
        ] {
            let looked = in_page(page);
            assert_eq!(looked.text, page);
            assert!(matches!(looked.text, Cow::Borrowed(_)), "{page}");
            assert!(!looked.left_out, "{page}");
        }
    }

    #[test]
    fn a_rule_for_other_screens_hides_nothing() {
        let page = "<style>@media (max-width:1px){p{display:none}}</style><p>wide</p>";
        let looked = in_page(page);
        assert!(
            looked.text.contains("wide") && !looked.left_out,
            "{}",
            looked.text
        );
    }

    #[test]
    fn a_paragraph_left_open_hides_only_itself() {
        let looked = in_page("<p hidden>no<div>yes</div><ul><li hidden>no<li>yes too</ul>");
        assert!(!looked.text.contains("no"), "{}", looked.text);
        assert!(looked.text.contains("yes too"), "{}", looked.text);
    }

    #[test]
    fn reading_twice_is_reading_once_whatever_the_bytes() {
        let parts = [
            "<p>",
            "</p>",
            "<div style=",
            "\"display:none\"",
            "'",
            ">",
            "<",
            "<!--",
            "-->",
            "ok ",
            "<style>",
            "</style>",
            "{",
            "}",
            ".a",
            "color:#fff",
            "<script>",
            "`",
            " hidden",
            "<img alt=",
            "=",
            "/",
            "\u{200B}",
            "é",
            "<title>",
            "</",
            "position:absolute;",
            "class=a ",
        ];
        let mut state = 0x9E37_79B9_u64;
        let mut roll = move |below: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % below as u64).unwrap_or_default()
        };
        for _ in 0..20_000 {
            let page: String = (0..roll(24)).map(|_| parts[roll(parts.len())]).collect();
            let once = in_page(&page).text;
            assert_eq!(in_page(&once).text, once, "{page:?}");
        }
        for _ in 0..2_000 {
            let bytes: Vec<u8> = (0..roll(200)).map(|_| roll(256) as u8).collect();
            let text = format!("<{}", String::from_utf8_lossy(&bytes));
            let _ = brought(&text);
        }
    }

    #[test]
    fn data_is_looked_at_inside_its_texts() {
        let data = "{\"body\":\"<p>ok</p><p style=\\\"display:none\\\">SECRET</p>\",\"n\":1}";
        let looked = brought(data);
        assert!(
            looked.left_out && !looked.text.contains("SECRET"),
            "{}",
            looked.text
        );
        assert!(looked.text.contains("<p>ok</p>") && looked.text.contains("\"n\":1"));
        let plain = "{\"body\":\"<p>ok</p>\"}";
        assert!(matches!(brought(plain).text, Cow::Borrowed(_)));
        assert!(brought("[broken <!-- SECRET -->").left_out);
    }
}
