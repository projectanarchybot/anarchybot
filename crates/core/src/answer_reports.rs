//! An answer of a bot that somebody reported. It goes to who takes care of this server and no
//! further: nothing of it leaves the server unless they send it on.

use anarchy_store::{AnswerReport, ConversationId, MessageId, PersonId, ReportReason};

use crate::{Core, CoreError, notices::Happened, now};

/// Characters somebody may write about an answer.
const LONGEST_NOTE: usize = 500;

impl Core {
    /// Keeps the report and tells the owner of a new one.
    ///
    /// # Errors
    ///
    /// Fails when what was written is too long or there is no such answer.
    pub async fn report_answer(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
        reason: ReportReason,
        note: &str,
    ) -> Result<(), CoreError> {
        let note = note.trim();
        if note.chars().count() > LONGEST_NOTE {
            return Err(CoreError::Invalid("write less about it"));
        }
        let new = self
            .inner
            .store
            .report_answer(
                conversation_id,
                message_id,
                person,
                reason,
                note.to_owned(),
                now(),
            )
            .await?;
        if new {
            self.inner.notices.happened(Happened::AnswerReported);
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answer_reports(&self) -> Result<Vec<AnswerReport>, CoreError> {
        let mut reports = self.inner.store.answer_reports().await?;
        let mask = self.inner.store.mask();
        for report in &mut reports {
            mask.hide(&mut report.text);
            mask.hide(&mut report.note);
        }
        Ok(reports)
    }

    /// Takes a report away and tells what is left.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn close_answer_report(&self, id: i64) -> Result<Vec<AnswerReport>, CoreError> {
        self.inner.store.close_answer_report(id).await?;
        self.answer_reports().await
    }
}
