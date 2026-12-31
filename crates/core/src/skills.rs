//! The skills of the team, as the person reads and changes them.

pub(crate) mod files;
pub(crate) mod import;
pub(crate) mod proof;
pub(crate) mod tools;

use std::path::{Path, PathBuf};

use anarchy_store::{
    AgentId, ProposalId, Sight, Skill, SkillDraft, SkillFile, SkillId, SkillUsers, SkillVersion,
    SkillsOverview,
};

use self::import::FoundSkill;
use crate::{Core, CoreError, Event, attachments, memory::fits, now};

pub(crate) const LONGEST_SKILL_NAME: usize = 60;
/// Characters of the line that says what a skill is for.
pub(crate) const LONGEST_ABOUT: usize = 160;
/// In bytes: a text is read whole by the agent that asks for it.
pub(crate) const LONGEST_TEXT: usize = 32_000;
/// Characters of why a change of a skill is suggested.
pub(crate) const LONGEST_REASON: usize = 200;

impl Core {
    /// The skills there are, and what waits for the person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skills(&self, sight: Sight) -> Result<SkillsOverview, CoreError> {
        Ok(self.inner.store.skills(sight).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_proposals_waiting(&self, sight: Sight) -> Result<u32, CoreError> {
        Ok(self.inner.store.skill_proposals_waiting(sight).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such skill.
    pub async fn skill(&self, id: SkillId) -> Result<Skill, CoreError> {
        Ok(self.inner.store.skill(id).await?)
    }

    /// Who uses a skill, and how often.
    ///
    /// # Errors
    ///
    /// Fails when there is no such skill.
    pub async fn skill_users(&self, id: SkillId) -> Result<SkillUsers, CoreError> {
        Ok(self.inner.store.skill_users(id).await?)
    }

    /// Gives a skill to these bots, or with `everyone` to all of them and the ones to come.
    ///
    /// # Errors
    ///
    /// Fails when there is no such skill.
    pub async fn share_skill(
        &self,
        id: SkillId,
        agent_ids: Vec<AgentId>,
        everyone: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.share_skill(id, agent_ids, everyone).await?;
        self.inner.tell(Event::Skills);
        Ok(())
    }

    /// Creates a skill, or changes one, and returns it as it was saved. `answers` is the
    /// suggestion of an agent the person accepts with it.
    ///
    /// # Errors
    ///
    /// Fails when the skill is not valid, another has its name, there are too many, or it changed
    /// after the version the draft was written from.
    pub async fn save_skill(
        &self,
        draft: SkillDraft,
        answers: Option<ProposalId>,
    ) -> Result<Skill, CoreError> {
        let draft = checked(draft)?;
        let id = draft.id.clone();
        let store = &self.inner.store;
        store.save_skill(draft, answers, now()).await?;
        self.inner.tell(Event::Skills);
        Ok(store.skill(id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_skill(&self, id: SkillId) -> Result<(), CoreError> {
        self.inner.store.remove_skill(id).await?;
        self.inner.tell(Event::Skills);
        Ok(())
    }

    /// What a skill was before, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_versions(&self, id: SkillId) -> Result<Vec<SkillVersion>, CoreError> {
        Ok(self.inner.store.skill_versions(id).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such version, or another skill has its name now.
    pub async fn restore_skill_version(
        &self,
        id: SkillId,
        version: u32,
    ) -> Result<Skill, CoreError> {
        let store = &self.inner.store;
        store.restore_skill(id.clone(), version, now()).await?;
        self.inner.tell(Event::Skills);
        Ok(store.skill(id).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn refuse_skill_proposal(&self, id: ProposalId) -> Result<(), CoreError> {
        self.inner.store.refuse_skill_proposal(id).await?;
        self.inner.tell(Event::Skills);
        Ok(())
    }

    /// The skills a folder of this computer has, to choose which to bring. Nothing is kept.
    ///
    /// # Errors
    ///
    /// Fails when it is not a folder that can be read.
    pub async fn read_skill_folder(&self, folder: &str) -> Result<Vec<FoundSkill>, CoreError> {
        of_folder(folder, import::read_folder).await
    }

    /// Keeps the files that come with the skill of a folder, to be saved with it.
    ///
    /// # Errors
    ///
    /// Fails when the folder has no skill, or a file cannot be read or kept.
    pub async fn keep_skill_folder_files(&self, folder: &str) -> Result<Vec<SkillFile>, CoreError> {
        let mut kept = Vec::new();
        for (name, data) in of_folder(folder, import::read_files).await? {
            let name = attachments::shown(&name);
            kept.push(self.inner.store.keep_skill_file(name, data, now()).await?);
        }
        Ok(kept)
    }
}

/// Reads something of a folder of this computer, off the threads that serve.
async fn of_folder<T: Send + 'static>(
    folder: &str,
    read: fn(&Path) -> Result<T, CoreError>,
) -> Result<T, CoreError> {
    let folder = PathBuf::from(folder);
    if !folder.is_absolute() {
        return Err(CoreError::Folder);
    }
    let done = tokio::task::spawn_blocking(move || read(&folder)).await;
    done.map_err(|_| CoreError::Folder)?
}

/// The draft as it is kept.
pub(crate) fn checked(mut draft: SkillDraft) -> Result<SkillDraft, CoreError> {
    draft.name = line(&draft.name, LONGEST_SKILL_NAME)?;
    draft.about = line(&draft.about, LONGEST_ABOUT)?;
    text_of(&draft.text)?;
    Ok(draft)
}

/// Something to be read in one line.
pub(crate) fn line(text: &str, longest: usize) -> Result<String, CoreError> {
    let text = text.trim();
    let is_line = (1..=longest).contains(&text.chars().count()) && !text.contains(char::is_control);
    if !is_line {
        return Err(CoreError::Invalid("this has to be one short line"));
    }
    Ok(text.to_owned())
}

pub(crate) fn text_of(text: &str) -> Result<(), CoreError> {
    if text.trim().is_empty() {
        return Err(CoreError::Invalid("the text is empty"));
    }
    fits(text, LONGEST_TEXT)
}
