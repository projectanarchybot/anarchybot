//! The commands of bots that prepare themselves and of memory: the questions before one is made,
//! its trials and what it studies, who takes care of it, the skills of each, the bot offered for
//! what keeps being asked, the changes that wait for who wrote a memory and what a group knows.

use anarchy_core::{CoreError, Learnt, Question, Studied};
use anarchy_store::{
    AgentId, BotOffer, ConversationId, Engine, GroupFact, NoteChange, NoteId, PersonId, ProjectId,
    ProposalId, SkillId, SkillUsers, Trials,
};
use serde::{Deserialize, Serialize};

use crate::{session::Session, wire::Payload};

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PreparedCommand {
    /// Asked before a bot is made. Answered when the model has answered.
    AskToPrepare {
        engine: Engine,
        model: String,
        name: String,
        job: String,
    },
    BotTrials {
        agent_id: AgentId,
    },
    PutBotTrials {
        agent_id: AgentId,
        trials: Vec<TrialAsked>,
    },
    /// Answered when the bot has answered every question.
    RunBotTrials {
        agent_id: AgentId,
        project_id: ProjectId,
    },
    /// Answered when what was given was read.
    StudyBot {
        agent_id: AgentId,
        project_id: ProjectId,
        given: Studied,
    },
    SkillUsers {
        id: SkillId,
    },
    ShareSkill {
        id: SkillId,
        agent_ids: Vec<AgentId>,
        everyone: bool,
    },
    BotOffer {
        conversation_id: ConversationId,
    },
    /// Taken or refused, it is not offered again.
    AnswerBotOffer {
        id: ProposalId,
    },
    BotCarer {
        agent_id: AgentId,
    },
    SetBotCarer {
        agent_id: AgentId,
        #[serde(default)]
        person: Option<PersonId>,
    },
    NoteChanges,
    AnswerNoteChange {
        id: NoteId,
        accept: bool,
    },
    GroupFacts {
        conversation_id: ConversationId,
    },
    PutGroupFact {
        conversation_id: ConversationId,
        #[serde(default)]
        id: Option<NoteId>,
        text: String,
    },
    RemoveGroupFact {
        conversation_id: ConversationId,
        id: NoteId,
    },
}

#[derive(Debug, Deserialize)]
pub(crate) struct TrialAsked {
    ask: String,
    expect: String,
}

/// What these answer with.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Prepared {
    Questions(Vec<Question>),
    Trials(Trials),
    Learnt(Learnt),
    SkillUsers(SkillUsers),
    /// Absent when nothing is offered.
    BotOffered(Option<BotOffer>),
    /// Absent when nobody in particular takes care of it.
    BotCarer(Option<PersonId>),
    NoteChanges(Vec<NoteChange>),
    GroupFacts(Vec<GroupFact>),
}

fn answered(prepared: Prepared) -> Payload {
    Payload::Prepared(prepared)
}

impl Session {
    /// Starts one that asks a model, which is answered when it has while the tab goes on. Gives
    /// back one that is done at once.
    pub(crate) fn prepare_apart(
        &self,
        request: u64,
        command: PreparedCommand,
    ) -> Option<PreparedCommand> {
        match command {
            PreparedCommand::AskToPrepare {
                engine,
                model,
                name,
                job,
            } => {
                self.later(request, move |app, who| async move {
                    let asked = app
                        .core
                        .questions_for(who.person, engine, model, &name, &job);
                    Ok(answered(Prepared::Questions(asked.await?)))
                });
            }
            PreparedCommand::RunBotTrials {
                agent_id,
                project_id,
            } => {
                self.later(request, move |app, who| async move {
                    let run = app.core.run_trials(who.person, agent_id, project_id);
                    Ok(answered(Prepared::Trials(run.await?)))
                });
            }
            PreparedCommand::StudyBot {
                agent_id,
                project_id,
                given,
            } => {
                self.later(request, move |app, who| async move {
                    let studied = app.core.study(who.person, agent_id, project_id, given);
                    Ok(answered(Prepared::Learnt(studied.await?)))
                });
            }
            other => return Some(other),
        }
        None
    }

    /// Does one of the others.
    pub(crate) async fn prepared(
        &self,
        command: PreparedCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let done = match command {
            // Answered apart, above.
            PreparedCommand::AskToPrepare { .. }
            | PreparedCommand::RunBotTrials { .. }
            | PreparedCommand::StudyBot { .. } => return Ok(None),
            PreparedCommand::BotTrials { agent_id } => {
                Prepared::Trials(core.trials(person, agent_id).await?)
            }
            PreparedCommand::PutBotTrials { agent_id, trials } => {
                let trials = trials.into_iter().map(|one| (one.ask, one.expect));
                Prepared::Trials(core.put_trials(person, agent_id, trials.collect()).await?)
            }
            PreparedCommand::SkillUsers { id } => {
                let mut users = core.skill_users(id).await?;
                let unused = core.bot_limits(&person).await?.unused;
                users.used.retain(|one| !unused.contains(&one.agent_id));
                Prepared::SkillUsers(users)
            }
            PreparedCommand::ShareSkill {
                id,
                agent_ids,
                everyone,
            } => {
                core.share_skill(id, agent_ids, everyone).await?;
                return Ok(None);
            }
            PreparedCommand::BotOffer { conversation_id } => {
                Prepared::BotOffered(core.bot_offer(person, conversation_id).await?)
            }
            PreparedCommand::AnswerBotOffer { id } => {
                core.answer_bot_offer(person, id).await?;
                return Ok(None);
            }
            PreparedCommand::BotCarer { agent_id } => {
                Prepared::BotCarer(core.carer(agent_id).await?)
            }
            PreparedCommand::SetBotCarer {
                agent_id,
                person: carer,
            } => {
                core.set_carer(agent_id, carer).await?;
                return Ok(None);
            }
            PreparedCommand::NoteChanges => Prepared::NoteChanges(core.note_changes(person).await?),
            PreparedCommand::AnswerNoteChange { id, accept } => {
                core.answer_note_change(person, id, accept).await?;
                return Ok(None);
            }
            PreparedCommand::GroupFacts { conversation_id } => {
                Prepared::GroupFacts(core.group_facts(conversation_id).await?)
            }
            PreparedCommand::PutGroupFact {
                conversation_id,
                id,
                text,
            } => {
                core.put_group_fact(conversation_id, person, id, &text)
                    .await?;
                return Ok(None);
            }
            PreparedCommand::RemoveGroupFact {
                conversation_id,
                id,
            } => {
                core.remove_group_fact(conversation_id, person, id).await?;
                return Ok(None);
            }
        };
        Ok(Some(answered(done)))
    }
}
