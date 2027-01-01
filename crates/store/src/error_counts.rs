//! How many errors of each code there were lately: numbers alone, in a small table.

use rusqlite::{Connection, params};

use crate::{Store, StoreError};

/// Today and the days before it.
const DAYS: i64 = 35;
/// However many codes and versions there were, no more than these are kept, the newest of them.
const MOST: u32 = 150;

/// The errors of one code on one day, under one version of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorCount {
    /// Days since 1970, of UTC.
    pub day: i64,
    pub version: String,
    pub code: u16,
    pub count: u32,
}

impl Store {
    /// Adds to what is kept and lets go of what is too old to be told.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn count_errors(
        &self,
        today: i64,
        counted: Vec<ErrorCount>,
    ) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                let add = "INSERT INTO error_counts (day, version, code, count)
                    VALUES (?1, ?2, ?3, ?4)
                    ON CONFLICT DO UPDATE SET count = min(count + excluded.count, 4294967295)";
                let mut add = connection.prepare_cached(add)?;
                for one in counted {
                    add.execute(params![one.day, one.version, one.code, one.count])?;
                }
                let old = "DELETE FROM error_counts WHERE day <= ?1";
                connection.execute(old, [today - DAYS])?;
                let beyond = "DELETE FROM error_counts WHERE (day, version, code) IN
                    (SELECT day, version, code FROM error_counts
                     ORDER BY day DESC, version DESC, code LIMIT -1 OFFSET ?1)";
                connection.execute(beyond, [MOST])?;
                Ok(())
            })
            .await
    }
}

/// What is kept of the last days, the newest first. Nothing in a database of an older program.
pub(crate) fn recent(connection: &Connection, today: i64) -> rusqlite::Result<Vec<ErrorCount>> {
    let there = "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = 'error_counts')";
    if !connection.query_row(there, [], |row| row.get::<_, bool>(0))? {
        return Ok(Vec::new());
    }
    let sql = "SELECT day, version, code, count FROM error_counts WHERE day > ?1
        ORDER BY day DESC, version DESC, code";
    connection
        .prepare(sql)?
        .query_map([today - DAYS], |row| {
            Ok(ErrorCount {
                day: row.get(0)?,
                version: row.get(1)?,
                code: row.get(2)?,
                count: row.get(3)?,
            })
        })?
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use rusqlite::OpenFlags;

    use super::*;

    fn one(day: i64, code: u16, count: u32) -> ErrorCount {
        ErrorCount {
            day,
            version: "1.0.0".to_owned(),
            code,
            count,
        }
    }

    /// Catches: a second save of a day writing over the first, days older than told kept for
    /// ever, and a table that grows with whatever fails.
    #[tokio::test]
    async fn counts_add_up_and_the_table_stays_small() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let database = folder.path().join("team.db");
        let store = Store::open(&database)?;
        store
            .count_errors(100, vec![one(100, 11, 2), one(66, 11, 1), one(65, 11, 9)])
            .await?;
        store.count_errors(100, vec![one(100, 11, 3)]).await?;
        let read = || -> Result<Vec<ErrorCount>> {
            let connection =
                Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            Ok(recent(&connection, 100)?)
        };
        ensure!(read()? == [one(100, 11, 5), one(66, 11, 1)]);
        let many = (1..=200).map(|code| one(99, code, 1)).collect();
        store.count_errors(100, many).await?;
        let kept = read()?;
        ensure!(kept.len() == MOST as usize, "{}", kept.len());
        ensure!(kept.first() == Some(&one(100, 11, 5)));
        Ok(())
    }

    /// Catches: `use` failing on a server stopped since before this table.
    #[test]
    fn a_database_without_the_table_counts_nothing() -> Result<()> {
        ensure!(recent(&Connection::open_in_memory()?, 100)?.is_empty());
        Ok(())
    }
}
