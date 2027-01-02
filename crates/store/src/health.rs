//! Whether the database is whole, and tidying it: indexes and search tables built again, and the
//! room that removed rows left given back.

use std::sync::Arc;

use rusqlite::{Connection, ErrorCode};

use crate::{Store, StoreError};

/// Room left empty below this is not worth a tidying.
const WORTH: u64 = 16 * 1024 * 1024;
/// The search tables whose index holds every row of what it is of.
const SEARCH: [&str; 5] = [
    "item_words",
    "memory_page_words",
    "memory_note_words",
    "document_words",
    "shelf_words",
];

impl Store {
    /// A file too damaged to be read is not whole either.
    ///
    /// It is asked on a connection of its own: one that searched before keeps what it knew of the
    /// index of words, and the check, which does not read that again, takes what was written since
    /// for damage.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be asked.
    pub async fn is_whole(&self) -> Result<bool, StoreError> {
        let readers = Arc::clone(&self.readers);
        let said = self
            .read(move |_| {
                let apart = readers.open()?;
                Ok(apart.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0))?)
            })
            .await;
        match said {
            Err(StoreError::Sqlite(error))
                if matches!(
                    error.sqlite_error_code(),
                    Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                ) =>
            {
                Ok(false)
            }
            said => {
                let said = said?;
                let whole = said == "ok";
                if !whole {
                    tracing::error!(said, "the database is damaged");
                }
                Ok(whole)
            }
        }
    }

    /// Whether a good part of the file is room that removed rows left behind.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn has_slack(&self) -> Result<bool, StoreError> {
        self.read(|connection| {
            let number = |sql| {
                let count = connection.query_row(sql, [], |row| row.get::<_, i64>(0));
                count.map(i64::unsigned_abs)
            };
            let free = number("PRAGMA freelist_count")?;
            let all = number("PRAGMA page_count")?;
            Ok(worth(free, all, number("PRAGMA page_size")?))
        })
        .await
    }

    /// Builds the indexes and the search tables again and gives back the empty room. Each table is
    /// a change of its own, so that other changes are saved in between.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn tidy(&self) -> Result<(), StoreError> {
        let run = |sql: String| {
            self.writer
                .write(move |connection: &Connection| Ok(connection.execute_batch(&sql)?))
        };
        run("REINDEX".to_owned()).await?;
        for table in SEARCH {
            run(format!("INSERT INTO {table} ({table}) VALUES ('rebuild')")).await?;
        }
        // The messages of what keeps nothing stay out, and so this one is filled by hand.
        run(
            "INSERT INTO message_words (message_words) VALUES ('delete-all');
            INSERT INTO message_words (rowid, text)
                SELECT seq, text FROM messages WHERE conversation_id NOT IN unkept;
            UPDATE search_fill SET done = last;"
                .to_owned(),
        )
        .await?;
        self.writer.compact().await
    }
}

fn worth(free: u64, all: u64, page: u64) -> bool {
    free.saturating_mul(page) >= WORTH && free.saturating_mul(5) >= all
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn only_much_empty_room_is_worth_tidying() -> Result<()> {
        ensure!(worth(5_000, 20_000, 4_096));
        // Little of a large file, and little in itself.
        ensure!(!worth(5_000, 90_000, 4_096));
        ensure!(!worth(100, 200, 4_096));
        Ok(())
    }

    /// Whoever searched before the last messages arrived is not told to put a copy back.
    #[tokio::test]
    async fn what_was_written_after_a_search_is_not_taken_for_damage() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let store = Store::open(&folder.path().join("a.db"))?;
        for round in 0..3 {
            let found: u32 = store
                .read(|connection| {
                    let sql = "SELECT count(*) FROM shelf_words WHERE shelf_words MATCH 'house'";
                    Ok(connection.query_row(sql, [], |row| row.get(0))?)
                })
                .await?;
            ensure!(found == round * 8, "{found}");
            // As many as make the index join the pieces it had.
            for _ in 0..8 {
                store
                    .writer
                    .write(|connection| {
                        let sql = "INSERT INTO shelf_words (file_id, name, text)
                            VALUES ('f', 'house', 'bills')";
                        Ok(connection.execute(sql, [])?)
                    })
                    .await?;
            }
            ensure!(store.is_whole().await?, "round {round}");
        }
        Ok(())
    }

    /// The writes of others go on while it is tidied, and none is lost.
    #[tokio::test]
    async fn a_tidying_gives_room_back_and_loses_no_write_of_others() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let database = folder.path().join("a.db");
        let store = Store::open(&database)?;
        store
            .writer
            .write(|connection| {
                Ok(connection.execute_batch(
                    "CREATE TABLE filler (bytes BLOB);
                    CREATE TABLE others (n INTEGER);
                    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 6000)
                    INSERT INTO filler SELECT zeroblob(4000) FROM n;
                    DELETE FROM filler;",
                )?)
            })
            .await?;
        ensure!(store.has_slack().await?);

        let writing = async {
            for n in 0..50 {
                store
                    .writer
                    .write(move |connection| {
                        Ok(connection.execute("INSERT INTO others VALUES (?1)", [n])?)
                    })
                    .await?;
            }
            Ok::<_, StoreError>(())
        };
        let (tidied, written) = tokio::join!(store.tidy(), writing);
        tidied?;
        written?;

        ensure!(!store.has_slack().await?);
        ensure!(store.is_whole().await?);
        let kept: u32 = store
            .read(|connection| {
                Ok(connection.query_row("SELECT count(*) FROM others", [], |row| row.get(0))?)
            })
            .await?;
        ensure!(kept == 50, "{kept}");
        Ok(())
    }
}
