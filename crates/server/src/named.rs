//! What a command names that may be somebody's, so that the one rule is asked about each before
//! it is done. A thing one may not see answers exactly as one that does not exist: its id is
//! changed for one nothing has.

use anarchy_store::{
    AgentId, ApprovalId, AttachmentId, ConversationId, FlowRunId, FolderId, Named, PageId,
    ProposalId, RoutineId,
};

use crate::wire::{Command, GeneralCommand};

pub(crate) enum Thing<'a> {
    Conversation(&'a mut ConversationId),
    /// One the command creates when it is not there: another's is refused, as no id can be taken.
    Made(Named),
    Bot(&'a mut AgentId),
    ChangedBot(&'a mut AgentId),
    /// Those of a list that are not usable are left out of it.
    Bots(&'a mut Vec<AgentId>),
    Routine(&'a mut RoutineId),
    Folder(&'a mut FolderId),
    Page(&'a mut PageId),
    Approval(&'a mut ApprovalId),
    FlowRun(&'a mut FlowRunId),
    Attachment(&'a mut AttachmentId),
    SkillProposal(&'a mut ProposalId),
}

impl Thing<'_> {
    /// What to ask about.
    pub(crate) fn named(&self) -> Vec<Named> {
        match self {
            Self::Conversation(id) => vec![Named::Conversation((*id).clone())],
            Self::Made(named) => vec![named.clone()],
            Self::Bot(id) | Self::ChangedBot(id) => vec![Named::Agent((*id).clone())],
            Self::Bots(ids) => ids.iter().cloned().map(Named::Agent).collect(),
            Self::Routine(id) => vec![Named::Routine((*id).clone())],
            Self::Folder(id) => vec![Named::Folder((*id).clone())],
            Self::Page(id) => vec![Named::Page((*id).clone())],
            Self::Approval(id) => vec![Named::Approval((*id).clone())],
            Self::FlowRun(id) => vec![Named::FlowRun((*id).clone())],
            Self::Attachment(id) => vec![Named::Attachment((*id).clone())],
            Self::SkillProposal(id) => vec![Named::SkillProposal((*id).clone())],
        }
    }

    /// Makes it name nothing.
    pub(crate) fn vanish(&mut self) {
        match self {
            Self::Conversation(id) => **id = ConversationId::random(),
            Self::Bot(id) | Self::ChangedBot(id) => **id = AgentId::random(),
            Self::Routine(id) => **id = RoutineId::random(),
            Self::Folder(id) => **id = FolderId::random(),
            Self::Page(id) => **id = PageId::random(),
            Self::Approval(id) => **id = ApprovalId::random(),
            Self::FlowRun(id) => **id = FlowRunId::random(),
            Self::Attachment(id) => **id = AttachmentId::random(),
            Self::SkillProposal(id) => **id = ProposalId::random(),
            // Refused whole, and filtered one by one.
            Self::Made(_) | Self::Bots(_) => {}
        }
    }
}

/// Everything of somebody's that `command` names. Without a wildcard, so that a new command does
/// not build until someone says what it names.
pub(crate) fn things(command: &mut Command) -> Vec<Thing<'_>> {
    use Thing::{
        Approval, Attachment, Bot, Bots, ChangedBot, Conversation, FlowRun, Folder, Made, Page,
        Routine, SkillProposal,
    };
    match command {
        Command::Open { conversation_id }
        | Command::Older {
            conversation_id, ..
        }
        | Command::Sources {
            conversation_id, ..
        }
        | Command::Send {
            conversation_id, ..
        }
        | Command::Topics { conversation_id }
        | Command::KeepHere {
            conversation_id, ..
        }
        | Command::RenameConversation {
            conversation_id, ..
        }
        | Command::RemoveConversation { conversation_id }
        | Command::CallStart {
            conversation_id, ..
        }
        | Command::Typing {
            conversation_id, ..
        }
        | Command::WholeFile {
            conversation_id, ..
        } => vec![Conversation(conversation_id)],
        Command::Watching { conversation_id } => {
            conversation_id.iter_mut().map(Conversation).collect()
        }
        Command::Separate {
            conversation_id,
            new_conversation_id,
            ..
        } => vec![
            Made(Named::Conversation(new_conversation_id.clone())),
            Conversation(conversation_id),
        ],
        Command::Steer {
            conversation_id,
            agent_id,
            ..
        }
        | Command::Reassign {
            conversation_id,
            agent_id,
            ..
        }
        | Command::Stop {
            conversation_id,
            agent_id,
        }
        | Command::Resume {
            conversation_id,
            agent_id,
        }
        | Command::WaitReset {
            conversation_id,
            agent_id,
        } => vec![Conversation(conversation_id), Bot(agent_id)],
        Command::Create {
            conversation_id,
            agent_ids,
            folder_id,
            ..
        } => {
            let mut things = vec![
                Made(Named::Conversation(conversation_id.clone())),
                Bots(agent_ids),
            ];
            things.extend(folder_id.iter_mut().map(Folder));
            things
        }
        Command::MoveConversation {
            conversation_id,
            folder_id,
        } => {
            let mut things = vec![Conversation(conversation_id)];
            things.extend(folder_id.iter_mut().map(Folder));
            things
        }
        Command::RemoveAttachment {
            conversation_id,
            id,
        } => vec![Conversation(conversation_id), Attachment(id)],
        Command::KeepDocument { attachment_id, .. } => vec![Attachment(attachment_id)],
        Command::StartAssistant {
            agent_id,
            conversation_id,
            ..
        } => vec![
            Made(Named::Agent(agent_id.clone())),
            Made(Named::Conversation(conversation_id.clone())),
        ],
        Command::RunFlow {
            conversation_id, ..
        } => vec![Made(Named::Conversation(conversation_id.clone()))],
        Command::TestAutomation {
            automation,
            conversation_id,
        } => {
            let mut things = vec![Made(Named::Conversation(conversation_id.clone()))];
            things.extend(
                automation
                    .steps
                    .iter_mut()
                    .map(|step| Bot(&mut step.agent_id)),
            );
            things
        }
        Command::PutAutomation { automation } => automation
            .steps
            .iter_mut()
            .map(|step| Bot(&mut step.agent_id))
            .collect(),
        Command::PutFlow { steps, .. } => steps
            .iter_mut()
            .filter_map(|step| step.agent_id.as_mut().map(Bot))
            .collect(),
        Command::PutRoutine { routine } => vec![
            Made(Named::Routine(routine.id.clone())),
            Bot(&mut routine.agent_id),
        ],
        Command::RemoveRoutine { id }
        | Command::RunRoutine { id }
        | Command::NewCallAddress { id } => vec![Routine(id)],
        Command::Answer { approval_id, .. } | Command::CallCardShown { approval_id, .. } => {
            vec![Approval(approval_id)]
        }
        Command::StopFlow { run_id } => vec![FlowRun(run_id)],
        Command::PutFolder { id, .. } => vec![Made(Named::Folder(id.clone()))],
        Command::RemoveFolder { id } => vec![Folder(id)],
        Command::MemoryPage { id }
        | Command::RemoveMemoryPage { id }
        | Command::MemoryVersions { id }
        | Command::RestoreMemoryVersion { id, .. } => vec![Page(id)],
        Command::PutMemoryPage { page } => vec![Made(Named::Page(page.id.clone()))],
        Command::UpdateAgent { agent_id, .. }
        | Command::RemoveAgent { agent_id }
        | Command::SetTrust { agent_id, .. } => vec![ChangedBot(agent_id)],
        Command::Profile { agent_id }
        | Command::BotPeople { agent_id }
        | Command::SetBotPeople { agent_id, .. }
        | Command::MadeBy { agent_id }
        | Command::MemoryNotes { agent_id }
        | Command::Trust { agent_id } => vec![Bot(agent_id)],
        Command::Deeds { agent_id } | Command::Items { agent_id, .. } => {
            agent_id.iter_mut().map(Bot).collect()
        }
        Command::PutGroup { agent_ids, .. } | Command::PutSecret { agent_ids, .. } => {
            vec![Bots(agent_ids)]
        }
        Command::PutRole { named } => named.bots.iter_mut().map(Bots).collect(),
        Command::PutSkill { skill, answers } => {
            let mut things = vec![Bots(&mut skill.agent_ids)];
            things.extend(answers.iter_mut().map(SkillProposal));
            things
        }
        Command::RefuseSkillProposal { id } => vec![SkillProposal(id)],
        Command::General(GeneralCommand::SetBotDefault { agents, .. }) => vec![Bots(agents)],
        // What these name is theirs who asks by the query that does them, is everybody's, or is
        // made anew.
        Command::Start { .. }
        | Command::LivePages
        | Command::LivePage { .. }
        | Command::TickPage { .. }
        | Command::KeepPage { .. }
        | Command::SharePage { .. }
        | Command::RestorePage { .. }
        | Command::RemovePage { .. }
        | Command::LinkPage { .. }
        | Command::UnlinkPage { .. }
        | Command::PrivateConversations
        | Command::Answered
        | Command::Home
        | Command::SetLimit { .. }
        | Command::SetDayLimit { .. }
        | Command::SetKeptPercent { .. }
        | Command::SetSpare { .. }
        | Command::AccountLimits
        | Command::Voice
        | Command::VoiceInstall { .. }
        | Command::VoiceCancel
        | Command::CallBack { .. }
        | Command::CallHangUp { .. }
        | Command::CallPlayed { .. }
        | Command::VoiceRemove
        | Command::CreateAgent { .. }
        | Command::SetMode { .. }
        | Command::Persona
        | Command::SetPersona { .. }
        | Command::ReadyBots
        | Command::AddBot { .. }
        | Command::Handoffs { .. }
        | Command::Assemble { .. }
        | Command::StopAssembly
        | Command::Project { .. }
        | Command::Folders { .. }
        | Command::AddProject { .. }
        | Command::Search { .. }
        | Command::Usage { .. }
        | Command::Settings
        | Command::SetKey { .. }
        | Command::Connect { .. }
        | Command::PutAccount { .. }
        | Command::UseAccount { .. }
        | Command::RemoveAccount { .. }
        | Command::Tools { .. }
        | Command::InstallTool { .. }
        | Command::UpdateTool { .. }
        | Command::StopInstalling
        | Command::RemoveTool { .. }
        | Command::TryTool { .. }
        | Command::SaveTool { .. }
        | Command::SetNewBot { .. }
        | Command::SetAccountChoices { .. }
        | Command::PutProvider { .. }
        | Command::RemoveProvider { .. }
        | Command::TestProvider { .. }
        | Command::RemoveSecret { .. }
        | Command::PutConnector { .. }
        | Command::RemoveConnector { .. }
        | Command::SignIn { .. }
        | Command::FinishSignIn { .. }
        | Command::SignOut { .. }
        | Command::BackUp
        | Command::ExportPlan
        | Command::Export { .. }
        | Command::EndSession { .. }
        | Command::NewCode
        | Command::Places
        | Command::SetPrivate { .. }
        | Command::Pair
        | Command::Subscribe { .. }
        | Command::Unsubscribe
        | Command::SetNotices { .. }
        | Command::SetNoticeText { .. }
        | Command::ConnectTelegram { .. }
        | Command::NewTelegramCode
        | Command::DisconnectTelegram
        | Command::ConnectWhatsapp { .. }
        | Command::NewWhatsappCode
        | Command::DisconnectWhatsapp
        | Command::UntieChat { .. }
        | Command::MoveItem { .. }
        | Command::StartItem { .. }
        | Command::SaveItem { .. }
        | Command::FinishItem { .. }
        | Command::Money { .. }
        | Command::ItemLists
        | Command::ItemChanges { .. }
        | Command::ChangeList { .. }
        | Command::RemoveItem { .. }
        | Command::UndoItem { .. }
        | Command::ItemHistory { .. }
        | Command::Rules
        | Command::AddRule { .. }
        | Command::RemoveRule { .. }
        | Command::UndoDeed { .. }
        | Command::WriteFrom { .. }
        | Command::UndoAdjustment { .. }
        | Command::SetDevice { .. }
        | Command::Arrange { .. }
        | Command::StartMenu { .. }
        | Command::RevealItemField { .. }
        | Command::Quiet { .. }
        | Command::Routines
        | Command::Terminals
        | Command::OpenTerminal { .. }
        | Command::ResizeTerminal { .. }
        | Command::CloseTerminal { .. }
        | Command::SetTerminal { .. }
        | Command::PreviewPorts
        | Command::OpenPreview { .. }
        | Command::RemoveGroup { .. }
        | Command::Flows
        | Command::AcceptFlow { .. }
        | Command::RemoveFlow { .. }
        | Command::Calendars
        | Command::AddCalendar { .. }
        | Command::RemoveCalendar { .. }
        | Command::RefreshCalendars
        | Command::PutEvent { .. }
        | Command::MailAccounts
        | Command::AddMailAccount { .. }
        | Command::RemoveMailAccount { .. }
        | Command::RefreshMail
        | Command::MailList { .. }
        | Command::MailMessage { .. }
        | Command::MailDrafts
        | Command::PutMailDraft { .. }
        | Command::RemoveMailDraft { .. }
        | Command::SendMailDraft { .. }
        | Command::SortMail { .. }
        | Command::UndoMailSort
        | Command::UnsubscribeMail { .. }
        | Command::MailAwaited
        | Command::StopAwaitingMail { .. }
        | Command::Agenda { .. }
        | Command::NewCalendarFeed
        | Command::EndCalendarFeed
        | Command::Waits
        | Command::CancelWait { .. }
        | Command::KeepRoutines { .. }
        | Command::Automations
        | Command::SetAutomation { .. }
        | Command::RemoveAutomation { .. }
        | Command::Memory
        | Command::SearchMemory { .. }
        | Command::RemoveMemoryNote { .. }
        | Command::AnswerProposal { .. }
        | Command::Facts { .. }
        | Command::CorrectFact { .. }
        | Command::RestoreFact { .. }
        | Command::PinFact { .. }
        | Command::ConfirmFact { .. }
        | Command::FactHistory { .. }
        | Command::ImportMemory { .. }
        | Command::AnswerImports { .. }
        | Command::MemoryFindings
        | Command::AnswerFinding { .. }
        | Command::SetTidying { .. }
        | Command::DocumentFiles
        | Command::Skills
        | Command::Skill { .. }
        | Command::RemoveSkill { .. }
        | Command::SkillVersions { .. }
        | Command::RestoreSkillVersion { .. }
        | Command::SkillFolder { .. }
        | Command::People
        | Command::Invite { .. }
        | Command::InviteLink { .. }
        | Command::RemoveInvite { .. }
        | Command::SetRole { .. }
        | Command::RemovePerson { .. }
        | Command::RemoveRole { .. }
        | Command::Shares
        | Command::SetShare { .. }
        | Command::Rename { .. }
        | Command::General(
            GeneralCommand::Read
            | GeneralCommand::SetPace { .. }
            | GeneralCommand::SetTimeZone { .. }
            | GeneralCommand::LookProgram
            | GeneralCommand::UpdateProgram
            | GeneralCommand::SetSelfUpdate { .. }
            | GeneralCommand::Restart { .. }
            | GeneralCommand::StopProgram { .. }
            | GeneralCommand::UndoBotDefault,
        ) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use anyhow::{Context, Result};
    use serde_json::Value;

    use super::*;

    /// Commands whose ids this place does not ask about, each for one of these reasons.
    const ELSEWHERE: &[&str] = &[
        // Looked up for the person who asks, by the query that does them: pages, things, mail,
        // calendars and what is known of each.
        "livePage",
        "tickPage",
        "keepPage",
        "sharePage",
        "restorePage",
        "removePage",
        "linkPage",
        "unlinkPage",
        "itemHistory",
        "moveItem",
        "startItem",
        "finishItem",
        "removeItem",
        "undoItem",
        "revealItemField",
        "removeCalendar",
        "removeMailAccount",
        "mailMessage",
        "removeMailDraft",
        "sendMailDraft",
        "unsubscribeMail",
        "stopAwaitingMail",
        "answerProposal",
        "removeMemoryNote",
        "correctFact",
        "restoreFact",
        "pinFact",
        "confirmFact",
        "factHistory",
        "answerFinding",
        "arrange",
        "undoAdjustment",
        "endSession",
        "removeRule",
        "undoDeed",
        "cancelWait",
        "callBack",
        "callHangUp",
        "callPlayed",
        // Of everybody.
        "project",
        "skill",
        "skillVersions",
        "restoreSkillVersion",
        "removeSkill",
        "removeGroup",
        "acceptFlow",
        "removeFlow",
        "setAutomation",
        "removeAutomation",
        // Made anew.
        "createAgent",
        "addBot",
        // Of the installation, which the role holds.
        "setRole",
        "inviteLink",
        "removeInvite",
        "removePerson",
        "removeRole",
        "putAccount",
        "useAccount",
        "removeAccount",
        "putProvider",
        "removeProvider",
        "installTool",
        "updateTool",
        "removeTool",
        "putConnector",
        "removeConnector",
        "signIn",
        "signOut",
        "removeSecret",
        "resizeTerminal",
        "closeTerminal",
        "connectWhatsapp",
    ];

    fn carries_an_id(written: &Value) -> bool {
        match written {
            Value::Object(fields) => fields.iter().any(|(name, value)| {
                let id = name == "id" || name.ends_with("Id") || name.ends_with("Ids");
                (id && !value.is_null()) || carries_an_id(value)
            }),
            Value::Array(values) => values.iter().any(carries_an_id),
            _ => false,
        }
    }

    #[test]
    fn every_command_that_carries_an_id_asks_about_it() -> Result<()> {
        let table: BTreeMap<String, Vec<Value>> = serde_json::from_str(include_str!("roles.json"))?;
        for written in table.values().flatten() {
            let kind = written["type"].as_str().context("no type")?;
            let mut command: Command = serde_json::from_value(written.clone())?;
            let asks = !things(&mut command).is_empty();
            if carries_an_id(written) {
                assert!(asks || ELSEWHERE.contains(&kind), "{kind} asks nothing");
            }
        }
        Ok(())
    }
}
