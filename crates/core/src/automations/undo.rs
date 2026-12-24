//! Taking one run back: what each thing it did allows is undone by what already undoes it, and
//! what does not come back is said.

use anarchy_store::{AutomationId, Back, PersonId, RunBack, RunEntry, StoreError, Undo};

use crate::{Core, CoreError, log, now};

impl Core {
    /// The runs of an automation of a person, with what each did and what of it comes back.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn automation_runs(
        &self,
        by: PersonId,
        id: AutomationId,
    ) -> Result<Vec<RunBack>, CoreError> {
        Ok(self.inner.store.runs_back(by, id, None).await?)
    }

    /// Takes a run back, once, and returns what of it stayed. No automation hears of what comes
    /// back, so that none is woken by it.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such run that ended, or it was taken back already.
    pub async fn undo_run(
        &self,
        by: PersonId,
        id: AutomationId,
        seq: i64,
    ) -> Result<Vec<RunEntry>, CoreError> {
        let store = &self.inner.store;
        let runs = store.runs_back(by.clone(), id.clone(), Some(seq)).await?;
        let run = runs.into_iter().next().ok_or(StoreError::NotFound("run"))?;
        if !store.mark_undone(by.clone(), id, seq, now()).await? {
            return Err(CoreError::Invalid("it was taken back already"));
        }
        let writing = self.inner.writing_of(by.clone()).await?;
        let span = run.span;
        let things = Undo::Span(span.conversation_id, span.from, span.to);
        self.inner.undo(writing, things).await?;
        let mut left = Vec::new();
        for mut entry in run.entries {
            match entry.back {
                Back::Never | Back::Changed => left.push(entry),
                Back::Undone => {}
                // The things went back above, all together.
                Back::Undo if entry.id.starts_with("item:") => {}
                Back::Undo | Back::Forget => {
                    if let Err(error) = self.undo_record(by.clone(), &entry.id, false).await {
                        log("could not take back what a run did", &error);
                        entry.back = Back::Changed;
                        left.push(entry);
                    }
                }
            }
        }
        self.inner.automations_changed();
        Ok(left)
    }
}
