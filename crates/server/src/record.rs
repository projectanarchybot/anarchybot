//! Who entered, from where, and what was refused, as the doors of the server say it. Where is
//! said by the server itself, by how the request arrived: no address is kept.

use std::sync::Arc;

use anarchy_store::{BrowserId, EntryKind, NewEntry, PersonId};

use crate::{App, access::Place};

/// From where a request came: this computer, the network of the house, or outside.
pub(crate) fn place(at: &Place) -> &'static str {
    match (at.anywhere, at.here) {
        (true, _) => "away",
        (false, true) => "here",
        (false, false) => "home",
    }
}

/// Keeps that `person` got a browser in.
pub(crate) async fn entered(
    app: &App,
    kind: EntryKind,
    person: PersonId,
    browser: BrowserId,
    device: String,
    place: &'static str,
) {
    let entry = NewEntry {
        device,
        place,
        browser_id: Some(browser),
        ..NewEntry::of(person, kind)
    };
    app.core.note_entry(entry).await;
}

/// Keeps a try at the door that was refused, which is one on the server.
pub(crate) async fn turned_away(app: &App, kind: EntryKind, device: String, place: &'static str) {
    let entry = NewEntry {
        device,
        place,
        ..NewEntry::of(PersonId::owner(), kind)
    };
    app.core.note_entry(entry).await;
}

/// [`turned_away`] from where nothing can wait.
pub(crate) fn turned_away_later(
    app: &Arc<App>,
    kind: EntryKind,
    device: String,
    place: &'static str,
) {
    let told = Arc::clone(app);
    app.spawn(async move { turned_away(&told, kind, device, place).await });
}
