//! What a command names that may be somebody's, so that the one rule is asked about each before
//! it is done. A thing one may not see answers exactly as one that does not exist: its id is
//! changed for one nothing has.

use anarchy_core::ItemSource;
use anarchy_store::{
    AgentId, ApprovalId, AttachmentId, BotList, BotTableId, ConversationId, FlowRunId, FolderId,
    Mend, Named, PageId, ProposalId, RoutineId,
};

use crate::{
    group::GroupCommand,
    inside::InsideCommand,
    prepared::PreparedCommand,
    team_care::TeamCareCommand,
    ties::TiesCommand,
    wire::{CallCommand, CareCommand, Command, GeneralCommand, MeetingCommand, NotingCommand},
};

pub(crate) enum Thing<'a> {
    Conversation(&'a mut ConversationId),
    /// One the command creates when it is not there: another's is refused, as no id can be taken.
    Made(Named),
    Bot(&'a mut AgentId),
    ChangedBot(&'a mut AgentId),
    /// Those of a list that are not usable are left out of it. When the list replaces one that
    /// is kept, the ones of that one out of sight stay in it.
    Bots(&'a mut Vec<AgentId>, Option<BotList>),
    Routine(&'a mut RoutineId),
    Folder(&'a mut FolderId),
    Page(&'a mut PageId),
    Approval(&'a mut ApprovalId),
    FlowRun(&'a mut FlowRunId),
    Attachment(&'a mut AttachmentId),
    SkillProposal(&'a mut ProposalId),
    Table(&'a mut BotTableId),
}

impl Thing<'_> {
    /// What to ask about.
    pub(crate) fn named(&self) -> Vec<Named> {
        match self {
            Self::Conversation(id) => vec![Named::Conversation((*id).clone())],
            Self::Made(named) => vec![named.clone()],
            Self::Bot(id) | Self::ChangedBot(id) => vec![Named::Agent((*id).clone())],
            Self::Bots(ids, _) => ids.iter().cloned().map(Named::Agent).collect(),
            Self::Routine(id) => vec![Named::Routine((*id).clone())],
            Self::Folder(id) => vec![Named::Folder((*id).clone())],
            Self::Page(id) => vec![Named::Page((*id).clone())],
            Self::Approval(id) => vec![Named::Approval((*id).clone())],
            Self::FlowRun(id) => vec![Named::FlowRun((*id).clone())],
            Self::Attachment(id) => vec![Named::Attachment((*id).clone())],
            Self::SkillProposal(id) => vec![Named::SkillProposal((*id).clone())],
            Self::Table(id) => vec![Named::BotTable((*id).clone())],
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
            Self::Table(id) => **id = BotTableId::random(),
            // Refused whole, and filtered one by one.
            Self::Made(_) | Self::Bots(..) => {}
        }
    }
}

/// Takes out of a list that is shown the bots the person does not use.
pub(crate) fn out_of_sight(ids: &mut Vec<AgentId>, unused: &[AgentId]) {
    ids.retain(|id| !unused.contains(id));
}

/// Everything of somebody's that `command` names. Without a wildcard, so that a new command does
/// not build until someone says what it names.
pub(crate) fn things(command: &mut Command) -> Vec<Thing<'_>> {
    use Thing::{
        Approval, Attachment, Bot, Bots, ChangedBot, Conversation, FlowRun, Folder, Made, Page,
        Routine, SkillProposal, Table,
    };
    match command {
        Command::Uncover {
            conversation_id, ..
        } => vec![Conversation(conversation_id)],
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
        | Command::Favourite {
            conversation_id, ..
        }
        | Command::Queue {
            conversation_id, ..
        }
        | Command::Schedule {
            conversation_id, ..
        }
        | Command::Reschedule {
            conversation_id, ..
        }
        | Command::Unschedule {
            conversation_id, ..
        }
        | Command::Topics { conversation_id }
        | Command::SplitRows {
            conversation_id, ..
        }
        | Command::LookAgain {
            conversation_id, ..
        }
        | Command::Usual { conversation_id }
        | Command::KeepHere {
            conversation_id, ..
        }
        | Command::AnswerServiceOffer {
            conversation_id, ..
        }
        | Command::RenameConversation {
            conversation_id, ..
        }
        | Command::RemoveConversation { conversation_id }
        | Command::Mend {
            conversation_id, ..
        }
        | Command::ShowVersion {
            conversation_id, ..
        }
        | Command::KeepOld { conversation_id }
        | Command::Call(CallCommand::Start {
            conversation_id, ..
        })
        | Command::Meeting(MeetingCommand::Plan {
            conversation_id, ..
        })
        | Command::Noting(NotingCommand::Start {
            conversation_id, ..
        })
        | Command::Typing {
            conversation_id, ..
        }
        | Command::LearnFrom {
            conversation_id, ..
        }
        | Command::LinkTeam {
            conversation_id, ..
        }
        | Command::WholeFile {
            conversation_id, ..
        }
        | Command::React {
            conversation_id, ..
        }
        | Command::BringBack {
            conversation_id, ..
        }
        | Command::LinkCard {
            conversation_id, ..
        }
        | Command::WhyNotice {
            conversation_id, ..
        }
        | Command::QuietNotice {
            conversation_id, ..
        } => vec![Conversation(conversation_id)],
        Command::AskOnce {
            conversation_id,
            agent_id,
            ..
        } => vec![Conversation(conversation_id), Bot(agent_id)],
        Command::SendOn {
            conversation_id,
            targets,
            ..
        } => std::iter::once(conversation_id)
            .chain(targets.iter_mut().map(|to| &mut to.conversation_id))
            .map(Conversation)
            .collect(),
        Command::TakeAside {
            conversation_id,
            new_conversation_id,
            ..
        } => vec![
            Made(Named::Conversation(new_conversation_id.clone())),
            Conversation(conversation_id),
        ],
        Command::TeamCare(command) => of_team_care(command),
        // Of whoever asks, and of nothing that has an id.
        Command::Help(_) => Vec::new(),
        Command::Inside(command) => of_inside(command),
        Command::Ties(command) => of_ties(command),
        // Computers are named by the account, and nothing here has an id.
        Command::Machines(_) => Vec::new(),
        Command::Group(command) => of_group(command),
        Command::Prepared(command) => of_prepared(command),
        Command::Watching {
            conversation_id, ..
        } => {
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
        }
        | Command::StopAndSend {
            conversation_id,
            agent_id,
            ..
        } => vec![Conversation(conversation_id), Bot(agent_id)],
        Command::Create {
            conversation_id,
            agent_ids,
            folder_id,
            ..
        } => {
            let mut things = vec![
                Made(Named::Conversation(conversation_id.clone())),
                Bots(agent_ids, None),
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
        Command::ReportAnswer {
            conversation_id, ..
        } => vec![Conversation(conversation_id)],
        Command::Erase {
            conversation_id,
            attachment_id,
            ..
        } => {
            let mut things = vec![Conversation(conversation_id)];
            things.extend(attachment_id.iter_mut().map(Attachment));
            things
        }
        Command::KeepDocument { attachment_id, .. } => vec![Attachment(attachment_id)],
        Command::StartAssistant {
            bot,
            conversation_id,
            ..
        } => vec![
            Made(Named::Agent(bot.agent_id.clone())),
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
        Command::PutAutomation { automation } | Command::AutomationPast { automation } => {
            automation
                .steps
                .iter_mut()
                .map(|step| Bot(&mut step.agent_id))
                .collect()
        }
        Command::PutFlow { steps, .. } => steps
            .iter_mut()
            .filter_map(|step| step.agent_id.as_mut().map(Bot))
            .collect(),
        Command::PutRoutine { routine } => {
            let mut things = vec![
                Made(Named::Routine(routine.id.clone())),
                Bot(&mut routine.agent_id),
            ];
            things.extend(routine.rules.also.iter_mut().map(Bot));
            things
        }
        Command::RoutineCalls { id }
        | Command::RemoveRoutine { id }
        | Command::RunRoutine { id }
        | Command::AnswerRecipe { id, .. }
        | Command::NewCallAddress { id } => vec![Routine(id)],
        Command::Answer { approval_id, .. }
        | Command::Explain { approval_id }
        | Command::ReadyMessages { approval_id, .. }
        | Command::AnswerSaid { approval_id, .. }
        | Command::Call(CallCommand::CardShown { approval_id, .. })
        | Command::ShareLocation { approval_id, .. }
        | Command::WriteSignIn { approval_id, .. }
        | Command::WritePayment { approval_id, .. }
        | Command::AnswerCode { approval_id } => {
            vec![Approval(approval_id)]
        }
        Command::Call(
            CallCommand::Invite { agent_id, .. } | CallCommand::Dismiss { agent_id, .. },
        ) => vec![Bot(agent_id)],
        Command::StopFlow { run_id } => vec![FlowRun(run_id)],
        Command::MendStep { run_id, mend, .. } => {
            let mut things = vec![FlowRun(run_id)];
            if let Mend::Hand { agent_id } = mend {
                things.push(Bot(agent_id));
            }
            things
        }
        Command::RunFlowItems { source, .. } => match source {
            ItemSource::Table { id } => vec![Table(id)],
            ItemSource::List { .. } | ItemSource::Rows { .. } => Vec::new(),
        },
        Command::PutFolder { id, .. } => vec![Made(Named::Folder(id.clone()))],
        Command::RemoveFolder { id } => vec![Folder(id)],
        Command::MemoryPage { id }
        | Command::RemoveMemoryPage { id }
        | Command::MemoryVersions { id }
        | Command::RestoreMemoryVersion { id, .. } => vec![Page(id)],
        Command::PutMemoryPage { page } => vec![Made(Named::Page(page.id.clone()))],
        Command::AcceptBots { agent_id, .. } => vec![Made(Named::Agent(agent_id.clone()))],
        Command::BotFile { agent_ids, .. } => agent_ids.iter_mut().map(ChangedBot).collect(),
        // A copy carries the whole way of a bot, which is for who may change it.
        Command::DuplicateBot {
            agent_id, new_id, ..
        } => vec![Made(Named::Agent(new_id.clone())), ChangedBot(agent_id)],
        Command::UpdateAgent { agent_id, .. }
        | Command::RemoveAgent { agent_id }
        | Command::SetTrust { agent_id, .. }
        | Command::SetPayAlone { agent_id, .. } => vec![ChangedBot(agent_id)],
        Command::Profile { agent_id }
        | Command::BotPeople { agent_id }
        | Command::SetBotPeople { agent_id, .. }
        | Command::MadeBy { agent_id }
        | Command::MemoryNotes { agent_id }
        | Command::WhoWaits { agent_id, .. }
        | Command::Trust { agent_id }
        | Command::PayAlone { agent_id }
        | Command::AppTools { agent_id, .. } => vec![Bot(agent_id)],
        Command::Performance {
            conversation_id, ..
        } => conversation_id.iter_mut().map(Conversation).collect(),
        Command::Deeds { agent_id } | Command::Items { agent_id, .. } => {
            agent_id.iter_mut().map(Bot).collect()
        }
        Command::PutBrowserProfile { id, agent_ids, .. } => {
            vec![Bots(agent_ids, Some(BotList::BrowserProfile(id.clone())))]
        }
        Command::PutGroup { id, agent_ids, .. } => {
            vec![Bots(agent_ids, Some(BotList::Group(id.clone())))]
        }
        Command::PutSecret { id, agent_ids, .. } => {
            vec![Bots(agent_ids, Some(BotList::Secret(id.clone())))]
        }
        Command::PutSitePassword { id, agent_ids, .. } => {
            vec![Bots(agent_ids, Some(BotList::SitePassword(id.clone())))]
        }
        Command::PutCertificate { id, agent_ids, .. } => {
            vec![Bots(agent_ids, Some(BotList::Certificate(id.clone())))]
        }
        Command::PutRole { named } => {
            let list = BotList::Role(named.id.clone());
            let bots = named.bots.iter_mut();
            bots.map(|bots| Bots(bots, Some(list.clone()))).collect()
        }
        Command::PutSkill { skill, answers } => {
            let list = BotList::Skill(skill.id.clone());
            let mut things = vec![Bots(&mut skill.agent_ids, Some(list))];
            things.extend(answers.iter_mut().map(SkillProposal));
            things
        }
        Command::RefuseSkillProposal { id }
        | Command::ProofCost { proposal_id: id }
        | Command::ProveSkill { proposal_id: id } => vec![SkillProposal(id)],
        Command::KeepExample {
            conversation_id, ..
        } => conversation_id.iter_mut().map(Conversation).collect(),
        Command::Shelve {
            agent_id,
            folder_id,
        } => {
            let mut things = vec![Bot(agent_id)];
            things.extend(folder_id.iter_mut().map(Folder));
            things
        }
        Command::General(GeneralCommand::SetBotDefault { agents, .. }) => {
            vec![Bots(agents, None)]
        }
        // A key reaches only bots its maker uses.
        Command::Care(CareCommand::MakeAppKey { bots, .. }) => vec![Bots(bots, None)],
        Command::Invite {
            conversation_id, ..
        } => conversation_id.iter_mut().map(Conversation).collect(),
        // What these name is theirs who asks by the query that does them, is everybody's, or is
        // made anew.
        // By name, so that a new one finds its place.
        Command::AcceptFlow { .. }
        | Command::Account(_)
        | Command::AccountLimits
        | Command::AddBot { .. }
        | Command::AddCalendar { .. }
        | Command::AddMailAccount { .. }
        | Command::AddProject { .. }
        | Command::AddRule { .. }
        | Command::Agenda { .. }
        | Command::AnswerFinding { .. }
        | Command::AnswerImports { .. }
        | Command::AnswerProposal { .. }
        | Command::Answered
        | Command::Standing
        | Command::TakeBack { .. }
        | Command::RequestWaits
        | Command::SetRequestWaits { .. }
        | Command::Arrange { .. }
        | Command::Way { .. }
        | Command::AutomationRuns { .. }
        | Command::MarkPlace { .. }
        | Command::Mute { .. }
        | Command::Assemble { .. }
        | Command::Automations
        | Command::Bin
        | Command::BinBack { .. }
        | Command::BinErase { .. }
        | Command::BinEmpty
        | Command::BackUp
        | Command::BotLater
        | Command::Calendars
        | Command::Call(_)
        | Command::Meeting(
            MeetingCommand::Save { .. }
            | MeetingCommand::Start { .. }
            | MeetingCommand::Pass { .. }
            | MeetingCommand::End { .. }
            | MeetingCommand::Keep { .. }
            | MeetingCommand::Confirm { .. },
        )
        | Command::Noting(NotingCommand::Finish { .. })
        | Command::CancelWait { .. }
        | Command::ChangeList { .. }
        | Command::CloseTerminal { .. }
        | Command::ConfirmFact { .. }
        | Command::Computer
        | Command::Connect { .. }
        | Command::Entry(_)
        | Command::ConnectTelegram { .. }
        | Command::LinkTelegram { .. }
        | Command::ConnectWhatsapp { .. }
        | Command::CorrectFact { .. }
        | Command::CreateAgent { .. }
        | Command::DisconnectTelegram
        | Command::DisconnectWhatsapp
        | Command::DocumentFiles
        | Command::EndCalendarFeed
        | Command::EndSession { .. }
        | Command::Export { .. }
        | Command::ExportPlan
        | Command::Files(_)
        | Command::RemovePlace { .. }
        | Command::ReportPosition { .. }
        | Command::TakePhoneNotices { .. }
        | Command::PhoneNotices
        | Command::SetLargestFile { .. }
        | Command::FactHistory { .. }
        | Command::Facts { .. }
        | Command::FinishItem { .. }
        | Command::Flows
        | Command::FlowSources { .. }
        | Command::FlowVersions { .. }
        | Command::GoFlowItems { .. }
        | Command::RestoreFlow { .. }
        | Command::FlowForm { .. }
        | Command::PutFlowForm { .. }
        | Command::SwitchFlowForm { .. }
        | Command::NewFlowFormLink { .. }
        | Command::StopFlowItems { .. }
        | Command::Folders { .. }
        | Command::Handoffs { .. }
        | Command::Home
        | Command::ImportMemory { .. }
        | Command::InstallTool { .. }
        | Command::InviteLink { .. }
        | Command::ItemChanges { .. }
        | Command::ItemHistory { .. }
        | Command::ItemLists
        | Command::KeepPage { .. }
        | Command::InviteToEvent { .. }
        | Command::KeepRoutines { .. }
        | Command::LeaveOld { .. }
        | Command::Leaving
        | Command::Entries
        | Command::DisownEntry { .. }
        | Command::OwnData
        | Command::SetAudioDays { .. }
        | Command::Stay
        | Command::TakeOwnData
        | Command::LinkPage { .. }
        | Command::LivePage { .. }
        | Command::LivePages
        | Command::MailRules
        | Command::TryMailRule { .. }
        | Command::MailAccounts
        | Command::MailFolders { .. }
        | Command::StarMail { .. }
        | Command::MailAwaited
        | Command::MailDrafts
        | Command::MailList { .. }
        | Command::MailMessage { .. }
        | Command::MailSeen
        | Command::SaveMailRule { .. }
        | Command::RemoveMailRule { .. }
        | Command::UnsendMail { .. }
        | Command::MailReplies { .. }
        | Command::SaveMailIdentity { .. }
        | Command::AttachMailFile { .. }
        | Command::RemoveMailDraftFile { .. }
        | Command::KeepMailFile { .. }
        | Command::Memory
        | Command::FreeBusyChoices
        | Command::SetFreeBusy { .. }
        | Command::MemoryFindings
        | Command::Money { .. }
        | Command::FreeBusy { .. }
        | Command::MoveItem { .. }
        | Command::NewCalendarFeed
        | Command::EndLink
        | Command::NewTelegramCode
        | Command::NewWhatsappCode
        | Command::RetryWhatsapp
        | Command::AwaitChat { .. }
        | Command::PickChatNumber { .. }
        | Command::EndChatWait { .. }
        | Command::OpenPreview { .. }
        | Command::OpenTerminal { .. }
        | Command::Pair
        | Command::LinkExtension
        | Command::People
        | Command::Persona
        | Command::PinFact { .. }
        | Command::Places
        | Command::PreviewPorts
        | Command::PrivateConversations
        | Command::Project { .. }
        | Command::PutAccount { .. }
        | Command::PutConnector { .. }
        | Command::TestConnector { .. }
        | Command::ReadyServices
        // Whose an account is, and which bots they use, is asked where it is done.
        | Command::AskAtTheComputer { .. }
        | Command::FinishSignIn { .. }
        | Command::LinkService { .. }
        | Command::SetServiceLevels { .. }
        | Command::UnlinkService { .. }
        | Command::PutEvent { .. }
        | Command::PutMailDraft { .. }
        | Command::PutProvider { .. }
        | Command::LinkAi { .. }
        | Command::EnterAi { .. }
        | Command::Register { .. }
        | Command::Unregister { .. }
        | Command::SetVaultBots { .. }
        | Command::Quiet { .. }
        | Command::Offering { .. }
        | Command::AnswerOffer { .. }
        | Command::ReadBots { .. }
        | Command::ReadyBots
        | Command::ReadyTeams
        | Command::MakeTeam { .. }
        | Command::RefreshCalendars
        | Command::RefreshMail
        | Command::RemoveAccount { .. }
        | Command::RemoveAutomation { .. }
        | Command::RemoveCalendar { .. }
        | Command::RemoveConnector { .. }
        | Command::RemoveFlow { .. }
        | Command::PauseFlow { .. }
        | Command::RemoveGroup { .. }
        | Command::RemoveInvite { .. }
        | Command::AnswerJoin { .. }
        | Command::PeopleUse
        | Command::SetPersonLimit { .. }
        | Command::Judge { .. }
        | Command::Deliver { .. }
        | Command::TaskTeam { .. }
        | Command::LeadTask { .. }
        | Command::JoinTask { .. }
        | Command::FinishPart { .. }
        | Command::LeaveTask { .. }
        | Command::RemoveItem { .. }
        | Command::RemoveMailAccount { .. }
        | Command::RemoveMailDraft { .. }
        | Command::RemoveMemoryNote { .. }
        | Command::RemovePage { .. }
        | Command::RemovePerson { .. }
        | Command::AnswerReports
        | Command::ReportsOnward
        | Command::CloseAnswerReport { .. }
        | Command::EraseAccount
        | Command::RemoveProvider { .. }
        | Command::RemoveRole { .. }
        | Command::RemoveRule { .. }
        | Command::RemoveSecret { .. }
        | Command::KeptForPages
        | Command::SignedInSites
        | Command::LeaveSite { .. }
        | Command::VisitedAddresses
        | Command::BrowserProfiles
        | Command::RemoveBrowserProfile { .. }
        | Command::RemoveSitePassword { .. }
        | Command::RemoveCertificate { .. }
        | Command::ImportSitePasswords { .. }
        | Command::PutCard { .. }
        | Command::SetCardCeilings { .. }
        | Command::SetHiddenWord { .. }
        | Command::RemoveCard
        | Command::PutPersonalData { .. }
        | Command::RemoveSkill { .. }
        | Command::RemoveTool { .. }
        | Command::Rename { .. }
        | Command::ResizeTerminal { .. }
        | Command::RestoreFact { .. }
        | Command::RestorePage { .. }
        | Command::RestoreSkillVersion { .. }
        | Command::RevealItemField { .. }
        | Command::Routines
        | Command::RoutineCalendar(_)
        // The folders are the person's own, and what they do not see is put in none of them.
        | Command::RoutineFolders { .. }
        | Command::AutomationFolders { .. }
        | Command::Rules
        | Command::ListMore
        | Command::KeptServers
        | Command::EndVisit
        | Command::KeepServer { .. }
        | Command::ForgetServer { .. }
        | Command::SaveItem { .. }
        | Command::SaveTool { .. }
        | Command::Search { .. }
        | Command::SearchMemory { .. }
        | Command::SendMailDraft { .. }
        | Command::SetAccountChoices { .. }
        | Command::SetAutostart { .. }
        | Command::SetAwake { .. }
        | Command::SetOpening { .. }
        | Command::ShutDown
        | Command::SetBotsFolder { .. }
        | Command::SetDailyBackup { .. }
        | Command::SetAutomation { .. }
        | Command::SetDayLimit { .. }
        | Command::SetDevice { .. }
        | Command::SetKeptPercent { .. }
        | Command::SetKey { .. }
        | Command::SetLimit { .. }
        | Command::SetLinkCards { .. }
        | Command::SetMode { .. }
        | Command::SetNewBot { .. }
        | Command::SetNoticeText { .. }
        | Command::SetRemindUnread { .. }
        | Command::TestNotices { .. }
        | Command::SetNotices { .. }
        | Command::SetPersona { .. }
        | Command::SetRole { .. }
        | Command::SetShare { .. }
        | Command::SetSpare { .. }
        | Command::SetTerminal { .. }
        | Command::SetTidying { .. }
        | Command::Settings
        | Command::SharePage { .. }
        | Command::Shares
        | Command::SignIn { .. }
        | Command::SignOut { .. }
        | Command::Skill { .. }
        | Command::SkillFolder { .. }
        | Command::SkillFolderFiles { .. }
        | Command::SkillExamples { .. }
        | Command::RemoveExample { .. }
        | Command::SkillVersions { .. }
        | Command::Skills
        | Command::SkillFindings
        | Command::JoinSkills { .. }
        | Command::AnswerSkillFinding { .. }
        | Command::SortMail { .. }
        | Command::Start { .. }
        | Command::StartItem { .. }
        | Command::AnswerRow { .. }
        | Command::StartMenu { .. }
        | Command::SetBackground(_)
        | Command::RemoveBackgroundPhoto
        | Command::SetMe { .. }
        | Command::StopAssembly
        | Command::StopAwaitingMail { .. }
        | Command::StopInstalling
        | Command::Subscribe { .. }
        | Command::Terminals
        | Command::TestProvider { .. }
        | Command::AiModels { .. }
        | Command::AiBalance { .. }
        | Command::TickPage { .. }
        | Command::Tools { .. }
        | Command::TryTool { .. }
        | Command::UndoAdjustment { .. }
        | Command::UndoDeed { .. }
        | Command::UndoItem { .. }
        | Command::UndoMailSort
        | Command::UndoRun { .. }
        | Command::UnlinkPage { .. }
        | Command::Unsubscribe
        | Command::AlarmDone { .. }
        | Command::UnsubscribeMail { .. }
        | Command::UntieChat { .. }
        | Command::Upkeep
        | Command::Prepare { .. }
        | Command::GetBrowser
        | Command::UpdateTool { .. }
        | Command::Usage { .. }
        | Command::MyYear { .. }
        | Command::UseAccount { .. }
        | Command::MoveAccount { .. }
        | Command::Voice
        | Command::VoiceOwn
        | Command::SetVoiceOwn { .. }
        | Command::Listening { .. }
        | Command::VoiceCancel
        | Command::VoiceInstall { .. }
        | Command::VoiceRemove
        | Command::Waits
        | Command::WriteFrom { .. }
        | Command::Care(
            CareCommand::Space
            | CareCommand::CleanSpace
            | CareCommand::Happened
            | CareCommand::Fix
            | CareCommand::Fixing
            | CareCommand::RemoveServer { .. }
            | CareCommand::GiveUpRemoval
            | CareCommand::Moments
            | CareCommand::GoBack { .. }
            | CareCommand::Ahead { .. }
            | CareCommand::DownloadCopy { .. }
            | CareCommand::OpenCopy { .. }
            | CareCommand::GoBackOpened
            | CareCommand::ToolsInDay
            | CareCommand::AnswerCard { .. }
            | CareCommand::RemoveExtra { .. }
            | CareCommand::CareAlone
            | CareCommand::SetCareAlone { .. }
            | CareCommand::SetToolsInDay { .. }
            | CareCommand::Checkup
            | CareCommand::Repair { .. }
            | CareCommand::SetAwayAddress { .. }
            | CareCommand::SetFigures { .. }
            | CareCommand::Report
            | CareCommand::AppKeys
            | CareCommand::RemoveAppKey { .. }
            | CareCommand::AppAsks { .. }
            | CareCommand::ConnectorUses
            | CareCommand::LimitConnector { .. }
            | CareCommand::Copies
            | CareCommand::CopyKey
            | CareCommand::SetCopies(_)
            | CareCommand::CopyToServer { .. }
            | CareCommand::ShowCopiesKey { .. }
            | CareCommand::StopCopies
            | CareCommand::StopTakingCopies
            | CareCommand::LookForCopies
            | CareCommand::RestoreCopy { .. }
            | CareCommand::RestoreState
            | CareCommand::StopRestore
            | CareCommand::AnswerCopyAsk { .. },
        )
        | Command::General(
            GeneralCommand::Read
            | GeneralCommand::SetPace { .. }
            | GeneralCommand::SetTimeZone { .. }
            | GeneralCommand::LookProgram
            | GeneralCommand::UpdateProgram
            | GeneralCommand::SetSelfUpdate { .. }
            | GeneralCommand::SetUpdates { .. }
            | GeneralCommand::SetUsageMap { .. }
            | GeneralCommand::SetServerName { .. }
            | GeneralCommand::SetBotsPaused { .. }
            | GeneralCommand::Restart { .. }
            | GeneralCommand::PostponeRestart
            | GeneralCommand::StopProgram { .. }
            | GeneralCommand::UndoBotDefault,
        ) => Vec::new(),
    }
}

/// The bot at a site is changed by whoever may change the bot; the rest is of whoever asks.
fn of_ties(command: &mut TiesCommand) -> Vec<Thing<'_>> {
    match command {
        TiesCommand::SiteDesk { agent_id }
        | TiesCommand::PutSiteDesk { agent_id, .. }
        | TiesCommand::SiteVisitors { agent_id }
        | TiesCommand::SiteVisit { agent_id, .. }
        | TiesCommand::AnswerVisitor { agent_id, .. } => vec![Thing::ChangedBot(agent_id)],
        TiesCommand::TelegramGroups
        | TiesCommand::AllowTelegramGroup { .. }
        | TiesCommand::Tell
        | TiesCommand::PutTell { .. }
        | TiesCommand::RemoveTell
        | TiesCommand::SendTellAgain { .. }
        | TiesCommand::LocalAi
        | TiesCommand::DismissLocalAi { .. }
        | TiesCommand::WhyNotConnected { .. }
        | TiesCommand::NotesFolder
        | TiesCommand::SetNotesFolder { .. } => Vec::new(),
    }
}

/// A bot is of who uses it, or of who may change it to try, teach or hand it over; a group of
/// who sees it. What is offered or waits is of who asks, which the store holds them to.
fn of_prepared(command: &mut PreparedCommand) -> Vec<Thing<'_>> {
    use Thing::{Bot, Bots, ChangedBot, Conversation};
    match command {
        PreparedCommand::BotTrials { agent_id } | PreparedCommand::BotCarer { agent_id } => {
            vec![Bot(agent_id)]
        }
        PreparedCommand::PutBotTrials { agent_id, .. }
        | PreparedCommand::RunBotTrials { agent_id, .. }
        | PreparedCommand::StudyBot { agent_id, .. }
        | PreparedCommand::SetBotCarer { agent_id, .. } => vec![ChangedBot(agent_id)],
        PreparedCommand::ShareSkill { id, agent_ids, .. } => {
            vec![Bots(agent_ids, Some(BotList::Skill(id.clone())))]
        }
        PreparedCommand::BotOffer { conversation_id }
        | PreparedCommand::GroupFacts { conversation_id }
        | PreparedCommand::PutGroupFact {
            conversation_id, ..
        }
        | PreparedCommand::RemoveGroupFact {
            conversation_id, ..
        } => vec![Conversation(conversation_id)],
        PreparedCommand::AskToPrepare { .. }
        | PreparedCommand::SkillUsers { .. }
        | PreparedCommand::AnswerBotOffer { .. }
        | PreparedCommand::NoteChanges
        | PreparedCommand::AnswerNoteChange { .. } => Vec::new(),
    }
}

/// A group is of who sees it. What was told apart, being away and whom one answers for are of
/// who asks, which the store holds them to.
fn of_group(command: &mut GroupCommand) -> Vec<Thing<'_>> {
    use Thing::{Bot, Conversation};
    match command {
        GroupCommand::TellGroup {
            conversation_id, ..
        }
        | GroupCommand::SetWriters {
            conversation_id, ..
        }
        | GroupCommand::SetGroupPhoto {
            conversation_id, ..
        }
        | GroupCommand::Readers {
            conversation_id, ..
        }
        | GroupCommand::SumUpMissed { conversation_id } => vec![Conversation(conversation_id)],
        GroupCommand::StopInGroup {
            conversation_id,
            agent_id,
            ..
        } => vec![Conversation(conversation_id), Bot(agent_id)],
        GroupCommand::ShowApart { .. }
        | GroupCommand::DropApart { .. }
        | GroupCommand::Away
        | GroupCommand::GoAway { .. }
        | GroupCommand::ComeBack
        | GroupCommand::AnswerStandIn { .. }
        | GroupCommand::AnswerFor { .. } => Vec::new(),
    }
}

/// What is inside a conversation is of who sees it, and what a bot keeps of who uses the bot.
fn of_inside(command: &mut InsideCommand) -> Vec<Thing<'_>> {
    use Thing::{Bot, Bots, ChangedBot, Conversation, Made, Table};
    match command {
        InsideCommand::Offered { agent_ids } => vec![Bots(agent_ids, None)],
        InsideCommand::Room { conversation_id }
        | InsideCommand::Vote {
            conversation_id, ..
        }
        | InsideCommand::PutVote {
            conversation_id, ..
        }
        | InsideCommand::CastVote {
            conversation_id, ..
        }
        | InsideCommand::PagePicture {
            conversation_id, ..
        }
        | InsideCommand::ConversationSummary { conversation_id }
        | InsideCommand::PutConversationSummary {
            conversation_id, ..
        }
        | InsideCommand::SubjectNotes { conversation_id }
        | InsideCommand::PutSubjectNotes {
            conversation_id, ..
        }
        | InsideCommand::SummarizeNow { conversation_id }
        | InsideCommand::Pins { conversation_id }
        | InsideCommand::Pin {
            conversation_id, ..
        }
        | InsideCommand::AskApart {
            conversation_id, ..
        } => vec![Conversation(conversation_id)],
        InsideCommand::SetModel {
            agent_id,
            conversation_id,
            ..
        } => {
            let mut things = vec![ChangedBot(agent_id)];
            things.extend(conversation_id.iter_mut().map(Conversation));
            things
        }
        InsideCommand::BotRules { agent_id }
        | InsideCommand::SetNoticeChoice { agent_id, .. }
        | InsideCommand::Tables { agent_id } => vec![Bot(agent_id)],
        InsideCommand::SetBotFolders { agent_id, .. } => vec![ChangedBot(agent_id)],
        InsideCommand::PutTable { id, agent_id, .. } => {
            vec![Made(Named::BotTable(id.clone())), Bot(agent_id)]
        }
        InsideCommand::Table { id }
        | InsideCommand::TableCsv { id, .. }
        | InsideCommand::RemoveTable { id } => vec![Table(id)],
        InsideCommand::PutRows { table_id, .. } | InsideCommand::RemoveRows { table_id, .. } => {
            vec![Table(table_id)]
        }
        // Its id is of an answer held for who asked, looked up as theirs.
        InsideCommand::KeepApart { .. } | InsideCommand::NoticeChoices {} => Vec::new(),
    }
}

/// Looking after a bot changes it for everybody who uses it. Only the list is one's own.
fn of_team_care(command: &mut TeamCareCommand) -> Vec<Thing<'_>> {
    use Thing::{Bot, Bots, ChangedBot, FlowRun};
    match command {
        TeamCareCommand::Pause { agent_ids, .. } => agent_ids.iter_mut().map(ChangedBot).collect(),
        TeamCareCommand::PauseRun { run_id, .. } => vec![FlowRun(run_id)],
        TeamCareCommand::Hide { agent_ids, .. } => vec![Bots(agent_ids, None)],
        TeamCareCommand::Retiring { agent_id } | TeamCareCommand::Unretire { agent_id } => {
            vec![ChangedBot(agent_id)]
        }
        TeamCareCommand::Retire { agent_id, heir } => {
            let mut things = vec![ChangedBot(agent_id)];
            things.extend(heir.iter_mut().map(Bot));
            things
        }
        TeamCareCommand::ChangeBots { changes, .. } => changes
            .iter_mut()
            .map(|change| ChangedBot(change.agent_id_mut()))
            .collect(),
        // Cards are looked up as theirs who asks.
        TeamCareCommand::LineUp { .. } | TeamCareCommand::BoardLine => Vec::new(),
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
        // Of whoever asks, and of nothing anyone else has.
        "linkExtension",
        // A line of the record, which the store finds among those the asker may act on.
        "disownEntry",
        // A notice and a connector of whoever asks, looked for among that person's.
        "sendTellAgain",
        "whyNotConnected",
        // The store looks for them among what was told to who asks, or what waits for one who
        // left them in their place.
        "showApart",
        "dropApart",
        "answerFor",
        // Calls of whoever asks: the core looks for them among that person's.
        "callAnswer",
        "callDecline",
        "callTake",
        // Looked up for the person who asks, by the query that does them: pages, things, mail,
        // calendars and what is known of each.
        "binBack",
        "binErase",
        "livePage",
        "tickPage",
        "keepPage",
        "sharePage",
        "restorePage",
        "removePage",
        "linkPage",
        "unlinkPage",
        "itemHistory",
        // The task is looked up for the person who asks, by the query that does them.
        "taskTeam",
        "joinTask",
        "leaveTask",
        "leadTask",
        "finishPart",
        "deliver",
        "moveItem",
        "startItem",
        // A row is a task: read with the sight of who answers, as `startItem` reads it.
        "answerRow",
        "finishItem",
        "removeItem",
        "undoItem",
        "revealItemField",
        "removeCalendar",
        "inviteToEvent",
        "starMail",
        "removeMailRule",
        "mailReplies",
        "removeMailAccount",
        "mailMessage",
        "removeMailDraft",
        "sendMailDraft",
        "unsendMail",
        "saveMailIdentity",
        "attachMailFile",
        "removeMailDraftFile",
        "keepMailFile",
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
        "mute",
        "lineUp",
        "undoAdjustment",
        "endSession",
        "removeRule",
        "undoDeed",
        "cancelWait",
        "callBack",
        "callHangUp",
        "callPlayed",
        "callRecord",
        "callHold",
        // Of a meeting, whose conversation is asked for who asks.
        "meetingSave",
        "meetingStart",
        "meetingPass",
        "meetingEnd",
        "meetingKeep",
        "meetingConfirm",
        // Only of its owner, or of the server's, which is looked up where it is done.
        "removeBrowserProfile",
        // Notes of whoever asks: the core looks for them among that person's.
        "notingFinish",
        // Folders of whoever asks, holding what that person arranged and is shown.
        "routineFolders",
        "automationFolders",
        // Of everybody.
        "project",
        "skill",
        "skillVersions",
        "restoreSkillVersion",
        "removeSkill",
        "joinSkills",
        "answerSkillFinding",
        "removeGroup",
        "acceptFlow",
        "removeFlow",
        "pauseFlow",
        // Of a flow, which the session first finds among those the person is shown.
        "flowSources",
        "flowVersions",
        "restoreFlow",
        "flowForm",
        "putFlowForm",
        "switchFlowForm",
        "newFlowFormLink",
        // Lists of whoever asks: the store looks for them among that person's.
        "stopFlowItems",
        "goFlowItems",
        "setAutomation",
        "removeAutomation",
        "automationRuns",
        "undoRun",
        "removePlace",
        // Of a person of the house, whom the core asks whether they let the asker know.
        "freeBusy",
        "setFreeBusy",
        // Made anew.
        "createAgent",
        "addBot",
        "makeTeam",
        // Of the installation, which the role holds.
        "setRole",
        "inviteLink",
        "removeInvite",
        "answerJoin",
        "setPersonLimit",
        "removePerson",
        "removeRole",
        "putAccount",
        "useAccount",
        "moveAccount",
        "removeAccount",
        "accountEnter",
        "accountEntry",
        "accountCode",
        "accountStop",
        "accountLeave",
        "answerArrival",
        "putProvider",
        "linkAi",
        "enterAi",
        "aiModels",
        "aiBalance",
        "removeProvider",
        "installTool",
        "updateTool",
        "removeTool",
        "putConnector",
        "testConnector",
        "removeConnector",
        "signIn",
        "signOut",
        // Whose the account is, is asked by the core.
        "setServiceLevels",
        "unlinkService",
        "register",
        "setVaultBots",
        "removeSecret",
        "resizeTerminal",
        "closeTerminal",
        "connectWhatsapp",
        // Made by who takes care of the installation, whose alone these commands are.
        "closeAnswerReport",
        "removeAppKey",
        "appAsks",
        "limitConnector",
        // What each person keeps is looked up as theirs.
        "removeSitePassword",
        "removeCertificate",
        "answerOffer",
        // An offer and a waiting change are looked up as of who asks; skills are the team's.
        "answerBotOffer",
        "answerNoteChange",
        "skillUsers",
        "skillExamples",
        "removeExample",
        "putFileFolder",
        "removeFileFolder",
        // Who reaches a file is asked where every file is opened.
        "moveFile",
        "sheet",
        "setCell",
        "undoCell",
        "fileText",
        "saveText",
        "restoreText",
        "fileChanges",
        "askApproval",
        "approveFile",
        "askAdjustment",
        "dropApproval",
        "keepPlace",
        "fileSlides",
        "fileBoard",
        "changeBoard",
        "makeCommonFolder",
        "takeFromCommon",
        "markFile",
        "openedFile",
        "fileAccess",
        "setFileAccess",
        "fileLink",
        "linkFile",
        "unlinkFile",
        "keepApart",
        "forgetServer",
        // An ask of the server itself, which only the phone it was asked of answers.
        "alarmDone",
        // A card of the server, or a copy another asks for: only the owner answers, which is checked.
        "answerCard",
        "answerCopyAsk",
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
