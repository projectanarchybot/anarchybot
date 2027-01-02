//! What is worth telling a person who is away, decided in one place for every way of telling: a
//! request waiting for them, an answer that ended or failed, a routine that failed, the limit of
//! the month near its end, a thing whose time came. Nothing is sent about a conversation a visible tab is showing, and no notice carries text of one unless
//! the person turned that on.

mod buttons;
mod chats;
mod groups;
mod inbound;
mod long_wait;
mod number;
mod numbered;
mod one_touch;
mod outbound;
mod presence;
mod trial;
mod unread;
mod waiting;
mod why;
mod words;

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::{Duration, Instant},
};

use anarchy_store::{
    AgentId, ApprovalId, Asked, BrowserId, Chat, ConnectorError, ConversationId, FailureKind, Item,
    ItemId, Language, LeftWaiting, Named, NoticeKinds, NoticePreferences, NoticeWay, PersonId,
    Proposed, PushSubscription, Receipt, RoutineId, Sealed, StepKind, Weight,
};
use anarchy_tools::{Delivery, Http, PushMessage, Subscription, VapidKey, text::clean};
use jiff::{Timestamp, civil::DateTime};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::{
    sync::{Notify, mpsc},
    time::sleep,
};

pub(crate) use inbound::{listen, listen_line};
pub use number::{NumberProblem, NumberState};
pub use numbered::{ChatWait, TieFailure};
pub use one_touch::{LinkFailure, LinkStatus};
pub(crate) use outbound::Reached;
use presence::{HELD_FOR, Presence, To};
pub use trial::{Trial, TrialWhy};
pub use why::WhyNotice;
pub(crate) use words::{CallWords, away_words, call_words, money, news_words, note_words};

use crate::{
    Core, CoreError, Inner, Limit,
    browsers::IDLE_END,
    items::{clock::insisting_medicine, schedule, stamp_of},
    log, now,
    vault::{Secret, hex},
};

/// What the key of the push services is sealed under. No secret nor engine key can have it.
const PUSH_KEY_ID: &str = "notices:push";
/// How much of what was said goes in a notice, when the person wants it.
const SNIPPET: usize = 120;
/// What the push message that only wakes an app carries (android/app: notify/Push.kt).
const PHONE_TAG: &str = "phone";
/// How long the push services keep a notice for a browser that is off. A request is kept only
/// while it can be answered.
const LASTING: Duration = Duration::from_secs(24 * 60 * 60);
/// The part of the limit of the month from which the person is told.
const NEAR_LIMIT: f64 = 0.8;
/// Pushes of someone at the door that may go in a minute, whatever comes to it.
const DOOR_A_MINUTE: u32 = 3;
/// A reminder this long after its time says when it was.
const LATE: i64 = 5 * 60 * 1000;
/// Who tells what no agent or routine does.
const PROGRAM: &str = "anarchy";
/// Messages of one person taken from the chats in a minute.
const HEARD_A_MINUTE: u32 = 20;

/// Something that may be worth a notice.
#[derive(Debug)]
pub(crate) enum Happened {
    /// A bot told one person of a group something only they read.
    ToldApart {
        conversation_id: ConversationId,
        agent_id: AgentId,
        person: PersonId,
    },
    /// Somebody opened a link that waits for a yes, told to who made it.
    AsksToJoin { person: PersonId, name: String },
    /// Somebody came in by a link, told once to who made it.
    CameIn { person: PersonId, name: String },
    /// A part of a task was handed in, told to who asked for the task.
    HandedIn {
        person: PersonId,
        name: String,
        title: String,
    },
    /// Somebody reached what they may spend in the month, told to who runs the server.
    PersonAtLimit { name: String },
    /// Somebody going away asks this person to answer their requests.
    AskedToStandIn { person: PersonId, name: String },
    /// Somebody of the house asked for their account to be erased.
    PersonLeaving { person: PersonId, name: String },
    /// A request of somebody away waits for who answers for them.
    StandingFor { person: PersonId, name: String },
    /// A request was made, or stands otherwise now.
    Asked(Box<Asked>),
    /// The time given to who is at a computer to see a notice by themselves is over.
    Waited(Box<Waited>),
    /// A turn ended by itself, well or not.
    Ended {
        conversation_id: ConversationId,
        agent_id: AgentId,
        failed: bool,
        routine: bool,
        text: String,
        /// The files it wrote where it works.
        made: Vec<PathBuf>,
    },
    /// A routine turned itself off.
    RoutineOff {
        routine_id: RoutineId,
        name: String,
        conversation_id: Option<ConversationId>,
    },
    /// The site a watch looks at stopped answering.
    WatchStopped {
        name: String,
        conversation_id: Option<ConversationId>,
    },
    /// An automation turned itself off.
    AutomationOff {
        name: String,
        too_often: bool,
        person: PersonId,
    },
    /// A message kept for later could not go: no bot is there to answer it.
    NotSent {
        conversation_id: ConversationId,
        person: PersonId,
    },
    /// A visitor of a site asked for a person.
    VisitorWaits {
        agent_id: AgentId,
        name: String,
        person: PersonId,
    },
    /// A path stopped because who it runs for no longer uses one of its bots.
    NoAccess {
        name: String,
        conversation_id: ConversationId,
        person: PersonId,
    },
    /// A step of a flow is past its deadline, or the list a flow is done for stands otherwise.
    Flow {
        news: FlowNews,
        /// The flow or the list.
        name: String,
        about: String,
        conversation_id: Option<ConversationId>,
        person: PersonId,
    },
    /// A routine failed three times in a row and turned itself off.
    RoutineGaveUp {
        name: String,
        conversation_id: ConversationId,
        failure: FailureKind,
    },
    /// Nobody has come for long: whether to keep the routines on.
    Away {
        conversation_id: Option<ConversationId>,
    },
    /// Conversations of a person leave in seven days.
    Leaving { person: PersonId, count: u32 },
    /// A certificate a person keeps has 30 or 7 days left, at most.
    CertificateEnding {
        person: PersonId,
        name: String,
        days: u32,
    },
    /// A turn cost this much, in dollars.
    Spent(f64),
    /// The disk of the server is nearly full.
    DiskFilling,
    /// What the server does by itself kept failing, and it needs the person.
    CareStuck,
    /// A linked service ended the sign-in of this person.
    SignInEnded { name: String, person: PersonId },
    /// This person asks to be reminded, where their devices are, of a service to link at the
    /// computer of the server.
    OpenThere { name: String, person: PersonId },
    /// The same, of the computer of the server, which did not let the program keep it awake.
    AllowAwake { person: PersonId },
    /// A new version waits, since somebody used the server every night it could be taken.
    UpdateWaiting,
    /// The memory of the machine is nearly full.
    MemoryFilling(Most),
    /// The server is back from a stop nobody asked for.
    CameBack { from: i64, to: i64, why: WhyOut },
    /// A newer version of this tool did not pass its trial.
    ToolKept(&'static str),
    /// From now on copies go between this computer and `other`.
    CopiesAgreed { other: String, kept_here: bool },
    /// There is a certificate of the name of this computer that it did not ask for.
    AnotherMayPretend,
    /// Someone with a ticket waits at the door of this computer for this long.
    AtTheDoor(Duration),
    /// The computer of this name asks for the backup kept here, and waits this long.
    CopyAsked { label: String, waits: Duration },
    /// Someone got in by the name of the account, with this browser and system.
    GotIn(String),
    /// Somebody reported an answer of a bot.
    AnswerReported,
    /// A bot paid without asking, for this person.
    Paid {
        conversation_id: ConversationId,
        person: PersonId,
        receipt: Receipt,
    },
    /// Something on the panel of a team left what is usual.
    OutOfUsual {
        name: String,
        conversation_id: ConversationId,
        agent_id: AgentId,
        about: String,
    },
}

/// A notice held for one person who is at a computer.
#[derive(Debug)]
pub(crate) struct Waited {
    notice: Notice,
    person: PersonId,
    answered: Vec<(NoticeWay, PersonId)>,
    since: Instant,
    /// When its time is over, which is how what keeps it across a restart is found.
    until: i64,
}

/// What takes most of the memory of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Most {
    Bots,
    Browser,
    Voice,
    Program,
    Others,
    /// The system did not say what each program takes.
    Unknown,
}

/// Why the server was out, as its own marks and the system say: never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WhyOut {
    /// Asked to stop, by the person or by the machine being turned off.
    Off,
    Restarted,
    /// The system ended a program for lack of memory.
    Memory,
    /// The machine went off without warning.
    Power,
    /// The program stopped without warning.
    Stopped,
}

/// What there is to tell of a flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlowNews {
    StepLate,
    /// The first item of a list is ready to be seen.
    FirstReady,
    ListDone,
    /// Someone filled the form of a flow.
    FormArrived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Request,
    /// A request that only the person signing in on a site in the browser answers.
    SignInCall,
    Answered,
    Failed,
    RoutineFailed,
    WatchStopped,
    AutomationOff,
    TooOften,
    NoAccess,
    NotSent,
    VisitorWaits,
    SignInEnded,
    OpenThere,
    AllowAwake,
    Flow(FlowNews),
    GaveUp(FailureKind),
    Away,
    /// How many conversations leave soon.
    Leaving(u32),
    /// How many days, at most, a certificate kept has left.
    CertificateEnding(u32),
    NearLimit,
    LimitReached,
    DiskFilling,
    CareStuck,
    UpdateWaiting,
    MemoryFilling(Most),
    CameBack {
        from: DateTime,
        to: DateTime,
        why: WhyOut,
    },
    ToolKept,
    /// Of another server of the account, and whether its copies are the ones kept here.
    CopiesAgreed(bool),
    AnswerReported,
    ToldApart,
    /// Somebody asks this person to answer for them while away.
    StandAsked,
    /// A request of somebody away waits for this person.
    Standing,
    /// Somebody of the house will erase their account.
    PersonLeaving,
    AsksToJoin,
    CameIn,
    HandedIn,
    PersonAtLimit,
    Reminder,
    /// A bot rings for the person, who marked what it is about.
    Calling,
    /// Someone may pretend to be this computer.
    AnotherMayPretend,
    /// Someone at the door, who waits this long.
    AtTheDoor(Duration),
    /// A computer of the account asks for the backup kept here, and waits this long.
    CopyAsked(Duration),
    /// Someone got in by the name of the account.
    GotIn,
    OutOfUsual,
    /// Money left without a yes: quiet hours hold it, and nothing turns it off.
    Paid,
    /// What quiet hours held, told once: how many.
    Held(u32),
    /// An answer not looked at, told once more where the person asked.
    Unread,
    /// Asked for by the person, to see whether notices arrive.
    Trial,
}

impl Kind {
    fn wanted(self, kinds: NoticeKinds) -> bool {
        match self {
            Self::Request
            | Self::SignInCall
            | Self::AtTheDoor(_)
            | Self::CopyAsked(_)
            | Self::VisitorWaits
            | Self::StandAsked
            | Self::Standing
            | Self::PersonLeaving
            | Self::AsksToJoin
            | Self::HandedIn => kinds.requests,
            Self::Answered | Self::Failed | Self::OutOfUsual | Self::ToldApart | Self::CameIn => {
                kinds.answers
            }
            Self::RoutineFailed
            | Self::WatchStopped
            | Self::AutomationOff
            | Self::TooOften
            | Self::NoAccess
            | Self::NotSent
            | Self::SignInEnded
            | Self::Flow(_)
            | Self::GaveUp(_)
            | Self::Away => kinds.routines,
            Self::NearLimit
            | Self::LimitReached
            | Self::PersonAtLimit
            | Self::DiskFilling
            | Self::CareStuck
            | Self::MemoryFilling(_)
            | Self::CameBack { .. }
            | Self::ToolKept
            | Self::AnswerReported
            | Self::UpdateWaiting => kinds.limit,
            Self::Reminder | Self::Leaving(_) | Self::CertificateEnding(_) => kinds.reminders,
            // Each of them was wanted when it was held, a call by who marked it, and no
            // choice hides that someone may pretend to be this computer, nor who got in.
            Self::Held(_)
            | Self::Calling
            | Self::AnotherMayPretend
            | Self::GotIn
            | Self::Paid
            // Nor that everything of this computer now goes to another.
            | Self::CopiesAgreed(_)
            | Self::OpenThere
            | Self::AllowAwake
            | Self::Unread
            | Self::Trial => true,
        }
    }

    /// Whether it tells what a bot did, which the person can turn off for one bot or group. A
    /// request waiting for their yes is never turned off.
    fn of_a_bot(self) -> bool {
        matches!(
            self,
            Self::Answered
                | Self::Failed
                | Self::RoutineFailed
                | Self::WatchStopped
                | Self::AutomationOff
                | Self::TooOften
                | Self::GaveUp(_)
                | Self::OutOfUsual
                | Self::ToldApart
                | Self::Unread
        )
    }
}

#[derive(Debug, Clone)]
struct Notice {
    kind: Kind,
    conversation_id: Option<ConversationId>,
    /// The routine it is of, when that decides who hears of it before there is a conversation.
    routine_id: Option<RoutineId>,
    /// The bot that did what is told, when one did.
    agent_id: Option<AgentId>,
    /// The agent, the routine or the program.
    who: String,
    /// What was said or asked.
    about: String,
    approval_id: Option<ApprovalId>,
    /// The thing a reminder is about.
    item: Option<Reminded>,
    /// What would be changed, when the request is of a change.
    change: Option<Proposed>,
    /// Only the person at the screen does what is asked.
    by_hand: bool,
    /// A serious request, whose yes from a chat takes a code of the program.
    held: bool,
    /// A call to prove they are human, which leads straight to the browser.
    proof: bool,
    /// A request that cannot wait, which is told with a sound whatever else waits.
    rings: bool,
    /// Ends too soon to be held for who is at a computer.
    at_once: bool,
    /// Whether a routine brought it about, which the person can turn off apart.
    routine: bool,
    /// The only one to hear of it, when it is of something of theirs.
    person: Option<PersonId>,
}

/// How a held notice is written down to be told again, when it can be: a request by itself, an
/// answer by how it ended and by which bot.
fn held_as(notice: &Notice) -> Option<String> {
    if let Some(id) = &notice.approval_id {
        return Some(id.to_string());
    }
    let word = match notice.kind {
        Kind::Answered => "answered",
        Kind::Failed => "failed",
        Kind::RoutineFailed => "routine",
        _ => return None,
    };
    let agent = notice.agent_id.as_ref()?;
    Some(format!("{word} {agent}"))
}

/// The part of the program where a notice about a conversation is answered.
fn screen_of(browser: bool) -> &'static str {
    if browser { "navegador" } else { "conversa" }
}

/// What a reminder says of its thing, besides the title.
#[derive(Debug, Clone)]
struct Reminded {
    id: ItemId,
    /// Absent: everybody is told.
    owner: Option<PersonId>,
    /// When it was for, as its person reads it.
    when: Option<DateTime>,
    /// That time went by before it could be told.
    late: bool,
    stamp: String,
    /// A medicine that insists, which no quiet hours hold.
    urgent: bool,
}

impl Notice {
    /// One that says only what happened and who did it.
    fn of(kind: Kind, who: impl Into<String>) -> Self {
        Self {
            kind,
            conversation_id: None,
            routine_id: None,
            agent_id: None,
            who: who.into(),
            about: String::new(),
            approval_id: None,
            item: None,
            change: None,
            by_hand: false,
            held: false,
            proof: false,
            rings: false,
            at_once: false,
            routine: false,
            person: None,
        }
    }

    /// What was said or asked, as read in the language of these words.
    fn about_in(&self, words: &words::Words) -> Cow<'_, str> {
        if self.proof {
            return Cow::Borrowed(words.proof);
        }
        match &self.change {
            Some(change) => Cow::Owned(buttons::visible(&words.change(change))),
            None => Cow::Borrowed(&self.about),
        }
    }

    /// What tells it from the others, and where it leads.
    fn place(&self) -> (String, String) {
        if let Some(item) = &self.item {
            return (item.id.to_string(), "#/".to_owned());
        }
        match (&self.conversation_id, self.kind) {
            (Some(id), kind) => {
                let screen = screen_of(kind == Kind::SignInCall || self.proof);
                (id.to_string(), format!("#/{screen}/{id}"))
            }
            (None, Kind::NearLimit | Kind::LimitReached) => {
                ("limit".to_owned(), "#/uso".to_owned())
            }
            (None, Kind::AutomationOff | Kind::TooOften) => {
                ("automations".to_owned(), "#/automacoes".to_owned())
            }
            (None, Kind::VisitorWaits) => {
                let agent = self.agent_id.as_ref().map_or("", AgentId::as_str);
                (
                    "visitor".to_owned(),
                    format!("#/agentes/{agent}?parte=visitantes"),
                )
            }
            (None, Kind::Held(_)) => ("held".to_owned(), "#/".to_owned()),
            (None, Kind::Leaving(_)) => {
                ("leaving".to_owned(), "#/configuracoes/antigas".to_owned())
            }
            (None, Kind::CertificateEnding(_)) => (
                "certificate".to_owned(),
                "#/configuracoes/senhas".to_owned(),
            ),
            (None, Kind::Calling) => ("calling".to_owned(), "#/".to_owned()),
            (None, Kind::Trial) => ("trial".to_owned(), "#/".to_owned()),
            (None, Kind::AnotherMayPretend) => {
                ("pretender".to_owned(), "#/configuracoes/lugar".to_owned())
            }
            (None, Kind::AtTheDoor(_)) => ("door".to_owned(), "#/".to_owned()),
            // The question is over whatever screen is open.
            (None, Kind::CopyAsked(_)) => ("copy-asked".to_owned(), "#/".to_owned()),
            // Where a device is told to leave.
            (None, Kind::GotIn) => ("got-in".to_owned(), "#/configuracoes/acesso".to_owned()),
            (None, Kind::DiskFilling) => ("disk".to_owned(), "#/configuracoes/espaco".to_owned()),
            (None, Kind::CareStuck) => ("care".to_owned(), "#/configuracoes/sozinho".to_owned()),
            (None, Kind::SignInEnded | Kind::OpenThere) => {
                ("store".to_owned(), "#/prontos".to_owned())
            }
            (None, Kind::AllowAwake) => ("awake".to_owned(), "#/configuracoes/programa".to_owned()),
            (None, Kind::StandAsked | Kind::Standing) => ("standing".to_owned(), "#/".to_owned()),
            (None, Kind::PersonLeaving) => ("person-leaving".to_owned(), "#/".to_owned()),
            (None, Kind::UpdateWaiting) => {
                ("program".to_owned(), "#/configuracoes/programa".to_owned())
            }
            (None, Kind::AsksToJoin | Kind::CameIn) => {
                ("join".to_owned(), "#/configuracoes/pessoas".to_owned())
            }
            (None, Kind::HandedIn) => ("handed-in".to_owned(), "#/quadro".to_owned()),
            (None, Kind::PersonAtLimit) => ("person-limit".to_owned(), "#/uso".to_owned()),
            (None, Kind::MemoryFilling(_)) => {
                ("memory".to_owned(), "#/configuracoes/certo".to_owned())
            }
            (None, Kind::CameBack { .. }) => ("away".to_owned(), "#/configuracoes/tudo".to_owned()),
            (None, Kind::ToolKept) => {
                ("tools".to_owned(), "#/configuracoes/ferramentas".to_owned())
            }
            (None, Kind::CopiesAgreed(_)) => {
                ("copies".to_owned(), "#/configuracoes/fora".to_owned())
            }
            (None, Kind::AnswerReported) => {
                ("report".to_owned(), "#/configuracoes/denuncias".to_owned())
            }
            // One that fails to start has no conversation.
            (None, _) => ("routines".to_owned(), "#/rotinas".to_owned()),
        }
    }
}

/// How the notices stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeStatus {
    pub preferences: NoticePreferences,
    /// What a browser subscribes with.
    pub push_key: String,
    /// Whether this browser is told.
    pub subscribed: bool,
    pub telegram: Option<BotStatus>,
    /// How linking Telegram by one touch stands, while there is no bot and it is offered.
    pub telegram_link: Option<LinkStatus>,
    pub whatsapp: Option<WhatsappStatus>,
    pub slack: Option<BotStatus>,
    pub discord: Option<BotStatus>,
}

/// How the bot of a chat service stands for one person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotStatus {
    /// The user name of the bot.
    pub bot: String,
    pub tied: bool,
    /// What the link to a bot of Telegram carries, while it is tied to nobody and it holds.
    pub code: Option<String>,
    /// Why nothing arrives.
    pub error: Option<ConnectorError>,
    /// Where the chat with a bot of Slack or of Discord opens, while it is tied to nobody.
    pub open: Option<String>,
    /// The wait for a chat of Slack or of Discord.
    pub wait: Option<ChatWait>,
}

/// How the number of WhatsApp stands for one person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatsappStatus {
    /// The number people write to.
    pub number: String,
    pub tied: bool,
    /// What to type to the number, while it is tied to nobody and the code still holds.
    pub code: Option<String>,
    pub error: Option<ConnectorError>,
    /// How setting it up at the service stands.
    pub setup: NumberState,
}

/// Where each chat service is asked. Others only to test with.
#[derive(Debug)]
pub(crate) struct ChatApis {
    pub(crate) telegram: String,
    pub(crate) whatsapp: String,
    pub(crate) slack: String,
    pub(crate) discord: String,
}

/// What the notices keep in memory.
#[derive(Debug)]
pub(crate) struct Notices {
    happened: mpsc::UnboundedSender<Happened>,
    /// What each page shows and who is at it.
    presence: Mutex<Presence>,
    /// What each person's devices show of the requests that wait for them.
    up: Mutex<HashMap<PersonId, waiting::Up>>,
    chats: Mutex<chats::State>,
    /// How much each person wrote in the chats lately.
    heard: Limit,
    /// How many numbers each person tapped lately, to tie a chat.
    taps: Limit,
    groups: groups::Groups,
    /// How much someone at the door was told of lately.
    door: Limit,
    /// How setting the number of WhatsApp up stands.
    setting: Mutex<number::Setting>,
    /// Held while the service of WhatsApp is told what to do.
    registering: tokio::sync::Mutex<()>,
    /// Held while what WhatsApp sent is done.
    incoming: tokio::sync::Mutex<()>,
    /// Held while a message of a chat is waited for and queued, and while a wait is settled: an
    /// answer settled in between would take away the wait of the message.
    settling: tokio::sync::Mutex<()>,
    /// The bot of Telegram, of Slack or of Discord was connected or forgotten.
    rewired: [Notify; 3],
    pub(crate) http: Http,
    /// For the address an app gave, which may be any public one.
    public_only: Http,
    pub(crate) apis: ChatApis,
    /// Where the screen is, when the server has an address.
    address: RwLock<Option<String>>,
    /// An origin taken for a push service besides those of the browsers, for tests.
    push_service: Option<String>,
}

impl Notices {
    pub(crate) fn new(
        http: Http,
        public_only: Http,
        apis: ChatApis,
        address: Option<String>,
        push_service: Option<String>,
    ) -> (Self, mpsc::UnboundedReceiver<Happened>) {
        let (happened, receiver) = mpsc::unbounded_channel();
        let notices = Self {
            happened,
            presence: Mutex::default(),
            up: Mutex::default(),
            chats: Mutex::default(),
            heard: Limit::new(HEARD_A_MINUTE),
            taps: Limit::within(numbered::TAPS_AN_HOUR, Duration::from_secs(60 * 60)),
            groups: groups::Groups::default(),
            door: Limit::new(DOOR_A_MINUTE),
            setting: Mutex::default(),
            registering: tokio::sync::Mutex::default(),
            incoming: tokio::sync::Mutex::default(),
            settling: tokio::sync::Mutex::default(),
            rewired: Default::default(),
            http,
            public_only,
            apis,
            address: RwLock::new(address),
            push_service,
        };
        (notices, receiver)
    }

    fn rewired(&self, way: NoticeWay) -> &Notify {
        let [telegram, slack, discord] = &self.rewired;
        match way {
            NoticeWay::Slack => slack,
            NoticeWay::Discord => discord,
            _ => telegram,
        }
    }

    pub(crate) fn address(&self) -> Option<String> {
        // What is kept under it is whole at every moment.
        let address = self.address.read().unwrap_or_else(PoisonError::into_inner);
        address.clone()
    }

    /// Keeps it, and says whether it is another one.
    pub(crate) fn set_address(&self, address: Option<String>) -> bool {
        let mut kept = self.address.write().unwrap_or_else(PoisonError::into_inner);
        let changed = *kept != address;
        *kept = address;
        changed
    }

    fn setting(&self) -> MutexGuard<'_, number::Setting> {
        // Nothing done under this lock can panic.
        self.setting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Never waits: what tells is in the middle of something.
    pub(crate) fn happened(&self, happened: Happened) {
        // Failing means the team is stopping.
        let _ = self.happened.send(happened);
    }

    fn presence(&self) -> MutexGuard<'_, Presence> {
        // Nothing done under this lock can panic.
        self.presence.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_watched(&self, conversation_id: &ConversationId) -> bool {
        self.presence().owner_shows(conversation_id)
    }

    pub(crate) fn watching_of(&self, conversation_id: &ConversationId) -> Vec<PersonId> {
        self.presence().watching_of(conversation_id)
    }
}

/// Sends what happens, one at a time, so that a request is never settled before it is sent.
pub(crate) async fn deliver(inner: Arc<Inner>, mut happened: mpsc::UnboundedReceiver<Happened>) {
    if let Err(error) = inner.drop_old_buttons().await {
        log("could not take old buttons away", &error);
    }
    if let Err(error) = inner.recall_up().await {
        log("could not recall what was told", &error);
    }
    if let Err(error) = inner.tell_left_waiting().await {
        log("could not send what was held", &error);
    }
    while let Some(happened) = happened.recv().await {
        if let Err(error) = inner.tell_away(happened).await {
            log("could not send a notice", &error);
        }
    }
}

impl Inner {
    async fn tell_away(self: &Arc<Self>, happened: Happened) -> Result<(), CoreError> {
        let mut answered = Vec::new();
        let notice = match happened {
            Happened::Asked(asked) if asked.approval.answer.is_some() => {
                self.lower(&asked).await?;
                return self.settle_in_chats(&asked).await;
            }
            Happened::Asked(asked) => self.request_notice(*asked).await?,
            Happened::Waited(waited) => return self.tell_waited(*waited).await,
            Happened::Ended {
                conversation_id,
                agent_id,
                failed,
                routine,
                text,
                made,
            } => {
                let text = self.store.mask().apply(&text).into_owned();
                let agent = self.store.agent(agent_id.clone()).await?;
                let who = agent.profile.name;
                answered = self
                    .answer_chats(
                        &conversation_id,
                        (&who, agent.profile.voice),
                        failed,
                        &text,
                        &made,
                    )
                    .await?;
                let kind = match (failed, routine) {
                    (false, _) => Kind::Answered,
                    (true, false) => Kind::Failed,
                    (true, true) => Kind::RoutineFailed,
                };
                let routine_id = match routine {
                    true => {
                        let behind = self.store.routine_behind(conversation_id.clone(), None);
                        behind.await?
                    }
                    false => None,
                };
                Notice {
                    conversation_id: Some(conversation_id),
                    agent_id: Some(agent_id),
                    about: text,
                    routine,
                    routine_id,
                    ..Notice::of(kind, who)
                }
            }
            Happened::RoutineOff {
                routine_id,
                name,
                conversation_id,
            } => Notice {
                conversation_id,
                routine_id: Some(routine_id),
                routine: true,
                ..Notice::of(Kind::RoutineFailed, name)
            },
            Happened::OutOfUsual {
                name,
                conversation_id,
                agent_id,
                about,
            } => Notice {
                conversation_id: Some(conversation_id),
                agent_id: Some(agent_id),
                about,
                ..Notice::of(Kind::OutOfUsual, name)
            },
            Happened::WatchStopped {
                name,
                conversation_id,
            } => Notice {
                routine_id: self.last_routine(conversation_id.as_ref()).await?,
                conversation_id,
                routine: true,
                ..Notice::of(Kind::WatchStopped, name)
            },
            Happened::AutomationOff {
                name,
                too_often,
                person,
            } => {
                let kind = if too_often {
                    Kind::TooOften
                } else {
                    Kind::AutomationOff
                };
                Notice {
                    person: Some(person),
                    ..Notice::of(kind, name)
                }
            }
            Happened::NotSent {
                conversation_id,
                person,
            } => Notice {
                conversation_id: Some(conversation_id),
                person: Some(person),
                ..Notice::of(Kind::NotSent, PROGRAM)
            },
            Happened::VisitorWaits {
                agent_id,
                name,
                person,
            } => Notice {
                agent_id: Some(agent_id),
                person: Some(person),
                ..Notice::of(Kind::VisitorWaits, name)
            },
            Happened::NoAccess {
                name,
                conversation_id,
                person,
            } => Notice {
                conversation_id: Some(conversation_id),
                person: Some(person),
                ..Notice::of(Kind::NoAccess, name)
            },
            Happened::Flow {
                news,
                name,
                about,
                conversation_id,
                person,
            } => Notice {
                conversation_id,
                person: Some(person),
                about,
                ..Notice::of(Kind::Flow(news), name)
            },
            Happened::RoutineGaveUp {
                name,
                conversation_id,
                failure,
            } => Notice {
                routine_id: self.last_routine(Some(&conversation_id)).await?,
                conversation_id: Some(conversation_id),
                routine: true,
                ..Notice::of(Kind::GaveUp(failure), name)
            },
            Happened::Leaving { person, count } => Notice {
                person: Some(person),
                ..Notice::of(Kind::Leaving(count), PROGRAM)
            },
            Happened::CertificateEnding { person, name, days } => Notice {
                person: Some(person),
                about: name,
                ..Notice::of(Kind::CertificateEnding(days), PROGRAM)
            },
            Happened::Away { conversation_id } => Notice {
                conversation_id,
                ..Notice::of(Kind::Away, PROGRAM)
            },
            Happened::Spent(cost) => {
                let spending = self.store.spending(now(), None).await?;
                let limit = spending.limit_usd.unwrap_or(f64::INFINITY);
                let Some(kind) = reached(spending.used_usd - cost, spending.used_usd, limit) else {
                    return Ok(());
                };
                Notice::of(kind, PROGRAM)
            }
            Happened::AnotherMayPretend => Notice {
                person: Some(PersonId::owner()),
                ..Notice::of(Kind::AnotherMayPretend, PROGRAM)
            },
            // Only to the phone: the question is on the screens already.
            Happened::AtTheDoor(waits) => {
                return self.push_to_owner(Kind::AtTheDoor(waits), PROGRAM).await;
            }
            Happened::CopyAsked { label, waits } => {
                return self.push_to_owner(Kind::CopyAsked(waits), &label).await;
            }
            Happened::GotIn(device) => Notice {
                person: Some(PersonId::owner()),
                ..Notice::of(Kind::GotIn, device)
            },
            Happened::DiskFilling => Notice::of(Kind::DiskFilling, PROGRAM),
            Happened::CareStuck => Notice::of(Kind::CareStuck, PROGRAM),
            Happened::Paid {
                conversation_id,
                person,
                receipt,
            } => {
                let agent = self.store.agent(receipt.agent_id.clone()).await?;
                let language = self.language_of(person.clone()).await?;
                Notice {
                    conversation_id: Some(conversation_id),
                    agent_id: Some(receipt.agent_id.clone()),
                    about: words::paid(language, &receipt),
                    person: Some(person),
                    ..Notice::of(Kind::Paid, agent.profile.name)
                }
            }
            Happened::SignInEnded { name, person } => Notice {
                person: Some(person),
                ..Notice::of(Kind::SignInEnded, name)
            },
            // Without a word of what was told: a notice is read on a locked screen.
            Happened::OpenThere { name, person } => Notice {
                person: Some(person),
                ..Notice::of(Kind::OpenThere, name)
            },
            Happened::AllowAwake { person } => Notice {
                person: Some(person),
                ..Notice::of(Kind::AllowAwake, PROGRAM)
            },
            Happened::ToldApart {
                conversation_id,
                agent_id,
                person,
            } => {
                let agent = self.store.agent(agent_id.clone()).await?;
                Notice {
                    conversation_id: Some(conversation_id),
                    agent_id: Some(agent_id),
                    person: Some(person),
                    ..Notice::of(Kind::ToldApart, agent.profile.name)
                }
            }
            Happened::AskedToStandIn { person, name } => Notice {
                person: Some(person),
                ..Notice::of(Kind::StandAsked, name)
            },
            Happened::PersonLeaving { person, name } => Notice {
                person: Some(person),
                ..Notice::of(Kind::PersonLeaving, name)
            },
            Happened::StandingFor { person, name } => Notice {
                person: Some(person),
                ..Notice::of(Kind::Standing, name)
            },
            Happened::AsksToJoin { person, name } => Notice {
                person: Some(person),
                ..Notice::of(Kind::AsksToJoin, name)
            },
            Happened::CameIn { person, name } => Notice {
                person: Some(person),
                ..Notice::of(Kind::CameIn, name)
            },
            Happened::HandedIn {
                person,
                name,
                title,
            } => Notice {
                person: Some(person),
                about: title,
                ..Notice::of(Kind::HandedIn, name)
            },
            Happened::PersonAtLimit { name } => Notice {
                person: Some(PersonId::owner()),
                ..Notice::of(Kind::PersonAtLimit, name)
            },
            Happened::UpdateWaiting => Notice::of(Kind::UpdateWaiting, PROGRAM),
            Happened::MemoryFilling(most) => Notice::of(Kind::MemoryFilling(most), PROGRAM),
            Happened::CameBack { from, to, why } => {
                let zone = self.zone_of(Some(PersonId::owner())).await?.0;
                let at = |time| {
                    Timestamp::from_millisecond(time)
                        .unwrap_or_default()
                        .to_zoned_datetime(zone.clone())
                        .datetime()
                };
                let kind = Kind::CameBack {
                    from: at(from),
                    to: at(to),
                    why,
                };
                Notice::of(kind, PROGRAM)
            }
            Happened::ToolKept(name) => Notice::of(Kind::ToolKept, name),
            Happened::CopiesAgreed { other, kept_here } => Notice {
                person: Some(PersonId::owner()),
                ..Notice::of(Kind::CopiesAgreed(kept_here), &other)
            },
            Happened::AnswerReported => Notice {
                person: Some(PersonId::owner()),
                ..Notice::of(Kind::AnswerReported, PROGRAM)
            },
        };
        // One that keeps nothing is told of nowhere else: the notice would carry what was said.
        let quiet = notice
            .conversation_id
            .as_ref()
            .is_some_and(|id| self.notices.is_watched(id) || self.unkept.has(id));
        if quiet {
            return Ok(());
        }
        let mut notice = notice;
        self.store.mask().hide(&mut notice.about);
        self.send_notice(&notice, &answered).await
    }

    async fn last_routine(
        &self,
        conversation_id: Option<&ConversationId>,
    ) -> Result<Option<RoutineId>, CoreError> {
        let Some(id) = conversation_id else {
            return Ok(None);
        };
        Ok(self.store.routine_behind(id.clone(), None).await?)
    }

    /// Tells a notice that was held, unless its person saw it or answered meanwhile.
    async fn tell_waited(self: &Arc<Self>, waited: Waited) -> Result<(), CoreError> {
        let Waited {
            notice,
            person,
            answered,
            since,
            until,
        } = waited;
        if let (Some(id), Some(what)) = (&notice.conversation_id, held_as(&notice)) {
            let ended = self.store.end_wait(person.clone(), id.clone(), what, until);
            ended.await?;
        }
        let seen = notice
            .conversation_id
            .as_ref()
            .is_some_and(|id| self.notices.presence().saw(&person, id, since));
        let settled = match &notice.approval_id {
            Some(id) => !open_requests(self).await?.contains(id),
            None => false,
        };
        if seen || settled {
            return Ok(());
        }
        self.send_ways(&notice, &answered, &To::Only(person)).await
    }

    /// Sends at once what was held for who was at a computer when the server stopped.
    async fn tell_left_waiting(self: &Arc<Self>) -> Result<(), CoreError> {
        for left in self.store.take_waits().await? {
            let person = left.person.clone();
            if let Some(notice) = self.notice_left(left).await? {
                self.send_ways(&notice, &[], &To::Only(person)).await?;
            }
        }
        Ok(())
    }

    /// The notice written as `held_as` again, unless it was a request that no longer waits.
    async fn notice_left(&self, left: LeftWaiting) -> Result<Option<Notice>, CoreError> {
        let Some((word, agent)) = left.what.split_once(' ') else {
            let waiting = self.store.waiting_requests().await?;
            let asked = waiting
                .into_iter()
                .find(|asked| asked.approval.id.as_str() == left.what);
            return match asked {
                Some(asked) => Ok(Some(self.request_notice(asked).await?)),
                None => Ok(None),
            };
        };
        let Ok(agent_id) = agent.parse::<AgentId>() else {
            return Ok(None);
        };
        let kind = match word {
            "failed" => Kind::Failed,
            "routine" => Kind::RoutineFailed,
            _ => Kind::Answered,
        };
        let routine_id = self.last_routine(Some(&left.conversation_id)).await?;
        let mut notice = Notice {
            conversation_id: Some(left.conversation_id),
            about: left.said,
            routine: routine_id.is_some(),
            routine_id,
            ..Notice::of(kind, self.agent_name(&agent_id).await?)
        };
        notice.agent_id = Some(agent_id);
        self.store.mask().hide(&mut notice.about);
        Ok(Some(notice))
    }

    /// The notice of a request that waits.
    async fn request_notice(&self, asked: Asked) -> Result<Notice, CoreError> {
        let who = self.agent_name(&asked.agent_id).await?;
        // One made to sign in on a site says so, and why, in place of what was asked.
        let called = match asked.approval.kind {
            StepKind::Handover => {
                let id = asked.approval.id.clone();
                self.store.called_to_sign_in(id).await?
            }
            _ => None,
        };
        let (kind, about) = match &called {
            Some(_) => (
                Kind::SignInCall,
                asked.approval.reason.clone().unwrap_or_default(),
            ),
            None => (Kind::Request, buttons::asked_for(&asked)),
        };
        let mut notice = Notice {
            about,
            person: called,
            by_hand: asked.approval.kind.by_hand(),
            held: asked.approval.weight == Weight::Hold,
            proof: asked.approval.proof,
            rings: waiting::rings(&asked),
            at_once: waiting::rings(&asked) || waiting::ends_soon(&asked, now()),
            conversation_id: Some(asked.conversation_id),
            approval_id: Some(asked.approval.id),
            change: asked.approval.change,
            ..Notice::of(kind, who)
        };
        self.store.mask().hide(&mut notice.about);
        Ok(notice)
    }

    /// Tells of a thing whose time came: the browsers and the chats of its person, or of
    /// everybody's. `time` is when it was to be told.
    pub(crate) async fn remind(
        self: &Arc<Self>,
        item: &Item,
        time: i64,
        now: i64,
    ) -> Result<(), CoreError> {
        let zone = self.zone_of(item.owner.clone()).await?.0;
        let was_for = item.due_at.unwrap_or(time);
        let when = Timestamp::from_millisecond(was_for).ok();
        let notice = Notice {
            about: item.text.clone(),
            item: Some(Reminded {
                id: item.id.clone(),
                owner: item.owner.clone(),
                when: when.map(|at| at.to_zoned_datetime(zone).datetime()),
                late: now - was_for.min(time) > LATE,
                stamp: stamp_of(item),
                urgent: insisting_medicine(item),
            }),
            ..Notice::of(Kind::Reminder, clean(&item.title))
        };
        self.send_notice(&notice, &[]).await
    }

    /// Tells the browsers of a person that a bot rings for them, and nothing of what about, so
    /// that a locked phone shows nothing of it.
    pub(crate) async fn push_calling(
        self: &Arc<Self>,
        person: PersonId,
        agent_id: &AgentId,
    ) -> Result<(), CoreError> {
        let notice = Notice::of(Kind::Calling, self.agent_name(agent_id).await?);
        let to = To::AllBut(HashSet::new());
        self.push(&notice, false, Some(person), &to, None).await
    }

    /// Only to the phones of the owner, and at once: it asks for an answer while somebody waits.
    async fn push_to_owner(self: &Arc<Self>, kind: Kind, title: &str) -> Result<(), CoreError> {
        let notice = Notice {
            person: Some(PersonId::owner()),
            ..Notice::of(kind, title)
        };
        // A stranger with tickets does not fill the phone.
        if self
            .notices
            .door
            .admit(&notice.place().0, Instant::now())
            .is_err()
        {
            return Ok(());
        }
        let preferences = self.store.notice_preferences().await?;
        if notice.kind.wanted(preferences.push) {
            let to = To::AllBut(HashSet::new());
            self.push(&notice, preferences.with_text, None, &to, None)
                .await?;
        }
        Ok(())
    }

    /// Sends a notice by every way it is wanted by, besides the chats that already got what it
    /// tells. Who is at a computer is given some time to see one about a conversation first.
    async fn send_notice(
        self: &Arc<Self>,
        notice: &Notice,
        answered: &[(NoticeWay, PersonId)],
    ) -> Result<(), CoreError> {
        self.await_read(notice, answered).await?;
        // Only what can be told again from what is kept waits: a restart loses nothing.
        let held_of = notice.conversation_id.as_ref().zip(held_as(notice));
        let held = match held_of {
            Some(_) if !notice.at_once => self.notices.presence().at_computer(Instant::now()),
            _ => HashSet::new(),
        };
        let until = now() + i64::try_from(HELD_FOR.as_millis()).unwrap_or_default();
        for person in &held {
            // Who has it in a chat already is not told again after a restart.
            let there = answered.iter().any(|(_, one)| one == person);
            if let Some((id, what)) = held_of.as_ref().filter(|_| !there) {
                let kept = self
                    .store
                    .hold_wait(person.clone(), (*id).clone(), what.clone(), until);
                kept.await?;
            }
            let waited = Waited {
                notice: notice.clone(),
                person: person.clone(),
                answered: answered.to_vec(),
                since: Instant::now(),
                until,
            };
            let inner = Arc::clone(self);
            self.spawn(async move {
                sleep(HELD_FOR).await;
                inner.notices.happened(Happened::Waited(Box::new(waited)));
            });
        }
        self.send_ways(notice, answered, &To::AllBut(held)).await?;
        self.tell_carer(notice).await
    }

    /// Who takes care of a bot hears of what goes wrong with it even where they may not look:
    /// the name of the bot and what happened, never a word of it nor a way into it. Where they
    /// may look, they hear as anyone who sees it does.
    async fn tell_carer(self: &Arc<Self>, notice: &Notice) -> Result<(), CoreError> {
        let troubled = matches!(
            notice.kind,
            Kind::Failed
                | Kind::RoutineFailed
                | Kind::WatchStopped
                | Kind::AutomationOff
                | Kind::TooOften
                | Kind::GaveUp(_)
                | Kind::OutOfUsual
        );
        let Some(agent) = notice.agent_id.as_ref().filter(|_| troubled) else {
            return Ok(());
        };
        let Some(carer) = self.store.carer(agent.clone()).await? else {
            return Ok(());
        };
        let theirs = notice.person.as_ref() == Some(&carer);
        let sees =
            notice.person.is_none() && !self.hearing(notice, vec![carer.clone()]).await?.is_empty();
        if theirs || sees {
            return Ok(());
        }
        let mut bare = Notice::of(notice.kind, notice.who.clone());
        bare.agent_id = Some(agent.clone());
        bare.person = Some(carer);
        self.send_ways(&bare, &[], &To::AllBut(HashSet::new()))
            .await
    }

    async fn send_ways(
        self: &Arc<Self>,
        notice: &Notice,
        answered: &[(NoticeWay, PersonId)],
        to: &To,
    ) -> Result<(), CoreError> {
        let preferences = self.store.notice_preferences().await?;
        // Of a bot the channels leave out, who asked for everything of it is still told.
        if notice.kind.wanted(preferences.push) || notice.kind.of_a_bot() {
            let kinds = Some(preferences.push);
            self.push(notice, preferences.with_text, None, to, kinds)
                .await?;
        }
        let chats = self.store.chats().await?;
        if chats.is_empty() {
            return Ok(());
        }
        let people = chats.iter().map(|chat| chat.person.clone()).collect();
        let hearing = self.hearing(notice, people).await?;
        let asker = match &notice.conversation_id {
            Some(id) => self.store.conversation_asker(id.clone()).await?,
            None => None,
        };
        let carer = match &notice.agent_id {
            Some(agent) => self.store.carer(agent.clone()).await?,
            None => None,
        };
        for chat in chats {
            let kinds = match chat.way {
                NoticeWay::Push => continue,
                way => preferences.of(way),
            };
            let told = answered
                .iter()
                .any(|(way, person)| *way == chat.way && *person == chat.person);
            if to.takes(&chat.person)
                && !told
                && hearing.contains(&chat.person)
                && (concerns(notice, &chat.person, asker.as_ref())
                    || notice.person.is_none() && carer.as_ref() == Some(&chat.person))
                && self.wanted_by(notice, kinds, &chat.person).await?
                && !self
                    .kept_from(notice, chat.person.clone(), chat.way.as_str())
                    .await?
            {
                self.notify_chat(&chat, notice, preferences.with_text, false)
                    .await?;
            }
        }
        // What is asked where a bot was called is decided there too, and at once.
        if matches!(to, To::AllBut(_))
            && notice.kind == Kind::Request
            && let Some(id) = &notice.conversation_id
        {
            for waiting in self.store.awaiting(id.clone()).await? {
                if let Some(place) = waiting.place {
                    let there = Chat {
                        chat: place,
                        ..waiting.chat
                    };
                    self.notify_chat(&there, notice, preferences.with_text, true)
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Those of `people` who may hear of a notice: what it is about is theirs to see.
    async fn hearing(
        &self,
        notice: &Notice,
        people: Vec<PersonId>,
    ) -> Result<Vec<PersonId>, CoreError> {
        let thing = match (&notice.conversation_id, &notice.routine_id) {
            (Some(id), _) => Named::Conversation(id.clone()),
            (None, Some(id)) => Named::Routine(id.clone()),
            (None, None) => return Ok(people),
        };
        Ok(self.store.seeing(thing, people).await?)
    }

    /// Whether this person is told of a notice by a channel that is told `kinds`: because the
    /// channel takes it, or because they asked for everything of the bot it is of.
    async fn wanted_by(
        &self,
        notice: &Notice,
        kinds: NoticeKinds,
        person: &PersonId,
    ) -> Result<bool, CoreError> {
        if notice.kind.wanted(kinds) {
            return Ok(true);
        }
        if !notice.kind.of_a_bot() {
            return Ok(false);
        }
        let told = self.store.told_in_full(
            person.clone(),
            notice.agent_id.clone(),
            notice.conversation_id.clone(),
            now(),
        );
        Ok(told.await?)
    }

    /// Whether a notice does not go to this person now: they turned off who it is about, or
    /// their quiet hours hold it for later, and then it is counted. A request waiting for their
    /// yes always goes. Every way of telling asks here.
    async fn kept_from(
        &self,
        notice: &Notice,
        person: PersonId,
        way: &'static str,
    ) -> Result<bool, CoreError> {
        let urgent = matches!(
            notice.kind,
            Kind::Request
                | Kind::Standing
                | Kind::SignInCall
                | Kind::AtTheDoor(_)
                | Kind::CopyAsked(_)
                | Kind::AnotherMayPretend
                | Kind::GotIn
                | Kind::OpenThere
                | Kind::AllowAwake
        ) || notice.item.as_ref().is_some_and(|item| item.urgent);
        if urgent {
            return Ok(false);
        }
        // Of who is away, a routine says only what cannot wait.
        if notice.routine && self.store.is_away(person.clone(), now()).await? {
            return Ok(true);
        }
        if notice.kind.of_a_bot() {
            let muted = self.store.is_muted(
                person.clone(),
                notice.agent_id.clone(),
                notice.conversation_id.clone(),
                // A reminder is of an answer, which who wants only what waits turned off.
                matches!(notice.kind, Kind::Answered | Kind::Unread),
                now(),
            );
            if muted.await? {
                return Ok(true);
            }
        }
        if notice.routine {
            let muted = self.store.is_routine_muted(
                person.clone(),
                notice.routine_id.clone(),
                notice.agent_id.clone(),
                notice.conversation_id.clone(),
                now(),
            );
            if muted.await? {
                return Ok(true);
            }
        }
        let Some(until) = self.quiet_of_until(&person, now()).await? else {
            return Ok(false);
        };
        self.store.hold_notice(person, way, until).await?;
        self.rescheduled.notify_one();
        Ok(true)
    }

    /// When the quiet hours of a person that hold at `at` end.
    pub(crate) async fn quiet_of_until(
        &self,
        person: &PersonId,
        at: i64,
    ) -> Result<Option<i64>, CoreError> {
        let time = self.store.person_time(person.clone()).await?;
        let hours = time
            .quiet
            .and_then(|quiet| schedule::quiet_until(&quiet, at));
        // A silence until a day and the hours of quiet: the later end holds.
        Ok(hours.max(time.silent_until.filter(|until| *until > at)))
    }

    /// Tells what quiet hours that ended had held: one notice by each way of each person.
    pub(crate) async fn tell_held(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        for held in self.store.held_due(at).await? {
            // They may have been made longer meanwhile.
            if let Some(until) = self.quiet_of_until(&held.person, at).await? {
                self.store.release_held(held.person, until).await?;
                continue;
            }
            let notice = Notice::of(Kind::Held(held.count), PROGRAM);
            let with_text = self.store.notice_preferences().await?.with_text;
            if held.way == NoticeWay::Push.as_str() {
                let to = To::AllBut(HashSet::new());
                self.push(&notice, with_text, Some(held.person.clone()), &to, None)
                    .await?;
            } else {
                let chats = self.store.chats().await?;
                let theirs = chats
                    .iter()
                    .find(|chat| chat.person == held.person && chat.way.as_str() == held.way);
                if let Some(chat) = theirs {
                    self.notify_chat(chat, &notice, with_text, false).await?;
                }
            }
            self.store.told_held(held).await?;
        }
        Ok(())
    }

    /// The language the person last asked to be told in, by a device of theirs.
    pub(crate) async fn language_of(&self, person: PersonId) -> Result<Language, CoreError> {
        let subscriptions = self.store.subscriptions(0, Some(person)).await?;
        Ok(subscriptions
            .first()
            .map_or(Language::Pt, |(_, one)| one.language))
    }

    async fn agent_name(&self, id: &AgentId) -> Result<String, CoreError> {
        let agents = self.store.agents().await?;
        let agent = agents.into_iter().find(|agent| agent.id == *id);
        Ok(agent.map(|agent| agent.profile.name).unwrap_or_default())
    }

    /// Sends to every browser that subscribed, without waiting for the services. `only` is the
    /// person it is for, when it is not told by what the notice is about, and `kinds` what the
    /// browsers are told of, absent for what goes whatever they are told of.
    async fn push(
        self: &Arc<Self>,
        notice: &Notice,
        with_text: bool,
        only: Option<PersonId>,
        to: &To,
        kinds: Option<NoticeKinds>,
    ) -> Result<(), CoreError> {
        let of = only
            .or_else(|| notice.person.clone())
            .or_else(|| notice.item.as_ref().and_then(|item| item.owner.clone()));
        let subscriptions = self.store.subscriptions(now() - IDLE_END, of).await?;
        if subscriptions.is_empty() {
            return Ok(());
        }
        let people = subscriptions.iter().map(|(person, _)| person.clone());
        let hearing = self.hearing(notice, people.collect()).await?;
        let key = Arc::new(self.push_identity().await?);
        let mut quiet = HashMap::new();
        let mut lifted = HashMap::new();
        let request =
            notice.approval_id.is_some() && matches!(notice.kind, Kind::Request | Kind::SignInCall);
        for (person, subscription) in subscriptions {
            if !hearing.contains(&person) || !to.takes(&person) {
                continue;
            }
            // Counted once for a person, however many browsers they have.
            let held = match quiet.get(&person) {
                Some(held) => *held,
                None => {
                    let held = match kinds {
                        Some(kinds) if !self.wanted_by(notice, kinds, &person).await? => true,
                        _ => self.kept_from(notice, person.clone(), "push").await?,
                    };
                    quiet.insert(person.clone(), held);
                    held
                }
            };
            if held {
                continue;
            }
            if request && !lifted.contains_key(&person) {
                let now = self.lift(&person, notice.rings).await?;
                lifted.insert(person.clone(), now);
            }
            let mut shown = showing(notice, with_text, subscription.language);
            // What counts on the icon: an answer not read is one thing that waits for the person.
            if matches!(
                notice.kind,
                Kind::Answered | Kind::Failed | Kind::RoutineFailed
            ) {
                shown["waits"] = 1.into();
            }
            if !request && let Some(id) = &notice.conversation_id {
                self.notices.presence().told(&person, id);
            }
            let (payload, group) = match lifted.get(&person) {
                Some(lifted) => lifted.payload(shown, words::of(subscription.language)),
                None => (shown.to_string(), None),
            };
            let tag = group.map_or_else(|| notice.place().0, str::to_owned);
            let lasting = match notice.kind {
                Kind::Request | Kind::SignInCall => self.approval_lifetime,
                Kind::AtTheDoor(waits) | Kind::CopyAsked(waits) => waits,
                _ => LASTING,
            };
            self.send_push(&key, subscription, payload, &tag, lasting);
        }
        Ok(())
    }

    /// Wakes the app of one phone that is closed, through what delivers its notices: it then
    /// opens its link and hears what is asked of it. Nothing is shown, and the message is dropped
    /// when the phone does not take it within `lasting`.
    pub(crate) async fn wake_phone(
        self: &Arc<Self>,
        person: &PersonId,
        phone: &BrowserId,
        lasting: Duration,
    ) -> Result<(), CoreError> {
        let subscriptions = self.store.subscriptions(0, Some(person.clone())).await?;
        let Some((_, subscription)) = subscriptions
            .into_iter()
            .find(|(_, one)| one.browser_id == *phone)
        else {
            return Ok(());
        };
        let key = self.push_identity().await?;
        let payload = serde_json::json!({"title": "anarchy", "tag": PHONE_TAG}).to_string();
        self.push_one(&key, subscription, &payload, &topic(PHONE_TAG), lasting)
            .await;
        Ok(())
    }

    async fn push_one(
        &self,
        key: &VapidKey,
        subscription: PushSubscription,
        payload: &str,
        topic: &str,
        lasting: Duration,
    ) -> Option<Delivery> {
        let PushSubscription {
            endpoint,
            p256dh,
            auth,
            ..
        } = subscription;
        let extra = self.notices.push_service.as_deref();
        // What is not of a browser was taken as an app's, and is asked only out on the web.
        let (to, http) = match Subscription::new(&endpoint, &p256dh, &auth, extra) {
            Ok(to) => (to, &self.notices.http),
            Err(_) => match Subscription::of_app(&endpoint, &p256dh, &auth) {
                Ok(to) => (to, &self.notices.public_only),
                Err(_) => return None,
            },
        };
        let message = PushMessage {
            payload: payload.as_bytes(),
            topic,
            lasting,
        };
        let sent = match http.push(key, &to, message).await {
            Ok(sent) => sent,
            Err(error) => {
                log("could not send a push message", &error);
                return None;
            }
        };
        // One the service could not take now is not tried again: the next one tells it.
        if matches!(sent, Delivery::Gone)
            && let Err(error) = self.store.forget_endpoint(endpoint).await
        {
            log("could not forget a subscription that is gone", &error);
        }
        Some(sent)
    }

    /// The key of this server, made at its first use, and again when the vault that sealed it is
    /// gone.
    async fn push_identity(&self) -> Result<VapidKey, CoreError> {
        let vault = self.accounts.vault()?;
        let read = |sealed: &Sealed| {
            let kept = vault.unseal(PUSH_KEY_ID, sealed)?;
            VapidKey::read(kept.expose()).map_err(|_| CoreError::Crypto)
        };
        let kept = self.store.push_key().await?;
        if let Some(key) = kept.as_ref().and_then(|sealed| read(sealed).ok()) {
            return Ok(key);
        }
        let made = VapidKey::generate().map_err(|_| CoreError::Crypto)?;
        let made = vault.seal(PUSH_KEY_ID, &Secret::new(made.to_string()))?;
        read(&self.store.keep_push_key(made, kept).await?)
    }
}

/// Whether a notice is for a person who has a chat: the owner hears of everything they see, and anyone else only of their own things and of what they asked.
fn concerns(notice: &Notice, person: &PersonId, asker: Option<&PersonId>) -> bool {
    if let Some(of) = &notice.person {
        return of == person;
    }
    if let Some(item) = &notice.item {
        return item.owner.as_ref().is_none_or(|owner| owner == person);
    }
    let asked = matches!(notice.kind, Kind::Request | Kind::Answered | Kind::Failed);
    *person == PersonId::owner() || (asked && asker == Some(person))
}

/// What the browser shows: who, what happened and, when wanted, how it begins.
fn showing(notice: &Notice, with_text: bool, language: Language) -> Value {
    let (tag, url) = notice.place();
    let body = body(notice, with_text, words::of(language));
    waiting::told(&notice.who, &body, &tag, &url)
}

/// What happened and, only when the person turned it on, how what was said begins.
fn body(notice: &Notice, with_text: bool, words: &words::Words) -> String {
    // Our own words, which say nothing of what was said: they go whether or not text does.
    if notice.proof {
        return words.proof.to_owned();
    }
    let happened = match notice.kind {
        Kind::Request => words.request,
        Kind::SignInCall => words.call.needed,
        Kind::Answered => words.answered,
        Kind::Failed => words.failed,
        Kind::RoutineFailed => words.routine_failed,
        Kind::WatchStopped => words.watch_stopped,
        Kind::AutomationOff => words.automation_off,
        Kind::TooOften => words.too_often,
        Kind::NoAccess => words.no_access,
        Kind::NotSent => words.not_sent,
        Kind::VisitorWaits => words.visitor_waits,
        Kind::SignInEnded => words.sign_in_ended,
        Kind::OpenThere => words.open_there,
        Kind::AllowAwake => words.allow_awake,
        Kind::ToldApart => words.told_apart,
        Kind::StandAsked => words.stand_asked,
        Kind::Standing => words.standing,
        Kind::PersonLeaving => words.person_leaving,
        Kind::Flow(news) => words.flow[news as usize],
        Kind::GaveUp(failure) => words.gave_up_over(failure),
        Kind::Away => words.away,
        Kind::Leaving(count) => {
            let said = words.leaving[usize::from(count != 1)];
            return format!("{count} {said}");
        }
        Kind::CertificateEnding(days) => words.certificate_ending[usize::from(days <= 7)],
        Kind::NearLimit => words.near_limit,
        Kind::LimitReached => words.limit_reached,
        Kind::AsksToJoin => words.asks_to_join,
        Kind::CameIn => words.came_in,
        Kind::HandedIn => words.handed_in,
        Kind::PersonAtLimit => words.person_at_limit,
        Kind::DiskFilling => words.disk_filling,
        Kind::CareStuck => words.care_stuck,
        Kind::UpdateWaiting => words.update_waiting,
        Kind::MemoryFilling(most) => words.memory_filling[most as usize],
        Kind::ToolKept => words.tool_kept,
        Kind::CopiesAgreed(kept_here) => words.copies_agreed[usize::from(kept_here)],
        Kind::AnswerReported => words.answer_reported,
        Kind::CameBack { from, to, why } => {
            let [out, back] = words.away_from_to;
            let (from, to) = (from.strftime(words.time), to.strftime(words.time));
            return format!("{out} {from} {back} {to}. {}", words.why_out[why as usize]);
        }
        Kind::Reminder => words.reminder,
        Kind::Calling => words.calling,
        Kind::AnotherMayPretend => words.another_may_pretend,
        Kind::AtTheDoor(_) => words.at_the_door,
        Kind::CopyAsked(_) => words.copy_asked,
        Kind::GotIn => words.got_in,
        Kind::OutOfUsual => words.out_of_usual,
        Kind::Held(count) => return words.held_back(count),
        Kind::Trial => words.trial,
        Kind::Unread => words.unread,
        // The sum is always told; what was bought and where, only with the text.
        Kind::Paid => {
            let told = notice.about.as_str();
            return match told.split_once('\n') {
                Some((sum, _)) if !with_text => sum.to_owned(),
                _ => told.to_owned(),
            };
        }
    };
    let happened = match notice
        .item
        .as_ref()
        .and_then(|item| Some((item.when?, item.late)))
    {
        Some((when, late)) => {
            let joined = if late { words.was_due } else { "" };
            let at = when.strftime(words.time);
            format!("{happened}\n{joined}{at}")
        }
        None => happened.to_owned(),
    };
    let about = notice.about_in(words);
    let snippet = snippet(&about);
    if with_text && !snippet.is_empty() {
        format!("{happened}\n{snippet}")
    } else {
        happened
    }
}

fn snippet(text: &str) -> String {
    let text = clean(text.trim());
    match text.char_indices().nth(SNIPPET) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.into_owned(),
    }
}

/// What a turn made the spending of the month go past, the furthest first.
fn reached(before: f64, after: f64, limit: f64) -> Option<Kind> {
    let passed = |mark: f64| before < mark && after >= mark;
    if passed(limit) {
        Some(Kind::LimitReached)
    } else {
        passed(limit * NEAR_LIMIT).then_some(Kind::NearLimit)
    }
}

/// The same for every notice with the tag, so that a later one replaces an earlier that is still
/// on its way.
fn topic(tag: &str) -> String {
    hex(&Sha256::digest(tag.as_bytes())[..16])
}

impl Core {
    /// Notes what a visible tab of a person shows, by any number that tells it from the others,
    /// and whether somebody touched it: `here` is absent when the tab does not say. Nothing is
    /// sent about what the owner shows meanwhile. Without a conversation, the tab shows none.
    pub fn watching(
        &self,
        viewer: u64,
        person: &PersonId,
        conversation_id: Option<ConversationId>,
        here: Option<bool>,
    ) {
        let now = Instant::now();
        let seen =
            self.inner
                .notices
                .presence()
                .watching(viewer, person, conversation_id, here, now);
        for conversation_id in seen {
            self.inner.seen(person.clone(), conversation_id, viewer);
        }
    }

    /// A tab that left shows nothing and has nobody at it.
    pub fn left(&self, viewer: u64) {
        let left = self.inner.notices.presence().left(viewer, Instant::now());
        if let Some((person, conversation_id)) = left {
            self.inner.seen(person, conversation_id, viewer);
        }
    }

    /// How the notices stand, for one browser and its person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used, or there is no vault to keep the key.
    pub async fn notices(
        &self,
        browser: &BrowserId,
        person: &PersonId,
    ) -> Result<NoticeStatus, CoreError> {
        let inner = &self.inner;
        let key = inner.push_identity().await?;
        let subscriptions = inner.store.subscriptions(now() - IDLE_END, None);
        let (preferences, subscriptions) =
            tokio::try_join!(inner.store.notice_preferences(), subscriptions)?;
        let chats = inner.chat_statuses(person).await?;
        Ok(NoticeStatus {
            preferences,
            push_key: key.public_key(),
            subscribed: subscriptions
                .iter()
                .any(|(_, one)| one.browser_id == *browser),
            telegram: chats.telegram,
            telegram_link: chats.telegram_link,
            whatsapp: chats.whatsapp,
            slack: chats.slack,
            discord: chats.discord,
        })
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_kinds(
        &self,
        way: NoticeWay,
        kinds: NoticeKinds,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.set_notice_kinds(way, kinds).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_text(&self, with_text: bool) -> Result<(), CoreError> {
        Ok(self.inner.store.set_notice_text(with_text).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_remind_unread(&self, remind: bool) -> Result<(), CoreError> {
        Ok(self.inner.store.set_remind_unread(remind).await?)
    }

    /// Tells a browser from now on. The address has to be of the push service of a browser, and
    /// the subscription ends with the session.
    ///
    /// # Errors
    ///
    /// Fails when it is not the subscription of a browser.
    pub async fn subscribe(&self, subscription: PushSubscription) -> Result<(), CoreError> {
        let extra = self.inner.notices.push_service.as_deref();
        let PushSubscription {
            endpoint,
            p256dh,
            auth,
            ..
        } = &subscription;
        Subscription::new(endpoint, p256dh, auth, extra)
            .map_err(|_| CoreError::Invalid("this is not the subscription of a browser"))?;
        Ok(self.inner.store.subscribe(subscription, now()).await?)
    }

    /// Tells an app from now on, through whatever delivers to its phone.
    ///
    /// # Errors
    ///
    /// Fails when the address is not a public one, or the keys are not of a subscription.
    pub async fn subscribe_app(&self, subscription: PushSubscription) -> Result<(), CoreError> {
        let PushSubscription {
            endpoint,
            p256dh,
            auth,
            ..
        } = &subscription;
        Subscription::of_app(endpoint, p256dh, auth)
            .map_err(|_| CoreError::Invalid("this is not a subscription of an app"))?;
        Ok(self.inner.store.subscribe(subscription, now()).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unsubscribe(&self, browser: BrowserId) -> Result<(), CoreError> {
        Ok(self.inner.store.unsubscribe(browser).await?)
    }
}

/// Which requests are still open, to tell them from buttons that outlived theirs.
async fn open_requests(inner: &Inner) -> Result<HashSet<ApprovalId>, CoreError> {
    let waiting = inner.store.waiting_requests().await?;
    Ok(waiting.into_iter().map(|one| one.approval.id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(notice: &Notice, with_text: bool, language: Language) -> String {
        showing(notice, with_text, language).to_string()
    }

    fn notice(kind: Kind, about: &str) -> Notice {
        Notice {
            conversation_id: Some(ConversationId::random()),
            about: about.to_owned(),
            ..Notice::of(kind, "Nina")
        }
    }

    #[test]
    fn a_notice_carries_no_text_unless_turned_on() {
        let secret = "a senha é 1234";
        for kind in [
            Kind::Request,
            Kind::Answered,
            Kind::Failed,
            Kind::RoutineFailed,
        ] {
            let notice = notice(kind, secret);

            assert!(!payload(&notice, false, Language::Pt).contains("senha"));
            assert!(payload(&notice, true, Language::Pt).contains(secret));
        }
    }

    #[test]
    fn a_call_for_a_proof_leads_to_the_browser_and_says_what_to_do() {
        let mut notice = notice(Kind::Request, "what the bot wrote");
        notice.proof = true;

        let said = payload(&notice, false, Language::Pt);

        assert!(said.contains("Marque a caixa"), "{said}");
        assert!(said.contains("#/navegador/"), "{said}");
    }

    #[test]
    fn someone_at_the_door_is_told_with_the_question_of_the_screen_and_no_more() {
        let notice = Notice::of(Kind::AtTheDoor(Duration::from_secs(300)), PROGRAM);

        let said = payload(&notice, true, Language::Pt);

        assert_eq!(
            said,
            serde_json::json!({
                "title": PROGRAM, "body": "É você entrando?", "tag": "door", "url": "#/",
            })
            .to_string()
        );
    }

    #[test]
    fn a_backup_asked_for_is_told_with_the_computer_that_asks_and_opens_the_screen() {
        let notice = Notice::of(Kind::CopyAsked(Duration::from_secs(600)), "Casa");

        let said = payload(&notice, true, Language::Pt);

        assert_eq!(
            said,
            serde_json::json!({
                "title": "Casa",
                "body": "Pede o backup guardado aqui. Confirme somente se o pedido é seu.",
                "tag": "copy-asked",
                "url": "#/",
            })
            .to_string()
        );
    }

    #[test]
    fn a_pretender_is_told_with_what_to_do_and_no_choice_hides_it() {
        let notice = Notice::of(Kind::AnotherMayPretend, PROGRAM);
        let nothing = NoticeKinds {
            requests: false,
            answers: false,
            routines: false,
            limit: false,
            reminders: false,
        };

        assert!(notice.kind.wanted(nothing));
        let said = payload(&notice, false, Language::Pt);
        assert!(said.contains("De fora"), "{said}");
        assert!(said.contains("#/configuracoes/lugar"), "{said}");
    }

    // Catches a notice about one thing of the server that only opens the way in of the settings.
    #[test]
    fn a_notice_of_the_server_opens_the_card_it_is_about() {
        for (kind, card) in [
            (Kind::DiskFilling, "espaco"),
            (Kind::CareStuck, "sozinho"),
            (Kind::UpdateWaiting, "programa"),
            (Kind::ToolKept, "ferramentas"),
            (Kind::AnswerReported, "denuncias"),
        ] {
            let said = payload(&Notice::of(kind, PROGRAM), false, Language::Pt);

            assert!(
                said.contains(&format!("#/configuracoes/{card}\"")),
                "{said}"
            );
        }
    }

    #[test]
    fn only_the_beginning_goes_and_nothing_hides_in_it() {
        let long = format!("\u{202E}{}", "a".repeat(SNIPPET + 50));

        let snippet = snippet(&long);

        assert_eq!(snippet, format!("{}…", "a".repeat(SNIPPET)));
    }

    #[test]
    fn a_topic_is_short_and_the_same_for_a_conversation() {
        let id = ConversationId::random().to_string();

        assert_eq!(topic(&id), topic(&id));
        assert_ne!(topic(&id), topic("routines"));
        assert_eq!(topic(&id).len(), 32);
    }

    #[test]
    fn each_mark_of_the_limit_is_told_once() {
        assert_eq!(reached(1.0, 7.9, 10.0), None);
        assert_eq!(reached(7.9, 8.0, 10.0), Some(Kind::NearLimit));
        assert_eq!(reached(8.0, 9.9, 10.0), None);
        assert_eq!(reached(1.0, 10.0, 10.0), Some(Kind::LimitReached));
        assert_eq!(reached(10.0, 12.0, 10.0), None);
        assert_eq!(reached(1.0, 99.0, f64::INFINITY), None);
    }
}
