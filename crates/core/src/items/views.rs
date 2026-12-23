//! What the pages of Dinheiro, Listas and Saúde ask that is not one thing at a time.

use anarchy_store::{ItemFilter, KindCount, ListChange, Money, PersonId, Sight, StoreError};
use jiff::{ToSpan, civil::Date};

use super::{schedule, title_of_list};
use crate::{Core, CoreError, now};

/// How long without being used a subscription is told as unused.
const UNUSED_AFTER_MONTHS: i64 = 3;
/// The kinds that the page of lists counts.
const LISTED: &[&str] = &[
    "entry", "list", "contact", "bookmark", "parcel", "upkeep", "habit",
];
/// The things of a list moved or removed in one go.
const MOST_OF_A_LIST: u32 = 10_000;

impl Core {
    /// What was spent in a month (`YYYY-MM`), what it was for and what is paid every month.
    ///
    /// # Errors
    ///
    /// Fails when there is no such month, or the database cannot be read.
    pub async fn money(&self, sight: Sight, month: &str) -> Result<Money, CoreError> {
        let first: Date = format!("{month}-01")
            .parse()
            .map_err(|_| CoreError::Invalid("a month is YYYY-MM"))?;
        let previous = first
            .checked_sub(1.month())
            .map_err(|_| CoreError::Invalid("a month is YYYY-MM"))?;
        let (zone, _) = self.inner.zone_of(sight.clone()).await?;
        let today = schedule::local(&zone, now()).map(|now| now.date());
        let unused = today
            .and_then(|today| today.checked_sub(UNUSED_AFTER_MONTHS.months()).ok())
            .map(|day| day.to_string())
            .unwrap_or_default();
        let previous = previous.strftime("%Y-%m").to_string();
        Ok(self
            .inner
            .store
            .money(sight, month.to_owned(), previous, unused)
            .await?)
    }

    /// How many things each list holds, of the kinds shown as lists.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn item_lists(&self, sight: Sight) -> Result<Vec<KindCount>, CoreError> {
        Ok(self.inner.store.item_counts(sight, LISTED).await?)
    }

    /// What changed lately among the things of a kind and list.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn item_changes(
        &self,
        sight: Sight,
        kind: String,
        list: String,
    ) -> Result<Vec<ListChange>, CoreError> {
        Ok(self.inner.store.list_changes(sight, kind, list).await?)
    }

    /// Renames a list of the person (`to`), says who sees it (`everybody`) or removes it
    /// (`remove`), with all it holds, in one change.
    ///
    /// # Errors
    ///
    /// Fails when the new name cannot be used, or the database cannot be written.
    pub async fn change_list(
        &self,
        by: PersonId,
        list: String,
        to: Option<String>,
        everybody: Option<bool>,
        remove: bool,
    ) -> Result<(), CoreError> {
        let to = to.map(|to| title_of_list(&to)).transpose()?;
        let writing = self.inner.writing_of(by).await?;
        let sight = writing.sight.clone();
        let mut ids = Vec::new();
        for kind in ["list", "entry"] {
            let filter = ItemFilter {
                kind: Some(kind.to_owned()),
                list: Some(list.clone()),
                limit: MOST_OF_A_LIST,
                ..ItemFilter::default()
            };
            let found = self.inner.store.items(sight.clone(), filter).await?;
            ids.extend(found.into_iter().map(|item| item.id));
        }
        let (author, at) = (writing.author(), writing.now);
        let owner = writing.sight.clone();
        self.inner
            .store
            .change_items(sight, ids, author, at, move |_, before| {
                let Some(mut item) = before else {
                    return Err(StoreError::NotFound("item"));
                };
                if remove {
                    return Ok(None);
                }
                if let Some(to) = &to {
                    item.list.clone_from(to);
                    if item.kind == "list" {
                        item.title.clone_from(to);
                    }
                }
                match everybody {
                    Some(true) => item.owner = None,
                    Some(false) => item.owner.clone_from(&owner),
                    None => {}
                }
                Ok(Some(item))
            })
            .await?;
        self.inner.items_changed();
        Ok(())
    }
}
