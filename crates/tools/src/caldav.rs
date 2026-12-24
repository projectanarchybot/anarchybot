//! What a calendar server is asked, as CalDAV (RFC 4791) says, and the reading of its answers.
//! An answer is XML from outside: no document type, no entity of its own, and no deeper nor
//! bigger than a calendar needs.

use quick_xml::{
    Reader,
    escape::escape,
    events::{BytesStart, Event},
};

use crate::{Address, FetchError, Fetcher, Login, fetch::Fetched};

const DEEPEST: usize = 24;
const MOST_NODES: usize = 200_000;
/// Objects asked for at once.
const AT_ONCE: usize = 50;
const NAMESPACES: &str = r#"xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/""#;

/// A calendar of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DavCollection {
    pub address: Address,
    pub name: String,
}

/// One object of a calendar, as the server names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DavResource {
    pub href: String,
    pub etag: String,
    /// Empty when only the etag was asked for.
    pub data: String,
}

/// A calendar server, signed in to.
#[derive(Debug, Clone, Copy)]
pub struct Dav<'a> {
    pub fetcher: &'a Fetcher,
    pub login: Login<'a>,
}

#[derive(Debug, Default)]
pub(crate) struct Node {
    name: String,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn new(start: &BytesStart) -> Self {
        let name = start.local_name().into_inner().to_owned();
        // Which kind a set of components holds is said in an attribute, taken as its text.
        let text = match name.as_str() {
            "comp" => start.try_get_attribute("name").ok().flatten(),
            _ => None,
        };
        Self {
            text: text.map(|name| name.value.into_owned()).unwrap_or_default(),
            name,
            children: Vec::new(),
        }
    }

    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|child| child.name == name)
    }

    /// The first of this name anywhere below.
    pub(crate) fn find(&self, name: &str) -> Option<&Node> {
        self.child(name)
            .or_else(|| self.children.iter().find_map(|child| child.find(name)))
    }

    /// The children of this name.
    pub(crate) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |child| child.name == name)
    }

    /// Every `response` of a multistatus.
    fn responses(&self) -> impl Iterator<Item = &Node> {
        let multistatus = self.child("multistatus");
        let children = multistatus.map(|node| node.children.as_slice());
        children
            .unwrap_or_default()
            .iter()
            .filter(|child| child.name == "response")
    }

    pub(crate) fn text_of(&self, name: &str) -> Option<&str> {
        Some(self.find(name)?.text.trim()).filter(|text| !text.is_empty())
    }

    /// The address written inside the property of this name.
    fn href_of(&self, name: &str) -> Option<&str> {
        self.find(name)?.text_of("href")
    }
}

pub(crate) fn parse(text: &str) -> Option<Node> {
    let mut reader = Reader::from_str(text);
    let mut open = vec![Node::default()];
    let mut nodes = 0;
    loop {
        let event = reader.read_event().ok()?;
        if matches!(event, Event::Start(_) | Event::Empty(_)) {
            nodes += 1;
        }
        match event {
            Event::Start(start) => {
                if open.len() > DEEPEST || nodes > MOST_NODES {
                    return None;
                }
                open.push(Node::new(&start));
            }
            Event::Empty(start) => {
                if nodes > MOST_NODES {
                    return None;
                }
                open.last_mut()?.children.push(Node::new(&start));
            }
            Event::End(_) => {
                let node = open.pop()?;
                open.last_mut()?.children.push(node);
            }
            Event::Text(text) => open.last_mut()?.text.push_str(&text.xml10_content()),
            Event::CData(data) => open.last_mut()?.text.push_str(&data.xml10_content()),
            Event::GeneralRef(entity) => {
                let found = match entity.resolve_char_ref().ok()? {
                    Some(found) => found,
                    None => match entity.xml10_content().as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        _ => return None,
                    },
                };
                open.last_mut()?.text.push(found);
            }
            Event::DocType(_) => return None,
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
        }
    }
    let root = open.pop()?;
    open.is_empty().then_some(root)
}

impl Dav<'_> {
    async fn ask(
        &self,
        method: &str,
        address: &Address,
        depth: &str,
        body: &str,
    ) -> Result<(Node, Address), FetchError> {
        let headers = [
            ("content-type", "application/xml; charset=utf-8"),
            ("depth", depth),
        ];
        let answer = self
            .fetcher
            .send(method, address, &headers, body, Some(self.login))
            .await?;
        if answer.status != 207 {
            return Err(FetchError::Unreadable);
        }
        let parsed = parse(&answer.body).ok_or(FetchError::Unreadable)?;
        Ok((parsed, answer.address))
    }

    async fn properties(
        &self,
        address: &Address,
        depth: &str,
    ) -> Result<(Node, Address), FetchError> {
        let body = format!(
            "<d:propfind {NAMESPACES}><d:prop><d:resourcetype/><d:displayname/>\
             <d:current-user-principal/><c:calendar-home-set/>\
             <c:supported-calendar-component-set/></d:prop></d:propfind>"
        );
        self.ask("PROPFIND", address, depth, &body).await
    }

    /// The calendars at an address: itself when it is one, or those of the account it leads to.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer, refuses the sign-in or shows no calendar.
    pub async fn discover(&self, address: &Address) -> Result<Vec<DavCollection>, FetchError> {
        let found = self.properties(address, "0").await;
        // A server that keeps CalDAV elsewhere says so at a well known place.
        let (mut answer, mut at) = match found {
            Ok(found) => found,
            Err(FetchError::Unreadable | FetchError::Unreachable) if address.path() == "/" => {
                let known = address.resolve("/.well-known/caldav");
                self.properties(&known.ok_or(FetchError::Unreadable)?, "0")
                    .await?
            }
            Err(error) => return Err(error),
        };
        if answer.responses().next().is_some_and(is_calendar) {
            return Ok(collections(&answer, &at));
        }
        if answer.href_of("calendar-home-set").is_none() {
            let principal = answer.href_of("current-user-principal");
            let principal = principal.and_then(|href| at.resolve(href));
            let principal = principal.ok_or(FetchError::Unreadable)?;
            (answer, at) = self.properties(&principal, "0").await?;
        }
        let home = answer.href_of("calendar-home-set");
        let home = home.and_then(|href| at.resolve(href));
        let (answer, at) = self
            .properties(&home.ok_or(FetchError::Unreadable)?, "1")
            .await?;
        let found = collections(&answer, &at);
        if found.is_empty() {
            return Err(FetchError::Unreadable);
        }
        Ok(found)
    }

    /// What the server says the whole calendar is at, when it says: the same means nothing in it
    /// changed.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer as it should.
    pub async fn mark(&self, collection: &Address) -> Result<Option<String>, FetchError> {
        let body = format!(
            "<d:propfind {NAMESPACES}><d:prop><cs:getctag/><d:sync-token/></d:prop></d:propfind>"
        );
        let (answer, _) = self.ask("PROPFIND", collection, "0", &body).await?;
        let mark = answer.text_of("getctag");
        Ok(mark.or(answer.text_of("sync-token")).map(str::to_owned))
    }

    /// The etags of the events that happen between two instants, as `YYYYMMDDTHHMMSSZ`.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer as it should.
    pub async fn etags(
        &self,
        collection: &Address,
        from: &str,
        to: &str,
    ) -> Result<Vec<DavResource>, FetchError> {
        let body = format!(
            "<c:calendar-query {NAMESPACES}><d:prop><d:getetag/></d:prop><c:filter>\
             <c:comp-filter name=\"VCALENDAR\"><c:comp-filter name=\"VEVENT\">\
             <c:time-range start=\"{from}\" end=\"{to}\"/>\
             </c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"
        );
        let (answer, _) = self.ask("REPORT", collection, "1", &body).await?;
        Ok(resources(&answer))
    }

    /// The objects of these names.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer as it should.
    pub async fn read(
        &self,
        collection: &Address,
        hrefs: &[String],
    ) -> Result<Vec<DavResource>, FetchError> {
        let mut read = Vec::with_capacity(hrefs.len());
        for some in hrefs.chunks(AT_ONCE) {
            let named: String = some
                .iter()
                .map(|href| format!("<d:href>{}</d:href>", escape(href.as_str())))
                .collect();
            let body = format!(
                "<c:calendar-multiget {NAMESPACES}><d:prop><d:getetag/><c:calendar-data/></d:prop>\
                 {named}</c:calendar-multiget>"
            );
            let (answer, _) = self.ask("REPORT", collection, "1", &body).await?;
            let found = resources(&answer);
            read.extend(found.into_iter().filter(|one| !one.data.is_empty()));
        }
        Ok(read)
    }

    /// Writes an object: a new one without an etag, or in the place of the one of this etag, an
    /// empty one being of an object whose etag was never told. Returns the new etag, empty when the
    /// server does not say.
    ///
    /// # Errors
    ///
    /// Fails with [`FetchError::Changed`] when the object is not as it was.
    pub async fn write(
        &self,
        object: &Address,
        etag: Option<&str>,
        data: &str,
    ) -> Result<String, FetchError> {
        let mut headers = vec![("content-type", "text/calendar; charset=utf-8")];
        match etag {
            Some("") => {}
            Some(etag) => headers.push(("if-match", etag)),
            None => headers.push(("if-none-match", "*")),
        }
        let written = self.change("PUT", object, &headers, data).await?;
        Ok(written.etag.unwrap_or_default())
    }

    /// # Errors
    ///
    /// Fails with [`FetchError::Changed`] when the object is not as it was.
    pub async fn remove(&self, object: &Address, etag: &str) -> Result<(), FetchError> {
        let headers = [("if-match", etag)];
        let headers: &[_] = if etag.is_empty() { &[] } else { &headers };
        self.change("DELETE", object, headers, "").await?;
        Ok(())
    }

    async fn change(
        &self,
        method: &str,
        object: &Address,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Result<Fetched, FetchError> {
        let answer = self
            .fetcher
            .send(method, object, headers, body, Some(self.login))
            .await?;
        match answer.status {
            404 => Err(FetchError::Changed),
            200..=299 => Ok(answer),
            _ => Err(FetchError::Unreadable),
        }
    }
}

fn is_calendar(response: &Node) -> bool {
    let kind = response.find("resourcetype");
    kind.is_some_and(|kind| kind.child("calendar").is_some())
}

/// The calendars among the responses that hold events.
fn collections(answer: &Node, at: &Address) -> Vec<DavCollection> {
    let holds_events = |response: &Node| {
        let set = response.find("supported-calendar-component-set");
        set.is_none_or(|set| {
            set.children.is_empty() || set.children.iter().any(|comp| comp.text == "VEVENT")
        })
    };
    answer
        .responses()
        .filter(|response| is_calendar(response) && holds_events(response))
        .filter_map(|response| {
            let address = at.resolve(response.text_of("href")?)?;
            let name = response.text_of("displayname").unwrap_or_default();
            Some(DavCollection {
                address,
                name: name.to_owned(),
            })
        })
        .collect()
}

fn resources(answer: &Node) -> Vec<DavResource> {
    answer
        .responses()
        .filter_map(|response| {
            Some(DavResource {
                href: response.text_of("href")?.to_owned(),
                etag: response.text_of("getetag")?.to_owned(),
                data: response
                    .find("calendar-data")
                    .map(|data| data.text.clone())
                    .unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn an_answer_is_read_and_one_that_plays_tricks_is_not() -> Result<()> {
        let good = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"><D:response>
            <D:href>/a&amp;b.ics</D:href><D:propstat><D:prop><D:getetag>"1"</D:getetag>
            <C:calendar-data><![CDATA[BEGIN:VCALENDAR]]></C:calendar-data>
            </D:prop></D:propstat></D:response></D:multistatus>"#;

        let found = resources(&parse(good).context("not read")?);

        assert_eq!(
            found,
            [DavResource {
                href: "/a&b.ics".to_owned(),
                etag: "\"1\"".to_owned(),
                data: "BEGIN:VCALENDAR".to_owned(),
            }]
        );
        for bad in [
            r#"<!DOCTYPE a [<!ENTITY x SYSTEM "file:///etc/passwd">]><a>&x;</a>"#.to_owned(),
            "<a>&x;</a>".to_owned(),
            "<a>".repeat(100),
            "<a></b>".to_owned(),
        ] {
            assert!(parse(&bad).is_none(), "{bad}");
        }
        Ok(())
    }
}
