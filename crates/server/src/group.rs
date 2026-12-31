//! The commands of a group and of being away: the page of the group, what a bot told one person
//! of it, who read a message, what was missed and who answers for whoever is out.

use anarchy_core::{CoreError, MissedLine};
use anarchy_store::{Absence, AgentId, ApprovalId, ConversationId, MessageId, PersonId};
use serde::{Deserialize, Serialize};

use crate::{faces::sent_photo, session::Session, wire::Payload};

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum GroupCommand {
    /// What its people tell every bot of the group.
    TellGroup {
        conversation_id: ConversationId,
        told: String,
    },
    /// Absent lets everybody write.
    SetWriters {
        conversation_id: ConversationId,
        #[serde(default)]
        writers: Option<Vec<PersonId>>,
    },
    /// In base64. Absent takes it away.
    SetGroupPhoto {
        conversation_id: ConversationId,
        #[serde(default)]
        photo: Option<String>,
    },
    StopInGroup {
        conversation_id: ConversationId,
        agent_id: AgentId,
        stopped: bool,
    },
    ShowApart {
        id: MessageId,
    },
    DropApart {
        id: MessageId,
    },
    Readers {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// Answered when the model has answered.
    SumUpMissed {
        conversation_id: ConversationId,
    },
    Away,
    GoAway {
        until: i64,
        #[serde(default)]
        delegate: Option<PersonId>,
        /// Whether routines go on, telling only what is urgent.
        routines: bool,
    },
    ComeBack,
    AnswerStandIn {
        person: PersonId,
        accept: bool,
    },
    AnswerFor {
        approval_id: ApprovalId,
        allow: bool,
    },
}

/// What these answer with.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Grouped {
    Readers(Vec<PersonId>),
    MissedLines(Vec<MissedLine>),
    StandIns(Box<Absence>),
}

impl Session {
    /// Sums up when the model has, and the tab goes on meanwhile.
    pub(crate) fn sum_up_missed(&self, request: u64, conversation_id: ConversationId) {
        self.later(request, |app, who| async move {
            let lines = app.core.sum_up_missed(conversation_id, who.person).await?;
            Ok(Payload::Grouped(Grouped::MissedLines(lines)))
        });
    }

    /// Does one of the others.
    pub(crate) async fn group(&self, command: GroupCommand) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let done = match command {
            // Answered apart, above.
            GroupCommand::SumUpMissed { .. } => return Ok(None),
            GroupCommand::Readers {
                conversation_id,
                message_id,
            } => Grouped::Readers(core.readers(conversation_id, message_id, person).await?),
            GroupCommand::Away => Grouped::StandIns(Box::new(core.away(person).await?)),
            GroupCommand::TellGroup {
                conversation_id,
                told,
            } => {
                core.tell_group(conversation_id, &told).await?;
                return Ok(None);
            }
            GroupCommand::SetWriters {
                conversation_id,
                writers,
            } => {
                core.set_writers(conversation_id, writers).await?;
                return Ok(None);
            }
            GroupCommand::SetGroupPhoto {
                conversation_id,
                photo,
            } => {
                let photo = photo.map(|photo| sent_photo(&photo)).transpose()?;
                core.set_group_photo(conversation_id, photo).await?;
                return Ok(None);
            }
            GroupCommand::StopInGroup {
                conversation_id,
                agent_id,
                stopped,
            } => {
                core.stop_in_group(conversation_id, agent_id, stopped)
                    .await?;
                return Ok(None);
            }
            GroupCommand::ShowApart { id } => {
                core.show_apart(person, id).await?;
                return Ok(None);
            }
            GroupCommand::DropApart { id } => {
                core.drop_apart(person, id).await?;
                return Ok(None);
            }
            GroupCommand::GoAway {
                until,
                delegate,
                routines,
            } => {
                core.go_away(person, until, delegate, routines).await?;
                return Ok(None);
            }
            GroupCommand::ComeBack => {
                core.come_back(person).await?;
                return Ok(None);
            }
            GroupCommand::AnswerStandIn { person: of, accept } => {
                core.answer_stand_in(person, of, accept).await?;
                return Ok(None);
            }
            GroupCommand::AnswerFor { approval_id, allow } => {
                core.answer_for(person, approval_id, allow).await?;
                return Ok(None);
            }
        };
        Ok(Some(Payload::Grouped(done)))
    }
}
