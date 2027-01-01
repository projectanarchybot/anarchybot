//! What was said and spent before: finding it, and keeping the index it is found by.

use std::sync::Arc;

use anarchy_store::{
    Filters, Found, Month, MonthUsage, MyYear, PersonId, ProjectId, Sight, Within,
};

use crate::{Core, CoreError, Inner, log, now};

/// Longest search, in bytes. Whatever is longer was not typed to find something.
const LONGEST_SEARCH: usize = 200;
/// Furthest a clock is from UTC, in minutes.
const FURTHEST_OFFSET: u32 = 18 * 60;

impl Core {
    /// The messages with these words that `sight` sees, of one project or of all. What was searched
    /// is never logged.
    ///
    /// # Errors
    ///
    /// Fails when the text is too long, or the database cannot be read.
    pub async fn search(
        &self,
        text: &str,
        project_id: Option<ProjectId>,
        sight: Sight,
        filters: Filters,
    ) -> Result<Vec<Found>, CoreError> {
        if text.len() > LONGEST_SEARCH {
            return Err(CoreError::Invalid("the search is too long"));
        }
        let within = Within {
            sight,
            project_id,
            filters,
            ..Within::default()
        };
        Ok(self.inner.store.search_within(text, within).await?)
    }

    /// # Errors
    ///
    /// Fails when the month is not one, or the database cannot be read.
    pub async fn usage(&self, month: Month, sight: Sight) -> Result<MonthUsage, CoreError> {
        if !is_month(&month.name) || month.offset_minutes.unsigned_abs() > FURTHEST_OFFSET {
            return Err(CoreError::Invalid("there is no such month"));
        }
        Ok(self.inner.store.usage(month, sight).await?)
    }

    /// The year of one person alone, for a clock `offset` minutes ahead of UTC.
    ///
    /// # Errors
    ///
    /// Fails when there is no such clock, or the database cannot be read.
    pub async fn my_year(&self, person: PersonId, offset: i32) -> Result<MyYear, CoreError> {
        if offset.unsigned_abs() > FURTHEST_OFFSET {
            return Err(CoreError::Invalid("there is no such clock"));
        }
        Ok(self.inner.store.my_year(person, now(), offset).await?)
    }
}

/// Puts the messages from before the index in it, a piece at a time, between other changes.
pub(crate) async fn index_older(inner: Arc<Inner>) {
    loop {
        match inner.store.index_more().await {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                log("could not index older messages", &error);
                break;
            }
        }
    }
}

/// Whether it is written as `2026-12`.
fn is_month(name: &str) -> bool {
    let Some((year, month)) = name.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|byte| byte.is_ascii_digit())
        && month.len() == 2
        && month
            .parse()
            .is_ok_and(|month: u8| (1..=12).contains(&month))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_month_has_a_year_and_a_number_of_two_digits() {
        assert!(is_month("2026-01") && is_month("2026-12"));
        for wrong in [
            "2026",
            "2026-13",
            "2026-0",
            "26-01",
            "2026-01-01",
            "+026-01",
        ] {
            assert!(!is_month(wrong), "{wrong}");
        }
    }
}
