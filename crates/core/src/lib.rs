//! Decides who answers, runs the turns and tells what happens. It knows nothing about HTTP.

mod access;
mod account_entry;
mod accounts;
mod acp_tools;
mod adjusting;
mod agent_browser;
mod alarms;
mod all_paused;
mod answer_reports;
mod apart;
mod apart_answers;
mod approvals;
mod apps;
mod arranging;
mod asked_often;
mod assemble;
mod assistant;
mod attachments;
mod automations;
mod backgrounds;
mod bin;
mod bot_prep;
mod botfile;
mod browsers;
mod calendar;
mod calls;
mod cards;
mod care;
mod carers;
mod catalogue;
mod central;
mod changes;
mod cheap;
mod checks;
mod choose;
mod connectors;
mod contacts;
mod conversation_tools;
mod conversations;
mod conversing;
mod covering;
mod day;
mod deeds;
mod defaults;
mod delivery_proof;
mod departing;
mod documents;
mod driving;
mod effort;
mod elsewhere;
mod engines;
mod entry_record;
mod error;
mod event;
mod explaining;
mod extension;
mod extras;
mod faces;
mod family_note;
mod favourites;
mod flows;
mod folders;
mod gate;
mod general;
mod google;
mod group_pages;
mod groups;
mod help;
mod hiding;
mod history;
mod hostinger;
mod import;
mod in_day;
mod included;
mod items;
mod kept_servers;
mod keyed;
mod later;
mod learning;
mod leaves;
mod leaving;
mod limit;
mod limits;
mod link_password;
mod linking;
mod list_folders;
mod listening;
mod live_pages;
mod local_ai;
mod local_programs;
mod locating;
mod logins;
mod long;
mod long_results;
mod mail;
mod making;
mod meetings;
mod memory;
mod mending;
mod mention;
mod model_changes;
mod models;
mod next_ask;
mod notes;
mod notices;
mod noticing;
mod noting;
mod number;
mod offered;
mod offering;
mod outside_vaults;
mod own_browser;
mod own_data;
mod patience;
mod pay_alone;
mod people;
mod performance;
mod phone_notices;
mod pictures;
mod pins;
mod planning;
mod policy;
mod preparing;
mod prices;
mod program_help;
mod projects;
mod prompt;
mod proofs;
mod proposing;
mod providers;
mod queue;
mod quotas;
mod reading;
mod ready_ais;
mod ready_bots;
mod ready_services;
mod ready_teams;
pub mod recall;
mod recipes;
mod registrations;
mod repeating;
mod reports;
mod resting;
mod rounds;
mod routines;
mod second_look;
mod secrets;
mod seen;
mod sending_on;
mod server_state;
mod service_offers;
mod sharing;
mod shelf;
mod shortcuts;
mod signed_in;
mod signin;
mod site_desk;
mod site_icons;
mod sites;
mod sized;
mod skill_tidying;
mod skills;
mod sources;
mod spent;
mod splitting;
mod stand_ins;
mod steering;
mod steps;
mod stranger;
mod subject_notes;
mod sure_forms;
mod tables;
mod team;
mod teams;
mod teamwork;
mod tells;
mod tidying;
mod together;
mod toolbox;
mod transcript;
mod trials;
mod triggers;
mod trusting;
mod turn;
mod turn_asked;
mod unkept;
mod uploads;
mod usual;
mod vault;
mod video_words;
mod visiting;
mod voice;
mod votes;
mod waiting;
mod warm;
mod watches;
mod who_waits;
mod why;
mod why_not;
mod writing;

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::{Path, PathBuf},
    sync::{
        self, Arc, OnceLock,
        atomic::{AtomicBool, AtomicI64, AtomicUsize},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_platform::files;
use anarchy_store::{
    Agent, AgentId, Answer, ApprovalId, Askers, Attachment, Call, Chosen, Conversation,
    ConversationId, ConversationSummary, DEEPEST, Engine, LONGEST_TITLE, Meeting, MessageId,
    NewMessage, NoticeWay, Page, PersonId, PersonName, Picked, Profile, Project, ProjectId, Quote,
    Sent, Sight, Store, StoreError, TurnId, Why, model_of, title_of as title,
};
use anarchy_tools::{
    DISCORD_API, Fetcher, Http, SLACK_API, TELEGRAM_API, WHATSAPP_API, text::is_hidden,
};
use tokio::{
    sync::{Mutex, Notify, broadcast, oneshot, watch},
    task::JoinHandle,
};
use tokio_util::{
    sync::{CancellationToken, DropGuard},
    task::TaskTracker,
};

pub use account_entry::{AccountEntry, EntryFailure, EntryStep};
pub use accounts::AccountStatus;
pub use acp_tools::{
    AddedTool, InstallFailure, InstallStep, Installation, ToolOffer, ToolTrial, ToolsStatus,
};
pub use adjusting::{Card, CardEnd, Deed, House, HouseState, Look, Setting};
pub use agent_browser::{Browsing, bot_of_profile};
pub use alarms::{Alarm, AlarmAnswer, AlarmAsk, AlarmAsked, AlarmProblem, PHONE_APP};
pub use anarchy_browser::{Ask, Ending, Tab, Wanted};
pub use anarchy_engine::ModelOffer;
pub use anarchy_store::{CareAlone, Looking, MapNote, Pace};
pub use anarchy_tools::{
    Balance, ByKey, CatalogueModel, KeyedProblem, KeyedRead, LinkCard, ServiceProblem,
};
pub use anarchy_voice::{
    ClientError, Failure, HEARD_RATE, Language as SpokenLanguage, SAMPLE_RATE, Speech,
    State as VoiceState, Status as VoiceStatus,
};
pub use apart::Aside;
pub use apps::AskedForApp;
pub use assistant::{NewAssistant, NewBot};
pub use attachments::{LARGEST_FILE, Upload};
pub use backgrounds::MOST_PHOTO;
pub use bot_prep::{Learnt, Question, Studied, StudyText};
pub use botfile::{BotSource, FileProblem, Warnings};
pub use browsers::Who;
pub use calendar::{
    Agenda, Busy, CalendarEvent, CalendarSummary, EventInput, FreeBusyChoices, Guest, NewCalendar,
};
pub use calls::{
    CallControl, CallEnd, CallGuest, CallNews, CallState, CallTimes, Caller, Ongoing, Phone,
    Ringing, Spoken,
};
pub use care::{Change, Heir, Retiring};
pub use catalogue::{StoreChanges, StoreList, StoreListing};
pub use central::{Answering, Asking, CentralEntry, EntryOffers};
pub use changes::{Changes, DiffLine, FileChange, LineKind};
pub use choose::choose;
pub use contacts::MuteSpan;
pub use defaults::{Account, BotDefaults, BotWays, FileUse, Followers, Way, Ways};
pub use elsewhere::{CopiesState, CopyPlace, SendCopies, copy_address};
pub use engines::{AccountFolders, Programs};
pub use error::CoreError;
pub use event::{Activity, ActivityState, Event};
pub use extension::Shared;
pub use extras::Installed;
pub use faces::MOST_FACE;
pub use flows::each::{ItemSource, ListPace, SourceTable, Sources};
pub use flows::form::{
    Closed, Filled, FormShown, LARGEST_PICTURE, LONGEST_LONG, LONGEST_NUMBER, LONGEST_SHORT,
    MOST_PICTURES, OpenForm, Submitted, Wrong,
};
pub use google::{GoogleAccount, GoogleApps, GooglePlaces, MicrosoftPlaces};
pub use in_day::ToolState;
pub use included::Included;
pub use items::{ItemInput, forget_sealed};
pub use learning::LearnedSkill;
pub use leaves::{ShownCode, Waiting};
pub use limit::Limit;
pub use linking::{Changer, LinkOutcome};
pub use listening::{ListenKind, Listened, ListenedGroup};
pub use live_pages::Visit;
pub use local_ai::LocalAi;
pub use long::Offer;
pub use mail::{
    Contact, DraftInput, MailAccountSummary, MailFile, MailFolder, MailFolders, MailHead, MailList,
    MailMessage, NewMailAccount, RuleInput, RuleShown,
};
pub use models::{Models, Offers};
pub use notes::NotesFolder;
pub use notices::{
    BotStatus, ChatWait, LinkFailure, LinkStatus, Most, NoticeStatus, NumberProblem, NumberState,
    TieFailure, Trial, TrialWhy, WhatsappStatus, WhyNotice, WhyOut,
};
pub use offered::{Offered, OfferedSkill};
pub use offering::{Counted, Number, OfferingState};
pub use own_browser::{BROWSER_RELEASES, BrowserState};
pub use own_data::OwnData;
pub use patience::{Patience, Retries, Summaries};
pub use pay_alone::{PayChoice, PutPayAlone};
pub use people::{Opened, Several};
pub use performance::{Advice, BotPerformance, Performance};
pub use pictures::picture_type;
pub use providers::ProviderProblem;
pub use quotas::{AccountLimit, LimitState, WindowLimit};
pub use reading::{MissedKind, MissedLine};
pub use ready_ais::{READY_AIS, ReadyAi, ready_ai};
pub use ready_bots::{READY_BOTS, ReadyBot, Shelf};
pub use ready_services::{READY_SERVICES, ReadyRead, ReadyService};
pub use ready_teams::{READY_TEAMS, ReadyTeam, TeamBot};
pub use registrations::{Provider, Registering, RegistrationStatus};
pub use routines::{
    Proof,
    agenda::{RoutineAgenda, RoutineDay, RoutineEntry, RoutineEntryKind, Span},
};
pub use sharing::{Accepted, Along, BotDownload, BotsRead, ShownBot, ShownSkill, ShownTask};
pub use shelf::{
    ApprovalView, BoardPicture, BoardPiece, BoardPieceKind, BoardTone, BoardView, CellSaved,
    CellView, Content, Hand, Merge, Present, SheetView, ShownLink, Slide, SlideLine, SlidePicture,
    SlidesView, TextView,
    cloud::{CloudFile, CloudFiles, PictureMaker},
};
pub use signed_in::SignedSite;
pub use signin::{
    CLIENT_PATH, Holder, RETURN_PATH, Returned, SignInStep, TypedClient, client_document,
};
pub use site_desk::{DeskPlan, Heard, LONGEST_SAID, Window};
pub use sites::{Brought, CertificateProblem, Kept, PutCertificate, PutPassword};
pub use skill_tidying::{JoinedText, SkillVerdict};
pub use skills::import::{FoundSkill, ImportProblem};
pub use skills::proof::{ProofCost, Proved};
pub use teams::{TeamMember, TeamRequest};
pub use tells::{TellOf, Telling};
pub use transcript::Transcript;
pub use trusting::AppTool;
pub use uploads::{DEFAULT_LARGEST, Piece, Received, Sending};
pub use vault::{Secret, Vault, hex};
pub use warm::Ahead;
pub use why_not::WhyNot;
pub use writing::{FilledForm, Make};

use accounts::Accounts;
use acp_tools::AcpTools;
use attachments::Files;
use browsers::IDLE_END;
use changes::Tracking;
use connectors::Connectors;
use engines::{Engines, ToolsRun};
use notices::{ChatApis, Notices};

/// Events a watcher may leave unread before it loses the oldest and has to read everything again.
const EVENT_QUEUE: usize = 4096;

const LONGEST_NAME: usize = 40;
/// What a routine or a step of a flow says to do.
const LONGEST_TASK: usize = 20_000;
const LONGEST_ROLE: usize = 80;
const LONGEST_INSTRUCTIONS: usize = 20_000;
/// A model of a service is named with the service before it.
const LONGEST_MODEL: usize = 150;
const LONGEST_MESSAGE: usize = 200_000;
const MOST_USD: f64 = 1e9;

#[derive(Debug, Clone)]
pub struct Settings {
    pub programs: Programs,
    /// Where what is known of the changes is kept. It must exist.
    pub data: PathBuf,
    /// Where the attached files are kept.
    pub files: PathBuf,
    /// The folder of the assistant of a person, made when the assistant is.
    pub assistant: PathBuf,
    /// Turns running together, in all conversations, while the person picks no other number. Each
    /// one may hold a process of its own.
    pub turns_at_once: usize,
    /// A folder of its own for Codex, so that the settings of the person do not apply.
    pub codex_home: PathBuf,
    /// Where the first account of Claude Code keeps things, instead of where it does by itself.
    pub claude_home: Option<PathBuf>,
    /// Where the accounts added by the person keep their things.
    pub accounts: AccountFolders,
    /// What the command shown for signing in begins with, when the tools run somewhere else.
    pub sign_in_with: Option<String>,
    /// The tools work with API keys alone, and signing in to them is not offered.
    pub keys_only: bool,
    /// The AI account the server was started with.
    pub included: Option<Included>,
    /// Claude Code is told of the tools seldom used only when it looks for them.
    pub search_tools: bool,
    /// When a tool is started before anyone asked for it.
    pub ahead: Ahead,
    /// How long a turn waits, with its process alive, for the person to answer a request.
    pub approval_wait: Duration,
    /// How long a request can be answered.
    pub approval_lifetime: Duration,
    /// How long an e-mail that was sent waits, so that it can still be stopped.
    pub mail_hold: Duration,
    /// How long a sign-in code sent by e-mail is waited for before the person is called.
    pub code_wait: Duration,
    /// How long a phone has to say that it did what it was asked about its alarms.
    pub alarm_wait: Duration,
    /// How long the person has to come back from signing in to a connector.
    pub sign_in_lasts: Duration,
    /// A list of the tools of a connector older than this is asked for again.
    pub connector_stale_after: Duration,
    /// How long the last list of a connector that stopped answering goes on being offered.
    pub connector_kept_for: Duration,
    /// How long an engine may say nothing before it is ended.
    pub patience: Patience,
    /// How a service that is down is tried again.
    pub retries: Retries,
    /// When a quiet conversation is summarized.
    pub summaries: Summaries,
    /// How long a tool has to say what its account may still use.
    pub limits_answer_within: Duration,
    /// An account is not asked for its limits again before this.
    pub limits_asked_every: Duration,
    /// Where the Telegram bot API is asked. Another only to test with.
    pub telegram_api: String,
    /// Where Hostinger answers. Only a test takes another.
    pub hostinger_api: String,
    /// The list of programs a task may lack. Only a test takes another.
    pub extras: String,
    /// Where the WhatsApp Cloud API is asked. Another only to test with.
    pub whatsapp_api: String,
    /// Where the Slack API is asked. Another only to test with.
    pub slack_api: String,
    /// Where the Discord API is asked. Another only to test with.
    pub discord_api: String,
    /// Where the programs of the password vaults are, instead of bringing them, to test with.
    pub vault_programs: Option<PathBuf>,
    /// A file that says where the e-mail and calendar servers of any address are, instead of
    /// looking for them, to test with.
    pub found_servers: Option<PathBuf>,
    /// Where Google is. Another only to test with.
    pub google: GooglePlaces,
    /// Where Microsoft is. Another only to test with.
    pub microsoft: MicrosoftPlaces,
    /// Our one registration at each provider, where this server may be of an account.
    pub central: Option<Arc<dyn CentralEntry>>,
    /// Where people open the screen, when the server has an address, for what a chat sends
    /// there.
    pub address: Option<String>,
    /// An origin taken for a push service besides those of the browsers, to test with.
    pub push_service: Option<String>,
    pub browsing: Browsing,
    /// The voice program. Without it, nothing is heard nor spoken.
    pub voice: Option<PathBuf>,
    /// Where the other tools are installed.
    pub tools: PathBuf,
    /// Starts the other tools as the user of the agents, where the server runs as another.
    pub tool_runner: Option<PathBuf>,
    /// The program that carries our tools to the other ones: this one, when it is the server.
    pub tool_bridge: Option<PathBuf>,
    /// Where the files of the other tools are asked for. Another than the makers only to test with.
    pub tool_site: Option<String>,
    /// Where the services of models known by themselves are asked for. Another than theirs only
    /// to test with.
    pub ai_site: Option<String>,
    /// How long a person has to sign an account in from the app.
    pub entry_time: Duration,
    pub call_times: CallTimes,
    /// The server is reached from the web, so the addresses people type may only be of the web.
    pub public_only: bool,
    /// An origin of this machine taken for a page of the web, to test waiting for one with.
    pub watched_origin: Option<String>,
    /// An origin of this machine taken for a service read by its key, to test with.
    pub keyed_origin: Option<String>,
    /// An address of this machine taken for every service of the store, to test linking one.
    pub store_address: Option<String>,
    /// The server runs on the person's own computer, where programs of theirs may be added.
    pub programs_here: bool,
    /// The programs of AI looked for on this machine, by name and address. Others only to test.
    pub local_ai: Vec<(String, String)>,
}

/// Where the attached files are kept when no other folder is given, inside the data folder.
#[must_use]
pub fn files_in(data: &Path) -> PathBuf {
    data.join("files")
}

impl Settings {
    /// With the times the product works with.
    #[must_use]
    pub fn new(programs: Programs, data: PathBuf, turns_at_once: usize) -> Self {
        Self {
            programs,
            turns_at_once,
            codex_home: data.join("codex"),
            claude_home: None,
            accounts: AccountFolders {
                path: data.join("accounts"),
                owned: true,
            },
            sign_in_with: None,
            keys_only: false,
            included: None,
            search_tools: false,
            ahead: Ahead::default(),
            files: files_in(&data),
            assistant: data.join("assistant"),
            browsing: Browsing::none(&data),
            tools: data.join("tools"),
            data,
            approval_wait: Duration::from_secs(10 * 60),
            approval_lifetime: Duration::from_secs(60 * 60),
            mail_hold: Duration::from_secs(10),
            code_wait: Duration::from_secs(2 * 60),
            alarm_wait: Duration::from_secs(30),
            sign_in_lasts: Duration::from_secs(10 * 60),
            patience: Patience::default(),
            retries: Retries::default(),
            summaries: Summaries::default(),
            limits_answer_within: Duration::from_secs(15),
            limits_asked_every: Duration::from_secs(60),
            connector_stale_after: Duration::from_secs(5 * 60),
            connector_kept_for: Duration::from_secs(10 * 60),
            telegram_api: TELEGRAM_API.to_owned(),
            hostinger_api: hostinger::API.to_owned(),
            extras: extras::LIST.to_owned(),
            whatsapp_api: WHATSAPP_API.to_owned(),
            slack_api: SLACK_API.to_owned(),
            discord_api: DISCORD_API.to_owned(),
            vault_programs: None,
            found_servers: None,
            google: GooglePlaces::default(),
            microsoft: MicrosoftPlaces::default(),
            central: None,
            address: None,
            push_service: None,
            voice: None,
            tool_runner: None,
            tool_bridge: None,
            tool_site: None,
            ai_site: None,
            entry_time: account_entry::ENTRY_TIME,
            call_times: CallTimes::default(),
            public_only: false,
            watched_origin: None,
            keyed_origin: None,
            store_address: None,
            programs_here: false,
            local_ai: local_ai::KNOWN
                .map(|(name, address)| (name.to_owned(), address.to_owned()))
                .to_vec(),
        }
    }
}

/// Something the person sends to a conversation. The browser makes the id, so that sending it
/// again never repeats it.
#[derive(Debug, Clone)]
pub struct Request {
    pub id: MessageId,
    pub text: String,
    /// Who of the people sends it, when it is not the owner.
    pub by: Option<PersonId>,
    /// The pieces of earlier messages it is about.
    pub quotes: Vec<Quote>,
    /// The skills and apps picked for it.
    pub uses: Vec<Picked>,
}

/// What is needed to show a conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenConversation {
    pub conversation: Conversation,
    pub latest: Page,
    pub activities: Vec<Activity>,
    /// The messages that wait behind the bots, in the order they will be read.
    pub waiting: Vec<MessageId>,
    pub attachments: Vec<Attachment>,
    /// As last read. Read again after this, and told when it differs.
    pub changes: Option<Changes>,
    /// The ended calls, the oldest first.
    pub calls: Vec<Call>,
    pub meetings: Vec<Meeting>,
}

/// What can reach a turn while it runs.
#[derive(Debug, Clone, Default)]
struct Signals {
    stop: CancellationToken,
    /// Something was said to it, waiting in the database.
    said: Arc<Notify>,
    /// Its step passed its deadline, and it has not been told.
    late: Arc<AtomicBool>,
}

/// The team at work. Dropping it cuts whatever is running; [`Core::shutdown`] also waits.
#[derive(Debug)]
pub struct Core {
    inner: Arc<Inner>,
    /// Absent in the handle our own tools use, which ends nothing.
    stop: Option<DropGuard>,
    scheduler: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct Inner {
    store: Store,
    /// What looks at the pages a link names, which are never inside.
    web: Fetcher,
    /// To test with: see [`Settings::found_servers`].
    found_servers: Option<PathBuf>,
    ahead: Ahead,
    /// See [`Core::person_names`].
    people: sync::RwLock<Arc<[PersonName]>>,
    faces: sync::RwLock<Arc<[anarchy_store::Face]>>,
    engines: Engines,
    accounts: Accounts,
    acp: AcpTools,
    /// See [`Settings::ai_site`].
    ai_site: Option<String>,
    ai_entries: ready_ais::AiEntries,
    connectors: Connectors,
    browsers: Arc<anarchy_browser::Browsers>,
    /// Where one comes from on a machine with none.
    own_browser: Option<Arc<own_browser::OwnBrowser>>,
    places: locating::Places,
    handsets: alarms::Handsets,
    notices: Notices,
    voice: voice::Voice,
    calls: calls::Calls,
    /// See [`Settings::entry_time`].
    entry_time: Duration,
    call_times: CallTimes,
    calendars: calendar::Calendars,
    google: google::Google,
    microsoft: MicrosoftPlaces,
    central: Option<Arc<dyn CentralEntry>>,
    /// The password vaults of other programs.
    vaults: outside_vaults::OutsideVaults,
    mail: mail::Mail,
    server_id: String,
    events: broadcast::Sender<Event>,
    hiding: hiding::Hiding,
    /// Held while a summary of what was missed is made, so that each is made once.
    summing: Mutex<()>,
    /// See [`Settings::watched_origin`].
    watched_origin: Option<String>,
    /// See [`Settings::local_ai`].
    local_ai: Vec<(String, String)>,
    /// See [`Settings::store_address`].
    store_address: Option<String>,
    /// The services of the store, which a list of the releases may change while it runs.
    catalogue: catalogue::Catalogue,
    /// See [`Settings::programs_here`].
    programs_here: bool,
    /// Held from a change until it is told, so that events come in the order things happened.
    order: Mutex<()>,
    /// Held while the order of a person is changed or read and then told, so that what is told
    /// last is what is kept.
    arranging: Mutex<()>,
    /// Something new may be waiting in the queue.
    wake: Notify,
    /// Where the coordinator, which has no project, runs.
    assembly_folder: PathBuf,
    /// How the team being assembled is stopped.
    assembling: sync::Mutex<Option<CancellationToken>>,
    /// A turn ended or was taken out of the queue, which a teammate may be waiting for.
    ended: watch::Sender<()>,
    /// The next time the clock has something to do may be another.
    rescheduled: Notify,
    /// Up to when the automations set off by time were looked at.
    noted_through: AtomicI64,
    pause: all_paused::Pause,
    /// See [`Core::set_house`].
    house: OnceLock<Arc<dyn House>>,
    /// See [`Settings::extras`].
    extras: Vec<extras::Extra>,
    /// See [`Settings::hostinger_api`].
    hostinger_api: String,
    /// How to reach each running turn. Whoever comes first, the turn or the one who wants it,
    /// creates the entry.
    signals: Mutex<HashMap<TurnId, Signals>>,
    /// How many turns run together, and what that is when the person picked no number.
    turns_at_once: AtomicUsize,
    automatic_at_once: usize,
    files: Files,
    assistant_folder: PathBuf,
    /// Where the files of the documents are.
    documents: PathBuf,
    /// The sheet open at the side, and the order of the saves of files.
    shelf: Arc<shelf::Lock>,
    /// The whiteboards somebody has open.
    boards: shelf::Boards,
    /// The uploads a piece is being written to right now.
    sending: uploads::Busy,
    /// Where the program keeps what is its own, which no bot changes.
    data: PathBuf,
    changes: Tracking,
    /// What goes on by itself, and what ends it.
    tasks: TaskTracker,
    stop: CancellationToken,
    /// Who listens for each request still open in a running turn.
    listeners: sync::Mutex<HashMap<ApprovalId, oneshot::Sender<Answer>>>,
    /// The open conversations that keep nothing.
    unkept: unkept::Unkept,
    driving: driving::Driving,
    /// The visitors of the sites being answered.
    desks: site_desk::Desks,
    /// How each browser with the app open looks, and where each conversation was spoken from.
    devices: adjusting::Devices,
    /// What was last seen of the usage limits of each account.
    quotas: quotas::Quotas,
    /// Running turns that wait for the person.
    waiting: AtomicUsize,
    /// Where passwords were written lately, for the codes asked after them.
    entries: sites::entering::Entries,
    /// The questions asked apart, and the answers that may still be kept.
    apart: sync::Mutex<apart::Held>,
    /// The requests being said again in other words, each asked once at a time.
    explaining: sync::Mutex<HashSet<ApprovalId>>,
    /// When the old conversations were last looked at.
    looked_old: AtomicI64,
    approval_wait: Duration,
    approval_lifetime: Duration,
    code_wait: Duration,
    alarm_wait: Duration,
    patience: Patience,
    retries: Retries,
    summaries: Summaries,
    /// A summary is being written.
    summarizing: AtomicBool,
}

impl Core {
    /// Sorts out what was running when the server last stopped, and starts to work.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn start(store: Store, settings: Settings) -> Result<Self, CoreError> {
        let (core, _) = Self::start_watched(store, settings, None).await?;
        Ok(core)
    }

    /// [`Core::start`], watched from before the first turn runs, so that nothing is ever missed.
    /// Without a vault no secret or key can be kept.
    ///
    /// # Errors
    ///
    /// Fails when the database or the data folder cannot be written.
    pub async fn start_watched(
        store: Store,
        settings: Settings,
        vault: Option<Vault>,
    ) -> Result<(Self, broadcast::Receiver<Event>), CoreError> {
        store.recover(now()).await?;
        store.end_open_calls(now()).await?;
        // Nobody hears a meeting that was by voice before the server stopped.
        store.silence_meetings(now()).await?;
        let server_id = store.server_id().await?;
        let people = sync::RwLock::new(store.person_names().await?.into());
        let faces = sync::RwLock::new(store.faces().await?.into());
        let paused_at = store.bots_paused_at().await?;
        let stop = CancellationToken::new();
        let http = Http::new().map_err(|_| CoreError::Crypto)?;
        let public_only = Http::public().map_err(|_| CoreError::Crypto)?;
        let (notices, happened) = Notices::new(
            http.clone(),
            public_only.clone(),
            ChatApis {
                telegram: settings.telegram_api,
                whatsapp: settings.whatsapp_api,
                slack: settings.slack_api,
                discord: settings.discord_api,
            },
            settings.address,
            settings.push_service,
        );
        let fetcher = Fetcher::new(settings.public_only).map_err(|_| CoreError::Crypto)?;
        let events = broadcast::Sender::new(EVENT_QUEUE);
        // Only a machine with no browser of its own gets one of ours.
        let own_browser = match (&settings.browsing.program, &settings.browsing.releases) {
            (None, Some(releases)) => Some(own_browser::OwnBrowser::new(
                std::path::absolute(&settings.tools)?,
                settings.tool_runner.clone(),
                releases.clone(),
                settings.browsing.sandbox,
                events.clone(),
                stop.clone(),
            )),
            _ => None,
        };
        let browsers = settings.browsing.start(
            own_browser
                .clone()
                .map(|own| own as Arc<dyn anarchy_browser::Own>),
        )?;
        let inner = Arc::new(Inner {
            notices,
            voice: voice::Voice::new(settings.voice, std::path::absolute(&settings.data)?),
            calls: calls::Calls::default(),
            driving: driving::Driving::default(),
            desks: site_desk::Desks::default(),
            entry_time: settings.entry_time,
            call_times: settings.call_times,
            mail: mail::Mail::new(
                settings.mail_hold,
                settings.public_only,
                fetcher.without_redirects(),
            ),
            calendars: calendar::Calendars::new(fetcher),
            google: google::Google::new(settings.google),
            microsoft: settings.microsoft,
            central: settings.central,
            vaults: outside_vaults::OutsideVaults::new(
                settings.vault_programs,
                std::path::absolute(&settings.data)?.join("vaults"),
            ),
            web: Fetcher::new(true).map_err(|_| CoreError::Crypto)?,
            found_servers: settings.found_servers,
            server_id,
            watched_origin: settings.watched_origin,
            local_ai: settings.local_ai,
            store_address: settings.store_address,
            catalogue: catalogue::Catalogue::default(),
            programs_here: settings.programs_here,
            store,
            people,
            faces,
            ahead: settings.ahead,
            engines: Engines::new(
                settings.programs,
                (settings.codex_home, settings.claude_home),
                AccountFolders {
                    path: std::path::absolute(&settings.accounts.path)?,
                    ..settings.accounts
                },
                ToolsRun {
                    runner: settings.tool_runner,
                    bridge: settings.tool_bridge,
                },
                settings.search_tools,
                settings.included,
            ),
            acp: AcpTools::new(std::path::absolute(&settings.tools)?, settings.tool_site),
            ai_site: settings.ai_site,
            ai_entries: ready_ais::AiEntries::default(),
            accounts: Accounts::new(vault, settings.sign_in_with, settings.keys_only),
            connectors: Connectors::new(
                http,
                Http::guarded().map_err(|_| CoreError::Crypto)?,
                public_only,
                settings.keyed_origin,
                settings.connector_stale_after,
                settings.connector_kept_for,
                settings.sign_in_lasts,
            ),
            events,
            hiding: hiding::Hiding::default(),
            summing: Mutex::default(),
            order: Mutex::default(),
            arranging: Mutex::default(),
            wake: Notify::new(),
            ended: watch::Sender::new(()),
            browsers,
            own_browser,
            places: locating::Places::default(),
            handsets: alarms::Handsets::default(),
            rescheduled: Notify::new(),
            noted_through: AtomicI64::new(i64::MIN),
            pause: all_paused::Pause::new(paused_at.is_some()),
            house: OnceLock::new(),
            extras: extras::read_list(&settings.extras)?,
            hostinger_api: settings.hostinger_api,
            signals: Mutex::default(),
            turns_at_once: AtomicUsize::new(settings.turns_at_once.max(1)),
            automatic_at_once: settings.turns_at_once.max(1),
            files: Files::new(std::path::absolute(&settings.files)?),
            assistant_folder: std::path::absolute(settings.assistant)?,
            documents: std::path::absolute(settings.data.join("documents"))?,
            shelf: shelf::lock(),
            boards: shelf::Boards::default(),
            sending: uploads::Busy::default(),
            changes: Tracking::new(&settings.data)?,
            assembly_folder: std::path::absolute(settings.data.join("assembly"))?,
            data: std::path::absolute(&settings.data)?,
            assembling: sync::Mutex::default(),
            tasks: TaskTracker::new(),
            stop: stop.clone(),
            listeners: sync::Mutex::default(),
            unkept: unkept::Unkept::default(),
            devices: adjusting::Devices::default(),
            quotas: quotas::Quotas::new(settings.limits_answer_within, settings.limits_asked_every),
            waiting: AtomicUsize::new(0),
            apart: sync::Mutex::default(),
            explaining: sync::Mutex::default(),
            looked_old: AtomicI64::new(0),
            approval_wait: settings.approval_wait,
            approval_lifetime: settings.approval_lifetime,
            code_wait: settings.code_wait,
            alarm_wait: settings.alarm_wait,
            entries: sites::entering::Entries::default(),
            patience: settings.patience,
            retries: settings.retries,
            summaries: settings.summaries,
            summarizing: AtomicBool::new(false),
        });
        // Before anything is read to be shown.
        inner.cover_kept().await;
        // Before the first turn, which may answer with it.
        inner.place_included().await?;
        inner.sweep_files().await?;
        // No sound of a meeting stays, not even that of a server that fell.
        inner.clear_notings().await?;
        // None of those outlives the server.
        inner.end_unkept(i64::MAX).await;
        inner.drop_gone_documents().await;
        // Before the first turn, which may need them.
        inner.load_connectors().await?;
        inner.take_up_downloaded().await?;
        inner.load_browser().await?;
        // What a stop in the middle left to be deleted.
        inner.delete_later();
        inner.keep_to(inner.store.pace().await?);
        inner.resume_held_mail().await?;
        let watched = inner.events.subscribe();
        let scheduler = tokio::spawn(turn::schedule(Arc::clone(&inner), stop.clone()));
        inner.spawn(history::index_older(Arc::clone(&inner)));
        inner.spawn(items::keep_time(Arc::clone(&inner)));
        inner.spawn(bin::keep_bin(Arc::clone(&inner)));
        inner.spawn(tells::keep_telling(Arc::clone(&inner)));
        inner.spawn(notices::deliver(Arc::clone(&inner), happened));
        inner.spawn(notices::listen(Arc::clone(&inner)));
        inner.set_up_number();
        for way in [NoticeWay::Slack, NoticeWay::Discord] {
            inner.spawn(notices::listen_line(Arc::clone(&inner), way));
        }
        let asked = Arc::clone(&inner);
        inner.spawn(async move { asked.notice_voice().await });
        let core = Self {
            inner,
            stop: Some(stop.drop_guard()),
            scheduler: Some(scheduler),
        };
        Ok((core, watched))
    }

    /// Cuts the running turns, which the next start sorts out, and closes the database.
    pub async fn shutdown(self) {
        drop(self.stop);
        if let Some(scheduler) = self.scheduler {
            // Failing means it panicked, and then it holds nothing anymore.
            let _ = scheduler.await;
        }
        self.inner.connectors.stop().await;
        self.inner.calls.close();
        self.inner.tasks.close();
        self.inner.tasks.wait().await;
        self.inner.browsers.shutdown().await;
        self.inner.keep_signed().await;
        if let Some(inner) = Arc::into_inner(self.inner) {
            let _ = tokio::task::spawn_blocking(move || inner.store.close()).await;
        }
    }

    /// Everything that happens from now on.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn projects(&self) -> Result<Vec<Project>, CoreError> {
        Ok(self.inner.store.projects().await?)
    }

    /// Adds a folder for the agents to work in.
    ///
    /// # Errors
    ///
    /// Fails when it is not a folder, or already is a project.
    pub async fn add_project(&self, folder: &str) -> Result<Project, CoreError> {
        let path = existing_folder(folder).await?;
        let name = Path::new(&path).file_name();
        let project = Project {
            id: ProjectId::random(),
            name: name.map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned()),
            path,
        };
        self.inner.store.add_project(project.clone(), now()).await?;
        self.inner.tell(Event::Workspace);
        Ok(project)
    }

    /// Every agent, removed ones included: old messages still carry their names.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn agents(&self) -> Result<Vec<Agent>, CoreError> {
        Ok(self.inner.store.agents().await?)
    }

    /// A bot of `owner`. The caller makes the id, so that asking again after a lost answer is
    /// harmless.
    ///
    /// # Errors
    ///
    /// Fails when the profile is not valid, or the name is taken.
    pub async fn create_agent(
        &self,
        id: AgentId,
        profile: Profile,
        owner: Option<PersonId>,
    ) -> Result<(), CoreError> {
        let profile = checked(profile).await?;
        let store = &self.inner.store;
        store.create_agent(id, profile, owner, now()).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Takes effect in the agent's next turn.
    ///
    /// # Errors
    ///
    /// Fails when the profile is not valid, the name is taken or there is no such agent.
    pub async fn update_agent(&self, id: AgentId, profile: Profile) -> Result<(), CoreError> {
        let mut profile = checked(profile).await?;
        let store = &self.inner.store;
        if profile.engine == Engine::Acp && !store.seen_folders(id.clone()).await?.is_empty() {
            return Err(CoreError::Invalid(seen::NOT_WITH_THIS_MODEL));
        }
        let before = store.agent(id.clone()).await?.profile;
        let was = (before.engine, &before.model, &before.effort);
        if was != (profile.engine, &profile.model, &profile.effort) {
            let kept = profile.effort.as_deref();
            let catalog = &self.inner.engines.catalog;
            profile.effort = catalog.kept_by(profile.engine, &profile.model, kept);
        }
        store.update_agent(id, profile).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Stops the agent and takes it out of every conversation. It waits in the bin of `by`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent, or it is the assistant of someone.
    pub async fn remove_agent(&self, id: AgentId, by: PersonId) -> Result<(), CoreError> {
        if self.inner.is_main(&id).await? {
            return Err(CoreError::Invalid("the main assistant cannot be removed"));
        }
        let removal = self.inner.store.remove_agent(id.clone(), by, now()).await?;
        // Its routines turned themselves off.
        self.inner.tell(Event::Routines);
        for turn in removal.running {
            self.inner.signals(turn).await.stop.cancel();
        }
        self.inner.turns_ended();
        self.inner.hang_up(|_, agent_id| *agent_id == id).await;
        // What it was signed in to goes with it, for everyone.
        self.inner.sweep_browsers().await?;
        // The line moved where nothing was running for it to tell by itself.
        for conversation_id in removal.left_line {
            self.inner.tell_activities(&conversation_id, None).await;
        }
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// The conversations of a project, the most recently used first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversations(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<Vec<ConversationSummary>, CoreError> {
        Ok(self.inner.store.conversations(project_id, sight).await?)
    }

    /// A conversation with its latest messages.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn open(
        &self,
        id: ConversationId,
        messages: u32,
    ) -> Result<OpenConversation, CoreError> {
        let store = &self.inner.store;
        let ((conversation, attachments), latest, activities, waiting, calls, meetings) = tokio::try_join!(
            store.conversation_with_files(id.clone()),
            store.messages(id.clone(), None, None, messages),
            self.inner.activities(&id),
            async { store.waiting(id.clone()).await },
            async { store.calls(id.clone()).await },
            async { store.meetings(id.clone()).await },
        )?;
        let changes = self.inner.changes.latest(&id);
        self.inner.refresh_changes(id);
        Ok(OpenConversation {
            conversation,
            latest,
            activities,
            waiting,
            attachments,
            changes,
            calls,
            meetings,
        })
    }

    /// The messages right before one that is already known, reaching back to `through` when that
    /// is older.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn older(
        &self,
        id: ConversationId,
        before: MessageId,
        through: Option<MessageId>,
        messages: u32,
    ) -> Result<Page, CoreError> {
        Ok(self
            .inner
            .store
            .messages(id, Some(before), through, messages)
            .await?)
    }

    /// Starts a conversation with the chosen agents, and with whoever the message calls.
    ///
    /// # Errors
    ///
    /// Fails when the message is not valid, or nobody would answer it.
    pub async fn create_conversation(
        &self,
        id: ConversationId,
        project_id: ProjectId,
        agent_ids: Vec<AgentId>,
        request: Request,
    ) -> Result<(), CoreError> {
        self.start_conversation(id, project_id, agent_ids, request, None)
            .await
    }

    /// [`Core::create_conversation`], or one of `unkept_of` that keeps nothing.
    async fn start_conversation(
        &self,
        id: ConversationId,
        project_id: ProjectId,
        mut agent_ids: Vec<AgentId>,
        request: Request,
        unkept_of: Option<PersonId>,
    ) -> Result<(), CoreError> {
        let message = accepted(request)?;
        let agents = self.inner.team_of(Some(sender(&message))).await?;
        agent_ids.retain(|id| agents.iter().any(|agent| agent.id == *id && !agent.removed));
        let (answering, answered) = answering(&message.text, &agents, &agent_ids, None);
        let person = Some(sender(&message));
        let uses = self
            .inner
            .picked(person, &agents, &agent_ids, message.uses)
            .await?;
        let message = NewMessage {
            answered,
            uses,
            ..message
        };
        if answering.is_empty() {
            return Err(CoreError::Invalid("choose at least one agent"));
        }
        // Nothing of a conversation that keeps nothing is counted.
        let person_typing = unkept_of.is_none().then(|| sender(&message));
        let conversation = Conversation {
            id: id.clone(),
            project_id,
            title: title(&message.text),
            agent_ids,
        };
        let store = &self.inner.store;
        match unkept_of {
            None => {
                store
                    .create_conversation(conversation, message, answering)
                    .await?
            }
            Some(person) => {
                store
                    .create_unkept_conversation(conversation, message, answering, person)
                    .await?
            }
        };
        self.inner.tell(Event::Workspace);
        self.inner.wake.notify_one();
        if let Some(person) = person_typing {
            self.inner.notice_repeats(person, id);
        }
        Ok(())
    }

    /// Adds a message to a conversation. Whoever it calls answers, in turn; when it calls nobody,
    /// the one asked last does, unless the text is clearly for another.
    ///
    /// # Errors
    ///
    /// Fails when the message is not valid, or there is no such conversation.
    pub async fn send(&self, id: ConversationId, request: Request) -> Result<(), CoreError> {
        self.inner.send(id, accepted(request)?).await
    }

    /// [`Core::send`] of what was just typed: in a long conversation, one that seems to be of
    /// another subject waits for the person to say where it is answered.
    ///
    /// # Errors
    ///
    /// Fails as [`Core::send`] does.
    pub async fn send_typed(&self, id: ConversationId, request: Request) -> Result<(), CoreError> {
        let message = accepted(request)?;
        let inner = &self.inner;
        // What a guest says stays in their group: it is never offered apart.
        let guest = inner.store.guest_of(sender(&message)).await?.is_some();
        let (conversation, agents) = tokio::try_join!(
            inner.store.conversation(id.clone()),
            inner.team_of(Some(sender(&message))),
        )?;
        if !guest && inner.done_without_a_bot(&id, &message).await? {
            return Ok(());
        }
        let order = inner.order.lock().await;
        // What is said in a meeting is of it, whatever it seems to be about.
        let meeting = inner.store.going_meeting(id.clone()).await?;
        if !guest && meeting.is_none() && inner.held_apart(&conversation, &agents, &message).await?
        {
            return Ok(());
        }
        drop(order);
        let person = sender(&message);
        inner.send(id.clone(), message).await?;
        if !guest {
            inner.notice_repeats(person, id);
        }
        Ok(())
    }

    /// Stops what an agent is doing in a conversation, and what it was going to do.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        self.inner.stop_agent(conversation_id, agent_id).await
    }

    /// Puts an agent back to work after it was stopped or failed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn resume(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        if store
            .take_up_again(conversation_id.clone(), agent_id)
            .await?
        {
            self.inner.wake.notify_one();
            self.inner.tell_activities(&conversation_id, None).await;
        }
        Ok(())
    }
}

impl Inner {
    /// Does something in the background, given up when the team stops.
    fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.tasks
            .spawn(self.stop.clone().run_until_cancelled_owned(work));
    }

    async fn stop_agent(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let asked = Askers::Agent(conversation_id.clone(), agent_id.clone());
        let (running, cancelled) = self
            .store
            .stop(conversation_id.clone(), agent_id, now())
            .await?;
        self.turns_ended();
        for asked in cancelled {
            self.tell_approval(asked).await;
        }
        // Stopping who speaks in one passes the floor.
        self.wake.notify_one();
        self.tell_meetings(&conversation_id).await;
        match running {
            // Its end will be told as any other.
            Some(turn) => self.signals(turn).await.stop.cancel(),
            None => self.tell_activities(&conversation_id, None).await,
        }
        // What it asked of others ends with it. Only after it was told to stop, so that it never
        // takes their end for an answer and goes on.
        self.withdraw(asked).await;
        Ok(())
    }

    /// Stops what a bot says, not what was asked of it or what it left to be done beside.
    async fn stop_talk(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let (running, cancelled) = self
            .store
            .stop_talk(conversation_id.clone(), agent_id, now())
            .await?;
        self.turns_ended();
        for asked in cancelled {
            self.tell_approval(asked).await;
        }
        self.wake.notify_one();
        match running {
            Some(turn) => {
                self.signals(turn).await.stop.cancel();
                self.withdraw(Askers::Turn(turn)).await;
            }
            None => self.tell_activities(&conversation_id, None).await,
        }
        Ok(())
    }

    /// Who is to answer what is written in a conversation now, as [`answering`] says it. With
    /// `only`, that bot answers unless the message calls another.
    async fn answerers(
        &self,
        id: &ConversationId,
        message: &NewMessage,
        only: Option<AgentId>,
    ) -> Result<(Conversation, (Vec<AgentId>, Option<Chosen>)), CoreError> {
        let store = &self.store;
        let (conversation, agents, last, stopped) = tokio::try_join!(
            store.conversation(id.clone()),
            self.team_of(Some(sender(message))),
            store.last_asked(id.clone()),
            store.stopped_here(id.clone()),
        )?;
        // One stopped here is not chosen. Called by name it is who was asked, and stays silent.
        let present = going(&conversation.agent_ids, &stopped);
        let who = match &only {
            Some(one) => answering(&message.text, &agents, std::slice::from_ref(one), None),
            None => answering(&message.text, &agents, &present, last.as_ref()),
        };
        // What is written while an idea waits answers it, unless it calls another.
        let called = mention::summoned(&message.text, &agents, &present);
        let proposer = match only {
            None if called.is_empty() && conversation.agent_ids.len() > 1 => {
                store.waiting_proposal(id.clone()).await?
            }
            _ => None,
        };
        let proposer = proposer.filter(|proposer| {
            present.contains(proposer)
                && agents
                    .iter()
                    .any(|agent| agent.id == *proposer && !agent.removed)
        });
        let who = match proposer {
            Some(agent_id) => (
                vec![agent_id.clone()],
                Some(Chosen {
                    agent_id,
                    why: Why::Last,
                }),
            ),
            None => who,
        };
        Ok((conversation, who))
    }

    async fn send(&self, id: ConversationId, message: NewMessage) -> Result<(), CoreError> {
        self.send_to(id, message, None).await
    }

    /// [`Inner::send`], answered by `only` unless the message calls another.
    async fn send_to(
        &self,
        id: ConversationId,
        message: NewMessage,
        only: Option<AgentId>,
    ) -> Result<(), CoreError> {
        self.send_as(id, message, only, false).await
    }

    /// [`Inner::send_to`]; one `scheduled` goes only while it is still kept for later.
    async fn send_as(
        &self,
        id: ConversationId,
        message: NewMessage,
        only: Option<AgentId>,
        scheduled: bool,
    ) -> Result<(), CoreError> {
        let store = &self.store;
        let (conversation, (answering, answered)) = self.answerers(&id, &message, only).await?;
        let uses = if message.uses.is_empty() {
            message.uses
        } else {
            let person = Some(sender(&message));
            let agents = self.team_of(person.clone()).await?;
            self.picked(person, &agents, &conversation.agent_ids, message.uses)
                .await?
        };
        let message = NewMessage {
            answered,
            uses,
            ..message
        };
        // In a meeting, those who sit in it answer when the floor is theirs.
        let meeting = store.going_meeting(id.clone()).await?;
        let answering = match &meeting {
            Some((_, seated)) => answering
                .into_iter()
                .filter(|agent| !seated.contains(agent))
                .collect(),
            None => answering,
        };

        let order = self.order.lock().await;
        let sent = if scheduled {
            store
                .send_scheduled(id.clone(), message.clone(), answering)
                .await?
        } else {
            Some(store.send(id.clone(), message.clone(), answering).await?)
        };
        let Some(Sent::New { joined }) = sent else {
            return Ok(());
        };
        let text = meeting.is_some().then(|| message.text.clone());
        self.tell_sent(&conversation, message, joined);
        drop(order);
        if let Some((meeting, text)) = meeting.zip(text) {
            self.said_in_meeting(meeting, &id, &text).await?;
        }
        self.follow_up(&id).await;
        Ok(())
    }

    /// Tells of a message of the person that was just kept, and of whom it brought. The caller
    /// holds the order, and then calls [`Inner::follow_up`].
    fn tell_sent(&self, conversation: &Conversation, message: NewMessage, joined: Vec<AgentId>) {
        let team = (!joined.is_empty()).then(|| [&conversation.agent_ids[..], &joined].concat());
        self.tell_message(&conversation.id, message, (None, None), team);
    }

    /// Tells of what a bot wrote by itself, which was just saved.
    fn tell_said(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        message_id: MessageId,
        at: i64,
        text: String,
    ) {
        let message = anarchy_store::Message::plain(message_id, Some(agent_id), at, text);
        self.tell(Event::Message {
            conversation_id,
            message: Box::new(message),
        });
    }

    /// Tells of a message that was just saved, from the person or in their place. The caller
    /// holds the order, and then calls [`Inner::follow_up`].
    fn tell_message(
        &self,
        conversation_id: &ConversationId,
        message: NewMessage,
        (routine, automation): (Option<String>, Option<String>),
        team: Option<Vec<AgentId>>,
    ) {
        self.tell(Event::Message {
            conversation_id: conversation_id.clone(),
            message: Box::new(anarchy_store::Message {
                routine,
                automation,
                answered: message.answered,
                by: message.by,
                quotes: message.quotes,
                uses: message.uses,
                ..anarchy_store::Message::plain(message.id, None, message.at, message.text)
            }),
        });
        if let Some(agent_ids) = team {
            self.tell(Event::Team {
                conversation_id: conversation_id.clone(),
                agent_ids,
            });
        }
    }

    /// Puts who is in line to work after a new message.
    async fn follow_up(&self, conversation_id: &ConversationId) {
        // What was attached now has the message that took it along.
        let files = self.store.attachments(conversation_id.clone()).await;
        if files.is_ok_and(|files| !files.is_empty())
            && let Err(error) = self.tell_attachments(conversation_id.clone()).await
        {
            log("could not tell of the attachments", &error);
        }
        self.wake.notify_one();
        self.tell_activities(conversation_id, None).await;
        self.tell(Event::Workspace);
    }

    fn tell(&self, event: Event) {
        for event in self.hiding.apply(&self.store.mask(), event) {
            // Failing only means that nobody is watching.
            let _ = self.events.send(event);
        }
    }

    async fn activities(&self, id: &ConversationId) -> Result<Vec<Activity>, StoreError> {
        let turns = self.store.agent_turns(id.clone(), now()).await?;
        Ok(event::activities(turns))
    }

    async fn signals(&self, turn: TurnId) -> Signals {
        self.signals.lock().await.entry(turn).or_default().clone()
    }
}

impl Inner {
    fn explaining(&self) -> sync::MutexGuard<'_, HashSet<ApprovalId>> {
        // Nothing done under this lock can panic.
        self.explaining
            .lock()
            .unwrap_or_else(sync::PoisonError::into_inner)
    }
}

fn log(what: &str, error: &(dyn std::error::Error + 'static)) {
    tracing::error!(error, "{what}");
}

/// Unix time in milliseconds.
#[must_use]
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

/// Those of a conversation who are not stopped in it.
fn going(agent_ids: &[AgentId], stopped: &[AgentId]) -> Vec<AgentId> {
    let going = agent_ids.iter().filter(|id| !stopped.contains(id));
    going.cloned().collect()
}

/// Who is to answer, with why when the server chose. `present` are the agents of the
/// conversation, and `last` the one asked last.
fn answering(
    text: &str,
    agents: &[Agent],
    present: &[AgentId],
    last: Option<&AgentId>,
) -> (Vec<AgentId>, Option<Chosen>) {
    let called = mention::summoned(text, agents, present);
    if !called.is_empty() {
        return (called, None);
    }
    let there: Vec<&Agent> = present
        .iter()
        .filter_map(|id| {
            agents
                .iter()
                .find(|agent| agent.id == *id && !agent.removed)
        })
        .collect();
    match choose(text, &there, last) {
        Some(chosen) => (vec![chosen.agent_id.clone()], Some(chosen)),
        None => (
            there
                .first()
                .map(|agent| agent.id.clone())
                .into_iter()
                .collect(),
            None,
        ),
    }
}

/// Who sent a message: the one who takes care of the installation says nothing of themselves.
fn sender(message: &NewMessage) -> PersonId {
    message.by.clone().unwrap_or_else(PersonId::owner)
}

fn accepted(
    Request {
        id,
        text,
        by,
        quotes,
        uses,
    }: Request,
) -> Result<NewMessage, CoreError> {
    if text.trim().is_empty() {
        return Err(CoreError::Invalid("the message is empty"));
    }
    if text.len() > LONGEST_MESSAGE {
        return Err(CoreError::Invalid("the message is too long"));
    }
    Ok(NewMessage {
        id,
        at: now(),
        text,
        answered: None,
        by,
        quotes,
        uses,
    })
}

/// A name the person gives to something, without what could not be seen in it.
fn named(name: &str) -> Result<String, CoreError> {
    trimmed(name, LONGEST_NAME)
}

/// [`named`] with a length of its own.
fn trimmed(name: &str, longest: usize) -> Result<String, CoreError> {
    let name = name.trim();
    if !(1..=longest).contains(&name.chars().count()) || name.contains(is_hidden) {
        return Err(CoreError::Invalid("this name cannot be used"));
    }
    Ok(name.to_owned())
}

/// What would let a name be taken for part of what an agent is told.
fn forges(letter: char) -> bool {
    matches!(letter, '@' | '<' | '>' | '"')
}

/// Whether a model is written as one a tool may run.
fn check_model(engine: Engine, model: &str) -> Result<(), CoreError> {
    // One that begins with a hyphen would be read as an option of the command line tool.
    if model.is_empty() || model.len() > LONGEST_MODEL || model.starts_with('-') {
        return Err(CoreError::Invalid("this model cannot be used"));
    }
    match (model_of(model).0.is_some(), engine) {
        (true, Engine::Claude) => Err(CoreError::Invalid(
            "the models of a service run through Codex",
        )),
        (false, Engine::Acp) => Err(CoreError::Invalid("this model names no tool")),
        _ => Ok(()),
    }
}

async fn checked(mut profile: Profile) -> Result<Profile, CoreError> {
    profile.name = profile.name.trim().to_owned();
    let is_name = (1..=LONGEST_NAME).contains(&profile.name.chars().count())
        && !profile.name.contains(forges)
        && !profile.name.contains(char::is_control);
    if !is_name {
        return Err(CoreError::Invalid("this name cannot be used"));
    }
    check_model(profile.engine, &profile.model)?;
    if profile.role.chars().count() > LONGEST_ROLE
        || profile.instructions.chars().count() > LONGEST_INSTRUCTIONS
    {
        return Err(CoreError::Invalid("the description is too long"));
    }
    // As they are read back, so that saving the same ones changes nothing.
    profile.tools.connectors.sort_by_key(ToString::to_string);
    profile.tools.connectors.dedup();
    if !(1..=DEEPEST).contains(&profile.team.depth) {
        return Err(CoreError::Invalid("a chain of requests has 1 to 3"));
    }
    profile.team.calls.sort_by_key(ToString::to_string);
    profile.team.calls.dedup();
    amount(profile.limit_usd)?;
    if let Some(folder) = &profile.folder {
        profile.folder = Some(existing_folder(folder).await?);
    }
    Ok(profile)
}

/// What may be spent has to be an amount.
fn amount(usd: Option<f64>) -> Result<(), CoreError> {
    match usd {
        Some(usd) if !(0.0..=MOST_USD).contains(&usd) => {
            Err(CoreError::Invalid("this limit cannot be used"))
        }
        _ => Ok(()),
    }
}

/// The real path of a folder, so that the same one is never known by two names.
async fn existing_folder(folder: &str) -> Result<String, CoreError> {
    if !Path::new(folder).is_absolute() {
        return Err(CoreError::Folder);
    }
    let unusable = |_| CoreError::Folder;
    let asked = PathBuf::from(folder);
    let path = tokio::task::spawn_blocking(move || files::canonicalize(&asked))
        .await
        .map_err(|_| CoreError::Folder)?
        .map_err(unusable)?;
    let metadata = tokio::fs::metadata(&path).await.map_err(unusable)?;
    if !metadata.is_dir() {
        return Err(CoreError::Folder);
    }
    path.into_os_string()
        .into_string()
        .map_err(|_| CoreError::Folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str, model: &str, folder: Option<&str>) -> Profile {
        Profile {
            folder: folder.map(str::to_owned),
            ..Profile::new(name, Engine::Claude, model)
        }
    }

    #[tokio::test]
    async fn refuses_a_profile_that_would_cause_trouble() {
        let long = "a".repeat(LONGEST_NAME + 1);
        for (name, model, folder) in [
            ("  ", "haiku", None),
            ("ni@na", "haiku", None),
            (&long, "haiku", None),
            ("Nina", "", None),
            ("Nina", "--dangerous", None),
            ("Nina", "haiku", Some("relativa")),
            ("Nina", "haiku", Some("/does/not/exist")),
        ] {
            let result = checked(profile(name, model, folder)).await;
            assert!(
                matches!(result, Err(CoreError::Invalid(_) | CoreError::Folder)),
                "{name} {model} {folder:?}"
            );
        }
    }

    #[tokio::test]
    async fn accepts_a_good_profile_and_cleans_the_name() {
        let folder = std::env::temp_dir().display().to_string();

        let result = checked(profile(" Nina ", "haiku", Some(&folder))).await;

        assert_eq!(result.ok().map(|profile| profile.name), Some("Nina".into()));
    }

    #[test]
    fn a_title_is_one_short_line() {
        assert_eq!(title("\n  Pix em dobro\nveja"), "Pix em dobro");
        assert_eq!(title(&"é".repeat(300)).chars().count(), LONGEST_TITLE);
    }
}
