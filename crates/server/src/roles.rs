//! What each role may ask. The screen hides what it cannot do; this is what refuses.

use anarchy_core::Setting;
use anarchy_store::{BinKind, Role};

use crate::{
    group::GroupCommand,
    inside::InsideCommand,
    prepared::PreparedCommand,
    ties::TiesCommand,
    wire::{CallCommand, Command, GeneralCommand},
};

/// Whether someone may ask this. A guest reads and writes in their one group, which the rule of
/// sight holds them to, and asks nothing else: what is not listed here is refused to them.
pub(crate) fn allows(role: Role, command: &Command) -> bool {
    match role {
        Role::Guest => matches!(
            command,
            Command::Start { .. }
                | Command::Open { .. }
                | Command::Older { .. }
                | Command::Send { .. }
                | Command::Typing { .. }
                | Command::Watching { .. }
                | Command::ReportAnswer { .. }
                | Command::ReportsOnward
                | Command::EraseAccount
        ),
        // Looks after how the server works and reads nothing of anyone. What is not listed here
        // is refused, and a test has `visitor.json` say which of the two each command is.
        Role::Visitor => matches!(
            command,
            Command::Start { .. }
                | Command::Settings
                | Command::General(
                    GeneralCommand::Read
                        | GeneralCommand::SetPace { .. }
                        | GeneralCommand::SetBotDefault { .. }
                        | GeneralCommand::UndoBotDefault,
                )
                // Their own lists, which are empty, and which the page of settings asks for.
                | Command::Rules
                | Command::KeptServers
                | Command::Entries
                | Command::OwnData
                | Command::Watching { .. }
                | Command::EndVisit
        ),
        role => role >= least(command),
    }
}

/// The least that may ask this. Without a wildcard, so that a new command does not build until
/// someone decides. Each role's are kept by name.
pub(crate) fn least(command: &Command) -> Role {
    match command {
        // What a bot changes too, when asked: one rule, read by both.
        Command::SetMode { .. } => Setting::Mode.role(),
        Command::Quiet { .. } => Setting::Quiet.role(),
        Command::SetNotices { .. } => Setting::Notices.role(),
        Command::SetNoticeText { .. } | Command::SetRemindUnread { .. } => {
            Setting::NoticeText.role()
        }
        Command::SetPersona { .. } => Setting::Manner.role(),
        Command::PutRoutine { .. } | Command::RemoveRoutine { .. } => Setting::Routine.role(),
        Command::PutAutomation { .. }
        | Command::SetAutomation { .. }
        | Command::RemoveAutomation { .. } => Setting::Automation.role(),
        Command::RemoveFlow { .. } | Command::PauseFlow { .. } => Setting::Flow.role(),
        Command::Inside(command) => inside(command),
        Command::Ties(command) => ties(command),
        Command::Group(command) => group(command),
        Command::Prepared(command) => prepared(command),
        // Reading, and what is of the asking browser alone.
        Command::Agenda { .. }
        | Command::Answered
        | Command::Home
        | Command::Automations
        | Command::Calendars
        | Command::EndSession { .. }
        | Command::Flows
        | Command::Handoffs { .. }
        | Command::Topics { .. }
        | Command::SplitRows { .. }
        | Command::LinkCard { .. }
        | Command::ItemChanges { .. }
        | Command::ItemHistory { .. }
        | Command::TaskTeam { .. }
        | Command::ItemLists
        | Command::Items { .. }
        | Command::Money { .. }
        | Command::MailAccounts
        | Command::Memory
        | Command::MemoryNotes { .. }
        | Command::MemoryPage { .. }
        | Command::MemoryVersions { .. }
        | Command::Older { .. }
        | Command::Open { .. }
        | Command::ListMore
        | Command::Profile { .. }
        | Command::Project { .. }
        | Command::Routines
        | Command::RoutineCalendar(_)
        | Command::RoutineCalls { .. }
        // The person's own, as the order of their other lists.
        | Command::RoutineFolders { .. }
        | Command::AutomationFolders { .. }
        | Command::LivePages
        | Command::LivePage { .. }
        | Command::MadeBy { .. }
        | Command::Search { .. }
        // Each person's own.
        | Command::Favourite { .. }
        | Command::SearchMemory { .. }
        | Command::Settings
        | Command::Skill { .. }
        | Command::SkillVersions { .. }
        | Command::Skills
        | Command::SkillFindings
        | Command::SkillExamples { .. }
        | Command::Sources { .. }
        | Command::Persona
        | Command::ReadyBots
        | Command::ReadyTeams
        | Command::Start { .. }
        | Command::Subscribe { .. }
        | Command::Unsubscribe
        // Only the phone that was asked may say it, which is looked at where it is done.
        | Command::AlarmDone { .. }
        | Command::Usage { .. }
        | Command::MyYear { .. }
        | Command::Voice
        | Command::VoiceOwn
        | Command::SetVoiceOwn { .. }
        | Command::Listening { .. }
        | Command::General(GeneralCommand::Read | GeneralCommand::SetTimeZone { .. })
        // Who is there asks for more time before the program starts again.
        | Command::General(GeneralCommand::PostponeRestart)
        | Command::Waits
        | Command::SetDevice { .. }
        // Each person ties and unties their own chat, and is shown only what is theirs.
        | Command::NewTelegramCode
        | Command::NewWhatsappCode
        | Command::AwaitChat { .. }
        | Command::PickChatNumber { .. }
        | Command::EndChatWait { .. }
        | Command::UntieChat { .. }
        // The order of one's own lists, which changes nothing of the others: who only reads
        // arranges theirs too.
        | Command::Arrange { .. }
        | Command::Way { .. }
        | Command::Mute { .. }
        // Each person's own places and their own silence.
        | Command::TestNotices { .. }
        | Command::WhyNotice { .. }
        | Command::QuietNotice { .. }
        | Command::Shelve { .. }
        | Command::StartMenu { .. }
        | Command::SetBackground(_)
        | Command::RemoveBackgroundPhoto
        // One's own name and photo, which change nothing of the others.
        | Command::SetMe { .. }
        // Whose change it is, and the role it takes, are looked at where it is done.
        | Command::UndoAdjustment { .. }
        | Command::Trust { .. }
        // Each sees their own, which is nothing of who only reads.
        | Command::PayAlone { .. }
        | Command::AppTools { .. }
        | Command::Rules
        | Command::Deeds { .. }
        | Command::Watching { .. }
        | Command::WholeFile { .. }
        | Command::BotPeople { .. }
        | Command::Shares
        // One's own list of other servers, which changes nothing of this one.
        | Command::KeptServers
        // Anyone of the house may send away whoever is helping.
        | Command::EndVisit
        | Command::KeepServer { .. }
        | Command::ForgetServer { .. }
        // Whoever reads an answer may say something is wrong with it, and anybody may leave.
        | Command::ReportAnswer { .. }
        | Command::ReportsOnward
        | Command::EraseAccount
        | Command::Entries
        | Command::DisownEntry { .. }
        | Command::OwnData
        | Command::SetAudioDays { .. }
        | Command::Stay
        | Command::TakeOwnData
        // Of each person's own: what comes back is checked by what it is.
        | Command::Bin
        | Command::BinBack { .. }
        | Command::BinErase { .. }
        | Command::BinEmpty => Role::Viewer,
        // Giving orders to the team.
        Command::AcceptFlow { .. }
        | Command::AddCalendar { .. }
        | Command::AddMailAccount { .. }
        | Command::Answer { .. }
        | Command::AnswerSaid { .. }
        // What is written in a request answers it, as saying where one is does.
        | Command::ShareLocation { .. }
        | Command::WriteSignIn { .. }
        | Command::WritePayment { .. }
        // The profiles of the browser, each seen as the one who asks sees it.
        | Command::BrowserProfiles
        | Command::PutBrowserProfile { .. }
        | Command::RemoveBrowserProfile { .. }
        // What the browsers keep of who asks, and what is covered in what they may read.
        | Command::SignedInSites
        | Command::LeaveSite { .. }
        | Command::VisitedAddresses
        | Command::Uncover { .. }
        // What each person keeps of their own to be filled into pages.
        | Command::KeptForPages
        | Command::PutSitePassword { .. }
        | Command::PutPersonalData { .. }
        | Command::PutCard { .. }
        | Command::SetCardCeilings { .. }
        | Command::SetHiddenWord { .. }
        | Command::ImportSitePasswords { .. }
        | Command::RemoveSitePassword { .. }
        | Command::PutCertificate { .. }
        | Command::RemoveCertificate { .. }
        | Command::RemoveCard
        | Command::AnswerProposal { .. }
        | Command::AnswerFinding { .. }
        | Command::AnswerImports { .. }
        | Command::ConfirmFact { .. }
        | Command::CorrectFact { .. }
        | Command::DocumentFiles
        | Command::FactHistory { .. }
        | Command::Facts { .. }
        | Command::ImportMemory { .. }
        | Command::KeepDocument { .. }
        | Command::KeepPage { .. }
        | Command::LinkPage { .. }
        | Command::MemoryFindings
        | Command::PinFact { .. }
        | Command::PrivateConversations
        | Command::RemovePage { .. }
        | Command::RestoreFact { .. }
        | Command::RestorePage { .. }
        | Command::SetTidying { .. }
        | Command::Assemble { .. }
        | Command::WhoWaits { .. }
        | Command::ReadyMessages { .. }
        | Command::CancelWait { .. }
        | Command::ChangeList { .. }
        | Command::Create { .. }
        | Command::CreateAgent { .. }
        | Command::BotFile { .. }
        | Command::DuplicateBot { .. }
        | Command::ReadBots { .. }
        | Command::AcceptBots { .. }
        | Command::LearnFrom { .. }
        | Command::JoinSkills { .. }
        | Command::EndCalendarFeed
        | Command::FinishItem { .. }
        | Command::JoinTask { .. }
        | Command::LeaveTask { .. }
        | Command::LeadTask { .. }
        | Command::FinishPart { .. }
        | Command::Deliver { .. }
        | Command::Judge { .. }
        | Command::KeepRoutines { .. }
        | Command::MoveConversation { .. }
        | Command::MailAwaited
        | Command::MailFolders { .. }
        | Command::StarMail { .. }
        | Command::MailRules
        | Command::TryMailRule { .. }
        | Command::SaveMailRule { .. }
        | Command::RemoveMailRule { .. }
        | Command::MailReplies { .. }
        | Command::InviteToEvent { .. }
        | Command::FreeBusyChoices
        | Command::SetFreeBusy { .. }
        | Command::FreeBusy { .. }
        | Command::MailDrafts
        | Command::MailList { .. }
        | Command::MailMessage { .. }
        | Command::MoveItem { .. }
        | Command::Performance { .. }
        | Command::NewCalendarFeed
        | Command::NewCallAddress { .. }
        | Command::OpenPreview { .. }
        | Command::PreviewPorts
        | Command::PutEvent { .. }
        | Command::PutFlow { .. }
        | Command::PutFolder { .. }
        | Command::PutGroup { .. }
        | Command::PutMailDraft { .. }
        | Command::PutMemoryPage { .. }
        | Command::PutSkill { .. }
        | Command::KeepExample { .. }
        | Command::RemoveExample { .. }
        | Command::ProofCost { .. }
        | Command::ProveSkill { .. }
        | Command::Reassign { .. }
        | Command::RefreshCalendars
        | Command::RefreshMail
        | Command::RefuseSkillProposal { .. }
        | Command::RemoveAgent { .. }
        | Command::RemoveAttachment { .. }
        | Command::RemoveCalendar { .. }
        | Command::RemoveConversation { .. }
        | Command::Mend { .. }
        | Command::ShowVersion { .. }
        | Command::Erase { .. }
        | Command::Explain { .. }
        | Command::Leaving
        | Command::LeaveOld { .. }
        | Command::KeepOld { .. }
        | Command::RemoveFolder { .. }
        | Command::RemoveGroup { .. }
        | Command::RemoveMailAccount { .. }
        | Command::RemoveMailDraft { .. }
        | Command::RemoveItem { .. }
        | Command::RemoveMemoryNote { .. }
        | Command::RemoveMemoryPage { .. }
        | Command::RemoveSkill { .. }
        | Command::AnswerSkillFinding { .. }
        | Command::RenameConversation { .. }
        | Command::RestoreMemoryVersion { .. }
        | Command::RestoreSkillVersion { .. }
        | Command::Resume { .. }
        | Command::RevealItemField { .. }
        | Command::RunFlow { .. }
        | Command::RunRoutine { .. }
        | Command::AnswerRecipe { .. }
        | Command::SaveItem { .. }
        | Command::SendMailDraft { .. }
        | Command::UnsendMail { .. }
        | Command::MailSeen
        | Command::SaveMailIdentity { .. }
        | Command::AttachMailFile { .. }
        | Command::RemoveMailDraftFile { .. }
        | Command::KeepMailFile { .. }
        | Command::SharePage { .. }
        | Command::SortMail { .. }
        | Command::StopAwaitingMail { .. }
        | Command::Send { .. }
        | Command::AskOnce { .. }
        | Command::LookAgain { .. }
        | Command::Usual { .. }
        | Command::Queue { .. }
        | Command::Schedule { .. }
        | Command::Reschedule { .. }
        | Command::Unschedule { .. }
        | Command::SendOn { .. }
        | Command::React { .. }
        | Command::StopAndSend { .. }
        | Command::TakeAside { .. }
        | Command::BringBack { .. }
        | Command::AnswerServiceOffer { .. }
        | Command::KeepHere { .. }
        | Command::Separate { .. }
        | Command::Meeting(_)
        | Command::Noting(_)
        | Command::Call(_)
        | Command::StartItem { .. }
        | Command::AnswerRow { .. }
        | Command::Steer { .. }
        | Command::Stop { .. }
        | Command::StopAssembly
        | Command::StopFlow { .. }
        | Command::FlowForm { .. }
        | Command::PutFlowForm { .. }
        | Command::SwitchFlowForm { .. }
        | Command::NewFlowFormLink { .. }
        | Command::MendStep { .. }
        | Command::FlowSources { .. }
        | Command::RunFlowItems { .. }
        | Command::StopFlowItems { .. }
        | Command::GoFlowItems { .. }
        | Command::FlowVersions { .. }
        | Command::RestoreFlow { .. }
        | Command::TestAutomation { .. }
        | Command::AutomationPast { .. }
        | Command::AutomationRuns { .. }
        | Command::UndoRun { .. }
        | Command::MarkPlace { .. }
        | Command::RemovePlace { .. }
        | Command::ReportPosition { .. }
        | Command::TakePhoneNotices { .. }
        | Command::PhoneNotices
        | Command::TickPage { .. }
        | Command::Typing { .. }
        | Command::UndoItem { .. }
        | Command::UndoMailSort
        | Command::UnlinkPage { .. }
        | Command::UnsubscribeMail { .. }
        | Command::UpdateAgent { .. }
        | Command::SetTrust { .. }
        | Command::SetPayAlone { .. }
        // Each their own, which is nothing of who only reads.
        | Command::Standing
        | Command::TakeBack { .. }
        | Command::RequestWaits
        | Command::SetRequestWaits { .. }
        | Command::AnswerCode { .. }
        | Command::AddRule { .. }
        | Command::RemoveRule { .. }
        | Command::UndoDeed { .. }
        | Command::WriteFrom { .. }
        | Command::WaitReset { .. }
        // Whose a bot is says who uses it, which is looked at where it is done.
        | Command::SetBotPeople { .. }
        | Command::SetShare { .. }
        // What looks costs, and what is offered is taken by who may ask.
        | Command::Offering { .. }
        | Command::AnswerOffer { .. }
        // One's own first bot, which someone invited makes too, or leaves for later.
        | Command::StartAssistant { .. }
        | Command::BotLater
        // Gives a bot one's own browser, which whoever only reads does not.
        | Command::LinkExtension
        // One's own account of a service; the house's is held to who runs it where it is done.
        | Command::LinkService { .. }
        | Command::SetServiceLevels { .. }
        | Command::UnlinkService { .. }
        // One's own password vault; what is the house's is held to who runs it where it is done.
        | Command::Register { .. }
        | Command::Unregister { .. }
        | Command::SetVaultBots { .. }
        // A notice to who asks, and to nobody else.
        | Command::AskAtTheComputer { .. }
        // Finishes only a sign-in that this very browser began.
        | Command::FinishSignIn { .. } => Role::Member,
        // The people and how the bots work for everybody, without seeing what is private.
        Command::AddBot { .. }
        // As many bots as it has.
        | Command::MakeTeam { .. }
        | Command::Invite { .. }
        | Command::InviteLink { .. }
        | Command::People
        | Command::PutRole { .. }
        | Command::AnswerReports
        | Command::CloseAnswerReport { .. }
        | Command::RemoveInvite { .. }
        | Command::AnswerJoin { .. }
        | Command::PeopleUse
        | Command::SetPersonLimit { .. }
        | Command::RemovePerson { .. }
        | Command::RemoveRole { .. }
        | Command::Rename { .. }
        | Command::SetRole { .. }
        | Command::General(
            GeneralCommand::SetPace { .. }
            | GeneralCommand::SetBotDefault { .. }
            | GeneralCommand::UndoBotDefault
            | GeneralCommand::SetUsageMap { .. }
            | GeneralCommand::SetServerName { .. },
        ) => Role::Admin,
        // The accounts, the keys, the money and the computer.
        Command::AccountLimits
        | Command::SetLinkCards { .. }
        | Command::AddProject { .. }
        | Command::BackUp
        | Command::ExportPlan
        | Command::Export { .. }
        | Command::Computer
        | Command::Upkeep
        | Command::SetAutostart { .. }
        | Command::SetAwake { .. }
        | Command::SetBotsFolder { .. }
        | Command::Prepare { .. }
        | Command::GetBrowser
        | Command::SetDailyBackup { .. }
        | Command::SetOpening { .. }
        | Command::ShutDown
        | Command::CloseTerminal { .. }
        | Command::Connect { .. }
        | Command::Entry(_)
        | Command::ConnectTelegram { .. }
        | Command::LinkTelegram { .. }
        | Command::DisconnectTelegram
        | Command::ConnectWhatsapp { .. }
        | Command::DisconnectWhatsapp
        | Command::RetryWhatsapp
        | Command::Folders { .. }
        | Command::InstallTool { .. }
        | Command::EndLink
        | Command::OpenTerminal { .. }
        | Command::PutAccount { .. }
        | Command::PutConnector { .. }
        | Command::TestConnector { .. }
        | Command::ReadyServices
        | Command::LinkTeam { .. }
        | Command::PutProvider { .. }
        | Command::LinkAi { .. }
        | Command::EnterAi { .. }
        | Command::AiModels { .. }
        | Command::AiBalance { .. }
        | Command::PutSecret { .. }
        | Command::RemoveAccount { .. }
        | Command::RemoveConnector { .. }
        | Command::RemoveProvider { .. }
        | Command::RemoveSecret { .. }
        | Command::RemoveTool { .. }
        | Command::ResizeTerminal { .. }
        | Command::SaveTool { .. }
        | Command::SetAccountChoices { .. }
        | Command::SetDayLimit { .. }
        | Command::SetKeptPercent { .. }
        | Command::SetLargestFile { .. }
        | Command::SetKey { .. }
        | Command::SetLimit { .. }
        | Command::SetNewBot { .. }
        | Command::SetSpare { .. }
        | Command::SetTerminal { .. }
        | Command::Places
        | Command::Pair
        | Command::SignIn { .. }
        | Command::SignOut { .. }
        | Command::SkillFolder { .. }
        | Command::SkillFolderFiles { .. }
        | Command::StopInstalling
        | Command::Terminals
        | Command::TestProvider { .. }
        | Command::Tools { .. }
        | Command::TryTool { .. }
        | Command::UpdateTool { .. }
        | Command::UseAccount { .. }
        | Command::MoveAccount { .. }
        | Command::VoiceCancel
        | Command::VoiceInstall { .. }
        | Command::VoiceRemove
        | Command::Account(_)
        | Command::General(_)
        | Command::Care(_)
        // The other computers of the account are of who owns this one.
        | Command::Machines(_) => Role::Owner,
        Command::TeamCare(command) => command.role(),
        // Each person's own card, numbers and lists.
        Command::Help(_) => Role::Viewer,
        Command::Files(command) => command.role(),
    }
}

/// Whether a role may have this back from its bin: what it may not make, it does not get to
/// run again.
pub(crate) fn may_bring_back(role: Role, kind: BinKind) -> bool {
    role >= match kind {
        BinKind::Routine => Setting::Routine.role(),
        BinKind::Automation => Setting::Automation.role(),
        BinKind::Flow => Setting::Flow.role(),
        _ => Role::Viewer,
    }
}

/// Whether it says yes or no to what a bot asks, which not every role does.
pub(crate) fn is_answer(command: &Command) -> bool {
    matches!(
        command,
        Command::Answer { .. }
            | Command::Explain { .. }
            | Command::Call(CallCommand::CardShown { .. })
            | Command::WriteSignIn { .. }
            | Command::WritePayment { .. }
            | Command::AnswerCode { .. }
            | Command::Group(GroupCommand::AnswerFor { .. })
    )
}

fn group(command: &GroupCommand) -> Role {
    match command {
        GroupCommand::Readers { .. } | GroupCommand::Away => Role::Viewer,
        // Who may write restricts other people.
        GroupCommand::SetWriters { .. } => Role::Admin,
        GroupCommand::TellGroup { .. }
        | GroupCommand::SetGroupPhoto { .. }
        | GroupCommand::StopInGroup { .. }
        | GroupCommand::ShowApart { .. }
        | GroupCommand::DropApart { .. }
        // It spends.
        | GroupCommand::SumUpMissed { .. }
        | GroupCommand::GoAway { .. }
        | GroupCommand::ComeBack
        | GroupCommand::AnswerStandIn { .. }
        | GroupCommand::AnswerFor { .. } => Role::Member,
    }
}

fn prepared(command: &PreparedCommand) -> Role {
    match command {
        // Reading, and answering what is offered or asked of the one who asks.
        PreparedCommand::BotTrials { .. }
        | PreparedCommand::SkillUsers { .. }
        | PreparedCommand::BotOffer { .. }
        | PreparedCommand::AnswerBotOffer { .. }
        | PreparedCommand::BotCarer { .. }
        | PreparedCommand::NoteChanges
        | PreparedCommand::AnswerNoteChange { .. }
        | PreparedCommand::GroupFacts { .. } => Role::Viewer,
        // Changes a bot or a group, or spends.
        PreparedCommand::AskToPrepare { .. }
        | PreparedCommand::PutBotTrials { .. }
        | PreparedCommand::RunBotTrials { .. }
        | PreparedCommand::StudyBot { .. }
        | PreparedCommand::ShareSkill { .. }
        | PreparedCommand::SetBotCarer { .. }
        | PreparedCommand::PutGroupFact { .. }
        | PreparedCommand::RemoveGroupFact { .. } => Role::Member,
    }
}

fn inside(command: &InsideCommand) -> Role {
    match command {
        // Reading, and what each chooses to be told.
        InsideCommand::Offered { .. }
        | InsideCommand::Room { .. }
        | InsideCommand::Pins { .. }
        | InsideCommand::Vote { .. }
        | InsideCommand::PagePicture { .. }
        | InsideCommand::ConversationSummary { .. }
        | InsideCommand::SubjectNotes { .. }
        | InsideCommand::BotRules { .. }
        | InsideCommand::NoticeChoices {}
        | InsideCommand::SetNoticeChoice { .. }
        | InsideCommand::Tables { .. }
        | InsideCommand::Table { .. }
        | InsideCommand::TableCsv { .. } => Role::Viewer,
        InsideCommand::SummarizeNow { .. }
        | InsideCommand::Pin { .. }
        | InsideCommand::PutVote { .. }
        | InsideCommand::CastVote { .. }
        | InsideCommand::PutConversationSummary { .. }
        | InsideCommand::PutSubjectNotes { .. }
        // It spends.
        | InsideCommand::AskApart { .. }
        | InsideCommand::KeepApart { .. }
        | InsideCommand::PutTable { .. }
        | InsideCommand::RemoveTable { .. }
        | InsideCommand::PutRows { .. }
        | InsideCommand::RemoveRows { .. }
        // As whoever may change the page of the bot.
        | InsideCommand::SetModel { .. } => Role::Member,
        // What a bot sees of the server is for whoever keeps it.
        InsideCommand::SetBotFolders { .. } => Role::Owner,
    }
}

fn ties(command: &TiesCommand) -> Role {
    match command {
        TiesCommand::TelegramGroups | TiesCommand::Tell => Role::Viewer,
        // What strangers wrote is for whoever may change the bot. And who only reads has nothing
        // done in their name.
        TiesCommand::SiteDesk { .. }
        | TiesCommand::SiteVisitors { .. }
        | TiesCommand::SiteVisit { .. }
        | TiesCommand::PutSiteDesk { .. }
        | TiesCommand::AnswerVisitor { .. }
        | TiesCommand::AllowTelegramGroup { .. }
        | TiesCommand::PutTell { .. }
        | TiesCommand::RemoveTell
        | TiesCommand::SendTellAgain { .. }
        | TiesCommand::WhyNotConnected { address: None, .. } => Role::Member,
        // Of the machine of the server: what runs on it and what is kept in its folders.
        TiesCommand::LocalAi
        // An address typed is asked by the server: for who may add one.
        | TiesCommand::WhyNotConnected { address: Some(_), .. }
        | TiesCommand::DismissLocalAi { .. }
        | TiesCommand::NotesFolder
        | TiesCommand::SetNotesFolder { .. } => Role::Owner,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};

    use anyhow::{Context, Result};
    use serde_json::Value;

    use super::*;

    /// Every command as a tab writes it, under the least role that may ask it. The test of the
    /// socket reads the same file.
    const TABLE: &str = include_str!("roles.json");
    /// Which of them a visit may ask. The test of the socket reads this one too.
    const VISITOR: &str = include_str!("visitor.json");

    #[test]
    fn each_command_takes_its_role() -> Result<()> {
        let table: BTreeMap<Role, Vec<Value>> = serde_json::from_str(TABLE)?;
        let mut kinds = HashSet::new();
        for (role, commands) in &table {
            for written in commands {
                let command: Command = serde_json::from_value(written.clone())?;
                assert_eq!(least(&command), *role, "{written}");
                kinds.insert(written["type"].to_string());
            }
        }
        // One of each, so that none is left out of the file.
        assert_eq!(kinds.len(), 632);
        Ok(())
    }

    #[test]
    fn what_a_visit_may_ask_is_decided_command_by_command() -> Result<()> {
        let table: BTreeMap<Role, Vec<Value>> = serde_json::from_str(TABLE)?;
        let decided: BTreeMap<&str, HashSet<String>> = serde_json::from_str(VISITOR)?;
        let (may, refused) = (&decided["may"], &decided["refused"]);
        let mut named = HashSet::new();
        for written in table.values().flatten() {
            let kind = written["type"].as_str().context("no type")?;
            let command: Command = serde_json::from_value(written.clone())?;
            assert_ne!(may.contains(kind), refused.contains(kind), "decide {kind}");
            assert_eq!(
                allows(Role::Visitor, &command),
                may.contains(kind),
                "{kind}"
            );
            named.insert(kind.to_owned());
        }
        let gone: Vec<_> = may
            .union(refused)
            .filter(|one| !named.contains(*one))
            .collect();
        assert!(gone.is_empty(), "no longer commands: {gone:?}");
        Ok(())
    }
}
