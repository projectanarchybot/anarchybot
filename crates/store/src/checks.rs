//! How often the checks on the answers found something. Only counts by day are kept.

use rusqlite::params;

use crate::{Store, StoreError};

impl Store {
    /// Counts one more of each of these today. Without waiting.
    pub fn count_checks(&self, found: Vec<&'static str>, at: i64) {
        self.writer.write_later(move |connection| {
            let sql = "INSERT INTO checks (day, found, count)
                VALUES (date(?1 / 1000, 'unixepoch'), ?2, 1)
                ON CONFLICT DO UPDATE SET count = count + 1";
            let mut query = connection.prepare_cached(sql)?;
            for found in found {
                query.execute(params![at, found])?;
            }
            Ok(())
        });
    }

    /// Each day, what was found on it and how many times, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn check_counts(&self) -> Result<Vec<(String, String, u32)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT day, found, count FROM checks ORDER BY day, found";
            let mut query = connection.prepare_cached(sql)?;
            let counts = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            Ok(counts.collect::<Result<_, _>>()?)
        })
        .await
    }
}
