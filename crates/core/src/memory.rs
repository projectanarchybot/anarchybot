//! The memory of the team, as the person reads and changes it.

pub(crate) mod tools;

use anarchy_store::{
    AgentId, Fact, FactSubject, Former, MemoryOverview, MemoryPage, Note, NoteChange, NoteId,
    Origin, PageDraft, PageFound, PageId, PageVersion, PersonId, ProjectId, ProposalAnswer, Sight,
};
use jiff::civil::Date;

use crate::{Core, CoreError, Event, now};

const LONGEST_PAGE_TITLE: usize = 120;
const LONGEST_FOLDER: usize = 40;
/// In bytes, as are the notes: it is what takes room.
const LONGEST_PAGE: usize = 100_000;
const LONGEST_NOTE: usize = 2_000;

impl Core {
    /// The pages of a project, how many notes each agent keeps, and what waits for the person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn memory(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<MemoryOverview, CoreError> {
        let mut overview = self.inner.store.memory(project_id, sight).await?;
        let mask = self.inner.store.mask();
        for proposal in &mut overview.proposals {
            mask.hide(&mut proposal.text);
        }
        Ok(overview)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn proposals_waiting(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<u32, CoreError> {
        Ok(self
            .inner
            .store
            .proposals_waiting(project_id, sight)
            .await?)
    }

    /// # Errors
    ///
    /// Fails when the project has no such page.
    pub async fn memory_page(
        &self,
        project_id: ProjectId,
        id: PageId,
    ) -> Result<MemoryPage, CoreError> {
        Ok(self.shown(self.inner.store.page(project_id, id).await?))
    }

    /// The page as the screen shows it.
    fn shown(&self, mut page: MemoryPage) -> MemoryPage {
        self.inner.store.mask().hide_written(&mut page.text);
        page
    }

    /// Creates a page, or changes one, and returns it as it was saved.
    ///
    /// # Errors
    ///
    /// Fails when the page is not valid, another has its title, or it changed after the version the
    /// draft was written from.
    pub async fn save_memory_page(
        &self,
        project_id: ProjectId,
        draft: PageDraft,
        person: PersonId,
    ) -> Result<MemoryPage, CoreError> {
        let draft = checked(draft)?;
        let id = draft.id.clone();
        let store = &self.inner.store;
        let origin = Origin {
            person: Some(person),
            ..Origin::default()
        };
        store
            .save_page(project_id.clone(), draft, origin, now())
            .await?;
        // One that was renamed begins its sessions anew.
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(self.shown(store.page(project_id, id).await?))
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_memory_page(
        &self,
        project_id: ProjectId,
        id: PageId,
        by: PersonId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_page(project_id, id, by).await?;
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// What a page was before, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn memory_versions(
        &self,
        project_id: ProjectId,
        id: PageId,
    ) -> Result<Vec<PageVersion>, CoreError> {
        let mut versions = self.inner.store.page_versions(project_id, id).await?;
        let mask = self.inner.store.mask();
        for version in &mut versions {
            mask.hide_written(&mut version.text);
        }
        Ok(versions)
    }

    /// # Errors
    ///
    /// Fails when there is no such version, or another page has its title now.
    pub async fn restore_memory_version(
        &self,
        project_id: ProjectId,
        id: PageId,
        version: u32,
    ) -> Result<MemoryPage, CoreError> {
        let store = &self.inner.store;
        store
            .restore_page(project_id.clone(), id.clone(), version, now())
            .await?;
        self.inner.tell(Event::Memory);
        Ok(self.shown(store.page(project_id, id).await?))
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_memory(
        &self,
        project_id: ProjectId,
        text: &str,
        sight: Sight,
    ) -> Result<Vec<PageFound>, CoreError> {
        Ok(self
            .inner
            .store
            .search_pages(project_id, text, sight)
            .await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn memory_notes(
        &self,
        agent_id: AgentId,
        sight: Sight,
    ) -> Result<Vec<Note>, CoreError> {
        Ok(self.inner.store.notes(agent_id, sight).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_memory_note(
        &self,
        sight: Sight,
        id: NoteId,
        by: PersonId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_note(sight, id, by).await?;
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// Keeps or lets go what an agent proposed.
    ///
    /// # Errors
    ///
    /// Fails when the text is too long, or the page changed after the proposal was written and no
    /// text was chosen.
    pub async fn answer_proposal(
        &self,
        sight: Sight,
        answer: ProposalAnswer,
    ) -> Result<(), CoreError> {
        if let Some(text) = &answer.text {
            fits(text, LONGEST_PAGE)?;
        }
        self.inner
            .store
            .answer_proposal(sight, answer, now())
            .await?;
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// What waits for the person to say of a memory another changed, and what they asked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn note_changes(&self, person: PersonId) -> Result<Vec<NoteChange>, CoreError> {
        Ok(self.inner.store.note_changes(person).await?)
    }

    /// Lets the change of another be made, or leaves the memory as it was. Only who wrote it
    /// says.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_note_change(
        &self,
        person: PersonId,
        id: NoteId,
        accept: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        let group = store
            .answer_group_change(person.clone(), id.clone(), accept)
            .await?;
        if let Some(conversation_id) = group {
            self.group_fact_changed(conversation_id);
            return Ok(());
        }
        let waiting = store.take_note_change(person.clone(), id.clone()).await?;
        match waiting.filter(|_| accept) {
            Some(Some(text)) => {
                let sight = Some(person);
                self.correct_fact(sight, id, &text, None, None).await
            }
            Some(None) => {
                self.remove_memory_note(Some(person.clone()), id, person)
                    .await
            }
            None => {
                self.inner.tell(Event::Memory);
                Ok(())
            }
        }
    }

    /// A page of the sentences known to the person, or of the archive.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn facts(
        &self,
        sight: Sight,
        archived: bool,
        page: u32,
    ) -> Result<Vec<Fact>, CoreError> {
        Ok(self.inner.store.facts(sight, archived, page).await?)
    }

    /// # Errors
    ///
    /// Fails when the person sees no such memory, the text is empty or too long, or it is pinned
    /// and no longer fits.
    pub async fn correct_fact(
        &self,
        sight: Sight,
        id: NoteId,
        text: &str,
        subject: Option<FactSubject>,
        until: Option<&str>,
    ) -> Result<(), CoreError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(CoreError::Invalid("the note is empty"));
        }
        fits(text, LONGEST_NOTE)?;
        let text = text.to_owned();
        // Empty takes the last day away, which the store is told as empty too.
        let until = match until {
            Some(until) => Some(last_day(until)?.unwrap_or_default()),
            None => None,
        };
        self.inner
            .store
            .correct_fact(sight, id, text, subject, until, now())
            .await?;
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person sees no such memory, or there is no room left among the pinned.
    pub async fn pin_fact(&self, sight: Sight, id: NoteId, pinned: bool) -> Result<(), CoreError> {
        self.inner.store.pin_fact(sight, id, pinned, now()).await?;
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person sees no such memory.
    pub async fn confirm_fact(&self, sight: Sight, id: NoteId) -> Result<(), CoreError> {
        self.inner.store.confirm_fact(sight, id, now()).await?;
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person sees no such memory.
    pub async fn restore_fact(&self, sight: Sight, id: NoteId) -> Result<(), CoreError> {
        self.inner.store.restore_fact(sight, id, now()).await?;
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person sees no such memory.
    pub async fn fact_history(&self, sight: Sight, id: NoteId) -> Result<Vec<Former>, CoreError> {
        Ok(self.inner.store.fact_history(sight, id).await?)
    }
}

/// The draft as it is kept.
fn checked(mut draft: PageDraft) -> Result<PageDraft, CoreError> {
    draft.title = named(&draft.title)?;
    draft.folder = foldered(&draft.folder)?;
    fits(&draft.text, LONGEST_PAGE)?;
    Ok(draft)
}

/// A title that a `[[link]]` can hold.
/// The last day a note holds, as it was written; `None` when nothing was.
fn last_day(written: &str) -> Result<Option<String>, CoreError> {
    let written = written.trim();
    if written.is_empty() {
        return Ok(None);
    }
    let day: Date = written
        .parse()
        .map_err(|_| CoreError::Invalid("the last day is not a date, YYYY-MM-DD"))?;
    Ok(Some(day.to_string()))
}

fn named(title: &str) -> Result<String, CoreError> {
    let title = title.trim();
    let is_title = (1..=LONGEST_PAGE_TITLE).contains(&title.chars().count())
        && !title.contains(['[', ']'])
        && !title.contains(char::is_control);
    if !is_title {
        return Err(CoreError::Invalid("this title cannot be used"));
    }
    Ok(title.to_owned())
}

/// Folders are one level deep.
fn foldered(folder: &str) -> Result<String, CoreError> {
    let folder = folder.trim();
    if folder.chars().count() > LONGEST_FOLDER
        || folder.contains('/')
        || folder.contains(char::is_control)
    {
        return Err(CoreError::Invalid("this folder name cannot be used"));
    }
    Ok(folder.to_owned())
}

pub(crate) fn fits(text: &str, longest: usize) -> Result<(), CoreError> {
    if text.len() > longest {
        return Err(CoreError::Invalid("the text is too long"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_fits_in_a_link_and_a_folder_is_one_level() {
        assert_eq!(named(" Regras ").ok().as_deref(), Some("Regras"));
        for title in ["", "  ", "a]b", "a\nb", &"a".repeat(LONGEST_PAGE_TITLE + 1)] {
            assert!(named(title).is_err(), "{title}");
        }
        assert_eq!(foldered("").ok().as_deref(), Some(""));
        assert!(foldered("a/b").is_err());
        assert!(fits(&"é".repeat(LONGEST_NOTE), LONGEST_NOTE).is_err());
    }
}
