//! An answer of a bot that somebody reported. It goes to who takes care of this server and, when
//! there is where, to who makes anarchy, who never learns who reported or from where.

use anarchy_store::{AnswerReport, NewReport, OutgoingReport};

use crate::{Core, CoreError, notices::Happened, now};

/// Characters somebody may write about an answer.
const LONGEST_NOTE: usize = 500;
/// Characters of an answer that go to who makes anarchy.
const LONGEST_ANSWER: usize = 4_000;

impl Core {
    /// Keeps the report and tells the owner of a new one.
    ///
    /// # Errors
    ///
    /// Fails when what was written is too long or there is no such answer.
    pub async fn report_answer(&self, mut report: NewReport) -> Result<(), CoreError> {
        report.note = report.note.trim().to_owned();
        if report.note.chars().count() > LONGEST_NOTE {
            return Err(CoreError::Invalid("write less about it"));
        }
        if self.inner.store.report_answer(report, now()).await? {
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

    /// What is to go to who makes anarchy by `at`, without the words that are hidden.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn reports_due(&self, at: i64) -> Result<Vec<OutgoingReport>, CoreError> {
        let mut due = self.inner.store.reports_due(at).await?;
        let mask = self.inner.store.mask();
        for report in &mut due {
            mask.hide(&mut report.note);
            if let Some(answer) = &mut report.answer {
                // Cut after hiding, so that no word is cut in two and let through.
                mask.hide(answer);
                if let Some((end, _)) = answer.char_indices().nth(LONGEST_ANSWER) {
                    answer.truncate(end);
                }
            }
        }
        Ok(due)
    }

    /// Takes away one that was delivered, or given up.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_report_out(&self, id: String) -> Result<(), CoreError> {
        Ok(self.inner.store.drop_report_out(id).await?)
    }

    /// Notes that one did not go through, and when it is tried again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_off_report_out(&self, id: String, next_at: i64) -> Result<(), CoreError> {
        Ok(self.inner.store.put_off_report_out(id, next_at).await?)
    }

    /// Takes away all that waits, when nothing is to go.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_reports_out(&self) -> Result<(), CoreError> {
        Ok(self.inner.store.forget_reports_out().await?)
    }
}
