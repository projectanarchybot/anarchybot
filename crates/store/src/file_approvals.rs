//! The documents somebody has to approve, and where each person stopped reading. Who may reach a
//! file is decided before, by the rule of the files.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{FileId, PersonId, Store, StoreError};

/// What is kept of a document that has to be approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileApproval {
    /// Absent when that person left.
    pub approver: Option<PersonId>,
    /// Versions approved so far.
    pub approved: u32,
    /// When the latest yes was said.
    pub approved_at: i64,
    /// Written after the approved version, which the file still holds.
    pub draft: Option<String>,
    pub note: Option<String>,
}

impl FileApproval {
    /// Whether a version waits for the yes of a person.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.draft.is_some()
    }
}

impl Store {
    /// What is kept of a document that has to be approved; `None` for any other file.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn file_approval(&self, file: FileId) -> Result<Option<FileApproval>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT approver, approved, approved_at, draft, note
                FROM file_approvals WHERE file_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([file], |row| {
                    let mut note: Option<String> = row.get(4)?;
                    if let Some(note) = &mut note {
                        mask.hide(note);
                    }
                    Ok(FileApproval {
                        approver: row.get(0)?,
                        approved: row.get(1)?,
                        approved_at: row.get(2)?,
                        draft: row.get(3)?,
                        note,
                    })
                })
                .optional()?;
            Ok(found)
        })
        .await
    }

    /// From now on what is written in the file waits for the yes of `approver`, and what it has
    /// counts as approved by them. One already so keeps who approves it, unless that person left.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn ask_approval(
        &self,
        file: FileId,
        approver: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        self.change_approval(move |connection| {
            let sql = "INSERT INTO file_approvals
                    (file_id, approver, approved, approved_by, approved_at)
                    VALUES (?1, ?2, 1, ?2, ?3)
                ON CONFLICT (file_id) DO UPDATE SET approver = coalesce(approver, excluded.approver)";
            connection.execute(sql, params![file, approver, at])?;
            Ok(())
        })
        .await
    }

    /// Keeps what was written after the approved version, or nothing when it is that version
    /// again. What was asked to be changed was answered by it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_draft(&self, file: FileId, draft: Option<String>) -> Result<(), StoreError> {
        self.change_approval(move |connection| {
            let sql = "UPDATE file_approvals SET draft = ?2, note = NULL WHERE file_id = ?1";
            connection.execute(sql, params![file, draft])?;
            Ok(())
        })
        .await
    }

    /// Counts one more version approved by `by`: what waited is now the file.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn approve_file(
        &self,
        file: FileId,
        by: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        self.change_approval(move |connection| {
            let sql = "UPDATE file_approvals SET approved = approved + 1, approved_by = ?2,
                    approved_at = ?3, draft = NULL, note = NULL
                WHERE file_id = ?1";
            connection.execute(sql, params![file, by, at])?;
            Ok(())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn ask_adjustment(&self, file: FileId, note: String) -> Result<(), StoreError> {
        self.change_approval(move |connection| {
            let sql = "UPDATE file_approvals SET note = ?2 WHERE file_id = ?1";
            connection.execute(sql, params![file, note])?;
            Ok(())
        })
        .await
    }

    /// The file no longer has to be approved.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_approval(&self, file: FileId) -> Result<(), StoreError> {
        self.change_approval(move |connection| {
            connection.execute("DELETE FROM file_approvals WHERE file_id = ?1", [file])?;
            Ok(())
        })
        .await
    }

    async fn change_approval(
        &self,
        change: impl FnOnce(&Connection) -> Result<(), StoreError> + Send + 'static,
    ) -> Result<(), StoreError> {
        self.writer.write(change).await
    }

    /// Keeps how far down the person was, on the line of what they opened.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_place(
        &self,
        person: PersonId,
        file: FileId,
        place: f64,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO shelf_marks (person_id, thing_id, folder, opened_at, place)
                    VALUES (?1, ?2, 0, ?3, ?4)
                ON CONFLICT (person_id, thing_id) DO UPDATE SET place = excluded.place";
            connection.execute(sql, params![person, file, at, place])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn place_of(
        &self,
        person: PersonId,
        file: FileId,
    ) -> Result<Option<f64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT place FROM shelf_marks WHERE person_id = ?1 AND thing_id = ?2";
            let found: Option<Option<f64>> = connection
                .prepare_cached(sql)?
                .query_row(params![person, file], |row| row.get(0))
                .optional()?;
            Ok(found.flatten())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version waits only while something was written after the approved one.
    #[test]
    fn what_waits_is_what_no_one_approved_yet() {
        let approval = |draft: Option<&str>| FileApproval {
            approver: None,
            approved: 2,
            approved_at: 1,
            draft: draft.map(str::to_owned),
            note: None,
        };
        assert!(!approval(None).waits());
        assert!(approval(Some("novo")).waits());
    }
}
