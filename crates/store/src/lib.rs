//! Keeps agents, conversations and turns in SQLite.
//!
//! One thread writes and groups what arrives together; reads use connections of their own. Every
//! rule that keeps the queue right lives in the database itself: see `migrations`.

mod access;
mod accounts;
mod acp_tools;
mod adjustments;
mod agents;
mod answer_reports;
mod answer_sources;
mod apart_answers;
mod approvals;
mod apps;
mod arrangement;
mod asked;
mod asker;
mod attachments;
mod audience;
mod automations;
mod away;
mod backgrounds;
mod backup;
mod binned;
mod board;
mod bot_browser;
mod bot_offers;
mod bot_tables;
mod briefing;
mod browser_logins;
mod browsers;
mod calendar;
mod calls;
mod cards;
mod care;
mod carers;
mod ceilings;
mod certificates;
mod changes;
mod chats;
mod checks;
mod clashes;
mod connector_use;
mod connectors;
mod contacts;
mod conversations;
mod conversing;
mod corrected_summaries;
mod day;
mod deeds;
mod departures;
mod documents;
mod elsewhere;
mod engine_versions;
mod entries;
mod erasing;
mod error;
mod error_counts;
mod explaining;
mod faces;
mod facts;
mod family_notes;
mod favourites;
mod file_approvals;
mod files;
mod flows;
mod folders;
mod forms;
mod fuzzy;
mod general;
mod going_back;
mod group_facts;
mod group_pages;
mod groups;
mod guests;
mod health;
mod help;
mod hidden_words;
mod items;
mod join_requests;
mod kept_servers;
mod kept_values;
mod leaving;
mod left_waiting;
mod limits;
mod line;
mod list_folders;
mod listening;
mod live_pages;
mod logins;
mod long;
mod mail;
mod mail_outbox;
mod mail_rules;
mod meetings;
mod memory;
mod mending;
mod model_changes;
mod moments;
mod moving;
mod my_year;
mod named_roles;
mod note_changes;
mod notes;
mod notices;
mod noticing;
mod off;
mod offers;
mod old_audio;
mod overview;
mod own_data;
mod page_pictures;
mod parts;
mod pay_alone;
mod people;
mod performance;
mod person_limits;
mod phone_notices;
mod pins;
mod places;
mod preferences;
mod preparing;
mod proposals;
mod queue;
mod read_marks;
mod readers;
mod recall;
mod recipes;
mod registrations;
mod reports_out;
mod request_waits;
mod resting;
mod results;
mod room;
mod routine_agenda;
mod routine_calls;
mod routines;
mod said;
mod scheduled;
mod schema;
mod search;
mod secrets;
mod seen_folders;
mod sending_on;
mod server_state;
mod service_offers;
mod shapes;
mod shares;
mod sharing;
mod shelf;
mod shelf_common;
mod shelf_links;
mod shelf_sharing;
mod site_desks;
mod sites;
mod skill_examples;
mod skill_files;
mod skill_tidying;
mod skill_users;
mod skills;
mod spending;
mod split_rows;
mod stand_ins;
mod standing;
mod steering;
mod steps;
mod subject_notes;
mod team;
mod teams;
mod teamwork;
mod telegram_groups;
mod tells;
mod tidying;
mod together;
mod transcript;
mod transcripts;
mod trials;
mod trust;
mod turns;
mod types;
mod unkept;
mod unread;
mod uploads;
mod usage;
mod usage_map;
mod usage_numbers;
mod usual;
mod visits;
mod votes;
mod waits;
mod watches;
mod way;
mod writer;

use std::{
    ffi::OsString,
    fs::{File, TryLockError},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use anarchy_platform::files::private_options;
use rusqlite::{Connection, Params, Row, types::FromSql};

pub use access::{BotLimits, BotList, May, Named};
pub use accounts::{Account, Choices, Provider, Via, model_of};
pub use acp_tools::{AcpRelease, AcpTool};
pub use adjustments::{Adjusted, Adjusting, Adjustment, Held, Removable, Under};
pub use answer_reports::{AnswerReport, NewReport};
pub use answer_sources::{AnswerSource, ShownSource};
pub use apart_answers::{ApartAnswer, ApartOf};
pub use approvals::{Ask, Settled};
pub use apps::{AppAnswer, AppAsk, AppKey};
pub use arrangement::{Arrangeable, Arrangement, Move, Placed};
pub use asked::counting;
pub use audience::{Barred, BarredTurn, BotUsers, Paired, UsesBot};
pub use automations::{
    AFTER, Automation, AutomationPlan, AutomationRun, BEFORE, BOT_DONE, BOT_FAILED, BOT_WAITS,
    CALLED, Compared, Condition, EVENT_CHANGED, EVENT_SOON, Expecting, FILE_ARRIVED, Gathering,
    HOURLY, Happening, ITEM_DONE, ITEM_DUE, ITEM_LATE, ITEM_MADE, Listening, MAIL_ARRIVED,
    MAIL_FROM, MAIL_SUBJECT, MEETING_ENDED, Missing, NOTICE_APP, NOTICE_ARRIVED, NOTICE_WORDS,
    OVER, Opened, PAGE_CHANGED, PLACE_CROSSED, PRICE_UNDER, PastEntry, PastVerdict, Pending, QUIET,
    RunBack, RunEntry, RunSpan, SPENT_OVER, TELEGRAM, Taken, Tally, Timed, UNDER, item_data,
};
pub use backgrounds::{Background, BackgroundChoice, BackgroundPhoto};
pub use backup::{Backup, back_up, backups, readable, remove_folder, restore};
pub use binned::{BinEntry, BinMissing, BroughtBack, Filed};
pub use board::Start;
pub use bot_browser::{BrowserProfile, HomeChosen, Taught};
pub use bot_offers::BotOffer;
pub use bot_tables::{BotRow, BotTable, Column, ColumnKind, MOST_ROWS, MOST_TABLES, RowChange};
pub use briefing::{Briefing, Kept as KeptBriefing};
pub use browser_logins::BrowserLogin;
pub use browsers::Browser;
pub use calendar::{CalendarObject, CalendarSource, CalendarSync, KeptObject};
pub use calls::{Call, CallStart, Said};
pub use cards::LookAgain;
pub use care::{Held as PausedTurns, NextCard, Record, Retired};
pub use ceilings::{CARD_CURRENCIES, Ceilings, PastCeiling};
pub use certificates::{Certificate, CertificateEnding, CertificateSecret, CertificateUse};
pub use chats::{Awaiting, Chat, ChatMessage, SEEN_FOR, TelegramBot, WhatsappNumber};
pub use clashes::ClashLook;
pub use connector_use::ConnectorUse;
pub use connectors::{BotApp, Connector};
pub use contacts::{About, Muted, MutedKind, NoticeChoice, Shelved};
pub use conversations::{LONGEST_TITLE, Removed, Sent, title_of};
pub use conversing::{Picked, Quote, Reacted, Reaction, Sign, Trip, TripKind, Unnamed, UseKind};
pub use day::{Around, DayKept};
pub use deeds::{Back, Deed, DeedDone};
pub use departures::{DAYS_TO_RETURN, Departed, Departure, Stayed};
pub use documents::{Document, DocumentFound};
pub use elsewhere::{Elsewhere, Peered, PlaceKind};
pub use engine_versions::EngineVersion;
pub use entries::{Entry, NewEntry};
pub use erasing::Erased;
pub use error::{StoreError, file_number};
pub use error_counts::ErrorCount;
pub use explaining::MOST_EXPLAINED;
pub use faces::{Face, Me, PhotoChange};
pub use facts::{Fact, Former, PIN_ROOM};
pub use family_notes::FamilyNote;
pub use file_approvals::FileApproval;
pub use files::{
    BIN_FILES, entries as folder_entries, files_in as files_under, make_folder, open_to_agents,
};
pub use flows::{
    Batch, BatchItem, BatchNews, Deadline, Flow, FlowRun, FlowStep, FlowVersion, ItemToDo,
    MOST_AT_ONCE, MOST_ITEMS, Mend, NOT_SO, NewBatch, OnFail, Overdue, PathStep, Plan, Returned,
    RunStep, SendBack, Starting, StepBrief, StepState, Stopping, Way, chooses, is_not_so,
    leading_to, next_in_line,
};
pub use folders::ConversationFolder;
pub use forms::{
    Arrived, Form, FormAnswer, FormArrival, FormPlan, FormReceived, FormToken, LinkedForm,
    Question, QuestionKind,
};
pub use fuzzy::{mistyped, plain};
pub use general::{CareAlone, KeptDefaults, Looking, Pace};
pub use going_back::{RestorePoint, Since, earliest, go_back, go_back_damaged, go_back_to};
pub use group_facts::GroupFact;
pub use group_pages::{GroupPage, GroupTurn};
pub use groups::Group;
pub use help::{FirstSteps, OwnMonth};
pub use hidden_words::{
    HIDDEN_WORD, LONGEST_HIDDEN, MOST_HIDDEN, Mask, SECRET_MARK, SHORTEST_HIDDEN,
    Stream as HiddenStream, can_hide,
};
pub use items::{
    Advance, Author, DueItem, Item, ItemChange, ItemFilter, KindCount, ListChange, Money,
    MoneyMonth, Period, Progress, Repeat, Sight, Subscriptions, Undo, Undone,
};
pub use join_requests::{Asked as JoinAsked, CameIn, JoinRequest};
pub use kept_servers::KeptServer;
pub use leaving::{Leaving, LeavingOne, Swept};
pub use left_waiting::{NewWaiting, TELL_WAITING, WaitingWay, WhoIsWaiting};
pub use limits::{LimitChoices, Spare, Spent};
pub use list_folders::{FolderChange, ListFolder};
pub use listening::Hearable;
pub use live_pages::{
    Block, Body, CheckLine, Dated, LinkRow, LinkState, LivePage, LivePageChange, LivePageLine,
    Made, MadeKind, NewLivePage, Number, Opened as OpenedLink, Part, Tone,
};
pub use long::{LongView, Recap, SoFar, Topic};
pub use mail::{
    MailAccount, MailAwaited, MailDraft, MailDraftFile, MailHeld, MailLook, MailMove, MailNews,
    MailServer,
};
pub use mail_rules::MailRule;
pub use meetings::{
    Agreed, AgreedState, Confirmed, Meeting, MeetingBot, MeetingBrief, MeetingEdit, MeetingPoint,
    MeetingStart, MeetingTopic, NewMeeting, NewPoint, NewTopic, Noted, NotedPoint, Noting,
    TopicEdit, TopicState,
};
pub use memory::{MemoryPage, Origin, PageDraft, PageFound, PageName, PageVersion, Source};
pub use mending::Mended;
pub use model_changes::ModelChange;
pub use moments::{filled, moments_folder};
pub use moving::{Forget, ToMove, TypedAgain, copy_to_move, to_move};
pub use my_year::{BotYear, MyYear};
pub use named_roles::NamedRole;
pub use note_changes::NoteChange;
pub use notes::IndexedNote;
pub use notices::{NoticeKinds, NoticePreferences, PushSubscription};
pub use noticing::{Lesson, QUIET_AFTER, Quieted, READINGS_A_DAY, Typed, Unread};
pub use offers::{HelpKept, HelpOffer, NewHelpOffer, Offering, Stopped, StoppedApp, WeekNumber};
pub use overview::{Away, Coming, Home, ProjectUse, Ready};
pub use own_data::{OwnKind, OwnNote, OwnTalk};
pub use pay_alone::{CardCode, PayAlone, Paying};
pub use people::{Invitation, Person, PersonName, PersonTime, Quiet};
pub use performance::{BotWork, Deliveries, Span, WorkDone};
pub use person_limits::PersonUse;
pub use phone_notices::{KeptPhoneNotice, Noticed, PhoneNotice, Understood};
pub use pins::{MOST_PINS, Pin};
pub use places::{MarkedPlace, NEAR_METRES};
pub use preferences::{Mode, VoiceOwn};
pub use proposals::{
    Kept, KeptNote, MemoryOverview, NewNote, Note, NoteCount, PageListing, Proposal,
    ProposalAnswer, ProposedPage,
};
pub use queue::QueueChange;
pub use read_marks::{Summed, Unseen};
pub use recall::{Having, KeptRow, Looked, Searcher};
pub use recipes::{KeptRecipe, LearnedCheck, RoutineLearned};
pub use registrations::{AppLogin, Registration};
pub use reports_out::{Onward, OutgoingReport};
pub use request_waits::{CodeTried, RequestWaits};
pub use resting::{Apart, Notes, Recalled, Resting};
pub use room::Room;
pub use routine_agenda::{Planned, Ran};
pub use routine_calls::RoutineCall;
pub use routines::{
    Check, Fired, Firing, MOST_MINUTES, MOST_TOLD_BYTES, Missed, Overlap, Routine, RoutineModel,
    RoutinePlan, RoutineRun, Rules, Unattended, When,
};
pub use schema::VERSION as SCHEMA_VERSION;
pub use search::{Filters, Found, FoundKind, Transcript, Within};
pub use secrets::{Sealed, SecretSummary};
pub use sending_on::{Sendable, SentOn};
pub use service_offers::{NewServiceOffer, Resumed, ServiceKept, ServiceLinked, ServiceOffer};
pub use shares::Share;
pub use sharing::{Arrival, Arriving, free as free_name};
pub use shelf::{
    ChangedBy, FileList, FilesAsked, Kept as KeptFile, Marks, NewChange, ShelfChange, ShelfFile,
    ShelfFolder,
};
pub use shelf_common::BotFiles;
pub use shelf_links::{KeptLink, LinkOpened, LinkedFile, NewLink};
pub use shelf_sharing::{FileSharing, HousePerson, Mark, Shared, Thing};
pub use site_desks::{Desk, SiteLine, Speaker, Visiting};
pub use sites::{
    CardKept, LastUse, PersonalData, SecondChange, SecondKept, SecondStep, SitePassword, SiteSecret,
};
pub use skill_examples::{MOST_EXAMPLES, NewExample, SkillExample};
pub use skill_files::{MOST_SKILL_BYTES, MOST_SKILL_FILES, SkillFile};
pub use skill_tidying::{JoinedSkill, LookedSkill, NewSkillFinding, SkillFinding};
pub use skill_users::{SkillUse, SkillUsers};
pub use skills::{
    AgentSkill, ProposedSkill, Skill, SkillCard, SkillDraft, SkillProposal, SkillVersion,
    SkillsOverview,
};
pub use spending::{AgentSpending, Over, Spending};
pub use split_rows::SplitRow;
pub use stand_ins::{Absence, StandIn, StoodFor};
pub use standing::{Leave, Standing};
pub use team::{Askers, HandedOff, Handing, Handoff, NoHandoff, Outcome, Withdrawn};
pub use teams::{Linked, NewTeam, Team};
pub use teamwork::{DeliveredFile, Delivery, Handed, Judged, MOST_DELIVERED, TaskPerson, TaskTeam};
pub use telegram_groups::TelegramGroup;
pub use tells::{TellCall, Told};
pub use tidying::{Finding, Matched, NewFinding, Sentence, Side, TidyEvery, Verdict};
pub use transcript::Written;
pub use transcripts::EngineRecord;
pub use trials::{Trial, Trials};
pub use trust::{Area, Level, Reach, Rule, Trust};
pub use turns::{ASK_AFTER_MS, Next};
pub use types::{
    AccountId, Agent, AgentId, AgentTurn, AlarmAskId, Answer, AnswerLength, AnswerTimes, Answered,
    Approval, ApprovalId, AskBefore, Asked, AskedBy, Attached, Attachment, AttachmentId,
    AttachmentKind, Audience, AutomationId, AutomationState, Autonomy, BackgroundWay, BatchId,
    BatchState, Before, BinId, BinKind, BotTableId, BrowserId, CalendarId, CalendarKind, CallId,
    CallOutcome, Card, Cause, Ceiling, CertificateId, Changed, Chosen, Color, ConnectorError,
    ConnectorId, Conversation, ConversationId, ConversationSummary, CutBy, DEEPEST, Down, Engine,
    EntryKind, Errand, Every, Exact, ExampleId, FactSubject, Failure, FailureKind, FileId,
    FindingId, FindingKind, FlowId, FlowRunId, FolderId, Gather, GroupId, Guard, InitialColor,
    Interrupted, InvalidId, InvitationId, ItemId, Language, Late, Learned, LearnedState, Line,
    Listing, LivePageId, MadeFile, MailAccountId, MailDraftId, MailRuleId, Manner, MeetingId,
    MeetingPart, MeetingState, Message, MessageId, NewMessage, NoteId, NoticeWay, OffReason,
    OfferTopic, OfferedWidget, Often, Page, PageId, PersonId, Persona, Place, PlaceId, PointKind,
    Priority, Profile, ProfileId, Project, ProjectId, Proof, ProposalId, Proposed, ProviderId,
    ReadyText, ReadyToStart, Receipt, Recorded, Removal, ReportReason, RequestOrigin, Role, RoleId,
    RoutineId, RunState, Scene, Scheduled, SecretId, SentFrom, ServiceLevel, Shape, Site,
    SitePasswordId, SkillFileId, SkillFindingKind, SkillIcon, SkillId, SourceError, SourceKind,
    Stage, Stand, StartedTurn, Step, StepKind, StepStatus, Subject, SwitchWhy, Switched, TaughtId,
    Teamwork, Times, Tools, TurnEnd, TurnId, TurnResult, TurnState, Usage, Versions, Voice,
    VoiceWait, VoteId, WaitId, WaitingId, Weight, Why, WidgetKind,
};
pub use unread::{LeftWaiting, UnreadAnswer};
pub use uploads::PendingUpload;
pub use usage::{AgentUsage, Month, MonthUsage, SourceUsage};
pub use usage_map::{MapNote, choose_usage_map};
pub use usage_numbers::{SentMoments, sent_by_people};
pub use usual::{LastSaid, SaidBefore};
pub use visits::{Visit, VisitorMessage};
pub use waits::{NewWait, Wait, Woken};
pub use watches::{News, Price, Trouble, Watch, WatchKind, WatchState, Watched};
pub use way::{Chime, HomeWay, OwnWay, OwnWayChange};

use readers::Readers;
use writer::Writer;

const LOCK_WAIT: Duration = Duration::from_secs(1);

/// The open database. Only one server at a time may hold it.
#[derive(Debug)]
pub struct Store {
    writer: Writer,
    readers: Arc<Readers>,
    /// The words hidden, read at once by all that shows text.
    hidden: hidden_words::Hidden,
    served: Arc<Mutex<line::Served>>,
}

impl Store {
    /// Opens the database at `path`, creating or updating it when needed. Blocks for a moment.
    ///
    /// # Errors
    ///
    /// Fails when another server is using it, or when it cannot be read or written.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let guard = lock(path)?;
        // Made here only so that nobody else on the machine can read it. SQLite gives its other
        // files the same permissions.
        private(path)?;
        let mut connection = Connection::open(path)?;
        // In this mode a crash of the server loses nothing. A power failure may lose the last
        // instant, but never damages the database.
        connection.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;
            PRAGMA secure_delete = ON;",
        )?;
        schema::migrate(&mut connection)?;
        keep_prepared(&connection);
        let hidden = hidden_words::Hidden::default();
        hidden.read(&connection)?;
        Ok(Self {
            hidden,
            writer: Writer::start(connection, guard)?,
            readers: Arc::new(Readers::new(path.to_owned())),
            served: Arc::default(),
        })
    }

    /// Begins a moment in the folder of the moments, and keeps in it what is saved from now on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be copied there.
    pub async fn keep_moments(&self, folder: PathBuf) -> Result<(), StoreError> {
        self.writer.keep(folder).await
    }

    /// Waits until everything is saved, and lets another server open the database. Blocks.
    pub fn close(self) {
        self.writer.close();
    }

    async fn read<T: Send + 'static>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        let readers = Arc::clone(&self.readers);
        asked::note();
        let turn = self.readers.turn().await?;
        tokio::task::spawn_blocking(move || {
            let _turn = turn;
            readers.read(query)
        })
        .await
        .map_err(|_| StoreError::Stopped)?
    }

    /// The first column of every row of a query that asks nothing.
    async fn column<T: FromSql + Send + 'static>(
        &self,
        sql: &'static str,
    ) -> Result<Vec<T>, StoreError> {
        self.read(move |connection| {
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map([], |row| row.get(0))?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// A turn runs more statements than the sixteen a connection keeps unless told, and one that is
/// dropped is read and planned again, its triggers with it.
/// Every row of a query kept prepared, as `read` reads it.
pub(crate) fn list<T>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    connection
        .prepare_cached(sql)?
        .query_map(params, read)?
        .collect()
}

fn keep_prepared(connection: &Connection) {
    connection.set_prepared_statement_cache_capacity(128);
}

/// Locks a file next to the database. Locking the database itself would get in the way of the
/// locks SQLite uses. One still held is waited for: a server that just stopped takes a moment to
/// let go, and so does a process being started, which holds every file until it becomes another.
fn lock(path: &Path) -> Result<File, StoreError> {
    let mut name = OsString::from(path);
    name.push(".lock");
    let file = private(Path::new(&name))?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if started.elapsed() < LOCK_WAIT => {
                thread::sleep(LOCK_WAIT / 50);
            }
            Err(TryLockError::WouldBlock) => return Err(StoreError::InUse),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
    }
}

/// Opens a file that only its owner can read, creating it if needed.
fn private(path: &Path) -> std::io::Result<File> {
    private_options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}
pub use corrected_summaries::{LONGEST_SUMMARY, Summary};
pub use subject_notes::LONGEST_NOTES;
pub use votes::{Choice, VoteRules, VoteTally};
