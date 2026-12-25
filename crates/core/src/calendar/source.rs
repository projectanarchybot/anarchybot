//! Where the events of a calendar come from: an address that serves a file, only read, or a
//! calendar server, read and written. Both say what changed since the copy kept here.

use std::collections::{BTreeMap, HashMap, HashSet};

use anarchy_tools::{Address, Dav, FetchError, Fetcher};
use sha2::{Digest, Sha256};

use super::{
    event::{self, utc},
    ical::{self, Component},
};
use crate::vault::{Secret, hex};

/// Events of one file at most.
const MOST_EVENTS: usize = 10_000;

/// What is kept of a calendar.
#[derive(Debug, Default)]
pub(super) struct Known {
    /// Of each object, by its name.
    pub(super) etags: HashMap<String, String>,
    /// What the whole of it was at.
    pub(super) mark: Option<String>,
    /// The window moved since it was last read, so it is looked at again whatever the mark says.
    pub(super) moved: bool,
}

/// An object as it is now.
#[derive(Debug)]
pub(super) struct Object {
    pub(super) href: String,
    pub(super) etag: String,
    pub(super) calendar: Component,
}

#[derive(Debug, Default)]
pub(super) struct Delta {
    pub(super) changed: Vec<Object>,
    pub(super) gone: Vec<String>,
    pub(super) mark: Option<String>,
}

/// From and to which instant events are kept.
pub(super) type Window = (i64, i64);

pub(super) trait Source: Send + Sync {
    /// What is not as `known` says, among the events of the window.
    fn changes(
        &self,
        known: &Known,
        window: Window,
    ) -> impl Future<Output = Result<Delta, FetchError>> + Send;

    /// Writes an object in the place of the one of `etag`, or a new one, and returns its etag.
    /// One that is only read refuses.
    fn write(
        &self,
        _href: &str,
        _etag: Option<&str>,
        _calendar: &Component,
    ) -> impl Future<Output = Result<String, FetchError>> + Send {
        async { Err(FetchError::Refused) }
    }

    fn remove(
        &self,
        _href: &str,
        _etag: &str,
    ) -> impl Future<Output = Result<(), FetchError>> + Send {
        async { Err(FetchError::Refused) }
    }
}

/// An address that serves a calendar file.
pub(super) struct Feed {
    pub(super) fetcher: Fetcher,
    pub(super) address: Address,
}

impl Source for Feed {
    async fn changes(&self, known: &Known, window: Window) -> Result<Delta, FetchError> {
        let mark = known.mark.as_deref().filter(|_| !known.moved);
        let headers: Vec<_> = mark
            .map(|mark| ("if-none-match", mark))
            .into_iter()
            .collect();
        let answer = self
            .fetcher
            .send("GET", &self.address, &headers, "", None)
            .await?;
        match answer.status {
            304 => Ok(Delta {
                mark: known.mark.clone(),
                ..Delta::default()
            }),
            200 => {
                let calendar = ical::parse(&answer.body).ok_or(FetchError::Unreadable)?;
                let mut delta = split(calendar, window)?;
                let there: HashSet<_> = delta.changed.iter().map(|one| &one.href).collect();
                let gone = known.etags.keys().filter(|href| !there.contains(href));
                delta.gone = gone.cloned().collect();
                delta
                    .changed
                    .retain(|one| known.etags.get(&one.href) != Some(&one.etag));
                delta.mark = answer.etag;
                Ok(delta)
            }
            _ => Err(FetchError::Unreachable),
        }
    }
}

/// The events of a file, each identifier with its exceptions as an object of its own.
fn split(calendar: Component, window: Window) -> Result<Delta, FetchError> {
    let mut by_identifier: BTreeMap<String, Vec<Component>> = BTreeMap::new();
    for mut event in calendar.inner {
        if event.name != "VEVENT" {
            continue;
        }
        // Many servers write the time of the answer there, which would change every event.
        event.remove("DTSTAMP");
        let identifier = match event.value("UID") {
            Some(identifier) => identifier.to_owned(),
            None => hash(&event.written()),
        };
        by_identifier.entry(identifier).or_default().push(event);
        if by_identifier.len() > MOST_EVENTS {
            return Err(FetchError::Unreadable);
        }
    }
    let mut delta = Delta::default();
    for (href, mut events) in by_identifier {
        events.sort_by_cached_key(Component::written);
        let mut calendar = Component::new("VCALENDAR");
        calendar.inner = events;
        let within = event::span(&calendar).is_some_and(|(first, last)| {
            first < window.1 && last.is_none_or(|last| last >= window.0)
        });
        if within {
            delta.changed.push(Object {
                href,
                etag: hash(&calendar.written()),
                calendar,
            });
        }
    }
    Ok(delta)
}

fn hash(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// A calendar of a CalDAV account.
pub(super) struct Server {
    pub(super) fetcher: Fetcher,
    pub(super) collection: Address,
    pub(super) user: String,
    pub(super) password: Secret,
    /// The password is a token of the service, sent as one.
    pub(super) bearer: bool,
}

impl Server {
    pub(super) fn dav(&self) -> Dav<'_> {
        Dav {
            fetcher: &self.fetcher,
            login: anarchy_tools::Login {
                user: &self.user,
                password: self.password.expose(),
                home: &self.collection,
                bearer: self.bearer,
            },
        }
    }

    fn object(&self, href: &str) -> Result<Address, FetchError> {
        self.collection.resolve(href).ok_or(FetchError::Unreadable)
    }
}

impl Source for Server {
    async fn changes(&self, known: &Known, window: Window) -> Result<Delta, FetchError> {
        let dav = self.dav();
        let mark = dav.mark(&self.collection).await?;
        if !known.moved && mark.is_some() && mark == known.mark {
            return Ok(Delta {
                mark,
                ..Delta::default()
            });
        }
        let listed = dav
            .etags(&self.collection, &utc(window.0), &utc(window.1))
            .await?;
        let there: HashSet<_> = listed.iter().map(|one| one.href.as_str()).collect();
        let gone = known
            .etags
            .keys()
            .filter(|href| !there.contains(href.as_str()))
            .cloned()
            .collect();
        let wanted: Vec<_> = listed
            .iter()
            .filter(|one| known.etags.get(&one.href) != Some(&one.etag))
            .map(|one| one.href.clone())
            .collect();
        let changed = dav
            .read(&self.collection, &wanted)
            .await?
            .into_iter()
            // One that cannot be read is left out, and asked for again next time.
            .filter_map(|one| {
                Some(Object {
                    calendar: ical::parse(&one.data)?,
                    href: one.href,
                    etag: one.etag,
                })
            })
            .collect();
        Ok(Delta {
            changed,
            gone,
            mark,
        })
    }

    async fn write(
        &self,
        href: &str,
        etag: Option<&str>,
        calendar: &Component,
    ) -> Result<String, FetchError> {
        let object = self.object(href)?;
        self.dav().write(&object, etag, &calendar.written()).await
    }

    async fn remove(&self, href: &str, etag: &str) -> Result<(), FetchError> {
        let object = self.object(href)?;
        self.dav().remove(&object, etag).await
    }
}
