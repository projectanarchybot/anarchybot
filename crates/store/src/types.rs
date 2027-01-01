use std::{fmt, str::FromStr, sync::Arc};

use rusqlite::{
    ToSql,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ValueRef},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::{
    Adjustment, Arrived, KeptBriefing, MeetingBrief, News, Over, Picked, Quote, Reaction, Recalled,
    StepBrief, Via, Visit,
};

const LONGEST_ID: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("an id has 1 to {LONGEST_ID} letters, digits or hyphens")]
pub struct InvalidId;

/// Identifiers are text because the browser makes some of them. Cloning one is cheap: every piece
/// of an answer carries two.
macro_rules! text_ids {
    ($($name:ident),+) => {$(
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(Arc<str>);

        impl $name {
            #[must_use]
            pub fn random() -> Self {
                Self(uuid::Uuid::new_v4().simple().to_string().into())
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl FromStr for $name {
            type Err = InvalidId;

            fn from_str(text: &str) -> Result<Self, InvalidId> {
                let is_valid = (1..=LONGEST_ID).contains(&text.len())
                    && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
                is_valid.then(|| Self(text.into())).ok_or(InvalidId)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
                self.0.to_sql(assign)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                value.as_str().map(|text| Self(text.into()))
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?.parse().map_err(D::Error::custom)
            }
        }
    )+};
}

text_ids!(
    BotTableId,
    VoteId,
    ExampleId,
    SkillFileId,
    ProjectId,
    AgentId,
    ConversationId,
    MessageId,
    BrowserId,
    AlarmAskId,
    AutomationId,
    PlaceId,
    SecretId,
    SitePasswordId,
    CertificateId,
    ConnectorId,
    AttachmentId,
    ApprovalId,
    CallId,
    RoutineId,
    LivePageId,
    PageId,
    NoteId,
    FindingId,
    ProposalId,
    AccountId,
    ProviderId,
    SkillId,
    PersonId,
    InvitationId,
    RoleId,
    GroupId,
    FolderId,
    FlowId,
    FlowRunId,
    BatchId,
    ItemId,
    CalendarId,
    MailAccountId,
    MailDraftId,
    MailRuleId,
    WaitId,
    WaitingId,
    FileId,
    MeetingId,
    ProfileId,
    TaughtId,
    BinId
);

impl ProfileId {
    /// The profile there always was, which every bot without another uses.
    #[must_use]
    pub fn first() -> Self {
        Self("first".into())
    }

    #[must_use]
    pub fn is_first(&self) -> bool {
        &*self.0 == "first"
    }
}

impl PersonId {
    /// Whoever holds the code of the server, there from the start.
    #[must_use]
    pub fn owner() -> Self {
        Self("owner".into())
    }

    /// Whoever helps with the server for a while, who is not among the people.
    #[must_use]
    pub fn visitor() -> Self {
        Self("visitor".into())
    }

    #[must_use]
    pub fn is_owner(&self) -> bool {
        &*self.0 == "owner"
    }
}

impl AccountId {
    /// The account every tool had before there could be several.
    #[must_use]
    pub fn first(engine: Engine) -> Self {
        Self(engine.name().into())
    }

    /// The account of a tool that the server was started with. Its name is reserved.
    #[must_use]
    pub fn included(engine: Engine) -> Self {
        Self(format!("{INCLUDED}{}", engine.name()).into())
    }

    #[must_use]
    pub fn is_included(&self) -> bool {
        self.0.starts_with(INCLUDED)
    }
}

/// How the id of an included account begins.
const INCLUDED: &str = "included-";

/// Enums kept as readable text.
macro_rules! text_enums {
    ($($(#[$meta:meta])* $name:ident { $($(#[$note:meta])* $variant:ident = $text:literal),+ $(,)? })+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $name {
            $($(#[$note])* #[serde(rename = $text)] $variant,)+
        }

        impl $name {
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
                self.as_str().to_sql(assign)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    )+};
}

impl Engine {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Acp => "acp",
        }
    }
}

text_enums! {
    /// What a suggestion is about, which a person may turn off.
    #[derive(Default)]
    OfferTopic {
        Deadlines = "deadlines",
        Replies = "replies",
        #[default]
        Next = "next",
        /// Kept to be seen, and off until asked for.
        Ideas = "ideas",
    }
    /// How long the voice waits until the person finishes what they are saying.
    #[derive(Default)]
    VoiceWait {
        Short = "short",
        #[default]
        Normal = "normal",
        Long = "long",
    }
    /// What became of a call.
    CallOutcome {
        Ran = "ran",
        /// It had already arrived.
        Repeated = "repeated",
        /// It showed no secret, or signature.
        NoProof = "noProof",
        WrongSecret = "wrongSecret",
        /// The routine was off.
        Off = "off",
        /// The run before had not ended: the caller is told to come again.
        Busy = "busy",
        /// The run before had not ended, and the routine lets such a call go.
        Skipped = "skipped",
        FlowPaused = "flowPaused",
        /// The runs of the day were made.
        Full = "full",
        /// What is checked before it did not hold.
        Held = "held",
    }
    /// What the folders hold.
    Listing {
        Routines = "routines",
        Automations = "automations",
    }
    /// What an entry of the bin was.
    BinKind {
        Conversation = "conversation",
        Bot = "bot",
        Routine = "routine",
        Automation = "automation",
        Flow = "flow",
        Note = "note",
        Page = "page",
        LivePage = "livePage",
        Folder = "folder",
        File = "file",
        Thing = "thing",
    }
    /// Where the background of the menu shows.
    #[derive(Default)]
    BackgroundWay {
        Top = "top",
        Menu = "menu",
        /// Behind the whole of the first page, and behind the whole menu on the others.
        #[default]
        Home = "home",
    }
    /// The colour a person chose for their initial.
    InitialColor {
        Pink = "pink",
        Blue = "blue",
        Violet = "violet",
        Green = "green",
        Orange = "orange",
        Red = "red",
    }
    /// The scenes of the background, in the order in which they change by the day.
    #[derive(Default)]
    Scene {
        Garden = "garden",
        Sea = "sea",
        #[default]
        Mountains = "mountains",
        City = "city",
        Space = "space",
        Balls = "balls",
        Balloons = "balloons",
        Photo = "photo",
    }
    /// Where a routine is in learning to run without its bot.
    #[derive(Default)]
    LearnedState {
        /// Runs beside the bot, which still answers.
        #[default]
        Trial = "trial",
        /// Takes the place of the bot.
        Active = "active",
        /// Gave the routine back to the bot, which may learn it again.
        Left = "left",
        /// The person wants the bot to do it.
        Undone = "undone",
    }
    /// What a bot speaks with in a call: only voices whose licence lets them be used, never a copy
    /// of a person's.
    #[derive(Default)]
    Voice {
        #[default]
        Eve = "eve",
        Mary = "mary",
        Vera = "vera",
        Charles = "charles",
        Alba = "alba",
        CaroDavy = "caro_davy",
        PeterYearsley = "peter_yearsley",
        BillBoerst = "bill_boerst",
        Marius = "marius",
        Javert = "javert",
    }
    /// Who uses a bot besides whoever made it.
    Audience {
        Mine = "mine",
        Everybody = "everybody",
        Chosen = "chosen",
    }
    /// What a memory is about. The screen says each in words.
    FactSubject {
        Family = "family",
        Way = "way",
        Home = "home",
        Work = "work",
        Health = "health",
        Money = "money",
        Other = "other",
    }
    /// What a tidying found about a skill, or about two.
    SkillFindingKind {
        Unused = "unused",
        Orphan = "orphan",
        Similar = "similar",
    }
    /// What a tidying found about two sentences.
    FindingKind {
        Repeated = "repeated",
        Clash = "clash",
    }
    /// Where a memory came from.
    Learned {
        Told = "told",
        Correction = "correction",
        Calendar = "calendar",
        Document = "document",
        /// A bot deduced it.
        Guess = "guess",
        /// Brought from another assistant.
        Imported = "imported",
    }
    /// What kind of piece an answer was read from. A new one costs a line here, its visibility in
    /// `answer_sources.rs` and its look on the screen.
    SourceKind {
        Document = "document",
        Mail = "mail",
        Conversation = "conversation",
        Thing = "thing",
        Event = "event",
        Page = "page",
        Note = "note",
    }
    /// How much the main bot looks for a person.
    #[derive(Default)]
    Often {
        Calm = "calm",
        #[default]
        Normal = "normal",
        Active = "active",
    }
    /// Where a task stands on the board.
    Stage { Todo = "todo", Doing = "doing", Waiting = "waiting", Done = "done" }
    /// How urgent a task is. The names sort as the urgency does, which the queries rely on.
    #[derive(Default)]
    Priority {
        Low = "low",
        #[default]
        Normal = "normal",
        Urgent = "urgent",
    }

    Engine {
        Claude = "claude",
        Codex = "codex",
        /// The other tools, by the Agent Client Protocol.
        Acp = "acp",
    }
    /// Where a calendar comes from.
    CalendarKind {
        /// An address that serves a calendar file, only read.
        Ics = "ics",
        /// An account of a calendar server, read and written.
        Caldav = "caldav",
    }
    /// Why the last look at a calendar or an e-mail account failed.
    SourceError {
        Offline = "offline",
        Refused = "refused",
        Unreadable = "unreadable",
    }
    /// Why somebody reported an answer of a bot.
    ReportReason {
        Offensive = "offensive",
        Dangerous = "dangerous",
        Wrong = "wrong",
        Other = "other",
    }
    /// From the one that may do least to the one that may do most.
    Role {
        /// Helps with the server for a while: no person, never kept, and reads nothing of anyone.
        Visitor = "visitor",
        /// Sees the one group they were invited to, and says things there. Kept as a viewer with
        /// that group, so that only an invitation makes one.
        Guest = "guest",
        /// Reads, and orders nothing.
        Viewer = "viewer",
        /// Gives orders to the agents.
        Member = "member",
        /// Also looks after the people and the general settings, without seeing what is private.
        Admin = "admin",
        /// Also holds the accounts, the keys and the computer.
        Owner = "owner",
    }
    Shape {
        Petals = "petals",
        Arch = "arch",
        Clover = "clover",
        Leaf = "leaf",
        Shield = "shield",
        Burst = "burst",
    }
    Color {
        Orange = "orange",
        Blue = "blue",
        Green = "green",
        Violet = "violet",
        Pink = "pink",
        Yellow = "yellow",
    }
    /// How an assistant talks.
    Manner { Direct = "direct", Close = "close", Formal = "formal" }
    /// How long its answers are.
    AnswerLength { Short = "short", Medium = "medium", Complete = "complete" }
    /// What a person wants help with.
    Subject {
        Agenda = "agenda",
        Email = "email",
        Money = "money",
        Home = "home",
        Health = "health",
        Travel = "travel",
        Studies = "studies",
        News = "news",
    }
    /// The drawing of a skill.
    SkillIcon {
        Flask = "flask",
        Rocket = "rocket",
        Palette = "palette",
        Book = "book",
        Sparkle = "sparkle",
        Terminal = "terminal",
        Globe = "globe",
        Shield = "shield",
    }
    /// How the server picked who answers a message that names nobody.
    Why { Last = "last", Role = "role", Only = "only" }
    /// Where a run of a flow stands.
    RunState {
        Running = "running",
        Done = "done",
        Stopped = "stopped",
        Failed = "failed",
    }
    /// Where a step of a run stands, as it is kept.
    Stand {
        /// Not reached.
        Wait = "wait",
        /// Under way, or asking the person.
        On = "on",
        Done = "done",
        /// No way reaches it any more.
        Off = "off",
        Failed = "failed",
        /// The person stopped its bot.
        Stopped = "stopped",
    }
    /// What is done when a step is past its deadline.
    Late {
        Remind = "remind",
        /// It goes to another bot that may do it.
        Hand = "hand",
        Tell = "tell",
    }
    /// Where a flow done once for each item of a list stands.
    BatchState {
        Running = "running",
        /// The first item is ready, and the person is to say whether the others go.
        Shown = "shown",
        Done = "done",
        Stopped = "stopped",
    }
    MeetingState {
        Planned = "planned",
        Going = "going",
        Ended = "ended",
    }
    /// What a turn of a meeting is for.
    MeetingPart {
        /// Gathering what it is going to say, before the hour.
        Prepare = "prepare",
        Speak = "speak",
        /// The last one, which writes the record.
        Close = "close",
    }
    PointKind {
        Decided = "decided",
        Task = "task",
        /// Something only the person can decide.
        Open = "open",
    }
    /// How often a meeting comes back.
    Every {
        Once = "once",
        Week = "week",
        Day = "day",
    }
    TurnState {
        Queued = "queued",
        Running = "running",
        Done = "done",
        Stopped = "stopped",
        /// Waits for the person to allow something.
        Waiting = "waiting",
        /// Did not start: what may be spent in the month was spent.
        Limit = "limit",
        /// Cut by a usage limit, and goes on by itself when that comes back.
        Paused = "paused",
        Failed = "failed",
    }
    /// Why a connector gives no tools.
    ConnectorError {
        /// Its address does not answer.
        Offline = "offline",
        /// It refused the key.
        Refused = "refused",
        /// It asks the person to sign in.
        SignIn = "signIn",
        /// The person did, and it no longer takes what they got.
        SignInAgain = "signInAgain",
    }
    /// What a bot may do with a linked app, from the least to the most. Paying is always asked.
    ServiceLevel {
        /// Only the tools the service itself marks as reading.
        Reads = "reads",
        /// Reads by itself and asks before anything else.
        Asks = "asks",
        /// Does it without asking.
        Does = "does",
    }
    /// From the one that may do least to the one that may do most.
    Autonomy {
        /// Reads, and changes nothing.
        Read = "read",
        /// Asks before every change.
        Careful = "careful",
        /// Asks before what reaches further than the files of its folder.
        Ask = "ask",
        /// Does everything inside its folder by itself.
        Act = "act",
    }
    StepKind {
        Read = "read",
        Search = "search",
        Edit = "edit",
        Command = "command",
        Web = "web",
        Tool = "tool",
        /// A request to a teammate.
        Ask = "ask",
        /// Something pressed on the page.
        Press = "press",
        /// A field written in.
        Fill = "fill",
        /// What only the person does in the browser.
        Handover = "handover",
        /// Where the person is, which their browser says.
        Location = "location",
        /// A change of the program, shown as before and after.
        Adjust = "adjust",
        /// A flow that asks before its next step.
        Step = "step",
        /// A plan shown before a long work.
        Plan = "plan",
        /// A name and a password the person writes for a page.
        SignIn = "signIn",
        /// A purchase with the card of the person.
        Pay = "pay",
        /// The details of the person, written into a page.
        Details = "details",
        /// The last button of something: what sends, buys, books or signs.
        Confirm = "confirm",
        /// A password the person wants to be asked about at each use.
        Password = "password",
        /// An entry at a site with the digital certificate of the person.
        Certificate = "certificate",
    }
    StepStatus {
        Running = "running",
        Done = "done",
        Failed = "failed",
        /// Not allowed to happen.
        Refused = "refused",
    }
    /// Why a bot went ahead with something.
    Cause {
        /// The person said yes to it.
        Yes = "yes",
        /// Within what a routine or an automation does.
        Routine = "routine",
        /// By itself, within what it may do.
        Alone = "alone",
    }
    Answer {
        Once = "once",
        /// And every identical one of this agent in this conversation.
        Always = "always",
        /// And every identical one until the request being answered is done.
        Turn = "turn",
        Refuse = "refuse",
        /// Nobody answered in time.
        Expired = "expired",
    }
    /// How much care an answer to a request takes, told by the server as it is asked.
    #[derive(Default)]
    Weight {
        /// May be answered together with others.
        Light = "light",
        /// Answered one by one: it deletes, sends to somebody new, or a second look warned of it.
        /// What a request weighs when nothing says.
        #[default]
        Alone = "alone",
        /// It pays, deletes everything or publishes: the yes takes a held button, and from a chat
        /// a code of the program.
        Hold = "hold",
    }
    FailureKind {
        /// The account is not signed in, or its credential was refused.
        SignedOut = "signed_out",
        /// A usage or spending limit was reached.
        QuotaExceeded = "quota_exceeded",
        /// The provider is overloaded or failing.
        Overloaded = "overloaded",
        /// The conversation no longer fits in the model's context.
        ContextFull = "context_full",
        /// The server went down in the middle of the answer.
        ServerStopped = "server_stopped",
        /// It did not start: what is left of the limit is kept for the person.
        Kept = "kept",
        /// The engine said nothing for too long, twice.
        Silent = "silent",
        /// Another tool changed something without asking first.
        Unasked = "unasked",
        /// What it works with is switched off. The message names it.
        Off = "off",
        /// A run of a routine passed the time it may take.
        Overtime = "overtime",
        /// It went round the same steps after being told so. The message names them.
        Repeating = "repeating",
        Other = "other",
    }
    /// Why the session an answer works in is not the one of the answer before it.
    SwitchWhy {
        Limit = "limit",
        Changed = "changed",
        /// The provider of the first one failed, and the spare one answers.
        Spare = "spare",
        /// The first one answers again, after the spare one.
        Back = "back",
        /// Little is left of the first one, and the spare one answers before it ends.
        Little = "little",
    }
    /// Where a routine writes: always in one conversation, or in a new one each time.
    Place { Same = "same", New = "new" }
    /// Why a routine turned itself off.
    OffReason {
        Agent = "agent",
        Folder = "folder",
        /// Its flow was removed.
        Flow = "flow",
        /// An automation that ran too many times in an hour.
        Often = "often",
        /// Its bot was retired with nobody to keep it.
        Retired = "retired",
        /// Whose it is no longer uses its bot.
        Access = "access",
    }
    /// When an automation asks the person: before the bot starts and at every change, or only
    /// for what a bot at `ask` would. `never` asks as `outside`: nothing leaves without a yes.
    AskBefore { Always = "always", Outside = "outside", Never = "never" }
    /// What the turns of the run of an automation are held to.
    Guard { All = "all", Leaving = "leaving", Test = "test" }
    /// How a run of an automation went.
    AutomationState {
        /// Noted, and about to be fired.
        Pending = "pending",
        Running = "running",
        Waiting = "waiting",
        Done = "done",
        Failed = "failed",
        Stopped = "stopped",
        /// What it asked to be so was not.
        Skipped = "skipped",
        /// Done in the run of an event before it, with which it was gathered.
        Joined = "joined",
    }
    /// How long an automation waits for what comes, to do it all at once.
    Gather { TenMinutes = "tenMinutes", Hour = "hour", Day = "day" }
    /// The language of who reads what the server writes by itself.
    Language { Pt = "pt", En = "en", Es = "es" }
    /// How the person is told of things while away.
    NoticeWay {
        Push = "push",
        Telegram = "telegram",
        Whatsapp = "whatsapp",
        Slack = "slack",
        Discord = "discord",
    }
    /// Told from the content of a file, never from its name.
    AttachmentKind { Image = "image", Text = "text", Other = "other" }
    /// What a line of the record of who entered says happened.
    EntryKind {
        Entered = "entered",
        Invited = "invited",
        WrongCode = "wrongCode",
        Refused = "refused",
        CodeChanged = "codeChanged",
        Role = "role",
        Leaving = "leaving",
        Staying = "staying",
        SentAway = "sentAway",
    }
}

impl Language {
    /// Of one sentence written in the three, the one of this language.
    pub fn pick<T>(self, pt: T, es: T, en: T) -> T {
        match self {
            Self::Pt => pt,
            Self::Es => es,
            Self::En => en,
        }
    }
}

impl StepKind {
    /// Whether only the person at the screen does what is asked: a password, a code, a payment or
    /// a new account, and a last button, whose page they see before they say yes.
    #[must_use]
    pub fn by_hand(self) -> bool {
        matches!(
            self,
            Self::Handover | Self::Location | Self::SignIn | Self::Pay | Self::Confirm
        )
    }
}

impl FailureKind {
    /// As the screens are told it.
    #[must_use]
    pub fn told(self) -> &'static str {
        match self {
            Self::SignedOut => "signedOut",
            Self::QuotaExceeded => "quotaExceeded",
            Self::Overloaded => "overloaded",
            Self::ContextFull => "contextFull",
            Self::ServerStopped => "serverStopped",
            Self::Kept => "kept",
            Self::Silent => "silent",
            Self::Unasked => "unasked",
            Self::Off => "off",
            Self::Overtime => "overtime",
            Self::Repeating => "repeating",
            Self::Other => "other",
        }
    }
}

/// Orders the turns, and never repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TurnId(pub(crate) i64);

/// What removing an agent leaves to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    /// Its running turns, which only the engine can stop.
    pub running: Vec<TurnId>,
    /// The conversations where it was waiting in line.
    pub left_line: Vec<ConversationId>,
}

/// A folder the agents work in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub path: String,
}

impl Voice {
    /// The one most bots keep, which is not worth saying.
    fn is_eve(&self) -> bool {
        *self == Self::Eve
    }
}

/// What the person decides about an agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub role: String,
    pub instructions: String,
    pub engine: Engine,
    pub model: String,
    /// Where it works. Without one, it works in the project of the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub shape: Shape,
    pub color: Color,
    pub autonomy: Autonomy,
    pub tools: Tools,
    /// What it may spend in a month.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_usd: Option<f64>,
    #[serde(default)]
    pub team: Teamwork,
    /// How hard it thinks, by the name of a level its model takes. Absent: that of the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Voice::is_eve")]
    pub voice: Voice,
}

impl Profile {
    /// One with nothing chosen yet but its name and what it runs on.
    #[must_use]
    pub fn new(name: &str, engine: Engine, model: &str) -> Self {
        Self {
            name: name.to_owned(),
            role: String::new(),
            instructions: String::new(),
            engine,
            model: model.to_owned(),
            folder: None,
            shape: Shape::Arch,
            color: Color::Orange,
            autonomy: Autonomy::Ask,
            tools: Tools::default(),
            limit_usd: None,
            team: Teamwork::default(),
            effort: None,
            voice: Voice::default(),
        }
    }
}

/// The longest chain of requests from one agent to another.
pub const DEEPEST: u8 = 3;

/// Whom an agent may ask to do a part of its work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Teamwork {
    pub delegates: bool,
    /// Whom it may ask. None means anyone of the team.
    pub calls: Vec<AgentId>,
    /// How long a chain of requests it starts may grow.
    pub depth: u8,
    /// Who answers when the one asked cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<AgentId>,
}

impl Default for Teamwork {
    fn default() -> Self {
        Self {
            delegates: false,
            calls: Vec::new(),
            depth: DEEPEST,
            fallback: None,
        }
    }
}

/// The most a turn that a teammate asked for may do: never more than whoever asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ceiling {
    pub autonomy: Autonomy,
    pub tools: Tools,
    pub secrets: Vec<SecretId>,
    /// Where the one who asked works.
    pub folder: String,
    /// Those who asked, the first first.
    pub chain: Vec<AgentId>,
    /// How long the chain may grow.
    pub depth: u8,
    /// The turn the whole chain began with.
    pub root: TurnId,
    /// The request that began the chain came from outside.
    #[serde(default)]
    pub fed: bool,
}

/// Who asked for an answer, and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskedBy {
    pub agent_id: AgentId,
    pub task: String,
    /// Who was asked first and could not answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<AgentId>,
}

/// What a turn that a teammate asked for is told, and held to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    /// The name of who asked.
    pub from: String,
    pub task: String,
    pub ceiling: Ceiling,
    /// Who asked is another program with a key, and not a teammate.
    pub outside: bool,
    /// Who asked is the one asked: something it left to be done beside its own talk.
    pub own: bool,
}

/// The groups of tools an agent has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tools {
    pub files: bool,
    pub commands: bool,
    pub web: bool,
    /// A browser of its own, when the machine has one.
    #[serde(default)]
    pub browser: bool,
    /// The calendar of whoever asks. The main assistant starts with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calendar: bool,
    /// The same of their e-mail.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mail: bool,
    /// The connectors it may use.
    #[serde(default)]
    pub connectors: Vec<ConnectorId>,
    /// The skills it knows.
    #[serde(default)]
    pub skills: Vec<SkillId>,
}

impl Tools {
    /// Whether whoever has these can do what was done with `other`.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        let flags = |tools: &Self| {
            [
                tools.files,
                tools.commands,
                tools.web,
                tools.browser,
                tools.calendar,
                tools.mail,
            ]
        };
        flags(self)
            .iter()
            .zip(flags(other))
            .all(|(has, needs)| *has || !needs)
            && other
                .connectors
                .iter()
                .all(|one| self.connectors.contains(one))
    }
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            files: true,
            commands: true,
            web: false,
            browser: false,
            calendar: false,
            mail: false,
            connectors: Vec::new(),
            skills: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    pub id: AgentId,
    pub profile: Profile,
    /// A removed agent takes no more turns, but still signs its old messages. So does a retired
    /// one, which may be brought back.
    pub removed: bool,
    pub retired: bool,
    /// Until when it starts nothing, in Unix milliseconds. It may be in the past.
    pub paused_until: Option<i64>,
    /// Present in the one that is the assistant of a person.
    pub persona: Option<Persona>,
    /// Whether the owner of the house sees it in the simple mode.
    pub plain: bool,
}

/// How the assistant of a person behaves with them, as they chose it. Never a piece of a prompt:
/// the server writes what the engine is told from these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Persona {
    /// What it calls the person. Empty for no name.
    pub calls_me: String,
    pub manner: Manner,
    pub length: AnswerLength,
    /// What it must always have in mind.
    pub remember: String,
    pub subjects: Vec<Subject>,
}

impl Default for Persona {
    fn default() -> Self {
        Self {
            calls_me: String::new(),
            manner: Manner::Close,
            length: AnswerLength::Medium,
            remember: String::new(),
            subjects: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    pub id: ConversationId,
    pub project_id: ProjectId,
    pub title: String,
    pub agent_ids: Vec<AgentId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationSummary {
    /// Requests in it waiting for the person.
    pub waiting: u32,
    pub conversation: Conversation,
    pub updated_at: i64,
    /// Who wrote the last message, and how it begins.
    pub latest: Option<(Option<AgentId>, String)>,
    /// Absent for a loose one.
    pub folder_id: Option<FolderId>,
    /// The oldest of those where its one agent is alone.
    pub first: bool,
    /// When the picture of a group was kept. Absent without one.
    pub photo: Option<i64>,
}

/// Which version of something mended is on the screen, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    pub at: u32,
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: MessageId,
    /// Absent when the person wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    /// The name of the routine that wrote it in the place of the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routine: Option<String>,
    /// The same, of an automation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automation: Option<String>,
    /// The same, of another program that asks with a key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    pub at: i64,
    pub text: String,
    /// Still being written.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// What it asked for last, waiting or answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval: Option<Approval>,
    /// Who the server chose to answer it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<Chosen>,
    /// Who took it in while answering.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_by: Option<AgentId>,
    /// The teammate whose request it answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<AskedBy>,
    /// The session of this answer is new, because the account is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switched: Option<Switched>,
    /// The answer read something of somebody, which is asked for apart, by who is looking.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sourced: bool,
    /// Who of the people wrote it. Absent for the owner, and for what nobody of them wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<PersonId>,
    /// What was changed of the program in this answer, and the rows that go with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub adjustments: Vec<Adjustment>,
    /// The pieces of earlier messages it is about.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quotes: Vec<Quote>,
    /// The skills and apps asked for with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<Picked>,
    /// How long the answer took, once it ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<i64>,
    /// The signs the people gave it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reaction>,
    /// What it suggests the person ask next.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// Of an answer of a watch, the change that began it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub news: Option<Box<News>>,
    /// Where the time of an answer that ended went.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spent: Option<AnswerTimes>,
    /// What a form brought, on the message that opens its run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<Box<Arrived>>,
    /// Of one mended, which of its versions this is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<Versions>,
    /// What the bot put under its answer for the person to act on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<Box<Card>>,
    /// Of an answer sent on to a group, whose it is and where it was written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Box<SentFrom>>,
}

/// What a bot puts under its answer: an idea that waits for a go-ahead, next steps to tick or a
/// text ready to be sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposal: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<ReadyText>,
    /// A widget of the first screen of the phone the bot proposes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<OfferedWidget>,
    /// What the bot paid without asking while it wrote this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paid: Vec<Receipt>,
    /// What shows that what it says is done was seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<Proof>,
    /// The request was split in rows, which are under this answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub split: bool,
    /// Who answered is not in the group, and was asked this once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
    /// The vote opened in this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vote: Option<VoteId>,
    /// Whose browser the picture of how its page ended is of, when one was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PersonId>,
}

/// What the program saw that shows something was done.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    /// One line each, all of them seen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<String>,
    /// Nothing seen shows it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unchecked: bool,
    /// The person already asked for it to be looked at again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// A file or a picture of the page that shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<AttachmentId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<AttachmentId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<AttachmentId>,
}

/// A widget and what it would say today, shown before the person puts it on the screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferedWidget {
    pub kind: WidgetKind,
    pub title: String,
    pub text: String,
}

/// Those that say something without being asked anything when they are put on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetKind {
    Parcel,
    Bill,
    Tasks,
    Habit,
    Medicine,
    Shopping,
    Menu,
}

/// One payment a bot made without asking, as it is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub agent_id: AgentId,
    pub currency: String,
    pub cents: i64,
    /// What was left of the day after it.
    pub left: i64,
    /// What the bot said it bought, empty when it said nothing.
    pub what: String,
    pub site: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyText {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentFrom {
    /// The name of the bot.
    pub bot: String,
    /// The title of the conversation it wrote in.
    pub title: String,
}

/// A message kept to be sent at an hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scheduled {
    /// The id the message will have.
    pub id: MessageId,
    pub conversation_id: ConversationId,
    #[serde(skip)]
    pub person: PersonId,
    pub text: String,
    pub at: i64,
    /// Its hour passed and no bot could answer it.
    pub failed: bool,
}

/// Where the time of one answer went, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerTimes {
    /// In line, before its turn.
    pub waited: i64,
    /// Opening the engine.
    pub opened: i64,
    /// Thinking until the first word.
    pub thought: i64,
    pub tools: i64,
    pub wrote: i64,
}

impl Message {
    /// One that is whole, with words alone.
    #[must_use]
    pub fn plain(id: MessageId, agent_id: Option<AgentId>, at: i64, text: String) -> Self {
        Self {
            id,
            agent_id,
            routine: None,
            automation: None,
            at,
            text,
            open: false,
            steps: Vec::new(),
            approval: None,
            answered: None,
            read_by: None,
            asked: None,
            switched: None,
            sourced: false,
            by: None,
            adjustments: Vec::new(),
            quotes: Vec::new(),
            uses: Vec::new(),
            took_ms: None,
            reactions: Vec::new(),
            next: None,
            news: None,
            app: None,
            spent: None,
            form: None,
            versions: None,
            card: None,
            origin: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Switched {
    /// The name of the account it goes on with, empty when the person gave it none.
    pub account: String,
    pub why: SwitchWhy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chosen {
    pub agent_id: AgentId,
    pub why: Why,
}

/// One use of a tool, as the person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub kind: StepKind,
    /// The file, the command, the address or the name of the tool.
    pub target: String,
    pub status: StepStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    /// Of the browser or of a site: its target quotes the page.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub page: bool,
}

/// A change of the program that waits for a yes: what, which one and from what to what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposed {
    pub setting: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub before: String,
    pub after: String,
    /// The other lines of the same change: who goes elsewhere, or each of several at once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<Proposed>,
}

/// A request for permission, as the person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub id: ApprovalId,
    pub kind: StepKind,
    pub target: String,
    /// The whole command, never cut: it is what gets allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Of a change of the program, which is shown in its own way in place of a command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Proposed>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub expires_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
    /// Who of the people answered it, when it was not the owner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<PersonId>,
    /// Asked every time: no answer of "always" stands for the next one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub each_time: bool,
    /// Of a use that spends: what its app says it costs, empty when it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    /// A call for the person that is for a proof of being human.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub proof: bool,
    /// What the bot said in other words, each time the person did not understand it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub explained: Vec<String>,
    #[serde(skip_serializing_if = "is_light")]
    pub weight: Weight,
    /// What the person wrote with their no.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Whether what was allowed worked, once it ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worked: Option<bool>,
    /// Where it came from: who asked, or what was running by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<RequestOrigin>,
    /// A serious one, and a chat is tied to the server: the program has a code to show for it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub coded: bool,
}

fn is_light(weight: &Weight) -> bool {
    *weight == Weight::Light
}

/// What a request came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "from", rename_all = "camelCase")]
pub enum RequestOrigin {
    Routine { name: String },
    Flow { name: String },
    Person { person: PersonId, at: i64 },
}

/// A request and where it was made, for the lists of all projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    pub project_id: ProjectId,
    /// Of the conversation.
    pub title: String,
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub agent_id: AgentId,
    pub at: i64,
    pub approval: Approval,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered_at: Option<i64>,
}

/// What is asked, exactly. Two uses of tools are the same when all of this is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exact {
    pub folder: String,
    pub tool: String,
    /// JSON with its keys in order.
    pub input: String,
}

/// Something the person wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    pub id: MessageId,
    pub at: i64,
    pub text: String,
    /// Who the server chose to answer it, when it named nobody.
    pub answered: Option<Chosen>,
    /// Who of the people wrote it, when it was not the owner.
    pub by: Option<PersonId>,
    /// The pieces of earlier messages it is about.
    pub quotes: Vec<Quote>,
    /// The skills and apps asked for with it, and with no other.
    pub uses: Vec<Picked>,
}

/// Messages in order, the latest last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub messages: Vec<Message>,
    pub has_older: bool,
}

/// Where an agent is in a conversation: its running turn, or else its latest one.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentTurn {
    pub agent_id: AgentId,
    pub state: TurnState,
    pub started_at: Option<i64>,
    pub failure: Option<Failure>,
    /// The request it waits for, with when it was asked and in which message.
    pub waiting: Option<(MessageId, i64, StepKind, String)>,
    /// What it is doing now.
    pub step: Option<(StepKind, String)>,
    /// The limit that kept it from starting, while it still holds.
    pub over: Option<Over>,
    /// Until when the person paused it, while that holds.
    pub held_until: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    /// What the engine said, for whoever investigates.
    pub message: String,
    /// When the usage limit that caused it comes back, when the engine told.
    pub resets_at: Option<i64>,
}

/// Why the last answer of an agent was cut before it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CutBy {
    UsageLimit,
    ServerStopped,
    ServiceDown,
    /// The engine said nothing for too long, while at this.
    Silence(String),
}

/// What an answer that was cut had done, so that it goes on without doing it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interrupted {
    pub why: CutBy,
    pub done: Vec<(StepKind, String)>,
    /// Began and was not seen to end, or failed.
    pub unfinished: Vec<(StepKind, String)>,
    /// What had been said, when the conversation does not have it for the agent.
    pub said: String,
}

/// A wait for a service that is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Down {
    /// When it was first found down.
    pub since: i64,
    /// How many times it was tried again.
    pub tries: u32,
}

/// Everything needed to run a turn that has just left the queue.
#[derive(Debug, Clone, PartialEq)]
pub struct StartedTurn {
    pub id: TurnId,
    /// What a bot gave it as work may do at most, beyond what it is allowed itself.
    pub held: Option<Ceiling>,
    /// Of a bot that is not in the conversation.
    pub visit: Option<Visit>,
    pub conversation_id: ConversationId,
    pub agent: Agent,
    /// The empty message the answer goes into.
    pub answer: Message,
    pub folder: String,
    /// The folders the bot is kept to, empty for none.
    pub seen: Vec<String>,
    /// The account or service that runs it.
    pub via: Via,
    /// The session to continue, when it was made with that account.
    pub session: Option<String>,
    /// What that session was told it is.
    pub briefing: Option<KeptBriefing>,
    /// The answer before this one was cut by a usage limit, with what it had already done.
    pub interrupted: Option<Interrupted>,
    /// What the person allowed and may not have finished, as `tool target`.
    pub unfinished: Vec<String>,
    /// What it asked in other conversations that still waits for the person, as `tool target`.
    pub waiting: Vec<String>,
    /// The wait for a service that this turn comes back from, or goes on with.
    pub down: Option<Down>,
    /// It answers what a routine wrote.
    pub routine: bool,
    /// Nobody is at the screen for it: a routine, an automation, a form or a step of a flow.
    pub alone: bool,
    /// Since when it has been going on by itself after a limit of the account.
    pub held_since: Option<i64>,
    /// The most a run of a routine may take.
    pub max_minutes: Option<u32>,
    /// What the session does not know yet, oldest first.
    pub news: Vec<Line>,
    /// What a summary left of the messages before those, when the session begins.
    pub recalled: Option<Recalled>,
    /// Every file attached to the conversation, oldest first.
    pub files: Vec<Attached>,
    /// What the person answered since the agent last worked.
    pub answered: Vec<Answered>,
    /// Present when a teammate asked for this turn.
    pub errand: Option<Errand>,
    /// What it did beside its own talk since it last worked, which its session does not hold.
    pub beside: Vec<String>,
    /// Present when the turn is a step of a flow.
    pub step: Option<StepBrief>,
    /// Present when this is a turn of a meeting.
    pub meeting: Option<MeetingBrief>,
    /// What a return or a wait that opened it says.
    pub wake: Option<String>,
    /// A routine that says nothing when there is no news.
    pub only_news: bool,
    /// What its routine told the last time, when it remembers it.
    pub told_before: Option<String>,
    /// The turns answered in the same request as this one, each in its own conversation.
    pub joined: Vec<StartedTurn>,
}

/// What a turn would start with, known ahead of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadyToStart {
    pub agent: Agent,
    pub via: Via,
    pub folder: String,
    pub session: Option<String>,
    pub briefing: Option<KeptBriefing>,
}

/// An answer the agent has not heard of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub tool: String,
    pub target: String,
    pub answer: Answer,
    /// What the person wrote with their no.
    pub why: Option<String>,
}

/// A file the person gave to a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attachment {
    pub id: AttachmentId,
    /// As the person typed it. It is shown, and never used as a path.
    pub name: String,
    pub bytes: i64,
    pub kind: AttachmentKind,
    /// The extension of the copy kept, chosen from the content.
    #[serde(skip)]
    pub extension: String,
    /// What was understood in it, when it is a recording that was heard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heard: Option<String>,
    /// The message it is the voice of, when the person spoke instead of writing.
    #[serde(rename = "saidIn", skip_serializing_if = "Option::is_none")]
    pub said_in: Option<MessageId>,
    /// The message of the person it went with. Absent while none followed it.
    #[serde(rename = "messageId", skip_serializing_if = "Option::is_none")]
    pub message_id: Option<MessageId>,
    /// How many pages a PDF has, when that can be told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    /// Of a file a bot made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made: Option<MadeFile>,
    /// Of the recording of a call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorded: Option<Recorded>,
}

impl Attachment {
    /// Whether `person` may meet it: the recording of a call is only of who made it.
    #[must_use]
    pub fn theirs(&self, person: &PersonId) -> bool {
        let recorded = self.recorded.as_ref();
        recorded.is_none_or(|recorded| recorded.by == *person)
    }
}

/// The call a recording is of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recorded {
    pub agent_id: AgentId,
    /// When it began.
    pub at: i64,
    /// Who made it: nobody else meets it.
    pub by: PersonId,
}

/// Where a file a bot delivered belongs and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeFile {
    /// The answer it was delivered with.
    pub message: MessageId,
    /// What it is, in one line.
    pub detail: String,
    pub sources: Vec<Site>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub url: String,
    pub title: String,
}

impl Attachment {
    /// What its bytes are called, in the folder of its conversation.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}.{}", self.id, self.extension)
    }
}

/// An attachment as the turn of one agent sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    pub attachment: Attachment,
    /// Arrived after the agent last answered.
    pub is_new: bool,
}

/// How a file was before a conversation first changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Before {
    /// Relative to the root of the repository.
    pub path: String,
    /// The mode and id of its blob. Absent when the file did not exist.
    pub blob: Option<(u32, String)>,
}

/// What a conversation changed in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub root: String,
    /// The last agent that changed something.
    pub agent_id: AgentId,
    /// In the order of their paths.
    pub files: Vec<Before>,
}

/// A message as another agent reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The name of the agent that wrote it. Absent when it was the person.
    pub author: Option<String>,
    /// A person wrote it, whether or not the agent is told their name.
    pub by_person: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnEnd {
    /// Tokens the conversation takes, and those the bot reads at once. Zero when not told.
    pub context: u32,
    pub window: u32,
    pub at: i64,
    pub text: String,
    pub result: TurnResult,
    /// The session that now knows everything up to this answer. Without one, the next turn
    /// starts from what was known before.
    pub session: Option<String>,
    /// What `session` was told it is, kept with it.
    pub briefing: Option<KeptBriefing>,
    /// When the conversation, if it rests until then, is to be summarized.
    pub summarize_at: Option<i64>,
    pub usage: Usage,
    /// The turn is put back in line right away, with another account: a flow it is a step of
    /// does not stop for it.
    pub retried: bool,
    /// Set when it waits for a service to come back.
    pub down: Option<Down>,
    pub spent: Times,
}

/// Where the time of a turn went while it ran, in milliseconds. What is left of it was spent
/// writing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Times {
    /// Opening the engine.
    pub opened: i64,
    /// Thinking until the first word.
    pub thought: i64,
    /// Using tools.
    pub tools: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnResult {
    Done,
    Stopped,
    /// The answer of the person is still to come.
    Waiting,
    Failed(Failure),
    /// Cut by a usage limit, to go on when it comes back.
    Paused(Failure),
}

/// Signed because SQLite has no unsigned numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    pub input: i64,
    pub cached_input: i64,
    pub output: i64,
    pub cost_usd: Option<f64>,
    /// The cost was worked out from the tokens, not reported by the engine.
    pub estimated: bool,
}
