//! The memory of the team, as the person reads and changes it.

pub(crate) mod tools;

use anarchy_store::{
    AgentId, MemoryOverview, MemoryPage, Note, NoteId, Origin, PageDraft, PageFound, PageId,
    PageVersion, ProjectId, ProposalId,
};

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
    pub async fn memory(&self, project_id: ProjectId) -> Result<MemoryOverview, CoreError> {
        Ok(self.inner.store.memory(project_id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn proposals_waiting(&self, project_id: ProjectId) -> Result<u32, CoreError> {
        Ok(self.inner.store.proposals_waiting(project_id).await?)
    }

    /// # Errors
    ///
    /// Fails when the project has no such page.
    pub async fn memory_page(
        &self,
        project_id: ProjectId,
        id: PageId,
    ) -> Result<MemoryPage, CoreError> {
        Ok(self.inner.store.page(project_id, id).await?)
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
    ) -> Result<MemoryPage, CoreError> {
        let draft = checked(draft)?;
        let id = draft.id.clone();
        let store = &self.inner.store;
        store
            .save_page(project_id.clone(), draft, Origin::default(), now())
            .await?;
        // One that was renamed begins its sessions anew.
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(store.page(project_id, id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_memory_page(
        &self,
        project_id: ProjectId,
        id: PageId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_page(project_id, id).await?;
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
        Ok(self.inner.store.page_versions(project_id, id).await?)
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
        Ok(store.page(project_id, id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_memory(
        &self,
        project_id: ProjectId,
        text: &str,
    ) -> Result<Vec<PageFound>, CoreError> {
        Ok(self.inner.store.search_pages(project_id, text).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn memory_notes(&self, agent_id: AgentId) -> Result<Vec<Note>, CoreError> {
        Ok(self.inner.store.notes(agent_id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_memory_note(&self, id: NoteId) -> Result<(), CoreError> {
        self.inner.store.remove_note(id).await?;
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Memory);
        Ok(())
    }

    /// Keeps or lets go what an agent proposed. `text` is what the person chose instead, after
    /// seeing what the page is now.
    ///
    /// # Errors
    ///
    /// Fails when the text is too long, or the page changed after the proposal was written and no
    /// text was chosen.
    pub async fn answer_proposal(
        &self,
        project_id: ProjectId,
        id: ProposalId,
        keep: bool,
        text: Option<String>,
    ) -> Result<(), CoreError> {
        if let Some(text) = &text {
            fits(text, LONGEST_PAGE)?;
        }
        self.inner
            .store
            .answer_proposal(project_id, id, keep, text, now())
            .await?;
        self.inner.tell(Event::Memory);
        Ok(())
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
