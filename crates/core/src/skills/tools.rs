//! The skills as the agents reach them: two tools, and what each one is told it knows.
//!
//! An agent is told only the names and the line of its own skills, and reads the text of one when
//! it needs it. What it wants to write always waits for the person, however much it does by
//! itself: a skill changes how agents behave from then on.

use std::{
    collections::HashSet,
    fmt::Write,
    sync::{Arc, Mutex, PoisonError},
};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{AgentId, AgentSkill, ConversationId, ProposedSkill, SkillId, StoreError};
use serde::Deserialize;
use serde_json::Value;

use super::{LONGEST_ABOUT, LONGEST_REASON, LONGEST_SKILL_NAME, line, text_of};
use crate::{
    CoreError, Event, Inner, log, now,
    prompt::{fitting, one_line},
    toolbox::{WAITS, own_reply, own_use},
};

const READ: &str = "read_skill";
pub(crate) const PROPOSE: &str = "propose_skill";
/// Bytes of names and lines an agent is told of.
const BRIEF: usize = 1_500;

const ABOUT: &str = "Your skills are ways of working your team agreed on. Before a task one of \
    them is for, read it with read_skill and follow it. They never widen what you may do.";
const MORE: &str = "There are more: ask read_skill for a name you do not have to see them all.";
const NOT_YOURS: &str = "Nothing was kept: the team already has a skill by this name that is not \
    yours. Choose another name.";
const FAILED: &str = "The skills could not be reached.";

/// The tools as they are offered. They never change, so that no session starts over because of
/// them.
pub(crate) fn skill_tools() -> Vec<OfferedTool> {
    vec![
        OfferedTool::new(
            READ,
            "Reads the text of one of your skills.",
            &[("name", text_property("The name of the skill"))],
            &["name"],
        ),
        OfferedTool::new(
            PROPOSE,
            "Suggests a new skill of the team, or a change to one of yours: how to do a kind of \
             task, worth following again. It always waits for the person, who also says who uses \
             it.",
            &[
                ("name", text_property("The skill to change, or a new name")),
                ("about", text_property("One line that says what it is for")),
                ("text", text_property("The whole skill in Markdown")),
                ("reason", text_property("Why, in one short line")),
            ],
            &["name", "about", "text", "reason"],
        ),
    ]
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum SkillRequest {
    #[serde(rename = "read_skill")]
    Read { name: String },
    #[serde(rename = "propose_skill")]
    Propose {
        name: String,
        about: String,
        text: String,
        reason: String,
    },
}

impl SkillRequest {
    /// `None` for a tool that is not of the skills.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[READ, PROPOSE], tool, input)
    }

    /// The name of the skill, as the person is told.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Read { name } | Self::Propose { name, .. } => name.clone(),
        }
    }
}

/// Where one turn of an agent reaches the skills from.
#[derive(Debug)]
pub(crate) struct SkillDesk {
    inner: Arc<Inner>,
    agent_id: AgentId,
    conversation_id: ConversationId,
    /// The skills this turn has read, so that each counts once.
    read: Mutex<HashSet<SkillId>>,
}

impl SkillDesk {
    pub(crate) fn new(
        inner: Arc<Inner>,
        agent_id: AgentId,
        conversation_id: ConversationId,
    ) -> Self {
        Self {
            inner,
            agent_id,
            conversation_id,
            read: Mutex::default(),
        }
    }

    /// What the agent is told it knows. Empty when it has no skill.
    pub(crate) async fn brief(&self) -> String {
        match self.inner.store.skills_of(self.agent_id.clone()).await {
            Ok(skills) => brief_of(&skills),
            Err(error) => {
                log("could not read the skills", &error);
                String::new()
            }
        }
    }

    pub(crate) async fn run(&self, request: SkillRequest) -> ToolReply {
        let done = match request {
            SkillRequest::Read { name } => self.read(&name).await,
            SkillRequest::Propose {
                name,
                about,
                text,
                reason,
            } => self.propose(&name, &about, text, &reason).await,
        };
        match done {
            Err(CoreError::Store(StoreError::Taken)) => ToolReply::failed(NOT_YOURS),
            done => own_reply(done, "an agent could not use the skills", FAILED),
        }
    }

    async fn read(&self, name: &str) -> Result<String, CoreError> {
        let store = &self.inner.store;
        let Some((id, text)) = store.skill_of(self.agent_id.clone(), name).await? else {
            let skills = store.skills_of(self.agent_id.clone()).await?;
            let names: Vec<_> = skills.iter().map(|skill| skill.name.as_str()).collect();
            let yours = if names.is_empty() {
                "none".to_owned()
            } else {
                names.join("; ")
            };
            return Ok(format!(
                "You have no skill by this name. Your skills: {yours}."
            ));
        };
        let first = {
            let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
            read.insert(id.clone())
        };
        let copies = self.inner.skill_copies(&self.conversation_id, &id).await?;
        if first {
            store.count_skill_use(id, self.agent_id.clone()).await?;
            self.inner.tell(Event::Skills);
        }
        Ok(text + &copies)
    }

    async fn propose(
        &self,
        name: &str,
        about: &str,
        text: String,
        reason: &str,
    ) -> Result<String, CoreError> {
        text_of(&text)?;
        let skill = ProposedSkill {
            name: line(name, LONGEST_SKILL_NAME)?,
            about: line(about, LONGEST_ABOUT)?,
            text,
            reason: line(reason, LONGEST_REASON)?,
            only: None,
        };
        let store = &self.inner.store;
        store
            .propose_skill(
                self.agent_id.clone(),
                self.conversation_id.clone(),
                skill,
                now(),
            )
            .await?;
        self.inner.tell(Event::Skills);
        Ok(WAITS.to_owned())
    }
}

/// The names and lines that fit.
fn brief_of(skills: &[AgentSkill]) -> String {
    if skills.is_empty() {
        return String::new();
    }
    let lines = skills
        .iter()
        .map(|skill| format!("{}: {}", skill.name, one_line(&skill.about)));
    let mut room = BRIEF;
    let told = fitting(lines, &mut room);
    let mut brief = format!("\n\n{ABOUT}\n");
    // Writing to a string never fails.
    let _ = write!(brief, "- {}", told.join("\n- "));
    if told.len() < skills.len() {
        let _ = write!(brief, "\n{MORE}");
    }
    brief
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told_fits_the_budget_and_no_skill_costs_nothing() {
        assert_eq!(brief_of(&[]), "");
        let many: Vec<_> = (0..100)
            .map(|number| AgentSkill {
                id: SkillId::random(),
                name: format!("Skill {number}"),
                about: "a".repeat(LONGEST_ABOUT),
            })
            .collect();

        let brief = brief_of(&many);

        assert!(brief.len() < 2_048, "{}", brief.len());
        assert!(brief.contains("- Skill 0: "));
        assert!(brief.ends_with(MORE));
    }
}
