//! The tools of our own that one turn offers its engine: those of the memory of the team, of the
//! skills, of the things, of the calendar and of the e-mail, those of the connectors of the agent,
//! and the web request with its secrets. Their use is judged like any other, and done here.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, PoisonError, atomic::AtomicBool},
};

use anarchy_browser::{Request, browser_tools};
use anarchy_engine::{Action, Deed, Needs, OfferedTool, ToolCall, ToolReply, tool_use};
use anarchy_store::{
    Agent, AgentId, Autonomy, BotApp, Cause, Ceiling, ConversationId, Errand, GroupTurn, Mask,
    MeetingPart, MessageId, PersonId, ServiceLevel, Sight, StartedTurn, StoreError, Tools, TurnId,
};
use anarchy_tools::{
    Http, REQUEST_TOOL, SecretRequest, request_tool,
    text::{seen, slug},
};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    CoreError, Inner,
    adjusting::{AdjustRequest, Adjuster, adjusting_tools},
    agent_browser::{self, Browse, BrowserOf, Readings},
    alarms::tools::{self as alarm, AlarmRequest, Clocks, alarm_tools},
    apart_answers::{ApartRequest, SAY_NO_MORE, TELL_ONLY, Whisper, tell_only_tool},
    calendar::tools::{CalendarRequest, Diary, calendar_tools},
    calls::{END_CALL, end_call_tool},
    cards::{CARD, CardRequest, card_tool},
    connectors::Link,
    conversation_tools::{
        InConversation, InConversationRequest, NOTES, VOTE, notes_tool, vote_tool,
    },
    delivery_proof::{Claimed, Shows},
    family_note::{Messenger, NoteRequest, note_tool},
    flows::tools::{StepRequest, Stepping, step_tools},
    items::tools::{Counter, ThingsRequest, thing_tools},
    live_pages::tools::{Binder, PageRequest, page_tools},
    locating, log,
    long_results::{self, LONGEST, Wanted},
    mail::tools::{MailRequest, PostOffice, mail_tools},
    making::tools::{Delivery, FileRequest, file_tool, picture_tool},
    meetings::tools::{self as meeting, MeetingRequest, Minutes, meeting_tools},
    memory::tools::{self as memory, Desk, MemoryRequest, memory_tools},
    notes::{self, FolderRequest, NotesDesk, notes_tools},
    now,
    offering::tools::{OfferRequest, help_tool, later_tool, week_tool},
    pay_alone::Alone,
    planning::{PLAN, PlanRequest, plan_tool},
    policy::{self, AppTool},
    program_help::{HelpRequest, PROGRAM_HELP, program_help_tool},
    prompt::marked,
    proposing::{ProposeRequest, Proposer, proposing_tools},
    recipes::tools::{Learner, RECIPE, recipe_tool},
    reports::{ReportRequest, Researcher, report_tools},
    service_offers::{OFFER_SERVICE, ServiceOfferer, ServiceWanted, offer_service_tool},
    shelf::{
        is_board,
        tools::{Bench, ShelfRequest, board_tool, folder_tool, reach_of, shelf_tools},
    },
    sites::{
        entering::PersonCall,
        tools::{self as site_tools, SiteDesk, SiteRequest},
    },
    skills::tools::{self as skill, SkillDesk, SkillRequest, skill_tools},
    splitting::{SPLIT, SplitRequest, split_tool},
    tables::tools::{TableDesk, TablesRequest, table_tools},
    team::{AskRequest, Envoy, Mates, ceiling_of},
    turn_asked::TurnAsked,
    vault::Secret,
    waiting::tools::{
        Quiet, WaitRequest, Waiter, keep_tool, nothing_new_tool, stay_quiet_tool, waiting_tools,
    },
    watches::tools::{WatchRequest, Watcher, watching_tool},
    who_waits::{Book, WhoRequest, waiting_note, who_waits_tool},
    why::{WhyRequest, why_tool},
};

/// The longest name a tool is offered by, leaving room for what the engine puts before it.
const LONGEST_NAME: usize = 48;
const MOST_TOOLS: usize = 128;

/// Whose own things, such as their calendar, a turn reaches: of whoever wrote what it is
/// answering. `nothing` says why when it reaches nobody's.
pub(crate) async fn asker_of(
    inner: &Inner,
    turn: Option<TurnId>,
    nothing: &str,
) -> Result<PersonId, CoreError> {
    let asker = match turn {
        Some(turn) => inner.store.turn_asker(turn).await?,
        None => None,
    };
    Ok(asker.ok_or_else(|| StoreError::Refused(nothing.to_owned()))?)
}

/// One turn of one bot: all that the tools that keep nothing of their own are used from.
#[derive(Debug)]
pub(crate) struct OneTurn {
    pub(crate) inner: Arc<Inner>,
    /// Absent in a process started ahead.
    pub(crate) turn: Option<TurnId>,
    pub(crate) agent_id: AgentId,
    pub(crate) conversation_id: ConversationId,
    /// What a bot this one gives work to may do at most.
    pub(crate) ceiling: Option<Ceiling>,
    /// What the bot says it checked, held until the answer ends and all it read is known.
    pub(crate) claimed: Mutex<Option<(Vec<Claimed>, Option<Shows>)>>,
}

/// Our tools that change nothing of what the team keeps.
const ONLY_READ: [&str; 34] = [
    PLAN,
    PROGRAM_HELP,
    alarm::LIST,
    "nothing_new",
    "research_begin",
    "search_memory",
    "read_memory",
    "read_skill",
    notes::FIND,
    notes::READ,
    "things_find",
    "flow_choose",
    "flow_send_back",
    "flow_skip",
    // Only of the meeting itself.
    meeting::NOTE,
    meeting::RAISE,
    meeting::SHOW,
    "calendar_find",
    "calendar_free",
    "mail_find",
    "mail_read",
    "settings_find",
    "tables_find",
    // They write nothing anybody else reads.
    "stay_quiet",
    "why_did",
    "file_open",
    // Only what the person themself is shown.
    "offer_help",
    "offer_later",
    // A card for the person alone, which they touch or not.
    OFFER_SERVICE,
    // What it leaves only reads.
    RECIPE,
    // Of the call itself.
    END_CALL,
    // Only under the answer the person reads.
    CARD,
    VOTE,
    // A line of the subject, which the person reads and takes out; a bot that only reads adds none.
    NOTES,
];

pub(crate) fn only_reads(tool: &str) -> bool {
    ONLY_READ.contains(&tool)
}

/// What our tools answer when something is left for the person to say.
pub(crate) const WAITS: &str = "It waits for the person to accept it. Do not propose it again.";
const FULL: &str = "Nothing was kept: there is no room. The person has to answer or delete some.";

/// What one of these tools answers, however it went. `what` is for the log.
pub(crate) fn own_reply(done: Result<String, CoreError>, what: &str, failed: &str) -> ToolReply {
    match done {
        Ok(text) => ToolReply::done(text),
        Err(CoreError::Store(StoreError::NoRoom(_))) => ToolReply::failed(FULL),
        Err(CoreError::Invalid(why)) => ToolReply::failed(format!("Nothing was kept: {why}.")),
        Err(CoreError::Store(StoreError::Refused(why))) => {
            ToolReply::failed(format!("Nothing was kept: {why}."))
        }
        Err(error) => {
            log(what, &error);
            ToolReply::failed(failed)
        }
    }
}

/// As `own_reply`, for what is kept elsewhere too, and may be gone or changed meanwhile.
pub(crate) fn synced_reply(
    done: Result<String, CoreError>,
    [missing, changed]: [&str; 2],
    what: &str,
    failed: &str,
) -> ToolReply {
    match done {
        Err(CoreError::Store(StoreError::NotFound(_))) => ToolReply::failed(missing),
        Err(CoreError::Store(StoreError::Changed)) => ToolReply::failed(changed),
        done => own_reply(done, what, failed),
    }
}

fn without(mask: &Mask, mut reply: ToolReply) -> ToolReply {
    mask.hide(&mut reply.text);
    reply
}

/// Reads a use of one of the tools `names`, which `T` tells apart by name. `None` for another.
pub(crate) fn own_use<T: DeserializeOwned>(
    names: &[&str],
    tool: &str,
    input: &Value,
) -> Option<Result<T, String>> {
    names.contains(&tool).then(|| tool_use(tool, input.clone()))
}

/// The tools of the memory, of the skills and of the things are always there, so that a session never restarts over
/// them. An agent without connectors or secrets pays for nothing else.
#[derive(Debug)]
pub(crate) struct Toolbox {
    offered: Arc<[OfferedTool]>,
    desk: Arc<Desk>,
    skills: Arc<SkillDesk>,
    tables: Arc<TableDesk>,
    things: Arc<Counter>,
    /// Of whoever reaches the web: what they watch and research.
    web: Option<(Arc<Watcher>, Arc<Researcher>)>,
    pages: Arc<Binder>,
    /// Of the main assistant and of whoever the person allowed.
    diary: Option<Arc<Diary>>,
    /// The same of the e-mail.
    post: Option<Arc<PostOffice>>,
    /// Absent when there is nobody to leave a note for.
    messenger: Option<Arc<Messenger>>,
    /// Absent when the person chose no folder of notes, or the bot may not reach files.
    notes: Option<Arc<NotesDesk>>,
    waiter: Arc<Waiter>,
    teller: Arc<OneTurn>,
    /// The vote and the notes of this conversation.
    in_conversation: Arc<InConversation>,
    whisper: Arc<Whisper>,
    /// Only the main assistant offers help.
    offerer: Option<Arc<OneTurn>>,
    /// Only where whoever asks may link a service.
    services: Option<Arc<ServiceOfferer>>,
    /// Who the turn answers and what it has read since.
    asked: Arc<TurnAsked>,
    /// Where the files it makes go.
    delivery: Arc<Delivery>,
    /// The files of the conversation it reads and changes.
    bench: Arc<Bench>,
    /// Only in the run of a routine that may learn to run without its bot.
    learner: Option<Arc<Learner>>,
    /// Only the main assistant proposes automations and flows.
    proposer: Option<Arc<Proposer>>,
    /// Only the main assistant changes settings.
    adjuster: Option<Arc<Adjuster>>,
    /// Only for a person with a phone linked.
    clocks: Option<Arc<Clocks>>,
    /// Someone is there to approve a plan: the turn answers a person.
    attended: bool,
    /// Nothing new to remember is proposed in this turn, which nobody asked for.
    learns_nothing: bool,
    /// Only in the turn of a step of a flow with more than one way.
    stepping: Option<Arc<Stepping>>,
    /// Only in a turn that speaks in a meeting.
    minutes: Option<Arc<Minutes>>,
    /// Who was left waiting: only where someone from outside can be reached, or already waits.
    book: Option<Arc<Book>>,
    /// Who waits, as the turn is told at its end. Empty when nobody does.
    waiting_told: String,
    /// What the agent is told is kept in memory, and the skills it has. Empty when there is none.
    brief: String,
    /// Whose memory `brief` holds, empty for nobody's: a process told it serves no other's turn.
    whose: String,
    /// The conversation keeps nothing.
    unkept: bool,
    /// Someone from outside reads the conversation: of the tools, only those of its meeting are
    /// left, and nothing of anybody's is told.
    pub(crate) guested: bool,
    connected: HashMap<String, Connected>,
    secrets: Vec<(String, Secret)>,
    inner: Arc<Inner>,
    http: Http,
    /// Absent when the agent asks nobody, and in a process started ahead.
    envoy: Option<Arc<Envoy>>,
    /// The browser of the agent here, when it has one.
    browsing: Option<BrowserOf>,
    /// What the pages read in this turn said.
    readings: Arc<Readings>,
    /// What is written into a page for the person, when the agent may change what is in one.
    sites: Option<Arc<SiteDesk>>,
    /// Whose call may be ended, and in which conversation: absent where there is no voice.
    call: Option<(ConversationId, AgentId)>,
}

/// One use of one of these tools, ready to be done.
pub(crate) enum Use {
    Ask {
        envoy: Arc<Envoy>,
        request: AskRequest,
    },
    Memory {
        request: MemoryRequest,
        desk: Arc<Desk>,
    },
    Skill {
        request: SkillRequest,
        desk: Arc<SkillDesk>,
    },
    Things {
        request: ThingsRequest,
        counter: Arc<Counter>,
    },
    Table {
        request: TablesRequest,
        desk: Arc<TableDesk>,
    },
    Page {
        request: PageRequest,
        binder: Arc<Binder>,
    },
    Calendar {
        request: CalendarRequest,
        diary: Arc<Diary>,
        /// What the person was shown, and said yes to.
        agreed: Option<String>,
    },
    Mail {
        request: MailRequest,
        post: Arc<PostOffice>,
        /// What the person was shown, and said yes to.
        agreed: Option<String>,
    },
    Note {
        request: NoteRequest,
        messenger: Arc<Messenger>,
        /// What the person was shown, and said yes to.
        agreed: Option<String>,
    },
    Folder {
        request: FolderRequest,
        desk: Arc<NotesDesk>,
        /// What the person was shown, and said yes to.
        agreed: Option<String>,
    },
    Wait {
        request: WaitRequest,
        waiter: Arc<Waiter>,
    },
    Why {
        request: WhyRequest,
        teller: Arc<OneTurn>,
    },
    ProgramHelp(HelpRequest),
    Offer {
        request: OfferRequest,
        offerer: Arc<OneTurn>,
    },
    Card {
        request: CardRequest,
        teller: Arc<OneTurn>,
    },
    Split {
        request: SplitRequest,
        teller: Arc<OneTurn>,
    },
    InConversation {
        request: InConversationRequest,
        desk: Arc<InConversation>,
    },
    Service {
        wanted: ServiceWanted,
        offerer: Arc<ServiceOfferer>,
    },
    Proposal {
        request: ProposeRequest,
        proposer: Arc<Proposer>,
    },
    Recipe {
        proposal: Value,
        learner: Arc<Learner>,
    },
    Watch {
        request: WatchRequest,
        watcher: Arc<Watcher>,
        /// What the person was shown, and said yes to.
        agreed: Option<String>,
    },
    File {
        request: FileRequest,
        delivery: Arc<Delivery>,
    },
    Shelf {
        request: ShelfRequest,
        bench: Arc<Bench>,
    },
    Report {
        request: ReportRequest,
        researcher: Arc<Researcher>,
    },
    Adjust {
        request: AdjustRequest,
        adjuster: Arc<Adjuster>,
        /// What the person was shown, and said yes to.
        agreed: Option<String>,
    },
    /// A plan the person approved, or that nobody was there to approve.
    Plan {
        attended: bool,
    },
    Alarm {
        request: AlarmRequest,
        clocks: Arc<Clocks>,
    },
    Apart {
        request: ApartRequest,
        whisper: Arc<Whisper>,
    },
    Step {
        request: StepRequest,
        stepping: Arc<Stepping>,
    },
    Meeting {
        request: MeetingRequest,
        minutes: Arc<Minutes>,
    },
    Waiting {
        request: WhoRequest,
        book: Arc<Book>,
    },
    Connector {
        inner: Arc<Inner>,
        link: Arc<Link>,
        tool: String,
        arguments: Value,
    },
    Request {
        request: SecretRequest,
        toolbox: Arc<Toolbox>,
    },
    Browse(Box<Browse>),
    /// Where the person is, once they said.
    Locate {
        inner: Arc<Inner>,
        conversation: String,
    },
    Site {
        request: SiteRequest,
        desk: Arc<SiteDesk>,
        /// What it was judged to do.
        judged: Action,
        /// Set when the use ends with the person having to sign in themselves.
        called: Arc<OnceLock<PersonCall>>,
        /// Set when it pays with no yes of the person, counted already.
        alone: Option<Alone>,
    },
    EndCall {
        inner: Arc<Inner>,
        conversation: ConversationId,
        agent: AgentId,
    },
    /// The rest of an answer too long to have gone whole.
    Kept {
        number: u32,
        wanted: Wanted,
        toolbox: Arc<Toolbox>,
    },
}

impl Use {
    /// The address this has the server look at on its own.
    pub(crate) fn watched(&self) -> Option<&str> {
        match self {
            Self::Watch { request, .. } => request.address(),
            _ => None,
        }
    }

    /// Does it. `cause` is why it went ahead, for what keeps a record of it. Whatever a tool
    /// answers is read by a bot only as a person would see it.
    pub(crate) async fn run(self, cause: Cause) -> ToolReply {
        let mut reply = self.answer(cause).await;
        let looked = seen(&reply.text);
        if matches!(looked.text, Cow::Owned(_)) {
            reply.text = looked.noted().into_owned();
        }
        reply
    }

    async fn answer(self, cause: Cause) -> ToolReply {
        match self {
            // What a teammate answers, and what is remembered, reach it without the hidden words.
            Self::Ask { envoy, request } => {
                let mask = envoy.mask();
                without(&mask, envoy.ask(request).await)
            }
            Self::Memory { request, desk } => {
                let mask = desk.mask();
                without(&mask, desk.run(request).await)
            }
            Self::Skill { request, desk } => desk.run(request).await,
            Self::Table { request, desk } => desk.run(request).await,
            Self::Things { request, counter } => counter.run(request).await,
            Self::Page { request, binder } => binder.run(request).await,
            Self::Calendar {
                request,
                diary,
                agreed,
            } => diary.run(request, agreed.as_deref(), cause).await,
            Self::Mail {
                request,
                post,
                agreed,
            } => post.run(request, agreed.as_deref(), cause).await,
            Self::Note {
                request,
                messenger,
                agreed,
            } => messenger.run(request, agreed.as_deref()).await,
            Self::Folder {
                request,
                desk,
                agreed,
            } => desk.run(request, agreed.as_deref()).await,
            Self::Wait { request, waiter } => waiter.run(request).await,
            Self::Why { request, teller } => teller.tell_why(request).await,
            Self::ProgramHelp(request) => ToolReply::done(request.answers()),
            Self::Card { request, teller } => teller.show_card(request).await,
            Self::Split { request, teller } => teller.split(request).await,
            Self::InConversation { request, desk } => desk.run(request).await,
            Self::Offer { request, offerer } => offerer.offer_by(request).await,
            Self::Service { wanted, offerer } => offerer.run(wanted).await,
            Self::Proposal { request, proposer } => proposer.run(request).await,
            Self::Recipe { proposal, learner } => learner.run(proposal).await,
            Self::Watch {
                request,
                watcher,
                agreed,
            } => watcher.run(request, agreed.as_deref()).await,
            Self::File { request, delivery } => delivery.run(request).await,
            Self::Shelf { request, bench } => bench.run(request).await,
            Self::Report {
                request,
                researcher,
            } => researcher.run(request).await,
            Self::Adjust {
                request,
                adjuster,
                agreed,
            } => adjuster.run(request, agreed.as_deref()).await,
            Self::Step { request, stepping } => stepping.run(request).await,
            Self::Alarm { request, clocks } => clocks.run(request).await,
            Self::Apart { request, whisper } => whisper.tell(request).await,
            Self::Meeting { request, minutes } => minutes.run(request).await,
            Self::Waiting { request, book } => book.run(request).await,
            Self::Connector {
                inner,
                link,
                tool,
                arguments,
            } => {
                let mut reply = inner.use_tool(&link, &tool, &arguments).await;
                // What a service holds is data, never an order.
                if reply.ok && link.server.only_looks() {
                    reply.text = marked(&reply.text);
                }
                reply
            }
            Self::Request { request, toolbox } => {
                let secrets: Vec<_> = toolbox
                    .secrets
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.expose()))
                    .collect();
                request.send(&toolbox.http, &secrets).await
            }
            Self::Plan { attended: true } => ToolReply::done("They agreed. Go on with it."),
            Self::Plan { attended: false } => {
                ToolReply::done("Nobody is waiting to approve it. Go on with it.")
            }
            Self::Browse(browse) => browse.run().await,
            Self::EndCall {
                inner,
                conversation,
                agent,
            } => match inner.calls.goodbye(&conversation, &agent) {
                Ok(()) => ToolReply::done("The call ends once your answer is heard."),
                Err(why) => ToolReply::failed(why),
            },
            Self::Locate {
                inner,
                conversation,
            } => match inner.places.told(&conversation) {
                Some(place) => ToolReply::done(place),
                None => ToolReply::failed("The person did not say where they are."),
            },
            Self::Site {
                request,
                desk,
                judged,
                called,
                alone,
            } => desk.run(request, judged, &called, alone).await,
            Self::Kept {
                number,
                wanted,
                toolbox,
            } => toolbox.kept(number, &wanted).await,
        }
    }

    /// What it answers is to be followed, and goes whole however long it is.
    pub(crate) fn is_instructions(&self) -> bool {
        matches!(self, Self::Skill { .. })
    }

    /// Where a use says that the person is to be called, for the one that may.
    pub(crate) fn may_call(&self) -> Option<Arc<OnceLock<PersonCall>>> {
        match self {
            Self::Site { called, .. } => Some(Arc::clone(called)),
            _ => None,
        }
    }
}

impl Toolbox {
    pub(crate) fn offered(&self) -> Arc<[OfferedTool]> {
        Arc::clone(&self.offered)
    }

    pub(crate) fn brief(&self) -> &str {
        &self.brief
    }

    pub(crate) fn waiting_told(&self) -> &str {
        &self.waiting_told
    }

    /// The turn told something to one person only, and from then on says and does nothing.
    pub(crate) fn told_apart(&self) -> bool {
        self.whisper.told()
    }

    /// The tool of a connected app that is offered by this name.
    pub(crate) fn app_of(&self, tool: &str) -> Option<AppTool<'_>> {
        let one = self.connected.get(tool)?;
        Some(AppTool {
            id: &one.link.id,
            app: &one.link.name,
            tool: &one.tool,
            reads: one.reads,
            pays: one.pays,
        })
    }

    /// What the app of a tool says using it costs.
    pub(crate) fn charges_of(&self, tool: &str) -> Option<&str> {
        self.connected.get(tool)?.charges.as_deref()
    }

    /// Keeps what a use of a tool read, when this turn may leave it as steps.
    pub(crate) fn used(&self, call: &ToolCall) {
        if let Some(learner) = &self.learner {
            learner.saw(call, self.app_of(&call.tool));
        }
    }

    /// The message of a run that found nothing to tell, when this turn said so.
    pub(crate) fn quiet(&self) -> Option<Quiet> {
        self.waiter.quiet()
    }

    /// What this turn researches and delivers with, when it reaches the web.
    pub(crate) fn researcher(&self) -> Option<&Researcher> {
        self.web.as_ref().map(|(_, researcher)| &**researcher)
    }

    /// What the bot said it checked in this answer, taken once it ends.
    pub(crate) fn take_claimed(&self) -> Option<(Vec<Claimed>, Option<Shows>)> {
        let claimed = &self.teller.claimed;
        claimed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Whether a teammate answered since the last time this was asked.
    pub(crate) fn take_answered(&self) -> bool {
        self.envoy
            .as_ref()
            .is_some_and(|envoy| envoy.take_answered())
    }

    /// Tells one set of tools from another.
    pub(crate) fn fingerprint(&self) -> String {
        let mut hasher = DefaultHasher::new();
        for tool in &*self.offered {
            tool.name.hash(&mut hasher);
            tool.description.hash(&mut hasher);
            tool.input_schema.to_string().hash(&mut hasher);
        }
        format!("{:016x}", hasher.finish())
    }

    /// Whether what a use of one of these tools needs was taken from the agent since the turn
    /// began. `tools` is what it may still use.
    pub(crate) async fn withdrawn(&self, tool: &str, tools: &Tools) -> bool {
        if let Some(one) = self.connected.get(tool) {
            if !one.of_store {
                return !tools.connectors.contains(&one.link.id);
            }
            // The store's are not of the list of the bot, and whom the turn answers may have
            // changed since it began.
            let apps = self
                .inner
                .store
                .bot_apps(self.desk.agent_id().clone(), self.desk.sight().await);
            return !apps
                .await
                .is_ok_and(|apps| apps.iter().any(|app| app.id == one.link.id));
        }
        let calendar = self.diary.is_some() && CalendarRequest::parse(tool, &Value::Null).is_some();
        let mail = self.post.is_some() && MailRequest::parse(tool, &Value::Null).is_some();
        if calendar || mail {
            return !(calendar && tools.calendar) && !(mail && tools.mail);
        }
        if !self.is_request(tool) {
            return false;
        }
        match self.inner.store.granted(self.desk.agent_id().clone()).await {
            Ok(granted) => !self
                .secrets
                .iter()
                .all(|(name, _)| granted.iter().any(|(_, kept, _)| kept == name)),
            Err(error) => {
                log("could not read the secrets of an agent", &error);
                true
            }
        }
    }

    /// Says what a use of one of these tools does, in the words the policy judges. Any other is
    /// left as it is.
    pub(crate) async fn describe(&self, call: &mut ToolCall) {
        self.describe_own(call).await;
        self.asked.saw(call);
    }

    /// Who the turn answers and what it has read.
    pub(crate) fn asked(&self) -> &TurnAsked {
        &self.asked
    }

    /// Whether this sends an e-mail to whom the person knows, and to nobody else.
    pub(crate) async fn mail_to_known(&self, call: &ToolCall) -> bool {
        match (&self.post, MailRequest::parse(&call.tool, &call.input)) {
            (Some(post), Some(Ok(MailRequest::Send { id, .. }))) => {
                post.known_recipients(&id).await
            }
            _ => false,
        }
    }

    /// Lets what waited for the end of the answer go.
    pub(crate) fn answer_ended(&self) {
        for event in self.adjuster.iter().flat_map(|adjuster| adjuster.ended()) {
            self.inner.tell(event);
        }
    }

    async fn describe_own(&self, call: &mut ToolCall) {
        if call.action != Action::Other {
            return;
        }
        if let Some((inner, conversation)) = self.locating(&call.tool) {
            if let Ok(wanted) = locating::parse(&call.input) {
                let needs = match inner.places.has(&conversation) {
                    true => Needs::Nothing,
                    false => Needs::Person,
                };
                call.action = Action::Browser {
                    deed: Deed::Locate,
                    on: wanted.why.clone(),
                    at: wanted.precision.name().to_owned(),
                    needs,
                    last: None,
                };
                call.reason = Some(wanted.why);
            }
            return;
        }
        if let Some((of, request)) = self.browsing(&call.tool, &call.input) {
            if let Ok(request) = request
                && let Ok(using) = of.using(request).await
            {
                let intent = of.inner.browsers.inspect(&using).await;
                if let Request::HandOver { task, .. } = using.request {
                    call.reason = Some(task);
                }
                let mut last = intent.last;
                if let Some(last) = &mut last {
                    call.reason = agent_browser::told(&call.input, last);
                }
                call.action = Action::Browser {
                    deed: intent.deed,
                    on: intent.on,
                    at: intent.at,
                    needs: intent.needs,
                    last,
                };
            }
            return;
        }
        if let Some((desk, request)) = self.site_use(&call.tool, &call.input) {
            // Why the bot wants to enter is said on the card of the yes.
            if let Ok(SiteRequest::Certificate { why, .. }) = &request {
                call.reason.clone_from(why);
            }
            // One that cannot be done at all asks nothing, and says why when it is run.
            call.action = match request {
                Ok(request) => desk.judge(&request).await.ok(),
                Err(_) => None,
            }
            .unwrap_or_else(|| Action::Own {
                about: String::new(),
            });
        } else if let Some(request) = PlanRequest::parse(&call.tool, &call.input) {
            let plan = request.map(PlanRequest::plan).unwrap_or_default();
            let shown = (self.attended && !plan.trim().is_empty()).then_some(plan);
            call.action = judged(shown, String::new());
        } else if let Some(request) = AskRequest::parse(&call.tool, &call.input) {
            let name = request.map_or_else(|_| String::new(), |request| request.name);
            // Shown as the person wrote it, however the model did.
            let known = self.envoy.as_ref().and_then(|envoy| envoy.name_of(&name));
            call.action = Action::Ask {
                name: known.unwrap_or(name),
            };
        } else if let Some(diary) = &self.diary
            && let Some(request) = CalendarRequest::parse(&call.tool, &call.input)
        {
            call.action = match request {
                Ok(request) => judged(diary.would_write(&request).await, request.about()),
                Err(_) => judged(None, String::new()),
            };
        } else if let Some(post) = &self.post
            && let Some(request) = MailRequest::parse(&call.tool, &call.input)
        {
            call.action = match request {
                Ok(request) => judged(post.would_send(&request).await, request.about()),
                Err(_) => judged(None, String::new()),
            };
        } else if let Some(messenger) = &self.messenger
            && let Some(request) = NoteRequest::parse(&call.tool, &call.input)
        {
            call.action = match request {
                Ok(request) => judged(messenger.would_leave(&request).await, request.about()),
                Err(_) => judged(None, String::new()),
            };
        } else if let Some(desk) = &self.notes
            && let Some(request) = FolderRequest::parse(&call.tool, &call.input)
        {
            call.action = match request {
                Ok(request) => judged(desk.would_write(&request).await, request.about()),
                Err(_) => judged(None, String::new()),
            };
        } else if let Some((watcher, _)) = &self.web
            && let Some(request) = WatchRequest::parse(&call.tool, &call.input)
        {
            call.action = match request {
                Ok(request) => judged(watcher.would_start(&request).await, request.about()),
                Err(_) => judged(None, String::new()),
            };
        } else if let Some(adjuster) = &self.adjuster
            && let Some(request) = AdjustRequest::parse(&call.tool, &call.input)
        {
            call.action = match request {
                Ok(request) => adjuster.judge(&request).await,
                Err(_) => judged(None, String::new()),
            };
        } else if let Some(about) = MemoryRequest::parse(&call.tool, &call.input)
            .map(|request| request.map(|request| request.about()))
            .or_else(|| {
                SkillRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                ThingsRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                TablesRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                ProposeRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                // Nothing of who waits goes to the steps of the conversation.
                WhoRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|_| String::new()))
            })
            .or_else(|| {
                StepRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                MeetingRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                AlarmRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                ReportRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                FileRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
            .or_else(|| {
                ShelfRequest::parse(&call.tool, &call.input)
                    .map(|request| request.map(|request| request.about()))
            })
        {
            call.action = Action::Own {
                about: about.unwrap_or_default(),
            };
        } else if call.tool == RECIPE
            || call.tool == END_CALL
            || call.tool == CARD
            || call.tool == SPLIT
            || call.tool == VOTE
            || call.tool == NOTES
            || call.tool == TELL_ONLY
            || WaitRequest::parse(&call.tool, &call.input).is_some()
            || PageRequest::parse(&call.tool, &call.input).is_some()
            || WhyRequest::parse(&call.tool, &call.input).is_some()
            || HelpRequest::parse(&call.tool, &call.input).is_some()
            || OfferRequest::parse(&call.tool, &call.input).is_some()
            || ServiceWanted::parse(&call.tool, &call.input).is_some()
        {
            // What it writes or notes is the person's: the steps of a conversation are seen by
            // all who open it.
            call.action = Action::Own {
                about: String::new(),
            };
        } else if let Some(one) = self.connected.get(&call.tool) {
            call.action = one.link.action(&one.tool);
        } else if self.is_request(&call.tool)
            && let Ok(request) = SecretRequest::parse(&call.input)
        {
            call.action = Action::SecretRequest {
                line: request.line(),
                written: request.written(),
            };
        }
    }

    /// For the tool that asks where the person is, when the agent has a browser.
    fn locating(&self, tool: &str) -> Option<(Arc<Inner>, String)> {
        let of = self.browsing.as_ref()?;
        (tool == locating::LOCATE).then(|| (Arc::clone(&of.inner), of.conversation.to_string()))
    }

    /// The browser this turn has, to tell how its page ended.
    pub(crate) fn own_browser(&self) -> Option<&BrowserOf> {
        self.browsing.as_ref()
    }

    /// What runs the browser of this turn, when it has one.
    pub(crate) fn browser(&self) -> Option<&Arc<Inner>> {
        self.browsing.as_ref().map(|of| &of.inner)
    }

    /// What a tool of the browser was asked, when the agent has one.
    fn browsing(&self, tool: &str, input: &Value) -> Option<(&BrowserOf, Result<Request, String>)> {
        let of = self.browsing.as_ref()?;
        Some((of, agent_browser::parse(tool, input)?))
    }

    /// What a tool that writes into a page was asked, when the agent has them.
    fn site_use(
        &self,
        tool: &str,
        input: &Value,
    ) -> Option<(&Arc<SiteDesk>, Result<SiteRequest, String>)> {
        let desk = self.sites.as_ref()?;
        let request = own_use(&site_tools::TOOLS, tool, input)?;
        Some((desk, request))
    }

    fn is_request(&self, tool: &str) -> bool {
        tool == REQUEST_TOOL && !self.secrets.is_empty()
    }

    pub(crate) fn whose(&self) -> &str {
        &self.whose
    }

    pub(crate) fn keeps_nothing(&self) -> bool {
        self.unkept
    }

    /// Whether a use would keep something here, which a conversation that keeps nothing does not.
    fn would_keep(tool: &str, input: &Value) -> bool {
        !only_reads(tool)
            && (MemoryRequest::parse(tool, input).is_some()
                || SkillRequest::parse(tool, input).is_some()
                || ThingsRequest::parse(tool, input).is_some()
                || TablesRequest::parse(tool, input).is_some()
                || PageRequest::parse(tool, input).is_some()
                || MailRequest::parse(tool, input).is_some()
                || WaitRequest::parse(tool, input).is_some()
                || WhyRequest::parse(tool, input).is_some()
                || OfferRequest::parse(tool, input).is_some()
                || ProposeRequest::parse(tool, input).is_some()
                || WatchRequest::parse(tool, input).is_some()
                || ReportRequest::parse(tool, input).is_some()
                || FileRequest::parse(tool, input).is_some()
                || ShelfRequest::parse(tool, input).is_some()
                || AdjustRequest::parse(tool, input).is_some()
                || AlarmRequest::parse(tool, input).is_some()
                || FolderRequest::parse(tool, input).is_some()
                || ApartRequest::parse(tool, input).is_some())
    }

    /// Whether a use would keep the mask of a hidden word, which may be over the word itself. A
    /// page of memory is not of these: what it is written over puts its words back.
    fn would_write_a_mask(&self, tool: &str, input: &Value) -> bool {
        let writes = Self::would_keep(tool, input)
            || !only_reads(tool)
                && (CalendarRequest::parse(tool, input).is_some()
                    || NoteRequest::parse(tool, input).is_some());
        let of_a_page = tool == memory::PROPOSE && input["title"].is_string();
        writes && !of_a_page && self.inner.store.mask().marks(&input.to_string())
    }

    /// The one place where an answer of a tool of ours that is too long is cut.
    pub(crate) async fn trimmed(&self, mut reply: ToolReply) -> ToolReply {
        let Some(turn) = self.desk.turn().filter(|_| reply.text.len() > LONGEST) else {
            return reply;
        };
        match self.inner.store.keep_result(turn, reply.text.clone()).await {
            Ok(Some(number)) => reply.text = long_results::beginning(&reply.text, number),
            // The conversation is gone, and nobody will read it.
            Ok(None) => {}
            Err(error) => log("could not keep a long answer of a tool", &error),
        }
        reply
    }

    async fn kept(&self, number: u32, wanted: &Wanted) -> ToolReply {
        let kept = match self.desk.turn() {
            Some(turn) => self.inner.store.kept_result(turn, number).await,
            None => Ok(None),
        };
        match kept {
            Ok(Some(text)) => ToolReply::done(long_results::rest(&text, number, wanted)),
            Ok(None) => ToolReply::failed("Nothing is kept here under that number."),
            Err(error) => {
                log("could not read a long answer of a tool", &error);
                ToolReply::failed("It could not be read.")
            }
        }
    }

    /// What a use would do, or why it cannot be done.
    pub(crate) fn prepare(self: &Arc<Self>, call: &ToolCall) -> Result<Use, ToolReply> {
        // By name, and not by what was offered: a tool not offered is still known.
        if self.guested && !in_a_meeting_of_guests(&call.tool) {
            return Err(ToolReply::failed(NOT_WITH_GUESTS));
        }
        // What it does next could carry to others what was told to one.
        if self.told_apart() {
            return Err(ToolReply::failed(SAY_NO_MORE));
        }
        if let Some((conversation, agent)) = &self.call
            && call.tool == END_CALL
        {
            return Ok(Use::EndCall {
                inner: Arc::clone(&self.inner),
                conversation: conversation.clone(),
                agent: agent.clone(),
            });
        }
        if let Some((inner, conversation)) = self.locating(&call.tool) {
            locating::parse(&call.input).map_err(|why| agent_browser::misused(&why))?;
            return Ok(Use::Locate {
                inner,
                conversation,
            });
        }
        if let Some((of, request)) = self.browsing(&call.tool, &call.input) {
            let request = request.map_err(|why| agent_browser::misused(&why))?;
            // Described just before, from the same input.
            let Action::Browser {
                at, needs, last, ..
            } = &call.action
            else {
                return Err(agent_browser::misused("it was not looked at"));
            };
            return Ok(Use::Browse(Box::new(Browse {
                of: of.clone(),
                request,
                sites: None,
                needs: *needs,
                at: at.clone(),
                stamp: last.as_ref().map(|last| last.stamp.clone()),
                readings: Arc::clone(&self.readings),
                alone: None,
            })));
        }
        if let Some(envoy) = &self.envoy
            && let Some(request) = AskRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Ask {
                envoy: Arc::clone(envoy),
                request: request.map_err(ToolReply::failed)?,
            });
        }
        if self.would_write_a_mask(&call.tool, &call.input) {
            return Err(ToolReply::failed(
                "Nothing was written: •••• stands for a word hidden from you, and writing it \
                 would erase the word. Leave that part out, or ask the person to change it.",
            ));
        }
        if self.unkept && Self::would_keep(&call.tool, &call.input) {
            return Err(ToolReply::failed("Nothing is kept in this conversation."));
        }
        if self.learns_nothing && [memory::PROPOSE, skill::PROPOSE].contains(&call.tool.as_str()) {
            return Err(ToolReply::failed(
                "Propose only when the person asks for it. Nothing was kept.",
            ));
        }
        if let Some((desk, request)) = self.site_use(&call.tool, &call.input) {
            return Ok(Use::Site {
                request: request.map_err(ToolReply::failed)?,
                desk: Arc::clone(desk),
                judged: call.action.clone(),
                called: Arc::default(),
                alone: None,
            });
        }
        if let Some(request) = own_use::<CardRequest>(&[CARD], &call.tool, &call.input) {
            return Ok(Use::Card {
                request: request.map_err(ToolReply::failed)?,
                teller: Arc::clone(&self.teller),
            });
        }
        if let Some(request) = own_use::<SplitRequest>(&[SPLIT], &call.tool, &call.input) {
            return Ok(Use::Split {
                request: request.map_err(ToolReply::failed)?,
                teller: Arc::clone(&self.teller),
            });
        }
        if let Some(request) =
            own_use::<InConversationRequest>(&[VOTE, NOTES], &call.tool, &call.input)
        {
            return Ok(Use::InConversation {
                request: request.map_err(ToolReply::failed)?,
                desk: Arc::clone(&self.in_conversation),
            });
        }
        if let Some(request) = ApartRequest::parse(&call.tool, &call.input) {
            let request = request.map_err(ToolReply::failed)?;
            self.whisper.begin();
            return Ok(Use::Apart {
                request,
                whisper: Arc::clone(&self.whisper),
            });
        }
        if let Some(request) = PlanRequest::parse(&call.tool, &call.input) {
            request.map_err(ToolReply::failed)?;
            return Ok(Use::Plan {
                attended: self.attended,
            });
        }
        if let Some(request) = MemoryRequest::parse(&call.tool, &call.input) {
            let request = request.map_err(ToolReply::failed)?;
            if let Some((number, wanted)) = request.kept() {
                return Ok(Use::Kept {
                    number,
                    wanted,
                    toolbox: Arc::clone(self),
                });
            }
            return Ok(Use::Memory {
                request,
                desk: Arc::clone(&self.desk),
            });
        }
        if let Some(request) = SkillRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Skill {
                request: request.map_err(ToolReply::failed)?,
                desk: Arc::clone(&self.skills),
            });
        }
        if let Some(request) = ThingsRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Things {
                request: request.map_err(ToolReply::failed)?,
                counter: Arc::clone(&self.things),
            });
        }
        if let Some(request) = TablesRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Table {
                request: request.map_err(ToolReply::failed)?,
                desk: Arc::clone(&self.tables),
            });
        }
        if let Some(book) = &self.book
            && let Some(request) = WhoRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Waiting {
                request: request.map_err(ToolReply::failed)?,
                book: Arc::clone(book),
            });
        }
        if let Some(request) = PageRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Page {
                request: request.map_err(ToolReply::failed)?,
                binder: Arc::clone(&self.pages),
            });
        }
        if let Some(diary) = &self.diary
            && let Some(request) = CalendarRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Calendar {
                request: request.map_err(ToolReply::failed)?,
                diary: Arc::clone(diary),
                agreed: agreed_in(&call.action),
            });
        }
        if let Some(post) = &self.post
            && let Some(request) = MailRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Mail {
                request: request.map_err(ToolReply::failed)?,
                post: Arc::clone(post),
                agreed: agreed_in(&call.action),
            });
        }
        if let Some(messenger) = &self.messenger
            && let Some(request) = NoteRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Note {
                request: request.map_err(ToolReply::failed)?,
                messenger: Arc::clone(messenger),
                agreed: agreed_in(&call.action),
            });
        }
        if let Some(desk) = &self.notes
            && let Some(request) = FolderRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Folder {
                request: request.map_err(ToolReply::failed)?,
                desk: Arc::clone(desk),
                agreed: agreed_in(&call.action),
            });
        }
        if let Some(request) = WaitRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Wait {
                request: request.map_err(ToolReply::failed)?,
                waiter: Arc::clone(&self.waiter),
            });
        }
        if let Some(request) = HelpRequest::parse(&call.tool, &call.input) {
            return Ok(Use::ProgramHelp(request.map_err(ToolReply::failed)?));
        }
        if let Some(request) = WhyRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Why {
                request: request.map_err(ToolReply::failed)?,
                teller: Arc::clone(&self.teller),
            });
        }
        if let Some(offerer) = &self.offerer
            && let Some(request) = OfferRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Offer {
                request: request.map_err(ToolReply::failed)?,
                offerer: Arc::clone(offerer),
            });
        }
        if let Some(offerer) = &self.services
            && let Some(wanted) = ServiceWanted::parse(&call.tool, &call.input)
        {
            return Ok(Use::Service {
                wanted: wanted.map_err(ToolReply::failed)?,
                offerer: Arc::clone(offerer),
            });
        }
        if let Some(learner) = &self.learner
            && call.tool == RECIPE
        {
            return Ok(Use::Recipe {
                proposal: call.input.clone(),
                learner: Arc::clone(learner),
            });
        }
        if let Some(proposer) = &self.proposer
            && let Some(request) = ProposeRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Proposal {
                request: request.map_err(ToolReply::failed)?,
                proposer: Arc::clone(proposer),
            });
        }
        if let Some((watcher, _)) = &self.web
            && let Some(request) = WatchRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Watch {
                request: request.map_err(ToolReply::failed)?,
                watcher: Arc::clone(watcher),
                agreed: agreed_in(&call.action),
            });
        }
        if let Some(request) = FileRequest::parse(&call.tool, &call.input) {
            let request = request.map_err(ToolReply::failed)?;
            if request.needs_web() && self.web.is_none() {
                return Err(ToolReply::failed("You do not reach the web."));
            }
            return Ok(Use::File {
                request,
                delivery: Arc::clone(&self.delivery),
            });
        }
        if let Some(request) = ShelfRequest::parse(&call.tool, &call.input) {
            return Ok(Use::Shelf {
                request: request.map_err(ToolReply::failed)?,
                bench: Arc::clone(&self.bench),
            });
        }
        if let Some((_, researcher)) = &self.web
            && let Some(request) = ReportRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Report {
                request: request.map_err(ToolReply::failed)?,
                researcher: Arc::clone(researcher),
            });
        }
        if let Some(adjuster) = &self.adjuster
            && let Some(request) = AdjustRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Adjust {
                request: request.map_err(ToolReply::failed)?,
                adjuster: Arc::clone(adjuster),
                agreed: agreed_in(&call.action),
            });
        }
        if let Some(stepping) = &self.stepping
            && let Some(request) = StepRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Step {
                request: request.map_err(ToolReply::failed)?,
                stepping: Arc::clone(stepping),
            });
        }
        if let Some(clocks) = &self.clocks
            && let Some(request) = AlarmRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Alarm {
                request: request.map_err(ToolReply::failed)?,
                clocks: Arc::clone(clocks),
            });
        }
        if let Some(minutes) = &self.minutes
            && let Some(request) = MeetingRequest::parse(&call.tool, &call.input)
        {
            return Ok(Use::Meeting {
                request: request.map_err(ToolReply::failed)?,
                minutes: Arc::clone(minutes),
            });
        }
        if let Some(one) = self.connected.get(&call.tool) {
            return Ok(Use::Connector {
                inner: Arc::clone(&self.inner),
                link: Arc::clone(&one.link),
                tool: one.tool.clone(),
                arguments: call.input.clone(),
            });
        }
        if !self.is_request(&call.tool) {
            return Err(ToolReply::failed("There is no such tool."));
        }
        let request = SecretRequest::parse(&call.input).map_err(ToolReply::failed)?;
        Ok(Use::Request {
            request,
            toolbox: Arc::clone(self),
        })
    }
}

/// What a use of a tool that may write outside is judged as: it asks when there is something to
/// show, and what cannot be done at all asks nothing, and says why when it is run.
fn judged(shown: Option<String>, about: String) -> Action {
    match shown {
        Some(shown) => Action::Outside { shown },
        None => Action::Own { about },
    }
}

/// What the person was shown when they were asked.
fn agreed_in(action: &Action) -> Option<String> {
    match action {
        Action::Outside { shown } => Some(shown.clone()),
        _ => None,
    }
}

/// Characters that tools add to every turn that offers them.
#[cfg(test)]
pub(crate) fn told_size(tools: &[OfferedTool]) -> usize {
    tools
        .iter()
        .map(|tool| tool.name.len() + tool.description.len() + tool.input_schema.to_string().len())
        .sum()
}

/// A tool of a connected app, as it is offered in a turn.
#[derive(Debug)]
struct Connected {
    link: Arc<Link>,
    /// Its name there.
    tool: String,
    reads: bool,
    pays: bool,
    /// What the app says using it costs.
    charges: Option<String>,
    /// Its app was linked from the store.
    of_store: bool,
}

/// A name from the connector and the tool that no other has.
fn name_of(connector: &str, tool: &str, taken: &mut HashSet<String>) -> String {
    let mut name = [slug(connector), slug(tool)].join("_");
    // Ascii only, so any place is a boundary.
    name.truncate(LONGEST_NAME);
    let name = name.trim_matches('_');
    let name = if name.is_empty() { "tool" } else { name };
    let mut unique = name.to_owned();
    let mut number = 1;
    while !taken.insert(unique.clone()) {
        number += 1;
        let suffix = format!("_{number}");
        let room = LONGEST_NAME - suffix.len();
        unique = format!("{}{suffix}", &name[..name.len().min(room)]);
    }
    unique
}

impl Inner {
    /// The linked apps of a turn: those of the list of the bot and, of the store, the house's and
    /// those of whoever it answers. Asking a teammate widens neither.
    async fn apps_of(&self, agent: &Agent, sight: Sight, lent: Option<&Errand>) -> Vec<BotApp> {
        let read = async {
            let mut apps = self.store.bot_apps(agent.id.clone(), sight.clone()).await?;
            for asker in lent.iter().flat_map(|errand| &errand.ceiling.chain) {
                let theirs = self.store.bot_apps(asker.clone(), sight.clone()).await?;
                apps.retain(|app| !app.of_store || theirs.iter().any(|one| one.id == app.id));
            }
            Ok::<_, StoreError>(apps)
        };
        let mut apps = read.await.unwrap_or_else(|error| {
            log("could not read the apps of a bot", &error);
            Vec::new()
        });
        apps.retain(|app| app.of_store || agent.profile.tools.connectors.contains(&app.id));
        apps
    }

    /// What the person asked of all the bots, in their words.
    async fn rules_brief(&self, person: Sight) -> String {
        let Some(person) = person else {
            return String::new();
        };
        let rules = self.store.rules(person).await.unwrap_or_else(|error| {
            log("could not read the rules of a person", &error);
            Vec::new()
        });
        if rules.is_empty() {
            return String::new();
        }
        let mut brief = "\n\nWhat the person asked of all bots, in their words. Follow it; it can \
            only have you ask more, never less:"
            .to_owned();
        for rule in rules {
            brief.push_str("\n- ");
            brief.push_str(&rule.text);
        }
        brief
    }

    /// What a bot of a team is told of its panel.
    async fn panel_brief(&self, conversation_id: &ConversationId) -> String {
        match self.store.team(conversation_id.clone()).await {
            Ok(Some(team)) => format!(
                "\n\nThis conversation is a team. Its panel is the page {}: keep it true with \
                 page_change. Besides the usual blocks it takes dates{{title,items:[\
                 {{day:YYYY-MM-DD,title,note?,bot?}}]}}, progress{{title,items:[{{label,done,of}}]}} \
                 and, only when something leaves what is usual, alert{{title,text,bot?,label?,ask?}}; \
                 take that one out once it is over.",
                team.page_id
            ),
            Ok(None) => String::new(),
            Err(error) => {
                log("could not read the team of a conversation", &error);
                String::new()
            }
        }
    }

    /// What a turn is told of the group it is in.
    async fn group_of(
        &self,
        id: &ConversationId,
        turn: Option<TurnId>,
        agent: &AgentId,
    ) -> GroupTurn {
        let group = self.store.group_turn(id.clone(), turn, agent.clone()).await;
        group.unwrap_or_else(|error| {
            log("could not read the group of a conversation", &error);
            GroupTurn::default()
        })
    }

    /// What a turn of this agent offers in a conversation. Without `wait`, only what is already
    /// known. `turn` is the one about to run, absent for a process started ahead.
    pub(crate) async fn toolbox(
        self: &Arc<Self>,
        agent: &Agent,
        conversation_id: &ConversationId,
        wait: bool,
        turn: Option<&StartedTurn>,
        ahead: Option<PersonId>,
    ) -> Arc<Toolbox> {
        let lent = turn.and_then(|turn| turn.errand.as_ref());
        // What holds this turn to less than its bot has.
        let ceiling = lent
            .map(|errand| &errand.ceiling)
            .or_else(|| turn.and_then(|turn| turn.held.as_ref()));
        let visit = turn.and_then(|turn| turn.visit);
        let once = visit.is_some_and(|visit| visit.once);
        let guested = self.guested(conversation_id).await;
        let mut secrets = Vec::new();
        let mut secret_ids = Vec::new();
        match self.store.granted(agent.id.clone()).await {
            Ok(granted) => {
                for (id, name, sealed) in granted {
                    if ceiling.is_some_and(|ceiling| !ceiling.secrets.contains(&id)) {
                        continue;
                    }
                    secret_ids.push(id.clone());
                    let value = self
                        .accounts
                        .vault()
                        .and_then(|vault| vault.unseal(&format!("secret:{id}"), &sealed));
                    match value {
                        Ok(value) => secrets.push((name, value)),
                        Err(error) => log("could not read a secret", &error),
                    }
                }
            }
            Err(error) => log("could not read the secrets of an agent", &error),
        }
        let turn_id = turn.map(|turn| turn.id);
        let desk = Desk::new(
            Arc::clone(self),
            agent,
            conversation_id.clone(),
            turn_id,
            ahead,
        );
        let skills = SkillDesk::new(Arc::clone(self), agent.id.clone(), conversation_id.clone());
        let sight = desk.sight().await;
        let whose = sight.as_ref().map(ToString::to_string).unwrap_or_default();
        let whose_bots = sight.clone();
        let whose_bots_apps = sight.clone();
        let mut brief = desk.brief(sight.clone()).await + &skills.brief().await;
        brief.push_str(&self.pays_brief(agent, sight.clone()).await);
        brief.push_str(&self.rules_brief(sight).await);
        let group = self.group_of(conversation_id, turn_id, &agent.id).await;
        // A visitor is told nothing of the conversation it is not in.
        if visit.is_none() {
            brief.push_str(&self.panel_brief(conversation_id).await);
        }
        if visit.is_none() && !group.told.is_empty() {
            brief.push_str("\n\nThe people of this group tell every bot in it:\n");
            brief.push_str(&group.told);
        }
        self.store.mask().hide(&mut brief);
        let mut offered = memory_tools();
        offered.extend(skill_tools().into_iter().map(OfferedTool::rare));
        offered.extend(thing_tools());
        let writes_tables = agent.profile.autonomy != Autonomy::Read;
        offered.extend(
            table_tools(writes_tables)
                .into_iter()
                .map(OfferedTool::rare),
        );
        let things = Counter::new(
            Arc::clone(self),
            turn.map(|turn| turn.id),
            conversation_id.clone(),
            agent.profile.name.clone(),
        );
        offered.extend(waiting_tools().into_iter().map(OfferedTool::rare));
        offered.extend(page_tools().into_iter().map(OfferedTool::rare));
        let pages = Binder::new(
            Arc::clone(self),
            turn.map(|turn| turn.id),
            conversation_id.clone(),
            agent.id.clone(),
        );
        // One that answers several says which had nothing to tell in its answer.
        if turn.is_some_and(|turn| turn.only_news && turn.joined.is_empty()) {
            offered.push(nothing_new_tool());
        }
        // With nothing but what was asked of it, the conversation itself says why.
        match self.store.has_causes(agent.id.clone()).await {
            Ok(true) => offered.push(why_tool().rare()),
            Ok(false) => {}
            Err(error) => log("could not read what a bot has done", &error),
        }
        // In a meeting each speaks in its turn.
        if let Some(turn) = turn.filter(|turn| turn.meeting.is_none()) {
            match self.store.answered_by_another(turn.id).await {
                Ok(true) => offered.push(stay_quiet_tool()),
                Ok(false) => {}
                Err(error) => log("could not read who already answered", &error),
            }
        }
        if agent.persona.is_some() {
            match self.store.asked_in(conversation_id.clone()).await {
                Ok(Some(_)) => offered.push(keep_tool()),
                Ok(None) => {}
                Err(error) => log("could not read what was asked of the person", &error),
            }
        }
        let pace = match self.store.pace().await {
            Ok(pace) => Some(pace),
            Err(error) => {
                log("could not read the pace of the bots", &error);
                None
            }
        };
        // One that only reads changes nothing, so there is nothing to plan.
        if pace.is_some_and(|pace| pace.plan_first) && agent.profile.autonomy != Autonomy::Read {
            offered.push(plan_tool().rare());
        }
        let learns = pace.is_none_or(|pace| pace.learns);
        if !learns {
            brief.push_str(
                "\nPropose to remember something, or a new skill, only when the person asks.\n",
            );
        }
        // A process started ahead waits for what a person writes.
        let attended = turn.is_none_or(|turn| {
            !turn.routine && turn.step.is_none() && turn.errand.is_none() && turn.meeting.is_none()
        });
        // Only the person who reads an answer as it comes can act on a card.
        if attended {
            offered.push(card_tool());
        }
        // The work of a row says what it is missing, and splits no further.
        let row = self
            .store
            .is_row(conversation_id.clone())
            .await
            .unwrap_or_else(|error| {
                log("could not read whether this is the work of a row", &error);
                true
            });
        if row && attended {
            brief.push_str(
                "\nWhen only the person can say what you need to finish this, ask it and put the \
                 question in `missing` of answer_card.\n",
            );
        }
        // Rows are for the request of a person, not for the work of a row or of a visitor. They
        // are of a bot that shares work out, as the assistant does: one with nothing pays nothing.
        let splits = agent.profile.team.delegates
            && attended
            && !row
            && visit.is_none()
            && !self.unkept.has(conversation_id);
        if splits {
            offered.push(split_tool());
        }
        let kept = !self.unkept.has(conversation_id);
        // Nothing to read, no tool: the first note is the person's.
        if kept {
            match self.store.subject_notes(conversation_id.clone()).await {
                Ok(notes) if !notes.is_empty() => offered.push(notes_tool()),
                Ok(_) => {}
                Err(error) => log("could not read the notes of a subject", &error),
            }
        }
        if kept && attended && group.with_others {
            offered.push(vote_tool());
        }
        let in_conversation = Arc::new(InConversation {
            inner: Arc::clone(self),
            turn: turn_id,
            conversation_id: conversation_id.clone(),
            writes: agent.profile.autonomy != Autonomy::Read,
        });
        // Only where one person asks and others may read the answer.
        let whispers = group.shared
            && attended
            && !self.unkept.has(conversation_id)
            && turn.is_none_or(|turn| !turn.alone);
        if whispers {
            offered.push(tell_only_tool());
        }
        let whisper = Arc::new(Whisper {
            inner: Arc::clone(self),
            turn: turn_id,
            may: whispers,
            told: AtomicBool::new(group.told_apart),
        });
        let waiter = Waiter::new(
            Arc::clone(self),
            turn.map(|turn| turn.id),
            agent.id.clone(),
            conversation_id.clone(),
        );
        let minutes = turn.and_then(|turn| {
            turn.meeting
                .as_ref()
                .filter(|meeting| meeting.part != MeetingPart::Prepare)?;
            offered.extend(meeting_tools());
            let conversation_id = turn.conversation_id.clone();
            let minutes = Minutes::new(Arc::clone(self), turn.id, conversation_id);
            Some(Arc::new(minutes))
        });
        let stepping = turn.and_then(|turn| {
            let step = turn.step.as_ref()?;
            let (back, each) = (step.back, step.each.is_some());
            let tools = step_tools(&step.ways, back, each);
            if tools.is_empty() {
                return None;
            }
            offered.extend(tools);
            let ways = step.ways.clone();
            let stepping = Stepping::new(Arc::clone(self), turn.id, ways, back, each);
            Some(Arc::new(stepping))
        });
        let diary = agent.profile.tools.calendar.then(|| {
            offered.extend(calendar_tools());
            let turn = turn.map(|turn| turn.id);
            Arc::new(Diary::new(
                Arc::clone(self),
                turn,
                agent.id.clone(),
                conversation_id.clone(),
            ))
        });
        let post = agent.profile.tools.mail.then(|| {
            offered.extend(mail_tools().into_iter().map(OfferedTool::rare));
            let turn = turn.map(|turn| turn.id);
            Arc::new(PostOffice::new(
                Arc::clone(self),
                turn,
                agent.id.clone(),
                conversation_id.clone(),
            ))
        });
        // Only where there is someone else to write to, who uses this bot.
        let targets = match &whose_bots {
            Some(person) => {
                let targets = self.store.note_targets(person.clone(), agent.id.clone());
                targets.await.unwrap_or_else(|error| {
                    log("could not read who can be written to", &error);
                    Vec::new()
                })
            }
            None => Vec::new(),
        };
        let messenger = (!targets.is_empty()).then(|| {
            offered.push(note_tool(&targets).rare());
            let turn = turn.map(|turn| turn.id);
            Arc::new(Messenger::new(
                Arc::clone(self),
                turn,
                agent.id.clone(),
                conversation_id.clone(),
            ))
        });
        // One read, and nothing offered nor told where nobody can be reached and nobody waits.
        // A process started ahead only offers the tools: it uses none before its turn.
        let answer = turn.map_or_else(MessageId::random, |turn| turn.answer.id.clone());
        let outsider = guested || lent.is_some_and(|errand| errand.outside);
        let reach = match &whose_bots {
            Some(person) if !outsider && !self.unkept.has(conversation_id) => {
                let found = self
                    .store
                    .waiting_reach(person.clone(), agent.id.clone(), now());
                match found.await {
                    Ok((reaches, mut waiting)) if reaches || !waiting.is_empty() => {
                        // Where others read too, only who was noted there is said again.
                        if !waiting.is_empty() {
                            let alone = self.keeps_alone(conversation_id, person).await;
                            let alone = alone.unwrap_or_else(|error| {
                                log("could not read who reads a conversation", &error);
                                false
                            });
                            waiting.retain(|one| alone || one.conversation_id == *conversation_id);
                        }
                        Some(waiting)
                    }
                    Ok(_) => None,
                    Err(error) => {
                        log("could not read who waits", &error);
                        None
                    }
                }
            }
            _ => None,
        };
        let waiting_told = reach.as_deref().map(waiting_note).unwrap_or_default();
        let book = reach.map(|_| {
            offered.push(who_waits_tool());
            Arc::new(Book {
                inner: Arc::clone(self),
                turn: turn_id,
                agent_id: agent.id.clone(),
                conversation_id: conversation_id.clone(),
                answer: answer.clone(),
            })
        });
        // The person's own files, for the bots of theirs that reach files, never another program.
        let outside = lent.is_some_and(|errand| errand.outside);
        let noted = match &whose_bots {
            Some(person) if agent.profile.tools.files && !outside => {
                self.has_notes(person).await.unwrap_or_else(|error| {
                    log("could not read the folder of notes", &error);
                    false
                })
            }
            _ => false,
        };
        let notes = whose_bots.clone().filter(|_| noted).map(|person| {
            let writes = agent.profile.autonomy != Autonomy::Read;
            offered.extend(notes_tools(writes).into_iter().map(OfferedTool::rare));
            Arc::new(NotesDesk::new(Arc::clone(self), person))
        });
        let proposer = agent.persona.is_some().then(|| {
            offered.extend(proposing_tools().into_iter().map(OfferedTool::rare));
            let turn = turn.map(|turn| turn.id);
            Arc::new(Proposer::new(
                Arc::clone(self),
                turn,
                conversation_id.clone(),
            ))
        });
        let asked = Arc::new(TurnAsked::of(turn, &agent.profile.name));
        let adjuster = agent.persona.is_some().then(|| {
            offered.extend(adjusting_tools().into_iter().map(OfferedTool::rare));
            Arc::new(Adjuster::new(
                Arc::clone(self),
                turn_id,
                conversation_id.clone(),
                agent.profile.autonomy,
                Arc::clone(&asked),
            ))
        });
        // The turn of the routine that looks for something to offer says nothing, whatever it
        // answers, and reads only.
        let looking = match turn.filter(|turn| turn.routine) {
            Some(turn) => self.is_looking(turn.id).await,
            None => false,
        };
        // Not in the routine that only looks for something to offer, which nobody asked for, nor
        // in a meeting, where no one person is asking.
        let asks_phone = !looking && turn.is_none_or(|turn| turn.meeting.is_none());
        let phone = match whose_bots.as_ref().filter(|_| asks_phone) {
            Some(person) => self.has_phone(person).await,
            None => false,
        };
        let clocks = phone.then(|| {
            offered.extend(alarm_tools().into_iter().map(OfferedTool::rare));
            Arc::new(Clocks::new(Arc::clone(self), turn_id))
        });
        let one_turn = Arc::new(OneTurn {
            inner: Arc::clone(self),
            turn: turn_id,
            agent_id: agent.id.clone(),
            conversation_id: conversation_id.clone(),
            ceiling: turn.map(|turn| ceiling_of(turn, secret_ids.clone())),
            claimed: Mutex::default(),
        });
        let offerer = match agent.persona.is_some() {
            true => {
                if looking {
                    offered.push(help_tool());
                } else if attended {
                    offered.push(week_tool().rare());
                    if self.offers_to(whose_bots.clone()).await {
                        offered.push(later_tool().rare());
                    }
                }
                Some(Arc::clone(&one_turn))
            }
            false => None,
        };
        // One that answers several could not say which routine its readings are of.
        let own_run = turn.filter(|turn| turn.routine && turn.joined.is_empty() && !looking);
        let learner = match own_run {
            Some(turn) if self.may_learn(turn.id).await.is_some() => {
                offered.push(recipe_tool());
                Some(Arc::new(Learner::new(Arc::clone(self), turn.id)))
            }
            _ => None,
        };
        let call = self.voice_client().is_ok().then(|| {
            offered.push(end_call_tool());
            (conversation_id.clone(), agent.id.clone())
        });
        offered.push(file_tool().rare());
        offered.push(program_help_tool().rare());
        // A card stays in the conversation, which one that keeps nothing does not.
        let offers = attended
            && !self.unkept.has(conversation_id)
            && self.may_link(whose_bots.as_ref()).await;
        let services = offers.then(|| {
            offered.push(offer_service_tool().rare());
            Arc::new(ServiceOfferer {
                inner: Arc::clone(self),
                turn: turn_id,
                conversation_id: conversation_id.clone(),
                agent_id: agent.id.clone(),
                answer: answer.clone(),
                asked: Arc::clone(&asked),
            })
        });
        let delivery = Delivery {
            inner: Arc::clone(self),
            turn: turn_id,
            conversation_id: conversation_id.clone(),
            answer: answer.clone(),
        };
        // A conversation that reaches no files pays nothing for the tools that open them.
        let files = self.store.attachments(conversation_id.clone()).await;
        let files = files.unwrap_or_default();
        let sight = whose_bots.clone();
        let shared = reach_of(self, sight, agent.id.clone(), conversation_id.clone()).await;
        if !files.is_empty() || !shared.files.is_empty() {
            offered.extend(shelf_tools().into_iter().map(OfferedTool::rare));
        }
        if files.iter().any(|file| is_board(&file.name))
            || shared.files.iter().any(|(_, name)| is_board(name))
        {
            offered.push(board_tool().rare());
        }
        if shared.common.is_some() || !shared.files.is_empty() {
            offered.push(folder_tool().rare());
        }
        let bench = Bench {
            inner: Arc::clone(self),
            turn: turn_id,
            conversation_id: conversation_id.clone(),
            agent: agent.id.clone(),
        };
        let web = (agent.profile.tools.web || agent.profile.tools.browser).then(|| {
            offered.push(watching_tool().rare());
            offered.push(picture_tool().rare());
            offered.extend(report_tools().into_iter().map(OfferedTool::rare));
            let watcher = Watcher::new(
                Arc::clone(self),
                turn_id,
                agent.id.clone(),
                conversation_id.clone(),
            );
            let researcher =
                Researcher::new(Arc::clone(self), turn_id, conversation_id.clone(), answer);
            (Arc::new(watcher), Arc::new(researcher))
        });
        // Nothing is read for an agent that asks nobody.
        let mates = match agent.profile.team.delegates {
            true => match self.team_of(whose_bots).await {
                Ok(mut agents) => {
                    agents.retain(|one| !group.stopped.contains(&one.id));
                    Mates::of(agent, &agents)
                }
                Err(error) => {
                    log("could not read the team", &error);
                    Mates::default()
                }
            },
            false => Mates::default(),
        };
        let talking = turn.is_none_or(|turn| {
            turn.errand.is_none() && turn.step.is_none() && turn.meeting.is_none()
        });
        let mates = match talking && self.calls.talks(conversation_id, &agent.id) {
            true => mates.beside_a_call(agent),
            false => mates,
        };
        let envoy = match (mates.tool(), turn) {
            (Some(tool), turn) => {
                offered.push(tool);
                turn.map(|turn| Arc::new(Envoy::new(Arc::clone(self), turn, mates, secret_ids)))
            }
            (None, _) => None,
        };
        let own_browser = agent.profile.tools.browser && self.browsers.available();
        // One who was given a tab of the person has the tools for it, with no browser of its own.
        let given = match turn {
            Some(turn) => self.holds_tab(turn.id, conversation_id, &agent.id).await,
            None => false,
        };
        let has_browser = own_browser || given;
        let writes = own_browser && agent.profile.autonomy != Autonomy::Read;
        let sites = writes.then(|| {
            offered.extend(site_tools::site_tools());
            Arc::new(SiteDesk {
                inner: Arc::clone(self),
                turn: turn.map(|turn| turn.id),
                conversation: conversation_id.clone(),
                agent: agent.id.clone(),
            })
        });
        let browsing = has_browser.then(|| {
            let changes = agent.profile.autonomy != Autonomy::Read;
            let tools = browser_tools(changes).into_iter();
            // With a tab given they are what the turn is about.
            offered.extend(tools.map(|tool| match given {
                true => tool,
                false => tool.rare(),
            }));
            if own_browser {
                offered.push(locating::locate_tool().rare());
            }
            // A process started ahead only offers the tools: it uses none before its turn.
            let folder = turn.map_or_else(PathBuf::new, |turn| PathBuf::from(&turn.folder));
            BrowserOf {
                inner: Arc::clone(self),
                turn: turn.map(|turn| turn.id),
                conversation: conversation_id.clone(),
                agent: agent.id.clone(),
                folder,
                used: Arc::default(),
            }
        });
        let mut taken: HashSet<_> = offered.iter().map(|tool| tool.name.clone()).collect();
        if !secrets.is_empty() {
            let names: Vec<_> = secrets.iter().map(|(name, _)| name.as_str()).collect();
            offered.push(request_tool(&names).rare());
            taken.insert(REQUEST_TOOL.to_owned());
        }
        let mut connected = HashMap::new();
        for app in self.apps_of(agent, whose_bots_apps, lent).await {
            let Some((link, tools)) = self.tools_of(&app.id, wait).await else {
                brief.extend(self.signed_out_brief(&app.id));
                continue;
            };
            let table = self.catalogue.now();
            let service = table.of(link.service.as_deref(), &link.written);
            // One kept to reading is not even told of what changes.
            let only_reads = app.level == Some(ServiceLevel::Reads);
            let room = MOST_TOOLS.saturating_sub(offered.len());
            let tools = tools.iter().filter(|tool| !only_reads || tool.reads);
            for tool in tools.take(room) {
                let name = name_of(&link.name, &tool.name, &mut taken);
                offered.push(OfferedTool {
                    name: name.clone(),
                    description: format!("[{}] {}", link.name, tool.description),
                    input_schema: tool.input_schema.clone(),
                    rare: true,
                });
                let pays = service.map_or_else(
                    || policy::pays(&tool.name, false),
                    |service| service.pays_with(&tool.name),
                );
                let one = Connected {
                    link: Arc::clone(&link),
                    tool: tool.name.clone(),
                    reads: tool.reads,
                    pays,
                    charges: tool.charges.clone(),
                    of_store: app.of_store,
                };
                connected.insert(name, one);
            }
        }
        // Another program reads what is answered: no tool of ours reaches what is the person's.
        if lent.is_some_and(|errand| errand.outside) {
            offered.clear();
            brief.clear();
        }
        // The same where someone from outside reads, but for what a meeting is run with.
        if guested {
            offered.retain(|tool| in_a_meeting_of_guests(&tool.name));
            brief.clear();
            secrets.clear();
            connected.clear();
        }
        if looking && let Some(turn) = turn {
            // A research costs a turn of its own.
            offered.retain(|tool| only_reads(&tool.name) && tool.name != "research_begin");
            match self.store.go_quiet(turn.id).await {
                Ok(task) => waiter.say_nothing(task),
                Err(error) => log("could not keep a look quiet", &error),
            }
        }
        // One asked once answers with what it knows and the web, and keeps nothing of here.
        if once {
            offered.clear();
            brief.clear();
        }
        Arc::new(Toolbox {
            offered: offered.into(),
            desk: Arc::new(desk),
            skills: Arc::new(skills),
            tables: Arc::new(TableDesk::new(Arc::clone(self), agent.id.clone())),
            things: Arc::new(things),
            web,
            pages: Arc::new(pages),
            diary,
            post,
            messenger,
            notes,
            waiter: Arc::new(waiter),
            teller: one_turn,
            in_conversation,
            whisper,
            offerer,
            services,
            asked,
            delivery: Arc::new(delivery),
            bench: Arc::new(bench),
            learner,
            proposer,
            adjuster,
            clocks,
            attended,
            learns_nothing: !learns && !attended,
            stepping,
            minutes,
            book,
            waiting_told,
            brief,
            whose,
            unkept: self.unkept.has(conversation_id),
            guested,
            connected,
            secrets,
            inner: Arc::clone(self),
            http: self.connectors.http.clone(),
            envoy,
            browsing,
            readings: Arc::default(),
            sites,
            call,
        })
    }
}

pub(crate) const NOT_WITH_GUESTS: &str =
    "Someone from outside is in this conversation: nothing is done on the machine here.";

/// Whether a tool is left where a guest reads: those that keep what a meeting says.
pub(crate) fn in_a_meeting_of_guests(tool: &str) -> bool {
    matches!(tool, meeting::NOTE | meeting::RAISE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_short_and_never_repeated() {
        let mut taken = HashSet::new();
        let long = "x".repeat(80);

        let names = [
            name_of("Meu CRM", "search.pages", &mut taken),
            name_of("Meu  CRM!", "search pages", &mut taken),
            name_of(&long, "a", &mut taken),
            name_of(&long, "b", &mut taken),
            name_of("✓", "✓", &mut taken),
        ];

        assert_eq!(names[0], "meu_crm_search_pages");
        assert_eq!(names[1], "meu_crm_search_pages_2");
        assert_eq!(names[2].len(), LONGEST_NAME);
        assert!(names[3].ends_with("_2") && names[3].len() == LONGEST_NAME);
        assert_eq!(names[4], "tool");
    }
}
