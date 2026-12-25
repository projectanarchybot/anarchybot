//! What a bot said in other words about a request that still waits.

use rusqlite::{Connection, params};

use crate::{ApprovalId, Asked, Store, StoreError, approvals};

/// How many times one request may be explained again.
pub const MOST_EXPLAINED: usize = 2;

impl Store {
    /// Keeps what was said of a request still waiting, and returns it as it now is, with the
    /// words the person keeps hidden hidden.
    ///
    /// # Errors
    ///
    /// Fails when the request no longer waits or was explained as often as it may be.
    pub async fn explain(
        &self,
        id: ApprovalId,
        text: String,
        at: i64,
    ) -> Result<Asked, StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO explanations (approval_id, place, at, text)
                SELECT a.id, count(e.place) + 1, ?2, ?3 FROM approvals a
                    LEFT JOIN explanations e ON e.approval_id = a.id
                WHERE a.id = ?1 AND a.answer IS NULL AND a.expires_at > ?2
                GROUP BY a.id HAVING count(e.place) < ?4";
            let kept = connection.execute(sql, params![id, at, text, MOST_EXPLAINED])?;
            if kept == 0 {
                return Err(StoreError::Refused(
                    "the request no longer waits, or was explained twice already".to_owned(),
                ));
            }
            approvals::one(connection, &id)
        };
        let mut asked = self.writer.write(change).await?;
        for said in &mut asked.approval.explained {
            mask.hide(said);
        }
        Ok(asked)
    }
}
