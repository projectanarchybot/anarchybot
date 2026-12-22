//! iCalendar text (RFC 5545) as a tree of components, read and written back. What is not looked at
//! is kept as it came, so that changing an event of a server loses nothing of it.

use std::fmt::Write;

/// Components inside one another: a calendar, an event and its alarm.
const DEEPEST: usize = 6;
const MOST_LINES: usize = 500_000;
/// Octets of a line, past which it is folded.
const FOLD: usize = 73;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Component {
    pub(crate) name: String,
    pub(crate) properties: Vec<Property>,
    pub(crate) inner: Vec<Component>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Property {
    pub(crate) name: String,
    /// As written, each after its `;`.
    pub(crate) parameters: String,
    /// As written, escapes and all.
    pub(crate) value: String,
}

impl Property {
    pub(crate) fn new(name: &str, value: impl Into<String>) -> Self {
        Self {
            name: name.to_owned(),
            parameters: String::new(),
            value: value.into(),
        }
    }

    /// One whose value is what a person wrote.
    pub(crate) fn text(name: &str, value: &str) -> Self {
        let escaped = value
            .replace('\\', "\\\\")
            .replace(';', "\\;")
            .replace(',', "\\,")
            .replace("\r\n", "\\n")
            .replace('\n', "\\n");
        Self::new(name, escaped)
    }

    pub(crate) fn parameter(&self, name: &str) -> Option<&str> {
        let mut quoted = false;
        self.parameters
            .split(|c| {
                quoted ^= c == '"';
                c == ';' && !quoted
            })
            .find_map(|parameter| {
                let (found, value) = parameter.split_once('=')?;
                found
                    .eq_ignore_ascii_case(name)
                    .then(|| value.trim_matches('"'))
            })
    }

    /// The value as a person reads it.
    pub(crate) fn read(&self) -> String {
        let mut read = String::with_capacity(self.value.len());
        let mut characters = self.value.chars();
        while let Some(character) = characters.next() {
            match character {
                '\\' => match characters.next() {
                    Some('n' | 'N') => read.push('\n'),
                    Some(other) => read.push(other),
                    None => {}
                },
                other => read.push(other),
            }
        }
        read
    }
}

impl Component {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    pub(crate) fn property(&self, name: &str) -> Option<&Property> {
        self.properties.iter().find(|one| one.name == name)
    }

    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        Some(self.property(name)?.value.as_str())
    }

    pub(crate) fn text(&self, name: &str) -> String {
        self.property(name).map(Property::read).unwrap_or_default()
    }

    /// Puts a property in the place of those of its name.
    pub(crate) fn set(&mut self, property: Property) {
        self.remove(&property.name);
        self.properties.push(property);
    }

    pub(crate) fn remove(&mut self, name: &str) {
        self.properties.retain(|one| one.name != name);
    }

    pub(crate) fn events(&self) -> impl Iterator<Item = &Component> {
        self.inner.iter().filter(|one| one.name == "VEVENT")
    }

    pub(crate) fn written(&self) -> String {
        let mut text = String::new();
        self.write(&mut text);
        text
    }

    fn write(&self, text: &mut String) {
        line(text, &format!("BEGIN:{}", self.name));
        for property in &self.properties {
            let Property {
                name,
                parameters,
                value,
            } = property;
            line(text, &format!("{name}{parameters}:{value}"));
        }
        for inner in &self.inner {
            inner.write(text);
        }
        line(text, &format!("END:{}", self.name));
    }
}

fn line(text: &mut String, mut rest: &str) {
    let mut room = FOLD;
    while rest.len() > room {
        let mut at = room;
        while !rest.is_char_boundary(at) {
            at -= 1;
        }
        // Writing to a string never fails.
        let _ = write!(text, "{}\r\n ", &rest[..at]);
        rest = &rest[at..];
        room = FOLD - 1;
    }
    let _ = write!(text, "{rest}\r\n");
}

/// The calendar in a text. `None` when it is not one.
pub(crate) fn parse(text: &str) -> Option<Component> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        match raw.strip_prefix([' ', '\t']) {
            Some(rest) => lines.last_mut()?.push_str(rest),
            None if raw.is_empty() => {}
            None => lines.push(raw.to_owned()),
        }
        if lines.len() > MOST_LINES {
            return None;
        }
    }
    let mut open = vec![Component::default()];
    for line in lines {
        let property = split(&line)?;
        match property.name.as_str() {
            "BEGIN" => {
                if open.len() > DEEPEST {
                    return None;
                }
                open.push(Component::new(&property.value.to_ascii_uppercase()));
            }
            "END" => {
                let closed = open.pop()?;
                if !closed.name.eq_ignore_ascii_case(&property.value) {
                    return None;
                }
                open.last_mut()?.inner.push(closed);
            }
            _ => open.last_mut()?.properties.push(property),
        }
    }
    let mut root = open.pop()?;
    let calendar = root.inner.pop()?;
    (open.is_empty() && calendar.name == "VCALENDAR").then_some(calendar)
}

/// A line in its parts: the value begins at the first `:` outside quotes.
fn split(line: &str) -> Option<Property> {
    let mut quoted = false;
    let colon = line.char_indices().find_map(|(at, c)| {
        quoted ^= c == '"';
        (c == ':' && !quoted).then_some(at)
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let (name, parameters) = head.split_at(head.find(';').unwrap_or(head.len()));
    Some(Property {
        name: name.to_ascii_uppercase(),
        parameters: parameters.to_owned(),
        value: value.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn what_is_read_is_written_back_folded_and_escaped() -> Result<()> {
        let mut calendar = Component::new("VCALENDAR");
        let mut event = Component::new("VEVENT");
        let title = "Almoço; com a Bia, no \\ centro\ne depois café".repeat(3);
        event.set(Property::text("SUMMARY", &title));
        let mut start = Property::new("DTSTART", "20270301T120000");
        start.parameters = ";TZID=\"America/Sao_Paulo\"".to_owned();
        event.set(start);
        calendar.inner.push(event);

        let written = calendar.written();
        let read = parse(&written).context("not read")?;

        assert!(written.split("\r\n").all(|line| line.len() <= 75));
        assert_eq!(read, calendar);
        let event = read.events().next().context("no event")?;
        assert_eq!(event.text("SUMMARY"), title);
        let zone = event
            .property("DTSTART")
            .and_then(|one| one.parameter("tzid"));
        assert_eq!(zone, Some("America/Sao_Paulo"));
        assert_eq!(parse("BEGIN:VEVENT\nEND:VCALENDAR"), None);
        assert_eq!(parse("<html>"), None);
        Ok(())
    }
}
