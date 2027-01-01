//! What the phone of a person announces, of the apps they picked. What is understood becomes the
//! thing the program already keeps, theirs alone, and any notice may set an automation of theirs
//! off. No bot is woken by one arriving.

mod read;

use anarchy_store::{
    Item, ItemId, KeptPhoneNotice, Noticed, PersonId, PhoneNotice, StoreError, Understood,
};
use jiff::tz::TimeZone;
use serde_json::{Map, json};

use crate::{
    Core, CoreError,
    items::{ItemInput, change::Writing, schedule},
    now,
};

use read::Read;

/// Notices in one sending: the queue of a phone holds no more.
const MOST: usize = 200;
const LONGEST_KEY: usize = 200;
const LONGEST_APP: usize = 80;
const LONGEST_TITLE: usize = 200;
const LONGEST_TEXT: usize = 1000;
/// How long the text of a notice is kept, which is what the person sees of it.
pub(crate) const KEPT_MS: i64 = 7 * 24 * 60 * 60 * 1000;

impl Core {
    /// Takes what a phone of the person announced. One already taken changes nothing.
    ///
    /// # Errors
    ///
    /// Fails when there are too many at once or the database cannot be written.
    pub async fn take_phone_notices(
        &self,
        by: PersonId,
        notices: Vec<PhoneNotice>,
    ) -> Result<(), CoreError> {
        if notices.len() > MOST {
            return Err(CoreError::Invalid("too many notices at once"));
        }
        let writing = self.inner.writing_of(by.clone()).await?;
        let at = writing.now;
        let (noticed, things): (Vec<_>, Vec<_>) = notices
            .into_iter()
            .filter_map(|notice| cleaned(notice, at))
            .map(|notice| understood(notice, &writing.zone))
            .unzip();
        let author = writing.author();
        let wrote = self
            .inner
            .store
            .take_phone_notices(by, noticed, author, at, move |index, before| {
                let thing = things.get(index).and_then(Option::as_ref);
                thing.map_or(Err(StoreError::NotFound("item")), |thing| {
                    thing.written(&writing, before)
                })
            })
            .await?;
        if wrote {
            self.inner.items_changed();
        }
        self.inner.rescheduled.notify_one();
        Ok(())
    }

    /// What the phones of the person announced in the days it is kept, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn phone_notices(&self, person: PersonId) -> Result<Vec<KeptPhoneNotice>, CoreError> {
        let since = now() - KEPT_MS;
        Ok(self.inner.store.phone_notices(person, since).await?)
    }
}

/// What is kept of a notice: nothing of one older than is kept, and no text without end.
fn cleaned(notice: PhoneNotice, at: i64) -> Option<PhoneNotice> {
    let cut = |text: &str, most: usize| text.trim().chars().take(most).collect::<String>();
    let app = cut(&notice.app, LONGEST_APP);
    let known = !app.is_empty() && !notice.key.is_empty() && notice.key.len() <= LONGEST_KEY;
    (known && notice.at >= at - KEPT_MS).then(|| PhoneNotice {
        app,
        title: cut(&notice.title, LONGEST_TITLE),
        text: cut(&notice.text, LONGEST_TEXT),
        at: notice.at.min(at),
        key: notice.key,
    })
}

/// A thing a notice tells of.
struct Thing {
    input: ItemInput,
    delivered: bool,
}

impl Thing {
    /// What it makes of the thing it is about, absent for a new one. One that is there keeps its
    /// name and whose it is.
    fn written(&self, writing: &Writing, before: Option<Item>) -> Result<Item, StoreError> {
        let mut input = self.input.clone();
        if before.is_some() {
            input = ItemInput {
                data: input.data,
                ..ItemInput::default()
            };
        }
        let id = before
            .as_ref()
            .map_or_else(ItemId::random, |item| item.id.clone());
        let item = writing.apply(&input, &id, before)?;
        if self.delivered && item.done_at.is_none() {
            writing.done(item, true)
        } else {
            Ok(item)
        }
    }
}

fn understood(notice: PhoneNotice, zone: &TimeZone) -> (Noticed, Option<Thing>) {
    let read = read::read(&notice.title, &notice.text);
    let (understood, thing) = match read {
        None => (None, None),
        Some(Read::Purchase { price, shop }) => {
            let mut data = from_a_notice();
            data.insert(
                "amount".to_owned(),
                json!({"cents": price.cents, "currency": price.currency}),
            );
            if let Some(shop) = &shop {
                data.insert("where".to_owned(), shop.as_str().into());
            }
            let day = schedule::local(zone, notice.at).map(|local| local.date().to_string());
            let input = ItemInput {
                kind: Some("expense".to_owned()),
                title: Some(shop.unwrap_or_else(|| notice.app.clone())),
                date: day,
                data: Some(data),
                everybody: Some(false),
                ..ItemInput::default()
            };
            let mark = format!("{}:{}", price.currency, price.cents);
            let thing = Thing {
                input,
                delivered: false,
            };
            (Some(Understood::Purchase { mark }), Some(thing))
        }
        Some(Read::Parcel {
            code,
            state,
            delivered,
        }) => {
            let mut data = from_a_notice();
            data.insert("last_state".to_owned(), state.into());
            if let Some(code) = &code {
                data.insert("code".to_owned(), code.as_str().into());
            }
            let input = ItemInput {
                kind: Some("parcel".to_owned()),
                title: Some(notice.app.clone()),
                data: Some(data),
                everybody: Some(false),
                ..ItemInput::default()
            };
            let thing = Thing { input, delivered };
            (Some(Understood::Parcel { code, delivered }), Some(thing))
        }
    };
    (Noticed { notice, understood }, thing)
}

/// Where a thing came from, which its page says.
fn from_a_notice() -> Map<String, serde_json::Value> {
    Map::from_iter([("from".to_owned(), "notice".into())])
}
