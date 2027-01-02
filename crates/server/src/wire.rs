//! What goes through the socket. The other side of it is `web/src/lib/protocol.ts`.

use std::{collections::BTreeMap, fmt};

use anarchy_core::{
    Alarm, AlarmAsked, AlarmProblem, AppTool, BotDefaults, Busy as BusyTime, EntryOffers,
    FreeBusyChoices, GoogleApps, Models, Offers, Pace, Provider as Registrable, RegistrationStatus,
    Retiring, SendCopies, Trial, Way, WhyNotice, now,
};

use crate::programs::ProgramsPlace;
use crate::updating::{Busy, Problem, WentBack, WhatChanged};
use crate::usage_map::MapState;
use crate::{pulse, removal, updating};
use anarchy_core::{
    AccountLimit, Activity, ActivityState, Agenda, Balance, BoardView, BotDownload, BotSource,
    BotsRead, Brought, ByKey, CalendarSummary, CatalogueModel, CellSaved, Changes, ChatWait,
    DiffLine, DraftInput, Event, EventInput, FilledForm, FoundSkill, ItemInput, ItemSource,
    JoinedText, Kept, KeyedProblem, LearnedSkill, LinkCard, LinkFailure, Listened, Look,
    MailAccountSummary, MailFolders, MailList, MailMessage, Make, MuteSpan, NewBot, NewCalendar,
    NewMailAccount, Offer, OfferingState, PayChoice, Performance, Phone, ProofCost, Proved,
    ProviderProblem, PutPayAlone, ReadyBot, ReadyService, ReadyTeam, RoutineAgenda, RuleInput,
    RuleShown, Secret, ServiceProblem, SheetView, ShownCode, SignedSite, SkillVerdict, SlidesView,
    Sources, Span, Spoken, SpokenLanguage, StoreChanges, StoreListing, TeamRequest, TextView,
    VoiceStatus, Waiting,
};
use anarchy_store::SplitRow;
use anarchy_store::{
    AccountId, Adjustment, Agent, AgentId, AgentSpending, AlarmAskId, Answer, AnswerReport,
    AnswerTimes, ApartAnswer, Approval, ApprovalId, Arrangeable, Arrangement, Asked, Attachment,
    AttachmentId, Audience, Automation, AutomationId, AutomationPlan, Background, BackgroundChoice,
    Batch, BatchId, BinEntry, BinId, BotLimits, BotUsers, BroughtBack, BrowserId, BrowserProfile,
    CalendarId, Call, CallId, Card, CertificateId, Chosen, Color, ConnectorError, ConnectorId,
    ConversationFolder, ConversationId, Deed, Document, Engine, Entry, ExampleId, Face, Fact,
    FactSubject, FileId, FileList, FileSharing, Filters, Finding, FindingId, Flow, FlowId, FlowRun,
    FlowRunId, FlowVersion, FolderChange, FolderId, FormPlan, Former, Found, Group, GroupId,
    GroupPage, Handoff, Home, HomeChosen, InitialColor, InvitationId, Item, ItemChange, ItemId,
    JoinRequest, KeptPhoneNotice, KeptServer, KindCount, Language, Leaving, Linked, ListChange,
    ListFolder, LivePage, LivePageId, LivePageLine, Made, MailAccountId, MailAwaited, MailDraft,
    MailDraftId, MailRuleId, MarkedPlace, Meeting, MeetingEdit, MeetingId, MemoryOverview,
    MemoryPage, Mend, Message, MessageId, Mode, ModelChange, Money, MonthUsage, MutedKind, MyYear,
    NamedRole, Note, NoteId, NoticeKinds, NoticePreferences, NoticeWay, OfferTopic, Often, OnFail,
    OwnMonth, OwnWayChange, PageDraft, PageFound, PageId, PageVersion, PathStep, Period, PersonId,
    PersonName, PersonUse, Persona, PersonalData, PhoneNotice, Picked, PlaceId, Profile, ProfileId,
    ProjectId, ProposalId, ProviderId, QueueChange, Quiet, Quote, Reaction, ReportReason, Role,
    RoleId, Routine, RoutineCall, RoutineId, RoutinePlan, Rule, RunBack, RunEntry, Scheduled,
    SecretId, ServiceLevel, ServiceOffer, Shape, Share, ShelfChange, ShownSource, Sign,
    SitePasswordId, Skill, SkillDraft, SkillExample, SkillFile, SkillFinding, SkillId,
    SkillVersion, SkillsOverview, Spare, Stage, Standing, Step, StepKind, Tally, TaskTeam, Team,
    Teamwork, TidyEvery, Trip, Trust, Unseen, UsesBot, Verdict, VoiceOwn, VoteId, Wait, WaitId,
    WaitingId, Watched, WhoIsWaiting,
};
use axum::extract::ws::Utf8Bytes;
use serde::{Deserialize, Serialize};

use crate::group::{GroupCommand, Grouped};
use crate::inside::{Inside, InsideCommand};
use crate::prepared::{Prepared, PreparedCommand};
use crate::{
    Plan,
    anywhere::{self, Sensitive},
    care::Care,
    checkup::Check,
    contract::{self, Numbers},
    flow_forms::ShownForm,
    help::HelpCommand,
    own_data::OwnState,
    places::{Pairing, Places},
    relocating::{Machines, MachinesCommand},
    setup::{Computer, Upkeep},
    shelf::{FilesCommand, LinkState},
    team_care::TeamCareCommand,
    ties::{Ties, TiesCommand},
};

/// What `offering` sets.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct OfferingSet {
    pub(crate) on: bool,
    pub(crate) reach: Often,
    /// Absent leaves the topics as they were, which an older phone does.
    #[serde(default)]
    pub(crate) topics: Option<Vec<OfferTopic>>,
}

/// From a tab.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Command {
    /// The first of every connection, and the only one without a request number.
    Start {
        /// The run of the server the numbers in `open` belong to.
        run: Option<String>,
        open: Vec<Shown>,
        /// The project the tab was last looking at.
        project_id: Option<ProjectId>,
        /// The time zone of the browser, in which the person reads times.
        zone: Option<String>,
        /// The contract the app speaks.
        #[serde(default = "contract::unsaid")]
        contract: u32,
        /// The tab takes a long list of conversations in parts.
        #[serde(default)]
        parts: bool,
    },
    /// The next part of the list of conversations. Comes as a frame of its own.
    ListMore,
    /// Sends away whoever is helping with the server.
    EndVisit,
    LivePages,
    LivePage {
        id: LivePageId,
    },
    /// The pages a bot keeps and the files it created.
    MadeBy {
        agent_id: AgentId,
    },
    /// A touch on a line of a checklist.
    TickPage {
        id: LivePageId,
        block: u32,
        item: usize,
        done: bool,
    },
    /// Keeps among the pages what was shown in a conversation.
    KeepPage {
        id: LivePageId,
    },
    SharePage {
        id: LivePageId,
        everybody: bool,
    },
    /// Back to what it was before its last change.
    RestorePage {
        id: LivePageId,
    },
    RemovePage {
        id: LivePageId,
    },
    /// Makes or changes the link to look. Without a password, the one it has stays.
    LinkPage {
        id: LivePageId,
        password: Option<Secret>,
        days: u32,
    },
    UnlinkPage {
        id: LivePageId,
    },
    Open {
        conversation_id: ConversationId,
    },
    Older {
        conversation_id: ConversationId,
        before: MessageId,
        /// An older message that has to come, with everything in between.
        until: Option<MessageId>,
    },
    /// Where an answer came from, as the one asking may see it now.
    Sources {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    Create {
        conversation_id: ConversationId,
        agent_ids: Vec<AgentId>,
        message: Written,
        /// Where to keep it from the start.
        folder_id: Option<FolderId>,
        /// The conversation keeps nothing, chosen as it begins.
        #[serde(default)]
        keeps_nothing: bool,
    },
    /// The conversations of the person that keep nothing and are still open, of the project of
    /// the tab.
    PrivateConversations,
    Send {
        conversation_id: ConversationId,
        message: Written,
    },
    /// The rows under an answer that split one request in several.
    SplitRows {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// Has tomorrow's look at what an answer could not check made, once.
    LookAgain {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// Asks a bot from outside a group, which reads only this and does not join.
    AskOnce {
        conversation_id: ConversationId,
        agent_id: AgentId,
        message: Written,
    },
    /// The places of a conversation one can jump to.
    Topics {
        conversation_id: ConversationId,
    },
    /// What one may ask with a touch, after only greeting. Answered with the requests.
    Usual {
        conversation_id: ConversationId,
    },
    /// What the person said of the service offered under an answer: linking it, or not now.
    AnswerServiceOffer {
        conversation_id: ConversationId,
        message_id: MessageId,
        link: bool,
    },
    /// The message offered apart is answered where it was written.
    KeepHere {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// The message offered apart goes, with its files, to a conversation of its own.
    Separate {
        conversation_id: ConversationId,
        message_id: MessageId,
        new_conversation_id: ConversationId,
    },
    /// Said to an agent without stopping it.
    Steer {
        conversation_id: ConversationId,
        agent_id: AgentId,
        message: Written,
    },
    /// Another agent answers a message the server had given to one of its choice.
    Reassign {
        conversation_id: ConversationId,
        message_id: MessageId,
        agent_id: AgentId,
    },
    /// Gives, changes or takes back a sign. `say` is the yes a 👍 sends on a plain question.
    React {
        conversation_id: ConversationId,
        message_id: MessageId,
        sign: Option<Sign>,
        say: Option<Written>,
    },
    /// Stops the bot at work and says this in its place.
    StopAndSend {
        conversation_id: ConversationId,
        agent_id: AgentId,
        message: Written,
    },
    /// Takes an answer to a side conversation.
    TakeAside {
        conversation_id: ConversationId,
        message_id: MessageId,
        new_conversation_id: ConversationId,
    },
    /// Brings a message of a side conversation back to the one it left.
    BringBack {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// What the page at an address written in an answer says of itself.
    LinkCard {
        conversation_id: ConversationId,
        message_id: MessageId,
        url: String,
    },
    SetLinkCards {
        on: bool,
    },
    RenameConversation {
        conversation_id: ConversationId,
        title: String,
    },
    RemoveConversation {
        conversation_id: ConversationId,
    },
    /// The person's last message, mended and sent again. What was said before is kept aside,
    /// where no bot reads it.
    Mend {
        conversation_id: ConversationId,
        message_id: MessageId,
        message: Written,
    },
    /// Shows the version `version`, from 1, of a message the person mended.
    ShowVersion {
        conversation_id: ConversationId,
        message_id: MessageId,
        version: u32,
    },
    /// Takes away a message, or one file of it, with what was answered. There is no going back.
    Erase {
        conversation_id: ConversationId,
        message_id: MessageId,
        attachment_id: Option<AttachmentId>,
    },
    /// The bot says again, in other words, what a request that waits asks.
    Explain {
        approval_id: ApprovalId,
    },
    /// Which of the person's conversations leave by themselves, and when.
    Leaving,
    LeaveOld {
        /// Absent keeps every one.
        months: Option<u32>,
    },
    KeepOld {
        conversation_id: ConversationId,
    },
    Stop {
        conversation_id: ConversationId,
        agent_id: AgentId,
    },
    Resume {
        conversation_id: ConversationId,
        agent_id: AgentId,
    },
    /// What a usage limit stopped goes on by itself when the limit comes back.
    WaitReset {
        conversation_id: ConversationId,
        agent_id: AgentId,
    },
    Answer {
        approval_id: ApprovalId,
        answer: Answer,
        /// What the person adds to the step of a flow they let go on, or have done.
        text: Option<String>,
        /// The step of the flow they choose to go to, where there is more than one.
        way: Option<u32>,
        /// What the person writes with a no, which the bot is told.
        why: Option<String>,
        /// Given to several at once: a yes counts only for one that may be.
        #[serde(default)]
        together: bool,
    },
    /// All that may be done without asking.
    Standing,
    /// Takes back one of those, or all of them.
    TakeBack {
        key: Option<String>,
    },
    /// How long what is asked of one waits, and the e-mail about a long wait.
    RequestWaits,
    SetRequestWaits {
        lasts: i64,
        mail: bool,
    },
    /// The code by which a serious request is answered from a chat.
    AnswerCode {
        approval_id: ApprovalId,
    },
    /// The requests already answered or expired.
    Answered,
    /// What the first screen shows beyond the workspace, of the project of the tab.
    Home,
    /// The person began to write in a conversation.
    Typing {
        conversation_id: ConversationId,
        #[serde(default)]
        text: String,
    },
    SetLimit {
        limit_usd: Option<f64>,
    },
    /// What may be spent in a day, beside the month.
    SetDayLimit {
        limit_usd: Option<f64>,
    },
    /// The part of every usage limit kept for the conversations of the person.
    SetKeptPercent {
        percent: u8,
    },
    /// What one file may weigh.
    SetLargestFile {
        bytes: u64,
    },
    /// What answers when the provider of the first one fails.
    SetSpare {
        spare: Option<Spare>,
        /// The part of a limit left from which it answers. Absent: as it was.
        #[serde(default)]
        at: Option<u8>,
    },
    /// How every account stands with its usage limits.
    AccountLimits,
    /// How talking and listening stand on this machine.
    Voice,
    /// Downloads what they need.
    VoiceInstall {
        /// The voice of English too.
        #[serde(default)]
        english: bool,
    },
    VoiceCancel,
    /// How whoever asks has the voice.
    VoiceOwn,
    SetVoiceOwn {
        own: VoiceOwn,
    },
    /// Answers a request with what was said, by the rule of the yes of a call. Who drives says
    /// it to the car.
    AnswerSaid {
        approval_id: ApprovalId,
        said: String,
        language: SpokenLanguage,
    },
    /// What the bots made that may be heard, as audio.
    Listening {
        language: SpokenLanguage,
    },
    /// Takes back what was downloaded.
    VoiceRemove,
    CreateAgent {
        agent_id: AgentId,
        profile: Profile,
    },
    /// The file of one bot or several, to be downloaded. `skills` and `tasks` say what goes with
    /// them.
    BotFile {
        agent_ids: Vec<AgentId>,
        skills: bool,
        tasks: bool,
    },
    DuplicateBot {
        agent_id: AgentId,
        new_id: AgentId,
        skills: bool,
        tasks: bool,
    },
    /// What files the person chose bring, to be read before anything is kept.
    ReadBots {
        files: Vec<BotSource>,
    },
    /// Brings what was chosen of those files.
    AcceptBots {
        files: Vec<BotSource>,
        chosen: Vec<usize>,
        /// The id of the first bot that arrives.
        agent_id: AgentId,
        /// The ready thing it is, when it came from there.
        ready: Option<String>,
    },
    /// Proposes a skill from an answer and what led to it. Nothing is kept.
    LearnFrom {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    UpdateAgent {
        agent_id: AgentId,
        profile: Profile,
    },
    RemoveAgent {
        agent_id: AgentId,
    },
    Profile {
        agent_id: AgentId,
    },
    /// Everything the program has, or the simple screens: for whoever asks, on every device.
    SetMode {
        advanced: bool,
    },
    /// What the assistant of whoever asks was told about them.
    Persona,
    SetPersona {
        persona: Persona,
    },
    /// The bots offered ready.
    ReadyBots,
    /// Makes a bot without asking about engines: a ready one, or one the person described.
    AddBot {
        #[serde(flatten)]
        bot: NewBot,
    },
    /// The first bot of whoever asks, and the conversation where it greets them.
    StartAssistant {
        #[serde(flatten)]
        bot: NewBot,
        conversation_id: ConversationId,
        message_id: MessageId,
        greeting: String,
    },
    /// The requests of one agent to another since a moment.
    Handoffs {
        since: i64,
    },
    /// Asks the coordinator for a team. Nothing is created by it.
    Assemble {
        goal: String,
        engine: Engine,
        model: String,
    },
    StopAssembly,
    Project {
        project_id: ProjectId,
    },
    Folders {
        path: String,
    },
    AddProject {
        path: String,
    },
    Search {
        text: String,
        /// Only in this project. In all of them when absent.
        project_id: Option<ProjectId>,
        #[serde(default)]
        filters: Filters,
    },
    /// Keeps a message among the favourites of who asks, or takes it from them.
    Favourite {
        conversation_id: ConversationId,
        message_id: MessageId,
        on: bool,
    },
    /// Changes what of who asks waits behind a bot that is working.
    Queue {
        conversation_id: ConversationId,
        change: QueueChange,
    },
    /// Keeps a message to be sent at an hour.
    Schedule {
        conversation_id: ConversationId,
        message: Written,
        at: i64,
    },
    Reschedule {
        conversation_id: ConversationId,
        message_id: MessageId,
        text: String,
        at: i64,
    },
    Unschedule {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// Sends an answer on to groups, each with the id of its copy there.
    SendOn {
        conversation_id: ConversationId,
        message_id: MessageId,
        targets: Vec<CopyTo>,
    },
    Usage {
        month: String,
        /// How far the clock of the tab is ahead of UTC, in minutes.
        offset: i32,
    },
    /// The year of who asks, by day and by bot: nobody else's.
    MyYear {
        offset: i32,
    },
    Settings,
    SetKey {
        engine: Engine,
        key: Option<Secret>,
    },
    Connect {
        engine: Engine,
    },
    /// Creates an account, or changes its name or key.
    PutAccount {
        id: AccountId,
        engine: Engine,
        name: String,
        key: Option<Secret>,
    },
    UseAccount {
        id: AccountId,
    },
    /// Puts an account ahead of another of its tool in the line; at the end without one.
    MoveAccount {
        id: AccountId,
        #[serde(default)]
        before: Option<AccountId>,
    },
    RemoveAccount {
        id: AccountId,
    },
    /// What is done at a usage limit.
    /// The other tools: what there is and may be had. When `look`, they are asked how they
    /// stand and newer versions are looked for.
    Tools {
        #[serde(default)]
        look: bool,
    },
    /// Installs one of the list, which the person said yes to.
    InstallTool {
        id: ProviderId,
    },
    UpdateTool {
        id: ProviderId,
    },
    /// Stops the installation that runs, or puts away one that failed.
    StopInstalling,
    RemoveTool {
        id: ProviderId,
    },
    /// Opens a tool of the person by its command and sees whether it asks before it acts.
    TryTool {
        command: String,
    },
    SaveTool {
        id: Option<ProviderId>,
        name: String,
        command: String,
    },
    /// What a new bot answers with.
    SetNewBot {
        engine: Engine,
        model: String,
    },
    SetAccountChoices {
        auto_switch: bool,
        auto_wait: bool,
    },
    PutProvider {
        id: ProviderId,
        name: String,
        address: String,
        key: Option<Secret>,
        models: Vec<String>,
    },
    RemoveProvider {
        id: ProviderId,
    },
    /// Links a service of models known by itself with a key, or chooses which of its models
    /// stand among those of a bot.
    LinkAi {
        id: ProviderId,
        key: Option<Secret>,
        models: Option<Vec<String>>,
    },
    /// Gives the page of the yes, where there is one that comes back here.
    EnterAi {
        id: ProviderId,
    },
    AiModels {
        id: ProviderId,
    },
    AiBalance {
        id: ProviderId,
    },
    /// Tries a service of models without keeping anything.
    TestProvider {
        id: Option<ProviderId>,
        address: String,
        key: Option<Secret>,
    },
    PutSecret {
        id: SecretId,
        name: String,
        value: Option<Secret>,
        agent_ids: Vec<AgentId>,
    },
    RemoveSecret {
        id: SecretId,
    },
    /// The sites the bots of who asks are signed in to.
    SignedInSites,
    /// Leaves a site, or every one without it.
    LeaveSite {
        site: Option<String>,
    },
    /// The addresses who asks opens most in the browser.
    VisitedAddresses,
    /// The passwords and keys covered in a message of a bot.
    Uncover {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// The profiles of the browser of the bots.
    BrowserProfiles,
    PutBrowserProfile {
        id: ProfileId,
        name: String,
        color: Color,
        private: bool,
        proxy: Option<String>,
        proxy_user: Option<String>,
        /// Without one, the password stays as it is, unless the address changed.
        password: Option<Secret>,
        /// The computer of the account to go out by, which only the owner chooses.
        home: Option<HomeChosen>,
        agent_ids: Vec<AgentId>,
    },
    RemoveBrowserProfile {
        id: ProfileId,
    },
    /// Where the person is, said by their browser for the request that asked.
    ShareLocation {
        approval_id: ApprovalId,
        latitude: f64,
        longitude: f64,
    },
    /// What the person keeps to be written into pages.
    KeptForPages,
    PutSitePassword {
        id: SitePasswordId,
        site: String,
        user: String,
        /// Without one, the password stays as it is.
        password: Option<Secret>,
        agent_ids: Vec<AgentId>,
        /// The key of an authenticator app. Empty takes away the one kept; without one it stays.
        code_key: Option<Secret>,
        /// Whether the code that comes by e-mail is read; without it, as it was.
        by_mail: Option<bool>,
        /// Whether each use waits for a yes; without it, as it was.
        ask_each: Option<bool>,
    },
    RemoveSitePassword {
        id: SitePasswordId,
    },
    PutCertificate {
        id: CertificateId,
        /// The `.pfx` or `.p12` in base64. Without one, only who may use it changes.
        file: Option<Secret>,
        password: Option<Secret>,
        agent_ids: Vec<AgentId>,
    },
    RemoveCertificate {
        id: CertificateId,
    },
    ImportSitePasswords {
        entries: Vec<Brought>,
    },
    PutCard {
        number: Secret,
        holder: String,
        /// As MM/YY.
        expiry: String,
    },
    RemoveCard,
    /// The most a purchase with the card kept, and all of a day, may be: in cents, absent for none.
    SetCardCeilings {
        currency: String,
        each_limit: Option<i64>,
        day_limit: Option<i64>,
    },
    /// Hides a word from all that is shown, or shows it again.
    SetHiddenWord {
        word: String,
        hide: bool,
    },
    PutPersonalData {
        data: PersonalData,
    },
    /// The name and password written in the form of a request.
    WriteSignIn {
        approval_id: ApprovalId,
        user: String,
        password: Secret,
        keep: bool,
    },
    /// The yes to a purchase, with the code on the back of the card.
    WritePayment {
        approval_id: ApprovalId,
        code: Secret,
    },
    PutConnector {
        id: ConnectorId,
        name: String,
        address: String,
        key: Option<Secret>,
        on: bool,
        /// Of a service that is only looked at, by its key. Without it, one stays as it was.
        #[serde(default)]
        by_key: Option<ByKey>,
        /// Of a program of this computer, what is typed to run it. It has no address.
        #[serde(default)]
        command: Option<String>,
        /// The yes of the person to that command.
        #[serde(default)]
        agreed: bool,
    },
    /// Reads, once and keeping nothing, a service read by its key.
    TestConnector {
        id: Option<ConnectorId>,
        address: String,
        key: Option<Secret>,
        by_key: ByKey,
    },
    ReadyServices,
    RemoveConnector {
        id: ConnectorId,
    },
    /// Links the account of a service of the store, or signs in again to one linked.
    LinkService {
        service: String,
        /// The house's, and not the asker's own.
        #[serde(default)]
        house: bool,
    },
    /// What some bots may do with a linked app.
    SetServiceLevels {
        id: ConnectorId,
        levels: Vec<BotLevel>,
    },
    /// Takes a linked app away, and its sign-in with it.
    UnlinkService {
        id: ConnectorId,
    },
    /// Keeps what a service of the store asks to be registered, once it was tried.
    Register {
        provider: Registrable,
        values: BTreeMap<String, Secret>,
        /// The house's, where it may be one's own.
        #[serde(default)]
        house: bool,
        /// The bots a password vault is given to.
        #[serde(default)]
        agents: Vec<AgentId>,
        language: Language,
    },
    Unregister {
        provider: Registrable,
        #[serde(default)]
        house: bool,
    },
    SetVaultBots {
        provider: Registrable,
        #[serde(default)]
        house: bool,
        agents: Vec<AgentId>,
    },
    /// Begins to sign in to a connector. `client` is typed when the server registers nobody.
    SignIn {
        id: ConnectorId,
        client: Option<ClientTyped>,
    },
    /// Finishes a sign-in begun by the app of a telephone, with what the browser handed back to it.
    FinishSignIn {
        address: String,
    },
    /// A notice to who asks, to link `name` at the computer of the server.
    AskAtTheComputer {
        #[serde(default)]
        name: String,
        /// The notice is about the sleep of the computer, which is allowed there.
        #[serde(default)]
        awake: bool,
    },
    SignOut {
        id: ConnectorId,
    },
    BackUp,
    /// What the file with everything would hold.
    ExportPlan,
    /// An address that downloads that file once. From outside the computer of the server it takes
    /// the code of its window.
    Export {
        code: Option<String>,
    },
    EndSession {
        id: BrowserId,
    },
    /// The link printed at the start stops entering.
    EndLink,
    /// Downloads the browser of the bots now, and brings first what the system lacks for it.
    GetBrowser,
    /// Where the server is reached from.
    Places,
    /// A code and a link that bring another device in, once.
    Pair,
    /// Asks for the code that links the extension of the browser of whoever asks.
    LinkExtension,
    /// What the computer of the server has, for the preparing.
    Computer,
    /// What keeps the server running: whether it starts with the computer, and where bots work.
    Upkeep,
    SetAutostart {
        on: bool,
        /// The code in the window of the program.
        code: Option<String>,
    },
    /// Keeps the computer from sleeping while the server runs, or no longer does.
    SetAwake {
        on: bool,
        /// The code in the window of the program.
        code: Option<String>,
        /// Does about a refusal what the button beside it says, at the computer of the server.
        #[serde(default)]
        fix: bool,
    },
    /// Whether the program opens in a window of its own, and shows its icon by the clock.
    SetOpening {
        window: bool,
        icon: bool,
    },
    /// Stops the server, from its own computer only.
    ShutDown,
    SetBotsFolder {
        path: String,
    },
    /// Goes to a step of the preparing of the server.
    Prepare {
        step: u8,
    },
    /// The first bot is left for later.
    BotLater,
    SetDailyBackup {
        on: bool,
    },
    /// The conversation a visible tab shows. None while the tab is out of sight.
    Watching {
        conversation_id: Option<ConversationId>,
        /// The tab is in sight and was just touched, or went out of sight.
        #[serde(default)]
        here: Option<bool>,
    },
    /// Tells this browser through its push service from now on.
    Subscribe {
        endpoint: String,
        p256dh: String,
        auth: String,
        language: Language,
        /// The app of a telephone, whose deliverer is not the push service of a browser.
        #[serde(default)]
        app: bool,
    },
    Unsubscribe,
    /// What the app of a phone says of an ask about its alarms.
    AlarmDone {
        id: AlarmAskId,
        #[serde(default)]
        problem: Option<AlarmProblem>,
        #[serde(default)]
        alarms: Vec<Alarm>,
    },
    SetNotices {
        way: NoticeWay,
        kinds: NoticeKinds,
    },
    SetNoticeText {
        on: bool,
    },
    /// Whether what was not read after a while is reminded in Telegram.
    SetRemindUnread {
        on: bool,
    },
    /// Sends a notice to every place of whoever asks, and says how each went.
    TestNotices {
        language: Language,
    },
    /// Why an answer was brought to whoever asks.
    WhyNotice {
        conversation_id: ConversationId,
        message_id: MessageId,
        language: Language,
    },
    /// Turns off what the routine behind an answer tells whoever asks, or back on.
    QuietNotice {
        conversation_id: ConversationId,
        message_id: MessageId,
        quiet: bool,
    },
    ConnectTelegram {
        token: Secret,
        language: Language,
    },
    /// The bot of Telegram by one touch: a link that takes the owner to make it.
    LinkTelegram {
        language: Language,
    },
    /// A code for the chat of whoever asks, as the next one.
    NewTelegramCode,
    DisconnectTelegram,
    ConnectWhatsapp {
        token: Secret,
        secret: Secret,
        #[serde(rename = "phoneId")]
        phone_id: String,
        language: Language,
    },
    NewWhatsappCode,
    DisconnectWhatsapp,
    /// Sets the number up at the service again.
    RetryWhatsapp,
    /// Whoever asks is at the window of Slack or of Discord, and writes to the bot now.
    AwaitChat {
        way: NoticeWay,
    },
    /// The number whoever asks was told by the bot.
    PickChatNumber {
        way: NoticeWay,
        number: u8,
    },
    /// The window was closed before the chat was tied.
    EndChatWait {
        way: NoticeWay,
    },
    /// Unties the chat of whoever asks.
    UntieChat {
        way: NoticeWay,
    },
    RemoveAttachment {
        conversation_id: ConversationId,
        id: AttachmentId,
    },
    /// What the person removed or was theirs, and can still be brought back.
    Bin,
    /// Brings back an entry of the bin, named by its id or by what it was.
    BinBack {
        id: BinId,
    },
    /// Deletes an entry of the bin for good.
    BinErase {
        id: BinId,
    },
    BinEmpty,
    WholeFile {
        conversation_id: ConversationId,
        path: String,
    },
    /// The things of the assistant that pass the filter, a page at a time, from page 0.
    Items {
        kind: Option<String>,
        list: Option<String>,
        /// Words of the title or the notes.
        text: Option<String>,
        /// The first and last day, `YYYY-MM-DD`.
        from: Option<String>,
        to: Option<String>,
        done: Option<bool>,
        /// Cards of a stage come in the order they were placed.
        stage: Option<Stage>,
        agent_id: Option<AgentId>,
        /// Only what was done from this moment on.
        done_since: Option<i64>,
        /// The parts of tasks, in place of the rest.
        #[serde(default)]
        parts: bool,
        #[serde(default)]
        page: u32,
    },
    /// Puts a card of the board in a stage, above `before` or at the end.
    MoveItem {
        id: ItemId,
        stage: Stage,
        before: Option<ItemId>,
    },
    /// Gives a task to its agent, in a conversation of the project of the tab.
    StartItem {
        id: ItemId,
    },
    /// Says what a row that never began was missing, and begins it.
    AnswerRow {
        id: ItemId,
        text: String,
    },
    SaveItem {
        item: ItemInput,
    },
    FinishItem {
        id: ItemId,
        done: bool,
        /// Which dose of a medicine, `HH:MM`.
        at: Option<String>,
    },
    /// How the bots did this week or month, only those of the team of a group when given.
    Performance {
        period: Period,
        conversation_id: Option<ConversationId>,
    },
    /// What was spent in a month, `YYYY-MM`.
    Money {
        month: String,
    },
    /// How many things each list holds.
    ItemLists,
    /// What changed lately among the things of a kind and list.
    ItemChanges {
        kind: String,
        list: String,
    },
    /// Renames a list, says who sees it or removes it.
    ChangeList {
        list: String,
        to: Option<String>,
        everybody: Option<bool>,
        #[serde(default)]
        remove: bool,
    },
    RemoveItem {
        id: ItemId,
    },
    /// Takes back the latest change of a thing.
    UndoItem {
        id: ItemId,
    },
    ItemHistory {
        id: ItemId,
    },
    /// Takes back what a bot changed, under one of its messages.
    /// What a bot does without asking.
    Trust {
        agent_id: AgentId,
    },
    SetTrust {
        agent_id: AgentId,
        trust: Trust,
    },
    /// Up to where the person lets a bot pay without asking.
    PayAlone {
        agent_id: AgentId,
    },
    /// Turns it on or changes it; without a choice, turns it off.
    SetPayAlone {
        agent_id: AgentId,
        choice: Option<PutPayAlone>,
    },
    /// The tools of a linked app of a bot, to be marked as spending or not.
    AppTools {
        agent_id: AgentId,
        connector_id: ConnectorId,
    },
    /// What the person asked of all bots, in their words.
    Rules,
    AddRule {
        text: String,
    },
    RemoveRule {
        id: String,
    },
    /// The other servers the person keeps.
    KeptServers,
    /// Keeps one, or changes the one of this id.
    KeepServer {
        #[serde(default)]
        id: Option<String>,
        name: String,
        address: String,
    },
    ForgetServer {
        id: String,
    },
    /// What the bots did for the person, of one bot or of all.
    Deeds {
        agent_id: Option<AgentId>,
    },
    UndoDeed {
        id: String,
    },
    /// A sentence to fill the form of a new routine or automation with.
    WriteFrom {
        what: Make,
        sentence: String,
    },
    UndoAdjustment {
        id: String,
    },
    /// How this browser looks, so that a bot it asks can say and change it. Kept only while it
    /// has a tab open.
    SetDevice {
        look: Look,
    },
    /// Takes one bot, group or app of whoever asks to another place: ahead of `before`, or last.
    /// `pinned` keeps a bot or a group on top, and for an app says whether it is in the menu.
    Arrange {
        kind: Arrangeable,
        id: String,
        pinned: bool,
        before: Option<String>,
    },
    /// Turns the notices of a bot or a group off for whoever asks, or without `lasting` back on.
    /// With `routines`, only what their routines tell.
    Mute {
        kind: MutedKind,
        id: String,
        lasting: Option<MuteSpan>,
        #[serde(default)]
        routines: bool,
    },
    /// Keeps a bot of whoever asks in a folder, or without one out of every folder.
    Shelve {
        agent_id: AgentId,
        folder_id: Option<FolderId>,
    },
    /// How whoever asks wants the background of their menu.
    SetBackground(BackgroundChoice),
    RemoveBackgroundPhoto,
    /// What whoever asks writes about themselves, all at once.
    SetMe {
        name: String,
        /// What their bots call them. Empty for the name.
        calls_me: String,
        /// The colour of their initial. Absent keeps none chosen.
        color: Option<InitialColor>,
        /// A new photo, in base64.
        photo: Option<String>,
        /// Takes the photo away.
        #[serde(default)]
        drop_photo: bool,
        /// Stops telling what they read, or goes back to it. Absent keeps it as it is.
        #[serde(default)]
        hides_reading: Option<bool>,
    },
    /// The menu a browser already had, taken when whoever asks has none here.
    StartMenu {
        keys: Vec<String>,
    },
    /// What a sealed field holds.
    RevealItemField {
        id: ItemId,
        field: String,
    },
    /// The quiet hours of the person: read, or set when given.
    Quiet {
        set: Option<Quiet>,
    },
    /// The program the person's own way: changed when given. The answer is until when they asked
    /// not to be disturbed, and the change comes with the arrangement.
    Way {
        set: Option<OwnWayChange>,
    },
    /// Whether the main bot offers help, and how much: read, or set when given.
    Offering {
        set: Option<OfferingSet>,
    },
    /// What the person said to an offer, or to an app that stopped.
    AnswerOffer {
        id: String,
        yes: bool,
    },
    /// The routines of the project of the tab. Each command about them answers with the list.
    Routines,
    /// What the bots did and are going to do on some days.
    RoutineCalendar(Span),
    /// Who called the address of a routine in the last days.
    RoutineCalls {
        id: RoutineId,
    },
    /// What the person does with their folders of routines. Answered with the routines.
    RoutineFolders {
        change: FolderChange,
    },
    /// The same of automations, answered with them.
    AutomationFolders {
        change: FolderChange,
    },
    Terminals,
    OpenTerminal {
        cols: u16,
        rows: u16,
    },
    ResizeTerminal {
        id: String,
        cols: u16,
        rows: u16,
    },
    CloseTerminal {
        id: String,
    },
    /// Turns the terminal of the browser on or off.
    SetTerminal {
        on: bool,
        /// The code in the window of the program, asked for from outside its computer.
        code: Option<String>,
    },
    /// The ports of the apps running in the folder of the project of the tab.
    PreviewPorts,
    OpenPreview {
        port: u16,
        path: String,
    },
    /// Creates or changes a saved group of a project.
    PutGroup {
        project_id: ProjectId,
        id: GroupId,
        name: String,
        agent_ids: Vec<AgentId>,
    },
    RemoveGroup {
        id: GroupId,
    },
    /// The teams offered ready.
    ReadyTeams,
    /// Makes the bots of a team, their conversation and its panel: all of it or nothing.
    MakeTeam {
        #[serde(flatten)]
        team: TeamRequest,
    },
    /// Says how a team reaches the system the person already uses.
    LinkTeam {
        conversation_id: ConversationId,
        linked: Linked,
        app: Option<ConnectorId>,
    },
    /// Creates or renames a folder of conversations of a project.
    PutFolder {
        project_id: ProjectId,
        id: FolderId,
        name: String,
    },
    RemoveFolder {
        id: FolderId,
    },
    /// Without a folder, the conversation is left loose.
    MoveConversation {
        conversation_id: ConversationId,
        folder_id: Option<FolderId>,
    },
    /// The flows of the project of the tab. Each command about them answers with the list.
    Flows,
    PutFlow {
        id: FlowId,
        name: String,
        steps: Vec<PathStep>,
        #[serde(default)]
        on_fail: OnFail,
    },
    /// Accepts a flow a bot proposed.
    AcceptFlow {
        id: FlowId,
    },
    RemoveFlow {
        id: FlowId,
    },
    /// Has a flow wait, so that nothing begins it by itself, or go on. The answer is the flows.
    PauseFlow {
        id: FlowId,
        paused: bool,
    },
    /// Runs a flow with what is asked, in a conversation made for it.
    RunFlow {
        id: FlowId,
        conversation_id: ConversationId,
        message: Written,
    },
    StopFlow {
        run_id: FlowRunId,
    },
    /// Does a step that failed or is late again, hands it over, passes over it or waits more.
    MendStep {
        run_id: FlowRunId,
        step: u32,
        mend: Mend,
    },
    /// What a list may be read from. The answer is [`Payload::FlowSources`].
    FlowSources {
        flow_id: FlowId,
    },
    /// Runs a flow once for each item of a list.
    RunFlowItems {
        id: BatchId,
        flow_id: FlowId,
        source: ItemSource,
        at_once: u32,
        first_alone: bool,
    },
    StopFlowItems {
        id: BatchId,
    },
    /// Goes on with the others, once the first one was seen.
    GoFlowItems {
        id: BatchId,
    },
    /// The answer is [`Payload::FlowVersions`].
    FlowVersions {
        id: FlowId,
    },
    /// Saves again what a version held, and answers with the flows.
    RestoreFlow {
        id: FlowId,
        number: u32,
    },
    /// The form of a flow. The answer is [`Payload::FlowForm`], as for each that changes it.
    FlowForm {
        id: FlowId,
    },
    PutFlowForm {
        id: FlowId,
        form: FormPlan,
    },
    /// Turns receiving on or off.
    SwitchFlowForm {
        id: FlowId,
        on: bool,
    },
    /// Ends the link of a form and makes another.
    NewFlowFormLink {
        id: FlowId,
    },
    PutRoutine {
        routine: RoutinePlan,
    },
    RemoveRoutine {
        id: RoutineId,
    },
    RunRoutine {
        id: RoutineId,
    },
    /// What the person says of what a routine learned: that they saw it, or, without `keep`,
    /// that its bot is to do it again.
    AnswerRecipe {
        id: RoutineId,
        keep: bool,
    },
    NewCallAddress {
        id: RoutineId,
    },
    /// The calendars of the person. Each command that changes them answers with the list.
    Calendars,
    AddCalendar {
        calendar: NewCalendar,
    },
    RemoveCalendar {
        id: CalendarId,
    },
    RefreshCalendars,
    /// Makes, changes or removes an event of a calendar that can be written.
    PutEvent {
        event: EventInput,
    },
    /// The e-mail accounts of the person. Each command that changes them answers with the list.
    MailAccounts,
    AddMailAccount {
        account: NewMailAccount,
    },
    RemoveMailAccount {
        id: MailAccountId,
    },
    RefreshMail,
    /// The latest of the inbox, or of the sent ones, of one account or all.
    MailList {
        account: Option<String>,
        #[serde(default)]
        sent: bool,
        #[serde(default)]
        unread: bool,
        /// One of the person's folders, by its name, in the place of the inbox.
        folder: Option<String>,
        #[serde(default)]
        starred: bool,
    },
    /// The folders of the server of the mail, counted.
    MailFolders {
        account: Option<String>,
    },
    StarMail {
        id: String,
        on: bool,
    },
    /// The rules that separate what arrives. Each command that changes them answers with the list.
    MailRules,
    /// How many of the last days a rule would take.
    TryMailRule {
        rule: RuleInput,
    },
    SaveMailRule {
        rule: RuleInput,
    },
    RemoveMailRule {
        id: MailRuleId,
    },
    /// Three short answers to a message, to choose from.
    MailReplies {
        id: String,
    },
    /// Invites people to an event and sends them the invitation.
    InviteToEvent {
        id: String,
        guests: Vec<String>,
    },
    /// Who is told whether the person is free, and who tells them.
    FreeBusyChoices,
    SetFreeBusy {
        person: PersonId,
        on: bool,
    },
    /// What another person has taken on a day, when they let the asker know.
    FreeBusy {
        person: PersonId,
        day: String,
    },
    MailMessage {
        id: String,
    },
    /// The drafts. Each command that changes them answers with the list.
    MailDrafts,
    PutMailDraft {
        draft: DraftInput,
    },
    RemoveMailDraft {
        id: MailDraftId,
    },
    /// `changed_at` is of the draft the person saw.
    SendMailDraft {
        id: MailDraftId,
        changed_at: i64,
        chase_days: Option<u32>,
    },
    /// Moves messages of the inbox to the `archive` or to a folder.
    SortMail {
        ids: Vec<String>,
        to: String,
    },
    UndoMailSort,
    UnsubscribeMail {
        id: String,
    },
    /// Stops one sent a moment ago, which is a draft again.
    UnsendMail {
        id: MailDraftId,
    },
    /// The signature of an account and the other address it sends from. Answers with the accounts.
    SaveMailIdentity {
        id: MailAccountId,
        signature: String,
        other: String,
        use_other: bool,
    },
    /// Puts a file of Arquivos with a draft. Answers with the draft.
    AttachMailFile {
        id: MailDraftId,
        file_id: FileId,
    },
    RemoveMailDraftFile {
        id: MailDraftId,
        seq: u32,
    },
    /// Keeps a file that came with a message in Arquivos.
    KeepMailFile {
        id: String,
        part: String,
        folder_id: Option<FolderId>,
    },
    /// The new e-mail was looked at.
    MailSeen,
    /// What still waits for an answer.
    MailAwaited,
    StopAwaitingMail {
        account_id: MailAccountId,
        message_id: String,
    },
    /// The things with a date and the events of the days from `from` to `to`, `YYYY-MM-DD`.
    Agenda {
        from: String,
        to: String,
    },
    /// Another address for a phone to subscribe to the things with a date, ending the one before.
    NewCalendarFeed,
    EndCalendarFeed,
    /// What the bots are still to come back to for the person. Cancelling one answers with the
    /// list.
    Waits,
    CancelWait {
        id: WaitId,
    },
    /// Who was left waiting for the person with a bot. With `drop`, one stops waiting.
    #[serde(rename_all = "camelCase")]
    WhoWaits {
        agent_id: AgentId,
        drop: Option<WaitingId>,
    },
    /// The messages a request holds for who waits, after what the person rewrote of them.
    #[serde(rename_all = "camelCase")]
    ReadyMessages {
        approval_id: ApprovalId,
        #[serde(default)]
        texts: Vec<ReadyText>,
    },
    /// The answer to whether to keep the routines on, asked of who has not come for long.
    KeepRoutines {
        keep: bool,
    },
    /// The automations of the person. Each command that changes them answers with the list.
    Automations,
    PutAutomation {
        automation: AutomationPlan,
    },
    /// Turning one on is also how a proposal is accepted.
    SetAutomation {
        id: AutomationId,
        on: bool,
    },
    RemoveAutomation {
        id: AutomationId,
    },
    /// Says in a conversation made for it what an automation would do, changing nothing.
    TestAutomation {
        automation: AutomationPlan,
        conversation_id: ConversationId,
    },
    /// What a plan would have done with the events of the last 30 days.
    AutomationPast {
        automation: AutomationPlan,
    },
    /// The runs of an automation that ended, with what each did.
    AutomationRuns {
        id: AutomationId,
    },
    /// Takes one run back, once, and answers with what stayed.
    UndoRun {
        id: AutomationId,
        run: i64,
    },
    /// Marks a place of the person by name. Answers with the automations.
    MarkPlace {
        name: String,
        latitude: f64,
        longitude: f64,
    },
    RemovePlace {
        id: PlaceId,
    },
    /// Where the phone of the person is, which is compared with their places and not kept.
    ReportPosition {
        latitude: f64,
        longitude: f64,
        accuracy: f64,
    },
    /// What the phone of the person announced, of the apps they picked.
    TakePhoneNotices {
        notices: Vec<PhoneNotice>,
    },
    /// What their phones announced in the days it is kept.
    PhoneNotices,
    /// The memory of the project of the tab: its pages, the notes and what waits.
    Memory,
    MemoryPage {
        id: PageId,
    },
    PutMemoryPage {
        page: PageDraft,
    },
    RemoveMemoryPage {
        id: PageId,
    },
    MemoryVersions {
        id: PageId,
    },
    RestoreMemoryVersion {
        id: PageId,
        version: u32,
    },
    SearchMemory {
        text: String,
    },
    MemoryNotes {
        agent_id: AgentId,
    },
    RemoveMemoryNote {
        id: NoteId,
    },
    AnswerProposal {
        id: ProposalId,
        keep: bool,
        /// What the person chose instead of what was proposed.
        text: Option<String>,
        /// Every bot is told of the note, not only the one that proposed it.
        #[serde(default)]
        everyone: bool,
    },
    /// A page of the sentences known to the person, or of the archive.
    Facts {
        #[serde(default)]
        archived: bool,
        #[serde(default)]
        page: u32,
    },
    CorrectFact {
        id: NoteId,
        text: String,
        subject: Option<FactSubject>,
        /// Its last day, empty to take it away.
        until: Option<String>,
    },
    /// Brings a sentence back from the archive.
    RestoreFact {
        id: NoteId,
    },
    PinFact {
        id: NoteId,
        pinned: bool,
    },
    ConfirmFact {
        id: NoteId,
    },
    /// What a sentence was before.
    FactHistory {
        id: NoteId,
    },
    /// Text another assistant knew, to be reviewed sentence by sentence.
    ImportMemory {
        text: String,
    },
    /// Keeps, or lets go, all that was brought and still waits.
    AnswerImports {
        keep: bool,
    },
    /// What repeats or clashes, and how often the memory is tidied.
    MemoryFindings,
    AnswerFinding {
        id: FindingId,
        verdict: Verdict,
    },
    SetTidying {
        every: TidyEvery,
    },
    /// Keeps a file of a conversation as a document of the person.
    KeepDocument {
        attachment_id: AttachmentId,
        title: Option<String>,
    },
    /// The files of the documents the person sees.
    DocumentFiles,
    /// The skills of the team and what waits. The other commands about them follow.
    Skills,
    Skill {
        id: SkillId,
    },
    PutSkill {
        skill: SkillDraft,
        /// The suggestion of an agent this accepts.
        answers: Option<ProposalId>,
    },
    RemoveSkill {
        id: SkillId,
    },
    SkillVersions {
        id: SkillId,
    },
    RestoreSkillVersion {
        id: SkillId,
        version: u32,
    },
    RefuseSkillProposal {
        id: ProposalId,
    },
    /// Skills nobody used for months, that no bot has or that say nearly the same.
    SkillFindings,
    /// Writes the two skills of a finding as one, for the person to read.
    JoinSkills {
        id: FindingId,
    },
    AnswerSkillFinding {
        id: FindingId,
        answer: SkillVerdict,
    },
    /// The skills a folder of the computer of the server has.
    SkillFolder {
        path: String,
    },
    /// Keeps the files that come with the skill of one of those folders.
    SkillFolderFiles {
        path: String,
    },
    /// What was asked that a skill answered.
    SkillExamples {
        skill_id: SkillId,
    },
    KeepExample {
        id: ExampleId,
        skill_id: SkillId,
        /// Where it was asked. Absent: it was written.
        conversation_id: Option<ConversationId>,
        /// What is asked of the bot.
        asked: String,
    },
    RemoveExample {
        id: ExampleId,
    },
    /// What trying a suggested change would cost. Nothing is asked of a model.
    ProofCost {
        proposal_id: ProposalId,
    },
    /// Answers the examples with the skill as it is and as suggested. Nothing is changed.
    ProveSkill {
        proposal_id: ProposalId,
    },
    /// Who is in and who was invited. The other commands about them follow.
    People,
    Invite {
        label: String,
        role: Role,
        /// For a guest: the one group they take part in.
        conversation_id: Option<ConversationId>,
        /// With `ends_at`, a link for that many people.
        places: Option<u32>,
        ends_at: Option<i64>,
        /// Whoever opens the link waits for a yes before coming in.
        #[serde(default)]
        asks: bool,
    },
    /// Lets in who waits at a link, or turns them away.
    AnswerJoin {
        id: String,
        yes: bool,
    },
    /// Who is on a task and what was handed in for it.
    TaskTeam {
        id: ItemId,
    },
    /// Lists a person or a bot on a task.
    JoinTask {
        id: ItemId,
        who: String,
        bot: bool,
    },
    LeaveTask {
        id: ItemId,
        who: String,
    },
    /// Says who answers for a task.
    LeadTask {
        id: ItemId,
        who: String,
    },
    FinishPart {
        id: ItemId,
        who: String,
        done: bool,
    },
    /// Hands in a part of a task, with documents of the person.
    Deliver {
        id: ItemId,
        text: String,
        #[serde(default)]
        documents: Vec<String>,
    },
    /// Approves what was handed in, or sends it back saying what to change.
    Judge {
        delivery: String,
        approved: bool,
        #[serde(default)]
        why: String,
    },
    /// What each person spent this month and may spend.
    PeopleUse,
    SetPersonLimit {
        id: PersonId,
        limit_usd: Option<f64>,
    },
    /// Another link for an invitation that waits, which ends the older one.
    InviteLink {
        id: InvitationId,
    },
    RemoveInvite {
        id: InvitationId,
    },
    /// A level, or with `role_id` what that role with a name says.
    SetRole {
        id: PersonId,
        role: Role,
        role_id: Option<RoleId>,
    },
    /// Makes or changes a role with a name. Who has it is held to it at once.
    PutRole {
        named: NamedRole,
    },
    RemoveRole {
        id: RoleId,
    },
    /// Who uses a bot.
    BotPeople {
        agent_id: AgentId,
    },
    SetBotPeople {
        agent_id: AgentId,
        audience: Audience,
        people: Vec<UsesBot>,
    },
    /// What the person asking divides with the house.
    Shares,
    SetShare {
        share: Share,
        on: bool,
    },
    RemovePerson {
        id: PersonId,
    },
    /// Reports an answer of a bot to who takes care of this server and, when there is where, to
    /// who makes anarchy.
    ReportAnswer {
        conversation_id: ConversationId,
        message_id: MessageId,
        reason: ReportReason,
        note: String,
        /// The answer of the bot goes to who makes anarchy too.
        #[serde(default)]
        answer: bool,
    },
    /// Whether a report also reaches who makes anarchy.
    ReportsOnward,
    /// The answers that were reported.
    AnswerReports,
    CloseAnswerReport {
        id: i64,
    },
    /// Takes the person asking out of this server, with what was theirs.
    EraseAccount,
    /// Who entered, from where, and what was refused.
    Entries,
    /// "It was not me": ends what a line of the record let in.
    DisownEntry {
        id: i64,
    },
    /// What the person asking is told of their own account.
    OwnData,
    /// After how many days their recordings go. Absent keeps them.
    SetAudioDays {
        days: Option<u32>,
    },
    /// Keeps the account that was to be erased.
    Stay,
    /// An address that downloads, once, what is the person's.
    TakeOwnData,
    /// What the person asking is called.
    Rename {
        name: String,
    },
    /// Reaching this computer with an account of the service.
    #[serde(untagged)]
    Account(AccountCommand),
    /// Signing the accounts of Claude Code and Codex in and out.
    #[serde(untagged)]
    Entry(EntryCommand),
    /// The general settings, apart so that they are one everywhere else.
    #[serde(untagged)]
    General(GeneralCommand),
    /// What keeps the server well.
    #[serde(untagged)]
    Care(CareCommand),
    #[serde(untagged)]
    TeamCare(TeamCareCommand),
    #[serde(untagged)]
    Help(HelpCommand),
    #[serde(untagged)]
    Inside(InsideCommand),
    #[serde(untagged)]
    Ties(TiesCommand),
    #[serde(untagged)]
    Machines(MachinesCommand),
    #[serde(untagged)]
    Group(GroupCommand),
    #[serde(untagged)]
    Prepared(PreparedCommand),
    #[serde(untagged)]
    Meeting(MeetingCommand),
    #[serde(untagged)]
    Noting(NotingCommand),
    /// The app of files.
    #[serde(untagged)]
    Files(FilesCommand),
    #[serde(untagged)]
    Call(CallCommand),
}

/// What a tab asks of the signing in of an account.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub(crate) enum EntryCommand {
    /// Signs an account in from the app, or gives how the sign-in that runs stands.
    #[serde(rename = "accountEnter")]
    Start { id: AccountId },
    #[serde(rename = "accountEntry")]
    Look { id: AccountId },
    /// The code the page of the maker showed.
    #[serde(rename = "accountCode")]
    Code { id: AccountId, code: Secret },
    /// Ends the sign-in of an account, or puts away one that ended.
    #[serde(rename = "accountStop")]
    Stop { id: AccountId },
    /// Signs an account out by its tool's own command.
    #[serde(rename = "accountLeave")]
    Leave { id: AccountId },
}

/// What a tab asks of a call with a bot. The sound goes in binary frames.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub(crate) enum CallCommand {
    /// Calls the bot of a conversation, or joins the meeting of its group. The sound then comes
    /// and goes in binary frames.
    #[serde(rename = "callStart")]
    Start {
        conversation_id: ConversationId,
        language: SpokenLanguage,
        #[serde(default)]
        phone: bool,
    },
    /// Takes the call that rings for whoever the tab is.
    #[serde(rename = "callAnswer")]
    Answer {
        ring_id: CallId,
        language: SpokenLanguage,
        #[serde(default)]
        phone: bool,
    },
    /// Not now: what the call was about is told without it.
    #[serde(rename = "callDecline")]
    Decline { ring_id: CallId },
    /// Takes to this tab the call whoever it is has on another device.
    #[serde(rename = "callTake")]
    Take {
        call_id: CallId,
        language: SpokenLanguage,
        #[serde(default)]
        phone: bool,
    },
    /// The line of this tab's call came back.
    #[serde(rename = "callBack")]
    Back { call_id: CallId },
    #[serde(rename = "callHangUp")]
    HangUp { call_id: CallId },
    /// The latest sentence that began to sound, and whether all the sound has played.
    #[serde(rename = "callPlayed")]
    Played {
        call_id: CallId,
        sentence: u32,
        done: bool,
    },
    /// The card of a request is on the screen.
    #[serde(rename = "callCardShown")]
    CardShown {
        call_id: CallId,
        approval_id: ApprovalId,
    },
    /// Records the call from here on, or stops and keeps what was recorded.
    #[serde(rename = "callRecord")]
    Record { call_id: CallId, on: bool },
    /// The person holds to speak, or let go and what they said is sent.
    #[serde(rename = "callHold")]
    Hold { call_id: CallId, held: bool },
    /// Brings another bot into the call, which hears from then on.
    #[serde(rename = "callInvite")]
    Invite { call_id: CallId, agent_id: AgentId },
    /// Takes a bot that was brought in out of the call.
    #[serde(rename = "callDismiss")]
    Dismiss { call_id: CallId, agent_id: AgentId },
}

/// What a tab asks of the meetings of a group. Each change is told to whoever follows the
/// conversation.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub(crate) enum MeetingCommand {
    /// Marks a meeting, when none is marked. `zone` is the one of the browser.
    #[serde(rename = "meetingPlan")]
    Plan {
        conversation_id: ConversationId,
        zone: String,
    },
    #[serde(rename = "meetingSave")]
    Save { id: MeetingId, edit: MeetingEdit },
    /// Begins it in writing: by voice, the call begins it.
    #[serde(rename = "meetingStart")]
    Start { id: MeetingId },
    #[serde(rename = "meetingPass")]
    Pass { id: MeetingId },
    #[serde(rename = "meetingEnd")]
    End { id: MeetingId },
    /// Turns the switch of a task of the record.
    #[serde(rename = "meetingKeep")]
    Keep {
        id: MeetingId,
        point: String,
        kept: bool,
    },
    /// Puts on the board the tasks switched on.
    #[serde(rename = "meetingConfirm")]
    Confirm { id: MeetingId },
}

/// What a tab asks of the notes of a meeting of people. The sound goes by itself, over HTTP.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub(crate) enum NotingCommand {
    /// Only a touch of the person leads to this: no bot has a way to ask it.
    #[serde(rename = "notingStart")]
    Start {
        conversation_id: ConversationId,
        title: String,
    },
    /// `today` is the day where the person is, `YYYY-MM-DD`.
    #[serde(rename = "notingFinish")]
    Finish { id: MeetingId, today: String },
}

/// What is asked about the account this computer is reached with.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum AccountCommand {
    /// Has this page go to the site to put this computer in an account.
    JoinAccount {
        /// The code in the window of the program.
        code: Option<String>,
    },
    /// What the site gave the page that asked to join.
    JoinedAccount {
        grant: String,
    },
    CancelJoin,
    LeaveAccount {
        /// The code in the window of the program, or a confirmation of the site.
        code: Option<String>,
    },
    /// Has this page go to the site for the person to say they are there.
    ConfirmPerson {
        action: Sensitive,
    },
    /// Whether who the person confirms by e-mail gets in without being asked about.
    SetAccountSure {
        on: bool,
        /// The code in the window of the program, or a confirmation of the site.
        code: Option<String>,
    },
    /// Whether the other computers of the account may go out by the internet of this one.
    SetLending {
        on: bool,
    },
    /// What the person says of who waits at the door of the account.
    AnswerArrival {
        id: String,
        yes: bool,
    },
}

/// What the owner asks about the care of the server. Each is answered with
/// [`Care`](crate::care::Care).
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum CareCommand {
    Space,
    CleanSpace,
    /// What happened to the server in the last 90 days, in its own marks.
    Happened,
    /// Looks at everything and puts right what loses nothing.
    Fix,
    /// How far that went.
    Fixing,
    /// Erases everything the server kept, after the time to give up, and after a copy unless
    /// told not to. `name` is the one of the server, typed by the person.
    RemoveServer {
        name: String,
        copy: bool,
        code: Option<String>,
    },
    /// Gives up a removal that did not start erasing.
    GiveUpRemoval,
    Moments,
    /// Puts everything back as it was at `at`, and starts again.
    GoBack {
        at: i64,
    },
    /// What going back to `at` would leave out.
    Ahead {
        at: i64,
    },
    /// The address that downloads a copy of now, locked with a password when one is given.
    DownloadCopy {
        password: Option<Secret>,
    },
    /// Opens the file brought, and tells what going back to it would leave out.
    OpenCopy {
        password: Option<Secret>,
    },
    /// Puts everything back as the file opened has it, and starts again.
    GoBackOpened,
    ToolsInDay,
    SetToolsInDay {
        on: bool,
    },
    /// The one touch on a card the bot prepared, or its "not now".
    AnswerCard {
        id: String,
        yes: bool,
    },
    /// Takes away a program installed for a task.
    RemoveExtra {
        key: String,
    },
    /// What the server does by itself.
    CareAlone,
    SetCareAlone {
        on: bool,
        space: bool,
    },
    Checkup,
    Repair {
        check: Check,
    },
    /// Where signs of life go; none stops them.
    SetAwayAddress {
        address: Option<String>,
    },
    /// Turning them on makes a new key.
    SetFigures {
        on: bool,
    },
    /// What went wrong, for the person to read before giving it to anybody.
    Report,
    AppKeys,
    MakeAppKey {
        name: String,
        bots: Vec<AgentId>,
        until: Option<i64>,
    },
    RemoveAppKey {
        id: String,
    },
    /// What the app of a key asked.
    AppAsks {
        id: String,
    },
    ConnectorUses,
    LimitConnector {
        id: ConnectorId,
        limit: Option<u32>,
    },
    /// Where the copy of the backup is sent too.
    Copies,
    /// A key to lock the copies with, shown to be kept. Nothing is kept of it yet.
    CopyKey,
    SetCopies(SendCopies),
    /// Has the server of the account called `server` keep the copies of this one.
    CopyToServer {
        server: String,
        /// The owner says that the computer now under that name is theirs.
        #[serde(default)]
        confirmed: bool,
    },
    /// What the copies are locked with, of this server or of the one whose copies are kept here,
    /// for who asks to see it.
    ShowCopiesKey {
        kept: bool,
    },
    StopCopies,
    /// Keeps the copies of another server no more.
    StopTakingCopies,
    /// Which copies the other computers of the account keep, for an empty server to bring back.
    LookForCopies,
    /// Asks the computer of that name for the copy it keeps.
    RestoreCopy {
        server: String,
    },
    RestoreState,
    StopRestore,
    /// The owner says whether the computer that asks for the copy kept here gets it.
    AnswerCopyAsk {
        id: String,
        yes: bool,
    },
}

/// What is asked about the general settings. Each is answered with [`General`].
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum GeneralCommand {
    #[serde(rename = "general")]
    Read,
    /// Names the server. With nothing written, it goes back to the name of its computer.
    SetServerName {
        name: String,
    },
    SetPace {
        pace: Pace,
    },
    /// The zone the person picks over the one of their browser. Absent follows the browser.
    SetTimeZone {
        zone: Option<String>,
    },
    LookProgram,
    UpdateProgram,
    SetSelfUpdate {
        on: bool,
    },
    /// When a new version is taken by itself, and of which kind.
    SetUpdates {
        at_night: bool,
        test: bool,
    },
    /// Whether the server says once a day that it exists.
    SetUsageMap {
        on: bool,
    },
    /// Pauses every bot at once, or lets them work again.
    SetBotsPaused {
        paused: bool,
    },
    /// Once no bot is at work, unless `atOnce`. Others who are there are warned first.
    Restart {
        at_once: bool,
    },
    /// Ten minutes more before a restart that was warned about, asked by anyone who is there.
    PostponeRestart,
    StopProgram {
        pid: u32,
    },
    SetBotDefault {
        #[serde(flatten)]
        way: Way,
        #[serde(default)]
        agents: Vec<AgentId>,
    },
    UndoBotDefault,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ClientTyped {
    pub(crate) id: String,
    pub(crate) secret: Option<Secret>,
}

/// What the person does next to sign in.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum SignInNext {
    /// Follows `path`, of this server, which leads to `host`.
    Visit { path: String, host: String },
    /// Types the id of a client registered with this address to come back to.
    Client { redirect: String },
    /// Goes to the computer of the server: the service sends a browser back nowhere else.
    AtTheComputer {
        #[serde(rename = "atTheComputer")]
        at_the_computer: bool,
    },
}

#[derive(Debug, Deserialize)]
pub(crate) struct Request {
    pub(crate) request: u64,
    #[serde(flatten)]
    pub(crate) command: Command,
}

/// What is left to read of a frame whose command makes no sense.
#[derive(Debug, Deserialize)]
pub(crate) struct Numbered {
    pub(crate) request: u64,
}

/// A conversation a tab already shows.
#[derive(Debug, Deserialize)]
pub(crate) struct Shown {
    pub(crate) id: ConversationId,
    /// The last change of it the tab saw.
    pub(crate) seq: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Written {
    pub(crate) id: MessageId,
    pub(crate) text: String,
    /// Said from a car, so the answer is made to be heard there.
    #[serde(default)]
    pub(crate) driving: bool,
    /// The pieces of earlier messages it is about.
    #[serde(default)]
    pub(crate) quotes: Vec<Quote>,
    /// The skills and apps it asks for.
    #[serde(default)]
    pub(crate) uses: Vec<Picked>,
}

/// To a tab, outside the numbered changes of the conversations.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum Notice<'a> {
    Welcome {
        run: &'a str,
        /// The number of the release, by which a page knows that it came from another one.
        version: &'static str,
        #[serde(flatten)]
        numbers: Numbers,
        /// What the server is called, for an app too new to speak with it to say which one is to
        /// be updated.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<&'a str>,
        /// Who the tab is, when it is not the owner.
        #[serde(skip_serializing_if = "Option::is_none")]
        me: Option<Me<'a>>,
    },
    Reply {
        request: u64,
        #[serde(flatten)]
        refusal: Option<Refusal>,
        // Much larger than any other notice.
        #[serde(flatten)]
        payload: Option<Box<Payload>>,
    },
    Workspace {
        workspace: &'a Workspace<'a>,
    },
    /// A part of the list of conversations that the workspace did not bring.
    Listed {
        conversations: &'a [Summary],
        /// How many are still to come.
        rest: usize,
    },
    /// Another tab of this person looked at a conversation.
    Looked {
        conversation_id: ConversationId,
    },
    /// The order of whoever the tab is: sent as it opens, and again when it changes.
    Arranged {
        order: &'a Arrangement,
    },
    /// The background of the menu of whoever the tab is: sent as it opens, and again when it
    /// changes.
    Background {
        background: &'a Background,
    },
    /// How the calls of whoever the tab is stand: sent as it opens, and again when they change.
    Phone {
        phone: &'a Phone,
    },
    /// The app of this phone is asked about its alarms.
    Alarm {
        #[serde(flatten)]
        asked: &'a AlarmAsked,
    },
    /// This browser is to look otherwise: a bot changed it when asked from here.
    Appearance {
        setting: &'a str,
        value: &'a str,
    },
    /// The favourites of the person in a conversation.
    #[serde(rename_all = "camelCase")]
    Favourites {
        conversation_id: ConversationId,
        message_ids: Vec<MessageId>,
    },
    /// What bots told only this person in a conversation.
    #[serde(rename_all = "camelCase")]
    Apart {
        conversation_id: ConversationId,
        answers: Vec<ApartAnswer>,
    },
    /// What this person missed in a group they are back to.
    #[serde(rename_all = "camelCase")]
    Missed {
        conversation_id: ConversationId,
        missed: Unseen,
    },
    /// How this person stands with being away, or answering for another, changed.
    Away,
    /// What the person keeps for later in a conversation.
    #[serde(rename_all = "camelCase")]
    Scheduled {
        conversation_id: ConversationId,
        scheduled: Vec<Scheduled>,
    },
}

#[derive(Debug, Serialize)]
pub(crate) struct Me<'a> {
    pub(crate) id: &'a PersonId,
    pub(crate) role: Role,
}

#[derive(Debug, Serialize)]
pub(crate) struct Refusal {
    /// In English, for the log. The screen writes its own words from the reason.
    pub(crate) error: String,
    pub(crate) reason: Reason,
    /// What the person can tell someone who looks at the record of the server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) code: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Reason {
    Missing,
    Taken,
    Folder,
    NotInstalled,
    NotSignedIn,
    Offline,
    Invalid,
    Busy,
    /// Every bot is paused.
    Paused,
    /// The copy before removing the server was not kept.
    NotCopied,
    Limit,
    Changed,
    NoRoom,
    /// Saving would write the mask of a hidden word over the word.
    Masked,
    Server,
    WrongCode,
    TooManyTries,
    TerminalOff,
    ManyTerminals,
    PreviewOff,
    NotListening,
    OwnPort,
    /// What the person may do does not reach this.
    Role,
    /// This server does not know what was asked: it is older than who asks.
    Unknown,
}

/// What a reply carries besides being ok, under its own name.
/// What waits for the person to say about their memory.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Findings {
    pub(crate) list: Vec<Finding>,
    pub(crate) every: TidyEvery,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReadyText {
    pub(crate) id: WaitingId,
    pub(crate) text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Payload {
    /// Nothing when no sign-in of the account is kept, as after the server started again.
    Entry(Option<EntryInfo>),
    Older(Older),
    /// The id of the notes that began.
    NotingId(MeetingId),
    /// Whether something was heard and became a record.
    Noted(bool),
    Sources(Vec<ShownSource>),
    Folders(Folders),
    ProjectId(ProjectId),
    Profile(Profile),
    Persona(Persona),
    Handoffs(Vec<Handoff>),
    Topics(Vec<Topic>),
    Usual(Vec<String>),
    /// Absent when there is nothing to show of the page.
    LinkCard(Option<LinkCard>),
    Proposals(Vec<Profile>),
    Settings(Box<Settings>),
    Kept(Kept),
    BrowserProfiles(Vec<BrowserProfile>),
    SignedSites(Vec<SignedSite>),
    Visited(Vec<String>),
    Uncovered(Vec<String>),
    AccountLimits(Vec<AccountLimit>),
    Voice(VoiceStatus),
    VoiceOwn(VoiceOwn),
    Said(Spoken),
    Listening(Listened),
    Tools(Tools),
    ToolTrial(ToolTrial),
    CallId(CallId),
    Lines(Vec<DiffLine>),
    Answered(Vec<Asked>),
    Leaving(Leaving),
    AnswerReports(Vec<AnswerReport>),
    ReportsOnward(bool),
    Home(Home),
    ReadyBots(&'static [ReadyBot]),
    ReadyTeams(&'static [ReadyTeam]),
    BotDownload(BotDownload),
    BotsRead(Box<BotsRead>),
    LearnedSkill(LearnedSkill),
    SkillFiles(Vec<SkillFile>),
    SkillExamples(Vec<SkillExample>),
    ProofCost(ProofCost),
    Proved(Vec<Proved>),
    Found(Vec<Found>),
    Usage(MonthUsage),
    MyYear(MyYear),
    Routines(Listed<Routine>),
    RoutineCalendar(Box<RoutineAgenda>),
    RoutineCalls(Vec<RoutineCall>),
    Automations(Box<AutomationsShown>),
    Bin(Vec<BinEntry>),
    BroughtBack(BroughtBack),
    AutomationPast(Box<Tally>),
    AutomationRuns(Vec<RunBack>),
    /// What a run that was taken back left as it was.
    RunLeft(Vec<RunEntry>),
    Calendars(Vec<CalendarSummary>),
    MailAccounts(Vec<MailAccountSummary>),
    Mail(MailList),
    MailMessage(Box<MailMessage>),
    MailDrafts(Vec<MailDraft>),
    MailDraft(Box<MailDraft>),
    MailAwaited(Vec<MailAwaited>),
    MailFolders(MailFolders),
    MailRules(Vec<RuleShown>),
    MailRuleCount(usize),
    MailReplies(Vec<String>),
    FreeBusyChoices(FreeBusyChoices),
    Busy(Vec<BusyTime>),
    Agenda(Box<Agenda>),
    /// Told once: only what proves it is kept.
    CalendarAddress(String),
    Waits(Vec<Wait>),
    WhoWaits(Vec<WhoIsWaiting>),
    Items(Vec<Item>),
    Item(Box<Item>),
    Money(Box<Money>),
    LivePages(Vec<LivePageLine>),
    LivePage(Box<ShownPage>),
    Made(Vec<Made>),
    ItemLists(Vec<KindCount>),
    ItemChanges(Vec<ListChange>),
    ItemHistory(Vec<ItemChange>),
    SplitRows(Vec<SplitRow>),
    TaskTeam(Box<TaskTeam>),
    PeopleUse(Vec<PersonUse>),
    Revealed(String),
    Quiet(Option<Quiet>),
    Way(Option<i64>),
    Offering(OfferingState),
    WhyNotice(WhyNotice),
    Trials(Vec<Trial>),
    General(General),
    Retiring(Retiring),
    /// The bots a change of several left as they were.
    Unchanged(Vec<AgentId>),
    BoardLine(Vec<ItemId>),
    Performance(Box<Performance>),
    Care(Care),
    Month(OwnMonth),
    Flows(Vec<Flow>),
    FlowSources(Sources),
    FlowVersions(Vec<FlowVersion>),
    FlowForm(Box<ShownForm>),
    CallAddress(CallAddress),
    Memory(MemoryOverview),
    Facts(Vec<Fact>),
    Former(Vec<Former>),
    DocumentFiles(Vec<Document>),
    FileList(FileList),
    FileSharing(FileSharing),
    FileLink(LinkState),
    Sheet(SheetView),
    CellSaved(CellSaved),
    TextFile(TextView),
    FileChanges(Vec<ShelfChange>),
    Slides(SlidesView),
    Board(BoardView),
    Imported(u32),
    Findings(Findings),
    Private(Vec<Summary>),
    MemoryPage(MemoryPage),
    Versions(Vec<PageVersion>),
    MemoryFound(Vec<PageFound>),
    Notes(Vec<Note>),
    Skills(SkillsOverview),
    SkillFindings(Vec<SkillFinding>),
    JoinedSkill(JoinedText),
    Skill(Skill),
    SkillVersions(Vec<SkillVersion>),
    SkillFolder(Vec<FoundSkill>),
    Terminals(TerminalList),
    Preview(PreviewPorts),
    PreviewUrl(String),
    SignIn(SignInNext),
    Linked(LinkedNext),
    Service(ServiceReport),
    Ai(AiReport),
    Tried(Vec<TriedRead>),
    ReadyServices(&'static [ReadyService]),
    People(PeopleReport),
    Link(String),
    Entries(Vec<Entry>),
    OwnData(OwnState),
    ExportPlan(Plan),
    Places(Places),
    PhoneNotices(Vec<KeptPhoneNotice>),
    Pairing(Pairing),
    Computer(Computer),
    Upkeep(Upkeep),
    BotPeople(BotUsers),
    Shares(Vec<Share>),
    /// Nothing was undone: it was changed since, and this is how it is now.
    ChangedSince(String),
    Trust(Trust),
    Standing {
        leaves: Vec<Standing>,
    },
    RequestWaits(Waiting),
    AnswerCode {
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<ShownCode>,
    },
    PayAlone {
        choice: Option<PayChoice>,
    },
    AppTools(Vec<AppTool>),
    Rules(Vec<Rule>),
    KeptServers(Vec<KeptServer>),
    Deeds(Vec<Deed>),
    FilledForm(FilledForm),
    #[serde(untagged)]
    Inside(Inside),
    #[serde(untagged)]
    Ties(Ties),
    #[serde(untagged)]
    Machines(Machines),
    #[serde(untagged)]
    Grouped(Grouped),
    #[serde(untagged)]
    Prepared(Prepared),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShownPage {
    #[serde(flatten)]
    pub(crate) page: LivePage,
    /// A link to look at it can be made: the program is reached from other machines.
    pub(crate) linkable: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct PeopleReport {
    pub(crate) you: PersonId,
    pub(crate) people: Vec<PersonInfo>,
    pub(crate) invitations: Vec<InvitationInfo>,
    /// Who opened a link that waits for a yes.
    pub(crate) requests: Vec<JoinRequest>,
    /// The roles with a name, in the order they were made.
    pub(crate) roles: Vec<NamedRole>,
    /// The link of an invitation works from other computers.
    pub(crate) public: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PersonInfo {
    pub(crate) id: PersonId,
    pub(crate) name: String,
    pub(crate) role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) role_id: Option<RoleId>,
    /// Absent while some tab of theirs is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seen_at: Option<i64>,
    /// The title of the conversation they look at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InvitationInfo {
    pub(crate) id: InvitationId,
    pub(crate) label: String,
    pub(crate) role: Role,
    pub(crate) ends_at: i64,
    /// More than one for a link for several.
    pub(crate) places: u32,
    pub(crate) used: u32,
}

/// What a service of models said when it was tried.
#[derive(Debug, Serialize)]
pub(crate) struct ServiceReport {
    pub(crate) models: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) problem: Option<&'static str>,
}

/// What was asked of a service of models known by itself gave.
#[derive(Debug, Default, Serialize)]
pub(crate) struct AiReport {
    /// The page of the yes, which carries the proof of who asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) models: Option<Vec<AiModel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) balance: Option<AiMoney>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) problem: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct AiModel {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Dollars for a million tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) input: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) output: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free: bool,
}

impl From<&CatalogueModel> for AiModel {
    fn from(model: &CatalogueModel) -> Self {
        Self {
            id: model.id.clone(),
            name: model.name.clone(),
            input: model.input,
            output: model.output,
            free: model.is_free(),
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct AiMoney {
    pub(crate) amount: f64,
    pub(crate) currency: String,
}

impl From<Balance> for AiMoney {
    fn from(balance: Balance) -> Self {
        Self {
            amount: balance.amount,
            currency: balance.currency,
        }
    }
}

/// What is wrong with a service, as the screen is told.
pub(crate) fn service_problem(problem: ServiceProblem) -> &'static str {
    match problem {
        ServiceProblem::Unreachable => "offline",
        ServiceProblem::Redirects => "redirect",
        ServiceProblem::Refused => "key",
        ServiceProblem::NoResponses => "noResponses",
        ServiceProblem::Failing => "failing",
    }
}

impl From<Result<Vec<String>, ProviderProblem>> for ServiceReport {
    fn from(tried: Result<Vec<String>, ProviderProblem>) -> Self {
        let (models, problem) = match tried {
            Ok(models) => (models, None),
            Err(problem) => (Vec::new(), Some(problem)),
        };
        let problem = problem.map(|problem| match problem {
            ProviderProblem::Address => "address",
            ProviderProblem::NoModels => "noModels",
            ProviderProblem::Service(problem) => service_problem(problem),
        });
        Self { models, problem }
    }
}

/// What one thing read of a service gave when it was tried.
#[derive(Debug, Serialize)]
pub(crate) struct TriedRead {
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) problem: Option<KeyedProblem>,
}

/// The terminals the browser has in the project of the tab.
#[derive(Debug, Serialize)]
pub(crate) struct TerminalList {
    pub(crate) on: bool,
    pub(crate) list: Vec<String>,
    /// The one just opened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) opened: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct PreviewPorts {
    pub(crate) on: bool,
    pub(crate) ports: Vec<u16>,
    /// What those that have one call themselves.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) names: BTreeMap<u16, String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Listed<T> {
    pub(crate) list: Vec<T>,
    /// Services outside this machine can reach the server.
    pub(crate) public: bool,
    /// The folders the person keeps some of them in.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) folders: Vec<ListFolder>,
}

/// The automations, with what else one of the person's may be set off by.
#[derive(Debug, Serialize)]
pub(crate) struct AutomationsShown {
    #[serde(flatten)]
    pub(crate) listed: Listed<Automation>,
    pub(crate) watches: Vec<Watched>,
    pub(crate) places: Vec<MarkedPlace>,
}

/// Told once: only the server keeps it, encrypted.
#[derive(Debug, Serialize)]
pub(crate) struct CallAddress {
    pub(crate) url: String,
    pub(crate) secret: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Folders {
    pub(crate) path: String,
    pub(crate) folders: Vec<Folder>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Folder {
    pub(crate) name: String,
    pub(crate) path: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) git: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) project_id: Option<ProjectId>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Settings {
    /// What of the store is registered, as whoever asks may see it.
    pub(crate) registrations: Vec<RegistrationStatus>,
    /// The page where whoever asks is entering a password vault right now.
    #[serde(rename = "vaultPage", skip_serializing_if = "Option::is_none")]
    pub(crate) vault_page: Option<String>,
    /// What of Google the apps of whoever asks use.
    pub(crate) google: GoogleApps,
    /// What a person enters with nothing registered in this server.
    pub(crate) entry: EntryOffers,
    pub(crate) engines: Vec<EngineInfo>,
    pub(crate) accounts: Vec<AccountInfo>,
    pub(crate) providers: Vec<ProviderInfo>,
    pub(crate) choices: AccountChoices,
    pub(crate) connectors: Vec<ConnectorInfo>,
    pub(crate) secrets: Vec<SecretInfo>,
    pub(crate) backup: BackupReport,
    pub(crate) sessions: Vec<BrowserSession>,
    pub(crate) notices: NoticeInfo,
    pub(crate) terminal: TerminalSwitch,
    /// What the whole workspace may spend in a month.
    #[serde(rename = "limitUsd", skip_serializing_if = "Option::is_none")]
    pub(crate) limit_usd: Option<f64>,
    /// And in a day.
    #[serde(rename = "dayLimitUsd", skip_serializing_if = "Option::is_none")]
    pub(crate) day_limit_usd: Option<f64>,
    #[serde(rename = "keptPercent", skip_serializing_if = "is_no_part")]
    pub(crate) kept_percent: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) spare: Option<Spare>,
    pub(crate) spare_at: u8,
    /// Whether links are looked at for their cards.
    #[serde(rename = "linkCards")]
    pub(crate) link_cards: bool,
    /// What a list of the releases changed in the services of the store.
    #[serde(skip_serializing_if = "StoreChanges::is_empty")]
    pub(crate) store: StoreChanges,
    /// Whether whoever asks may add a program of this computer. Told to the owner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) programs: Option<ProgramsPlace>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct General {
    pub(crate) time: TimeState,
    /// This and what follows are of who takes care of the installation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) program: Option<ProgramState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pace: Option<PaceState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) defaults: Option<BotDefaults>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) at_work: Vec<AtWork>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) running: Vec<RunningProgram>,
    /// Absent while there is nowhere to tell that the server exists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) map: Option<MapState>,
}

#[derive(Debug, Serialize)]
pub(crate) struct TimeState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fixed: Option<String>,
    /// The one in use, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) zone: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct PaceState {
    #[serde(flatten)]
    pub(crate) pace: Pace,
    /// How many work at once when no number is picked.
    pub(crate) automatic: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct ProgramChanges {
    pub(crate) version: String,
    #[serde(flatten)]
    pub(crate) changes: WhatChanged,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgramState {
    pub(crate) version: &'static str,
    /// A newer one, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) latest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) looked_at: Option<i64>,
    pub(crate) self_update: bool,
    pub(crate) at_night: bool,
    pub(crate) test: bool,
    pub(crate) contained: bool,
    /// A package of the system installed it: a newer one is opened in the system's installer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) packaged: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) busy: Option<Busy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) problem: Option<Problem>,
    /// What changed: of the newer version when there is one, else of this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changes: Option<ProgramChanges>,
    /// A version shown before and stopped before it was taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stopped: Option<String>,
    /// A version that did not do well and was gone back from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) went_back: Option<WentBack>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AtWork {
    pub(crate) agent_id: AgentId,
    pub(crate) title: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunningProgram {
    pub(crate) pid: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) agent_id: Option<AgentId>,
    pub(crate) seconds: u64,
    pub(crate) command: String,
}

fn is_no_part(percent: &u8) -> bool {
    *percent == 0
}

/// How the chat of who asks stands with one service.
#[derive(Debug, Serialize)]
pub(crate) struct ChatInfo {
    pub(crate) tied: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<ConnectorError>,
}

/// How the notices stand, for the browser asking.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NoticeInfo {
    #[serde(flatten)]
    pub(crate) preferences: NoticePreferences,
    pub(crate) push_key: String,
    pub(crate) subscribed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bot: Option<BotInfo>,
    /// Linking Telegram by one touch, which only the owner is told of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) link: Option<LinkInfo>,
    /// The number of WhatsApp, when one is linked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) number: Option<NumberInfo>,
    /// The bots of Slack and of Discord: their names are those of the choices of notices too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slack_bot: Option<BotInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) discord_bot: Option<BotInfo>,
}

#[derive(Debug, Serialize)]
pub(crate) struct BotInfo {
    pub(crate) name: String,
    /// Of Telegram, while its chat is to be tied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) phone: Option<PhoneLink>,
    /// Of Slack and of Discord, while the chat is to be tied: where it opens, and the wait.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) open: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) wait: Option<ChatWait>,
    #[serde(flatten)]
    pub(crate) chat: ChatInfo,
}

#[derive(Debug, Serialize)]
pub(crate) struct LinkInfo {
    /// The link to open, while it holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) phone: Option<PhoneLink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) failed: Option<LinkFailure>,
}

/// A link that a phone opens.
#[derive(Debug, Serialize)]
pub(crate) struct PhoneLink {
    pub(crate) open: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct NumberInfo {
    pub(crate) number: String,
    #[serde(flatten)]
    pub(crate) chat: ChatInfo,
    /// How setting it up at the service stands. Only the owner is told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) setup: Option<NumberSetup>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum NumberSetup {
    Configuring,
    Ready,
    Failed {
        problem: &'static str,
        /// What the key does not allow.
        #[serde(skip_serializing_if = "Option::is_none")]
        permission: Option<&'static str>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TerminalSwitch {
    pub(crate) on: bool,
    /// Turning it on takes the code of the program.
    pub(crate) needs_code: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineInfo {
    pub(crate) engine: Engine,
    pub(crate) installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    /// Its program is there and does not open.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) broken: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) account: Option<Account>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key_end: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Account {
    /// The one the server was started with.
    Included,
    Login,
    Key,
}

/// One of the accounts of a tool.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountInfo {
    pub(crate) id: AccountId,
    pub(crate) engine: Engine,
    /// Empty while the person has given it none.
    pub(crate) name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) chosen: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) account: Option<Account>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key_end: Option<String>,
    /// What the person types to sign it in. Absent where only API keys are taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) command: Option<String>,
    /// It may also sign in in a window on this computer, which is where the tab is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) window: bool,
    /// When a limit it reached comes back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) resets_at: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderInfo {
    pub(crate) id: ProviderId,
    pub(crate) name: String,
    pub(crate) address: String,
    /// Present when a key is kept, empty when it is too short to show any of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key_end: Option<String>,
    pub(crate) models: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountChoices {
    pub(crate) auto_switch: bool,
    pub(crate) auto_wait: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SecretInfo {
    pub(crate) id: SecretId,
    pub(crate) name: String,
    pub(crate) end: String,
    pub(crate) agent_ids: Vec<AgentId>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ConnectorInfo {
    pub(crate) id: ConnectorId,
    pub(crate) name: String,
    pub(crate) address: String,
    pub(crate) on: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tools: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<ConnectorError>,
    #[serde(rename = "signedIn", skip_serializing_if = "std::ops::Not::not")]
    pub(crate) signed_in: bool,
    /// Of a service that is only looked at: how its key goes and what may be read. Never the key.
    #[serde(rename = "byKey", skip_serializing_if = "Option::is_none")]
    pub(crate) by_key: Option<ByKey>,
    /// Its key in the list of the store, when it came from there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) service: Option<String>,
    /// Of a program of this computer, the exact command. Told to the owner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) command: Option<String>,
    /// The asker's own account, not the house's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) mine: bool,
    /// Has a picture of its site to show.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) icon: bool,
    /// The bots that use it, of those the asker sees.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) bots: Vec<BotLevel>,
    /// How its service stands against the list of the store.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) listing: Option<StoreListing>,
}

/// What a bot may do with a linked app.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BotLevel {
    pub(crate) agent_id: AgentId,
    /// Always told. In a change, without it the app is taken from the bot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) level: Option<ServiceLevel>,
}

/// What linking a service came to.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum LinkedNext {
    Ready {
        id: ConnectorId,
    },
    /// Follows `path`, of this server, which leads to `host`.
    Visit {
        id: ConnectorId,
        path: String,
        host: String,
    },
    /// The service only takes programs it knows.
    Unwelcome,
    /// It is linked at the computer of the server.
    AtTheComputer,
}

#[derive(Debug, Serialize)]
pub(crate) struct BackupReport {
    /// Whether one is made every day.
    pub(crate) daily: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bytes: Option<u64>,
    pub(crate) days: Vec<i64>,
    /// Where the copies are, on the computer of the server.
    pub(crate) folder: String,
    /// The newest first.
    pub(crate) copies: Vec<Copy>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) failed: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Copy {
    pub(crate) name: String,
    pub(crate) at: i64,
    pub(crate) bytes: u64,
    /// Made just before going back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) before: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct BrowserSession {
    pub(crate) id: BrowserId,
    pub(crate) name: String,
    pub(crate) at: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) current: bool,
    /// Whose it is, when not the owner's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) by: Option<PersonId>,
    /// The extension of a browser.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) extension: bool,
    /// Came in through the account.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) anywhere: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Older {
    pub(crate) messages: Vec<Message>,
    pub(crate) has_older: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Visit {
    /// When it ends by itself.
    pub(crate) until: i64,
}

/// An e-mail on its way out, or one that could not go.
#[derive(Debug, Serialize)]
pub(crate) struct LeavingMail<'a> {
    pub(crate) id: &'a MailDraftId,
    pub(crate) to: &'a [String],
    /// Milliseconds in which it may still be stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) left: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) failed: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct OwnBrowser {
    /// `toCome`, `coming`, `failed`, `lacks` or `unmade`.
    pub(crate) state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) done: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) failed: Option<&'static str>,
    /// The button can bring what the system lacks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) fixable: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Workspace<'a> {
    pub(crate) project: Project,
    pub(crate) projects: Vec<ProjectListing>,
    pub(crate) agents: Vec<Member<'a>>,
    /// How each person who chose something has the program.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) modes: &'a [Mode],
    pub(crate) models: Choices<'a>,
    /// Whether this machine has a browser to give to agents.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) browser: bool,
    /// The browser the program downloads, while it is not there to be used.
    #[serde(rename = "ownBrowser", skip_serializing_if = "Option::is_none")]
    pub(crate) own_browser: Option<OwnBrowser>,
    /// `off` or `on`, where the server can talk and listen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) voice: Option<&'static str>,
    /// What a call needs is there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) calls: bool,
    /// Pictures from outside are loaded without a touch.
    #[serde(rename = "loadsOutside", skip_serializing_if = "std::ops::Not::not")]
    pub(crate) loads_outside: bool,
    /// Somebody is helping with the server, which everybody of the house is told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) visit: Option<Visit>,
    /// The account of the service, for the owner of a program that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) anywhere: Option<anywhere::Shown>,
    /// The step the preparing of the server is at, while it is not over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) preparing: Option<u8>,
    /// What the server is called: chosen, or the name of its computer.
    #[serde(rename = "serverName", skip_serializing_if = "Option::is_none")]
    pub(crate) server_name: Option<&'a str>,
    /// The name is one a person chose.
    #[serde(rename = "serverNamed", skip_serializing_if = "std::ops::Not::not")]
    pub(crate) server_named: bool,
    /// Every bot is paused: what is sent waits.
    #[serde(rename = "botsPaused", skip_serializing_if = "std::ops::Not::not")]
    pub(crate) bots_paused: bool,
    /// The program is about to start again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) restarting: Option<Box<updating::Restarting>>,
    /// The server was out for a while before this start.
    #[serde(rename = "wasOut", skip_serializing_if = "Option::is_none")]
    pub(crate) was_out: Option<Box<pulse::WasOut>>,
    /// The server is being removed, which only owners see.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) removal: Option<Box<removal::Shown>>,
    /// What one file may weigh.
    #[serde(rename = "largestFile")]
    pub(crate) largest_file: u64,
    pub(crate) conversations: Vec<Summary>,
    /// How many of them come later, to a tab that takes parts.
    #[serde(skip_serializing_if = "is_none_left")]
    pub(crate) rest: usize,
    /// When the newest of those that come later may be from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cut: Option<i64>,
    /// The saved groups of every project: a new conversation may be in another one.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) groups: &'a [Group],
    /// The teams whose conversation is in the list.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) teams: &'a [Team],
    /// The folders of every project, by name.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) folders: &'a [ConversationFolder],
    /// Who has a calendar linked, and who an e-mail account: their apps are in the bar.
    #[serde(rename = "calendarOf", skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) calendar_of: &'a [PersonId],
    #[serde(rename = "mailOf", skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) mail_of: &'a [PersonId],
    /// Who of them has new e-mail they did not see: a dot on its entry.
    #[serde(rename = "mailNew", skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) mail_new: &'a [PersonId],
    /// What this person sent and has not left, or did not leave.
    #[serde(rename = "mailLeaving", skip_serializing_if = "Vec::is_empty")]
    pub(crate) mail_leaving: Vec<LeavingMail<'a>>,
    /// The runs of flows the conversations of this project show.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) runs: Vec<FlowRun>,
    /// The lists this person is doing with a flow of this project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) batches: Vec<Batch>,
    pub(crate) live: Vec<Live>,
    /// Waiting for the person, in all projects.
    pub(crate) requests: &'a [Asked],
    pub(crate) spend: Spend,
    /// What to call whoever wrote a message or answered a request, gone or not. Nothing while
    /// only the owner ever entered.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) people: &'a [PersonName],
    /// How each one who is in is drawn. A guest has names alone.
    pub(crate) faces: &'a [Face],
    /// Another one means the things are to be asked for again.
    #[serde(rename = "itemsRev", skip_serializing_if = "is_zero")]
    pub(crate) items_rev: u32,
    /// Another one means the pages are to be asked for again.
    #[serde(rename = "pagesRev", skip_serializing_if = "is_zero")]
    pub(crate) pages_rev: u32,
    /// Another one means the files are to be asked for again.
    #[serde(rename = "filesRev", skip_serializing_if = "is_zero")]
    pub(crate) files_rev: u32,
    #[serde(rename = "tablesRev", skip_serializing_if = "is_zero")]
    pub(crate) tables_rev: u32,
    /// Another one means the events are to be asked for again.
    #[serde(rename = "calendarRev", skip_serializing_if = "is_zero")]
    pub(crate) calendar_rev: u32,
    /// Another one means the mail, the drafts and what waits are to be asked for again.
    #[serde(rename = "mailRev", skip_serializing_if = "is_zero")]
    pub(crate) mail_rev: u32,
    /// Another one means the routines are to be asked for again.
    #[serde(rename = "routinesRev", skip_serializing_if = "is_zero")]
    pub(crate) routines_rev: u32,
    /// The same for the automations.
    #[serde(rename = "automationsRev", skip_serializing_if = "is_zero")]
    pub(crate) automations_rev: u32,
    /// The same for the flows.
    #[serde(rename = "flowsRev", skip_serializing_if = "is_zero")]
    pub(crate) flows_rev: u32,
    /// The same for the memory.
    #[serde(rename = "memoryRev", skip_serializing_if = "is_zero")]
    pub(crate) memory_rev: u32,
    /// What the agents of this project want to keep and the person has not answered.
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) proposals: u32,
    /// Another one means the skills are to be asked for again.
    #[serde(rename = "skillsRev", skip_serializing_if = "is_zero")]
    pub(crate) skills_rev: u32,
    /// Suggestions of skills the person has not answered.
    #[serde(rename = "skillProposals", skip_serializing_if = "is_zero")]
    pub(crate) skill_proposals: u32,
    /// Another one means the settings are to be asked for again.
    #[serde(rename = "connectorsRev", skip_serializing_if = "is_zero")]
    pub(crate) connectors_rev: u32,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_none_left(rest: &usize) -> bool {
    *rest == 0
}

/// What was spent this month.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Spend {
    pub(crate) used_usd: f64,
    /// Part of it was worked out from tokens.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) estimated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) limit_usd: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Project {
    pub(crate) id: ProjectId,
    pub(crate) name: String,
    pub(crate) path: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ProjectListing {
    #[serde(flatten)]
    pub(crate) project: Project,
    pub(crate) conversations: u32,
}

/// The models that can be chosen for an agent.
#[derive(Debug, Serialize)]
pub(crate) struct Choices<'a> {
    pub(crate) claude: &'a [String],
    pub(crate) codex: &'a [String],
    /// What the tools told of each model, the older ones too. Absent before they did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) offers: Option<&'a Offers>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) providers: &'a [ProviderModels],
    /// The other tools that can answer.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) tools: &'a [ProviderModels],
    /// What a new bot answers with, when the person chose.
    #[serde(rename = "newBot", skip_serializing_if = "Option::is_none")]
    pub(crate) new_bot: Option<&'a ModelPick>,
}

/// The models of one service, which run through Codex, or of another tool.
#[derive(Debug, Serialize)]
pub(crate) struct ProviderModels {
    pub(crate) id: ProviderId,
    pub(crate) name: String,
    pub(crate) models: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) offers: Vec<anarchy_engine::ModelOffer>,
}

/// An agent, as the screen needs it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Member<'a> {
    id: &'a AgentId,
    name: &'a str,
    role: &'a str,
    engine: Engine,
    model: &'a str,
    shape: Shape,
    color: Color,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    removed: bool,
    /// Who looks uses it and may not change it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    use_only: bool,
    /// Removed for now: it may be brought back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    retired: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    paused_until: Option<i64>,
    /// Whether it has a browser of its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    browses: bool,
    /// When its last turn ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    free_since: Option<i64>,
    /// This month.
    #[serde(skip_serializing_if = "Option::is_none")]
    spent_usd: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    spent_estimated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit_usd: Option<f64>,
    /// Only for one that asks others.
    #[serde(skip_serializing_if = "Option::is_none")]
    team: Option<&'a Teamwork>,
    /// How hard it thinks, where its model takes levels.
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<String>,
}

impl<'a> Member<'a> {
    /// A bot as a guest of its group knows it: who it is and what it looks like.
    pub(crate) fn to_guest(agent: &'a Agent) -> Self {
        let profile = &agent.profile;
        Self {
            id: &agent.id,
            name: &profile.name,
            role: "",
            engine: profile.engine,
            model: "",
            shape: profile.shape,
            color: profile.color,
            removed: agent.removed,
            use_only: true,
            retired: agent.retired,
            paused_until: None,
            browses: false,
            free_since: None,
            spent_usd: None,
            spent_estimated: false,
            limit_usd: None,
            team: None,
            effort: None,
        }
    }

    pub(crate) fn new(
        agent: &'a Agent,
        free_since: Option<i64>,
        spent: Option<&AgentSpending>,
        limits: &BotLimits,
        models: &Models,
    ) -> Self {
        let profile = &agent.profile;
        let unused = limits.unused.contains(&agent.id);
        Self {
            id: &agent.id,
            name: &profile.name,
            role: &profile.role,
            engine: profile.engine,
            model: &profile.model,
            shape: profile.shape,
            color: profile.color,
            // One they do not use is there only as the one who said something they see.
            removed: agent.removed || unused,
            use_only: limits.use_only.contains(&agent.id),
            retired: agent.retired && !unused,
            paused_until: agent.paused_until.filter(|until| *until > now()),
            browses: profile.tools.browser,
            free_since,
            spent_usd: spent.map(|spent| spent.used_usd),
            spent_estimated: spent.is_some_and(|spent| spent.estimated),
            limit_usd: profile.limit_usd,
            team: profile.team.delegates.then_some(&profile.team),
            effort: models.level_of(profile.engine, &profile.model, profile.effort.as_deref()),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Summary {
    pub(crate) id: ConversationId,
    pub(crate) title: String,
    pub(crate) agent_ids: Vec<AgentId>,
    pub(crate) latest: String,
    /// Requests of it waiting for the person.
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) waiting: u32,
    #[serde(rename = "folderId", skip_serializing_if = "Option::is_none")]
    pub(crate) folder_id: Option<FolderId>,
    #[serde(rename = "updatedAt")]
    pub(crate) updated_at: i64,
    /// The oldest of those where its one bot is alone: its main one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) first: bool,
    /// When the picture of a group was kept. Absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) photo: Option<i64>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(count: &u32) -> bool {
    *count == 0
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Live {
    pub(crate) conversation_id: ConversationId,
    pub(crate) activity: Doing,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Conversation {
    pub(crate) id: ConversationId,
    pub(crate) title: String,
    pub(crate) agent_ids: Vec<AgentId>,
    pub(crate) messages: Vec<Message>,
    pub(crate) has_older: bool,
    pub(crate) activities: Vec<Doing>,
    pub(crate) attachments: Vec<Attachment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changes: Option<Changes>,
    /// The ended calls, the oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) calls: Vec<Call>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) meetings: Vec<Meeting>,
    /// Where the person stopped, when they come back after days.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) recap: Option<Recap>,
    /// The message that waits for the person to say whether it is of another subject.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) offer: Option<MessageId>,
    /// The conversation this one was separated from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from: Option<CameFrom>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) trips: Vec<Trip>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) model_changes: Vec<ModelChange>,
    /// The pinned messages, the latest said first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) pins: Vec<MessageId>,
    /// The services offered to the person to link.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) service_offers: Vec<ServiceOffer>,
    /// The conversation is of who is told, who may then take away anything said in it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) owned: bool,
    /// The messages that wait behind the bots, in the order they will be read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) waiting: Vec<MessageId>,
    /// Those of who reads among their favourites.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) favourites: Vec<MessageId>,
    /// What who reads keeps for later here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) scheduled: Vec<Scheduled>,
    /// What bots told only who reads.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) apart: Vec<ApartAnswer>,
    /// Present where there is more than one bot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<GroupPage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) missed: Option<Unseen>,
}

/// A group an answer is sent on to, and the id of its copy there.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CopyTo {
    pub(crate) conversation_id: ConversationId,
    pub(crate) message_id: MessageId,
}

#[derive(Debug, Serialize)]
pub(crate) struct Recap {
    pub(crate) text: String,
    pub(crate) at: i64,
    pub(crate) after: MessageId,
}

#[derive(Debug, Serialize)]
pub(crate) struct CameFrom {
    pub(crate) id: ConversationId,
    pub(crate) title: String,
}

/// A place of a conversation one can jump to.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Topic {
    pub(crate) message_id: MessageId,
    pub(crate) at: i64,
    pub(crate) text: String,
}

impl From<anarchy_store::Topic> for Topic {
    fn from(topic: anarchy_store::Topic) -> Self {
        Self {
            message_id: topic.message_id,
            at: topic.at,
            text: topic.text,
        }
    }
}

/// How the offer to take a message apart stands.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum OfferState {
    Open,
    Kept,
    Separated,
}

/// What an agent is doing.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Doing {
    agent_id: AgentId,
    #[serde(flatten)]
    state: State,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum State {
    Working {
        since: i64,
        #[serde(skip_serializing_if = "Option::is_none")]
        step: Option<Use>,
        /// Some of its answer was already written.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        writing: bool,
    },
    Waiting {
        since: i64,
        message_id: MessageId,
        approval: Use,
    },
    Limit {
        used_usd: f64,
        limit_usd: f64,
        of: &'static str,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        estimated: bool,
        /// The limit of a day, not of the month.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        day: bool,
    },
    Queued {
        position: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        after_agent_id: Option<AgentId>,
    },
    Done {
        took_ms: i64,
    },
    Stopped,
    Held {
        until: i64,
    },
    Paused {
        until: i64,
        /// It waits for a service that is down.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        down: bool,
        /// It waits because the rest of the limit is kept for the person.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        kept: bool,
    },
    Failed {
        kind: &'static str,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        resets_at: Option<i64>,
    },
}

/// A use of a tool, in a few words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Use {
    kind: StepKind,
    target: String,
}

impl Doing {
    pub(crate) fn is_working(&self) -> bool {
        matches!(self.state, State::Working { .. })
    }

    /// Whether it waits for the person to allow something.
    pub(crate) fn is_asking(&self) -> bool {
        matches!(self.state, State::Waiting { .. })
    }

    /// Carries over what was already known of the same turn.
    pub(crate) fn keep_writing(&mut self, before: &Self) {
        if let (
            State::Working { since, writing, .. },
            State::Working {
                since: earlier,
                writing: true,
                ..
            },
        ) = (&mut self.state, &before.state)
            && since == earlier
            && self.agent_id == before.agent_id
        {
            *writing = true;
        }
    }

    /// Whether this is news: the first words of the answer of whoever works.
    pub(crate) fn start_writing(&mut self) -> bool {
        let State::Working { writing, .. } = &mut self.state else {
            return false;
        };
        !std::mem::replace(writing, true)
    }
}

impl From<Activity> for Doing {
    fn from(Activity { agent_id, state }: Activity) -> Self {
        let state = match state {
            ActivityState::Working { since, step } => State::Working {
                since,
                step: step.map(|(kind, target)| Use { kind, target }),
                writing: false,
            },
            ActivityState::Waiting {
                since,
                message_id,
                kind,
                target,
            } => State::Waiting {
                since,
                message_id,
                approval: Use { kind, target },
            },
            ActivityState::Limit {
                used_usd,
                limit_usd,
                of_all,
                estimated,
                of_day,
                of_person,
            } => State::Limit {
                used_usd,
                limit_usd,
                estimated,
                day: of_day,
                of: match (of_person, of_all) {
                    (true, _) => "you",
                    (false, true) => "all",
                    (false, false) => "agent",
                },
            },
            ActivityState::Queued { position, after } => State::Queued {
                position,
                after_agent_id: after,
            },
            ActivityState::Done { took_ms } => State::Done { took_ms },
            ActivityState::Stopped => State::Stopped,
            ActivityState::Held { until } => State::Held { until },
            ActivityState::Paused { until, down, kept } => State::Paused { until, down, kept },
            ActivityState::Failed(failure) => State::Failed {
                kind: failure.kind.told(),
                message: failure.message,
                resets_at: failure.resets_at,
            },
        };
        Self { agent_id, state }
    }
}

/// Something that happened in a conversation.
#[derive(Debug, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Change {
    Conversation {
        /// Boxed for the same reason as a message below: far larger than the other changes.
        conversation: Box<Conversation>,
    },
    Team {
        conversation_id: ConversationId,
        agent_ids: Vec<AgentId>,
    },
    Message {
        conversation_id: ConversationId,
        /// Boxed, as in the event it comes from.
        message: Box<Message>,
    },
    Text {
        conversation_id: ConversationId,
        message_id: MessageId,
        text: String,
    },
    Closed {
        conversation_id: ConversationId,
        message_id: MessageId,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        spent: Option<AnswerTimes>,
        #[serde(skip_serializing_if = "Option::is_none")]
        took_ms: Option<i64>,
    },
    /// Every message pinned in the conversation.
    Pins {
        conversation_id: ConversationId,
        message_ids: Vec<MessageId>,
    },
    /// Who was chosen for a message of the person, and who read it, as it stands now.
    Marked {
        conversation_id: ConversationId,
        message_id: MessageId,
        #[serde(skip_serializing_if = "Option::is_none")]
        answered: Option<Chosen>,
        #[serde(skip_serializing_if = "Option::is_none")]
        read_by: Option<AgentId>,
    },
    Offer {
        conversation_id: ConversationId,
        message_id: MessageId,
        state: OfferState,
        /// Whose it is, when not the owner's: only they are asked.
        #[serde(skip_serializing_if = "Option::is_none")]
        by: Option<PersonId>,
    },
    /// The services offered to one person, as they wait in a conversation now.
    ServiceOffers {
        conversation_id: ConversationId,
        person_id: PersonId,
        offers: Vec<ServiceOffer>,
    },
    Title {
        conversation_id: ConversationId,
        title: String,
    },
    Removed {
        conversation_id: ConversationId,
    },
    Reacted {
        conversation_id: ConversationId,
        message_id: MessageId,
        reactions: Vec<Reaction>,
    },
    Trips {
        conversation_id: ConversationId,
        trips: Vec<Trip>,
    },
    ModelChanges {
        conversation_id: ConversationId,
        model_changes: Vec<ModelChange>,
    },
    Gone {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// A message that waited says something else.
    Reworded {
        conversation_id: ConversationId,
        message_id: MessageId,
        text: String,
    },
    Carded {
        conversation_id: ConversationId,
        message_id: MessageId,
        card: Box<Card>,
    },
    Voted {
        conversation_id: ConversationId,
        vote_id: VoteId,
    },
    Noted {
        conversation_id: ConversationId,
    },
    Step {
        conversation_id: ConversationId,
        message_id: MessageId,
        step: Step,
    },
    Approval {
        conversation_id: ConversationId,
        message_id: MessageId,
        /// Boxed, as a message is.
        approval: Box<Approval>,
    },
    Activities {
        conversation_id: ConversationId,
        activities: Vec<Doing>,
        /// The messages that wait behind them, in the order they will be read.
        waiting: Vec<MessageId>,
    },
    Attachments {
        conversation_id: ConversationId,
        attachments: Vec<Attachment>,
    },
    Calls {
        conversation_id: ConversationId,
        calls: Vec<Call>,
    },
    Meetings {
        conversation_id: ConversationId,
        meetings: Vec<Meeting>,
    },
    Changes {
        conversation_id: ConversationId,
        #[serde(skip_serializing_if = "Option::is_none")]
        changes: Option<Changes>,
    },
    /// The answer read something of somebody, which is asked for with [`Command::Sources`].
    Sourced {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// A row under a message: what a bot changed, or a change that was undone.
    Adjusted {
        conversation_id: ConversationId,
        message_id: MessageId,
        adjustment: Adjustment,
    },
}

impl Change {
    /// Whether a guest is sent it: what is said and who is at it. Nothing of what was done on the
    /// machine, asked of the person or kept with the conversation. Listed, so that a new change
    /// reaches no guest until someone says it may.
    pub(crate) fn for_guests(&self) -> bool {
        matches!(
            self,
            Self::Team { .. }
                | Self::Message { .. }
                | Self::Text { .. }
                | Self::Closed { .. }
                | Self::Title { .. }
                | Self::Removed { .. }
                | Self::Reacted { .. }
                | Self::Gone { .. }
                | Self::Reworded { .. }
                | Self::Carded { .. }
                | Self::Activities { .. }
                | Self::Meetings { .. }
                | Self::Marked { .. }
        )
    }

    /// The change an event makes to one conversation, and to which.
    pub(crate) fn of(event: Event) -> Option<(ConversationId, Self)> {
        let change = match event {
            Event::Workspace
            | Event::Routines
            | Event::Items
            | Event::Files
            | Event::Pages
            | Event::Calendar
            | Event::Mail
            | Event::Flows
            | Event::Automations
            | Event::Memory
            | Event::Skills
            | Event::Connectors
            | Event::Tables
            | Event::Arranged { .. }
            | Event::Looked { .. }
            // The hub has the conversation read anew, which is no change of it.
            | Event::Rewritten { .. }
            | Event::Background { .. }
            | Event::Phone { .. }
            | Event::Favourites { .. }
            | Event::Apart { .. }
            | Event::Missed { .. }
            | Event::Away { .. }
            | Event::Scheduled { .. }
            | Event::Appearance { .. }
            | Event::AlarmAsked { .. } => return None,
            Event::Pins {
                conversation_id,
                message_ids,
            } => (
                conversation_id.clone(),
                Self::Pins {
                    conversation_id,
                    message_ids,
                },
            ),
            Event::Sourced {
                conversation_id,
                message_id,
            } => (
                conversation_id.clone(),
                Self::Sourced {
                    conversation_id,
                    message_id,
                },
            ),
            Event::Adjusted {
                conversation_id,
                message_id,
                adjustment,
            } => (
                conversation_id.clone(),
                Self::Adjusted {
                    conversation_id,
                    message_id,
                    adjustment,
                },
            ),
            Event::Team {
                conversation_id,
                agent_ids,
            } => (
                conversation_id.clone(),
                Self::Team {
                    conversation_id,
                    agent_ids,
                },
            ),
            Event::Message {
                conversation_id,
                message,
            } => (
                conversation_id.clone(),
                Self::Message {
                    conversation_id,
                    message,
                },
            ),
            Event::Text {
                conversation_id,
                message_id,
                text,
            } => (
                conversation_id.clone(),
                Self::Text {
                    conversation_id,
                    message_id,
                    text,
                },
            ),
            Event::Closed {
                conversation_id,
                message_id,
                next,
                spent,
                took_ms,
            } => (
                conversation_id.clone(),
                Self::Closed {
                    conversation_id,
                    message_id,
                    next,
                    spent,
                    took_ms,
                },
            ),
            Event::Reacted {
                conversation_id,
                message_id,
                reactions,
            } => (
                conversation_id.clone(),
                Self::Reacted {
                    conversation_id,
                    message_id,
                    reactions,
                },
            ),
            Event::ModelChanges {
                conversation_id,
                model_changes,
            } => (
                conversation_id.clone(),
                Self::ModelChanges {
                    conversation_id,
                    model_changes,
                },
            ),
            Event::Trips {
                conversation_id,
                trips,
            } => (
                conversation_id.clone(),
                Self::Trips {
                    conversation_id,
                    trips,
                },
            ),
            Event::Marked {
                conversation_id,
                message_id,
                answered,
                read_by,
            } => (
                conversation_id.clone(),
                Self::Marked {
                    conversation_id,
                    message_id,
                    answered,
                    read_by,
                },
            ),
            Event::Offer {
                conversation_id,
                message_id,
                offer,
            } => {
                let (state, by) = match offer {
                    Offer::Open { by } => (OfferState::Open, by),
                    Offer::Kept => (OfferState::Kept, None),
                    Offer::Separated => (OfferState::Separated, None),
                };
                (
                    conversation_id.clone(),
                    Self::Offer {
                        conversation_id,
                        message_id,
                        state,
                        by,
                    },
                )
            }
            Event::ServiceOffers {
                conversation_id,
                person_id,
                offers,
            } => (
                conversation_id.clone(),
                Self::ServiceOffers {
                    conversation_id,
                    person_id,
                    offers,
                },
            ),
            Event::Title {
                conversation_id,
                title,
            } => (
                conversation_id.clone(),
                Self::Title {
                    conversation_id,
                    title,
                },
            ),
            Event::Removed { conversation_id } => {
                (conversation_id.clone(), Self::Removed { conversation_id })
            }
            Event::Gone {
                conversation_id,
                message_id,
            } => (
                conversation_id.clone(),
                Self::Gone {
                    conversation_id,
                    message_id,
                },
            ),
            Event::Reworded {
                conversation_id,
                message_id,
                text,
            } => (
                conversation_id.clone(),
                Self::Reworded {
                    conversation_id,
                    message_id,
                    text,
                },
            ),
            Event::Carded {
                conversation_id,
                message_id,
                card,
            } => (
                conversation_id.clone(),
                Self::Carded {
                    conversation_id,
                    message_id,
                    card,
                },
            ),
            Event::Voted {
                conversation_id,
                vote_id,
            } => (
                conversation_id.clone(),
                Self::Voted {
                    conversation_id,
                    vote_id,
                },
            ),
            Event::Noted { conversation_id } => (
                conversation_id.clone(),
                Self::Noted { conversation_id },
            ),
            Event::Step {
                conversation_id,
                message_id,
                step,
            } => (
                conversation_id.clone(),
                Self::Step {
                    conversation_id,
                    message_id,
                    step,
                },
            ),
            Event::Approval {
                conversation_id,
                message_id,
                approval,
            } => (
                conversation_id.clone(),
                Self::Approval {
                    conversation_id,
                    message_id,
                    approval: Box::new(approval),
                },
            ),
            Event::Activities {
                conversation_id,
                activities,
                waiting,
            } => (
                conversation_id.clone(),
                Self::Activities {
                    conversation_id,
                    activities: activities.into_iter().map(Doing::from).collect(),
                    waiting,
                },
            ),
            Event::Attachments {
                conversation_id,
                attachments,
            } => (
                conversation_id.clone(),
                Self::Attachments {
                    conversation_id,
                    attachments,
                },
            ),
            Event::Calls {
                conversation_id,
                calls,
            } => (
                conversation_id.clone(),
                Self::Calls {
                    conversation_id,
                    calls,
                },
            ),
            Event::Meetings {
                conversation_id,
                meetings,
            } => (
                conversation_id.clone(),
                Self::Meetings {
                    conversation_id,
                    meetings,
                },
            ),
            Event::Changes {
                conversation_id,
                changes,
            } => (
                conversation_id.clone(),
                Self::Changes {
                    conversation_id,
                    changes,
                },
            ),
        };
        Some(change)
    }
}

/// A change with its place in the order of everything that happened.
#[derive(Debug, Serialize)]
pub(crate) struct Stamped<'a> {
    pub(crate) seq: u64,
    #[serde(flatten)]
    pub(crate) change: &'a Change,
}

/// Written once, whoever and however many receive it.
pub(crate) fn frame(value: &impl Serialize) -> Utf8Bytes {
    // Only maps with keys that are not text fail, and there are none here.
    serde_json::to_string(value)
        .inspect_err(|error| tracing::error!(%error, "could not write a frame"))
        .unwrap_or_default()
        .into()
}

/// The other tools, for the card of the settings.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tools {
    pub(crate) added: Vec<ToolInfo>,
    pub(crate) offers: Vec<ToolOfferInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) installing: Option<InstallationInfo>,
    pub(crate) own_allowed: bool,
    pub(crate) programs: Vec<ProgramNewer>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolInfo {
    pub(crate) id: ProviderId,
    pub(crate) name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) version: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) signed_in: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) unasked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) newer: Option<NewerInfo>,
    /// Of a tool of the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) command: Option<String>,
    /// It is not signed in, and may be from the screen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sign_in: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) licence: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct NewerInfo {
    pub(crate) version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bytes: Option<u64>,
    /// Whether its makers publish a sum to check it by.
    pub(crate) summed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolOfferInfo {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) licence: &'static str,
    pub(crate) from: &'static str,
    pub(crate) bytes: u64,
}

#[derive(Debug, Serialize)]
pub(crate) struct InstallationInfo {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) done: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) total: Option<u64>,
    pub(crate) step: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) failed: Option<&'static str>,
}

/// How signing an account in goes. Nothing of it is written down.
#[derive(Serialize)]
pub(crate) struct EntryInfo {
    pub(crate) id: AccountId,
    pub(crate) engine: Engine,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) code: Option<String>,
    #[serde(rename = "takesCode", skip_serializing_if = "std::ops::Not::not")]
    pub(crate) takes_code: bool,
    #[serde(rename = "codeCarried", skip_serializing_if = "std::ops::Not::not")]
    pub(crate) code_carried: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) setting: Option<&'static str>,
    pub(crate) step: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) failure: Option<&'static str>,
}

impl fmt::Debug for EntryInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EntryInfo")
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct ProgramNewer {
    pub(crate) engine: Engine,
    pub(crate) newer: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ModelPick {
    pub(crate) engine: Engine,
    pub(crate) model: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolTrial {
    pub(crate) answered: bool,
    pub(crate) signed_in: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) asks: Option<bool>,
}
