//! What happens now, for the open tabs: numbers each change, writes it once and hands it to the
//! tabs that follow its conversation. Nothing here waits for anything.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use anarchy_core::{Event, Who};
use anarchy_store::{BrowserId, ConversationId, Message, MessageId, PersonId, ProjectId, Role};
use axum::extract::ws::{Utf8Bytes, close_code};
use tokio::sync::{broadcast, mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::{
    listed::Listing,
    veil,
    wire::{Change, Doing, Live, Notice, Stamped, frame},
};

/// Tabs open at the same time, of everybody: room for fifty people with four pages each.
const MOST_TABS: usize = 256;
/// Changes kept for a tab that reconnects, at most so many and so big.
const KEPT_CHANGES: usize = 8192;
const KEPT_BYTES: usize = 4 * 1024 * 1024;
/// A tab that leaves this much unread is cut, and catches up when it comes back.
const UNREAD_BYTES: usize = 8 * 1024 * 1024;
/// A tab that leaves this much unread loses the sound that would come next.
const SOUND_UNREAD_BYTES: usize = 1024 * 1024;

/// What the hub asks of the writer of a tab.
#[derive(Debug)]
pub(crate) enum Out {
    Frame(Utf8Bytes),
    /// The sound of a call, its first byte saying so.
    Sound(Vec<u8>),
    /// The last thing: says goodbye, with a reason when there is one.
    Close(Option<u16>),
}

/// The receiving end of a tab.
#[derive(Debug)]
pub(crate) struct Inbox {
    pub(crate) out: mpsc::UnboundedReceiver<Out>,
    /// Bytes handed over and not yet written.
    pub(crate) unread: Arc<AtomicUsize>,
    /// Cancelled when the connection has to end.
    pub(crate) gone: CancellationToken,
    /// Conversations whose whole state has to be sent again.
    pub(crate) stale: mpsc::UnboundedReceiver<ConversationId>,
}

/// The moment a tab's view of some conversations is read at.
#[derive(Debug)]
pub(crate) struct Moment {
    pub(crate) seq: u64,
    /// The text so far of the messages being written.
    open: HashMap<MessageId, String>,
}

impl Moment {
    /// Makes messages read from the database agree with this moment, so that the changes after it
    /// apply to them exactly.
    ///
    /// One that was being written and is not known here started after the moment: all of its text
    /// is still to come.
    pub(crate) fn settle(&self, messages: &mut [Message]) {
        for message in messages {
            if let Some(text) = self.open.get(&message.id) {
                message.text.clone_from(text);
                message.open = true;
            } else if message.open {
                message.text.clear();
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Hub {
    state: Mutex<State>,
    /// Marked when what the workspace shows may have changed.
    changed: watch::Sender<()>,
}

#[derive(Debug, Default)]
struct State {
    seq: u64,
    kept: VecDeque<Kept>,
    kept_bytes: usize,
    /// Changes up to this one were lost, of any conversation.
    lost: u64,
    /// The latest change of each conversation that is no longer kept.
    forgotten: HashMap<ConversationId, u64>,
    open: HashMap<MessageId, (ConversationId, String)>,
    working: HashMap<ConversationId, Doing>,
    /// Where a bot waits for the person.
    asking: HashSet<ConversationId>,
    tabs: HashMap<u64, Follower>,
    last_tab: u64,
    /// The latest workspace of each project some tab looks at, as each person sees it.
    workspaces: HashMap<(ProjectId, PersonId), (Instant, Listing)>,
    /// Browsers that may not come back in.
    ended: HashSet<BrowserId>,
    /// The roles given while running, so that a tab let in under an older one is not joined.
    roles: HashMap<PersonId, Role>,
    closed: bool,
    /// Grows whenever a thing of the assistant changes.
    items_rev: u32,
    files_rev: u32,
    /// Grows whenever a page changes.
    pages_rev: u32,
    /// Grows whenever a table of a bot changes.
    tables_rev: u32,
    /// Grows whenever a calendar or what it holds changes.
    calendar_rev: u32,
    /// Grows whenever mail arrives, or an account, a draft or what waits changes.
    mail_rev: u32,
    /// Grows whenever a routine changes.
    routines_rev: u32,
    automations_rev: u32,
    /// Grows whenever a flow changes.
    flows_rev: u32,
    /// Grows whenever the memory changes.
    memory_rev: u32,
    /// Grows whenever the skills change.
    skills_rev: u32,
    /// Grows whenever what a connector says of itself changes.
    connectors_rev: u32,
}

#[derive(Debug)]
struct Kept {
    seq: u64,
    conversation_id: ConversationId,
    frame: Utf8Bytes,
    for_guests: bool,
    whose: Whose,
}

/// Who a change of a conversation is for, among those who may read it.
#[derive(Debug)]
enum Whose {
    All,
    /// Only who made some of its recordings, who is told of their own.
    Of(PersonId),
    /// Everybody else, who is told of none.
    Not(Vec<PersonId>),
}

impl Whose {
    fn includes(&self, person: &PersonId) -> bool {
        match self {
            Self::All => true,
            Self::Of(one) => one == person,
            Self::Not(those) => !those.contains(person),
        }
    }
}

#[derive(Debug)]
struct Follower {
    who: Who,
    /// The conversation on screen, while the tab is visible.
    watching: Option<ConversationId>,
    /// What the tab looks at, once it said.
    project: Option<ProjectId>,
    out: mpsc::UnboundedSender<Out>,
    stale: mpsc::UnboundedSender<ConversationId>,
    unread: Arc<AtomicUsize>,
    gone: CancellationToken,
    following: HashSet<ConversationId>,
    /// Receives no change while the state of a conversation is being read for it, so that what it
    /// gets is always in order.
    held: bool,
    /// It takes a long list of conversations in parts.
    takes_parts: bool,
    /// The parts of its list it was not told yet.
    owed: Option<Owed>,
}

#[derive(Debug)]
struct Owed {
    parts: Arc<[Utf8Bytes]>,
    told: usize,
    /// What was to come changed since: the whole goes once all was told.
    changed: bool,
}

impl Follower {
    /// What shows it a workspace for the first time: cut, if its list is long and it takes parts.
    fn first_of(&mut self, listing: &Listing) -> Utf8Bytes {
        match &listing.head {
            Some(head) if self.takes_parts => {
                self.owed = Some(Owed {
                    parts: Arc::clone(&listing.rest),
                    told: 0,
                    changed: false,
                });
                head.clone()
            }
            _ => listing.whole.clone(),
        }
    }

    /// What tells it of a change: while it is owed parts, no more than the head.
    fn next_of(&mut self, listing: &Listing) -> Utf8Bytes {
        match (&mut self.owed, &listing.head) {
            (Some(owed), Some(head)) => {
                owed.changed |= owed.parts != listing.rest;
                head.clone()
            }
            _ => {
                self.owed = None;
                listing.whole.clone()
            }
        }
    }

    fn may_hear(&self, for_guests: bool) -> bool {
        for_guests || !matches!(self.who.role, Role::Guest | Role::Visitor)
    }

    fn push(&self, frame: Utf8Bytes) {
        let frame = veil::veiled(frame, self.who.role);
        self.unread.fetch_add(frame.len(), Ordering::Relaxed);
        // Failing means the connection is ending.
        let _ = self.out.send(Out::Frame(frame));
    }

    fn is_behind(&self) -> bool {
        self.unread.load(Ordering::Relaxed) > UNREAD_BYTES
    }
}

/// One open tab, followed until dropped.
#[derive(Debug)]
pub(crate) struct Tab {
    hub: Arc<Hub>,
    id: u64,
}

impl Drop for Tab {
    fn drop(&mut self) {
        let mut state = self.hub.lock();
        state.tabs.remove(&self.id);
        state.forget_unwatched();
    }
}

impl Hub {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::default(),
            changed: watch::Sender::new(()),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes in what the core tells, until told to stop.
    pub(crate) async fn follow(
        &self,
        mut events: broadcast::Receiver<Event>,
        stop: CancellationToken,
    ) {
        loop {
            let event = tokio::select! {
                () = stop.cancelled() => break,
                event = events.recv() => event,
            };
            match event {
                Ok(event) => self.apply(event),
                Err(broadcast::error::RecvError::Lagged(lost)) => {
                    tracing::warn!(lost, "fell behind what happens");
                    self.start_over();
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    }

    fn apply(&self, event: Event) {
        let mut state = self.lock();
        let mut outdated = None;
        let mut workspace_changed = false;
        match &event {
            Event::Workspace => workspace_changed = true,
            Event::Pages => {
                state.pages_rev += 1;
                workspace_changed = true;
            }
            Event::Files => {
                state.files_rev += 1;
                workspace_changed = true;
            }
            Event::Tables => {
                state.tables_rev += 1;
                workspace_changed = true;
            }
            Event::Items => {
                state.items_rev += 1;
                workspace_changed = true;
            }
            Event::Mail => {
                state.mail_rev += 1;
                workspace_changed = true;
            }
            Event::Calendar => {
                state.calendar_rev += 1;
                workspace_changed = true;
            }
            Event::Routines => {
                state.routines_rev += 1;
                workspace_changed = true;
            }
            Event::Automations => {
                state.automations_rev += 1;
                workspace_changed = true;
            }
            Event::Flows => {
                state.flows_rev += 1;
                workspace_changed = true;
            }
            Event::Memory => {
                state.memory_rev += 1;
                workspace_changed = true;
            }
            Event::Skills => {
                state.skills_rev += 1;
                workspace_changed = true;
            }
            Event::Connectors => {
                state.connectors_rev += 1;
                workspace_changed = true;
            }
            Event::Message {
                conversation_id,
                message,
            } if message.open => {
                state.open.insert(
                    message.id.clone(),
                    (conversation_id.clone(), message.text.clone()),
                );
            }
            Event::Text {
                conversation_id,
                message_id,
                text,
            } => {
                if let Some(doing) = state.working.get_mut(conversation_id) {
                    workspace_changed = doing.start_writing();
                }
                if let Some((_, so_far)) = state.open.get_mut(message_id) {
                    so_far.push_str(text);
                }
            }
            Event::Closed {
                conversation_id,
                message_id,
                ..
            } => {
                // One never seen started while changes were being lost.
                if state.open.remove(message_id).is_none() {
                    outdated = Some(conversation_id.clone());
                }
            }
            Event::Activities {
                conversation_id,
                activities,
                ..
            } => {
                let mut working = activities
                    .iter()
                    .cloned()
                    .map(Doing::from)
                    .find(Doing::is_working);
                // The same agent going on with the same turn keeps what it already wrote.
                if let (Some(doing), Some(before)) =
                    (&mut working, state.working.get(conversation_id))
                {
                    doing.keep_writing(before);
                }
                let before = match &working {
                    Some(doing) => state.working.insert(conversation_id.clone(), doing.clone()),
                    None => state.working.remove(conversation_id),
                };
                let mut doings = activities.iter().cloned().map(Doing::from);
                let asked_changed = if doings.any(|doing| doing.is_asking()) {
                    state.asking.insert(conversation_id.clone())
                } else {
                    state.asking.remove(conversation_id)
                };
                workspace_changed = before != working || asked_changed;
            }
            // Its title may have changed with what it says.
            Event::Rewritten { conversation_id } => {
                state.read_anew(conversation_id);
                workspace_changed = true;
            }
            // Whatever a turn that is being stopped still says reaches nobody: see below.
            Event::Removed { conversation_id } => {
                state.working.remove(conversation_id);
                state.asking.remove(conversation_id);
                state.open.retain(|_, (of, _)| of != conversation_id);
            }
            Event::Message { .. }
            | Event::Title { .. }
            | Event::Team { .. }
            | Event::Attachments { .. }
            | Event::Calls { .. }
            | Event::Meetings { .. }
            | Event::Changes { .. }
            | Event::Gone { .. }
            | Event::Reworded { .. }
            | Event::Carded { .. }
            | Event::Voted { .. }
            | Event::Noted { .. }
            | Event::Step { .. }
            | Event::Marked { .. }
            | Event::Offer { .. }
            | Event::ServiceOffers { .. }
            | Event::Pins { .. }
            | Event::Reacted { .. }
            | Event::Trips { .. }
            | Event::ModelChanges { .. }
            | Event::Approval { .. }
            | Event::Adjusted { .. }
            | Event::Sourced { .. } => {}
            Event::Looked {
                person,
                conversation_id,
                viewer,
            } => {
                let told = frame(&Notice::Looked {
                    conversation_id: conversation_id.clone(),
                });
                let others = state
                    .tabs
                    .iter()
                    .filter(|(id, tab)| tab.who.person == *person && **id != *viewer);
                for (_, tab) in others {
                    tab.push(told.clone());
                }
            }
            Event::Arranged {
                person,
                arrangement,
            } => {
                let told = frame(&Notice::Arranged { order: arrangement });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::Background { person, background } => {
                let told = frame(&Notice::Background { background });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::Favourites {
                person,
                conversation_id,
                message_ids,
            } => {
                let told = frame(&Notice::Favourites {
                    conversation_id: conversation_id.clone(),
                    message_ids: message_ids.clone(),
                });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::Scheduled {
                person,
                conversation_id,
                scheduled,
            } => {
                let told = frame(&Notice::Scheduled {
                    conversation_id: conversation_id.clone(),
                    scheduled: scheduled.clone(),
                });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::Apart {
                person,
                conversation_id,
                answers,
            } => {
                let told = frame(&Notice::Apart {
                    conversation_id: conversation_id.clone(),
                    answers: answers.clone(),
                });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::Missed {
                person,
                conversation_id,
                missed,
            } => {
                let told = frame(&Notice::Missed {
                    conversation_id: conversation_id.clone(),
                    missed: *missed,
                });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            // What it is now is asked for by whoever shows it.
            Event::Away { person } => {
                let told = frame(&Notice::Away);
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::Phone { person, phone } => {
                let told = frame(&Notice::Phone { phone });
                state.send_where(&told, |tab| tab.who.person == *person);
            }
            Event::AlarmAsked { browser, asked } => {
                let told = frame(&Notice::Alarm { asked });
                state.send_where(&told, |tab| tab.who.browser == *browser);
            }
            Event::Appearance {
                browser,
                setting,
                value,
            } => {
                let told = frame(&Notice::Appearance { setting, value });
                let there = state
                    .tabs
                    .values()
                    .filter(|tab| tab.who.browser == *browser);
                for tab in there {
                    tab.push(told.clone());
                }
            }
        }
        if let Some((conversation_id, change)) = Change::of(event) {
            state.publish(conversation_id.clone(), &change);
            if let Change::Removed { .. } = change {
                for tab in state.tabs.values_mut() {
                    tab.following.remove(&conversation_id);
                }
            }
        }
        if let Some(conversation_id) = outdated {
            for tab in state.tabs.values() {
                if tab.following.contains(&conversation_id) {
                    // Failing means the connection is ending.
                    let _ = tab.stale.send(conversation_id.clone());
                }
            }
        }
        drop(state);
        if workspace_changed {
            self.changed.send_replace(());
        }
    }

    /// Changes were lost: forgets what can no longer be trusted, and has every tab read again.
    fn start_over(&self) {
        let mut state = self.lock();
        state.seq += 1;
        state.lost = state.seq;
        state.kept.clear();
        state.kept_bytes = 0;
        state.open.clear();
        state.working.clear();
        state.asking.clear();
        for tab in state.tabs.values() {
            for conversation_id in &tab.following {
                let _ = tab.stale.send(conversation_id.clone());
            }
        }
        drop(state);
        self.changed.send_replace(());
    }

    /// Follows a new tab of a browser, which is greeted with `welcome`. `None` when there is no
    /// room for it, the browser may not come in, or its role is no longer this one.
    pub(crate) fn join(self: &Arc<Self>, welcome: Utf8Bytes, who: Who) -> Option<(Tab, Inbox)> {
        let mut state = self.lock();
        let stale = state
            .roles
            .get(&who.person)
            .is_some_and(|role| *role != who.role);
        if state.closed
            || state.tabs.len() >= MOST_TABS
            || state.ended.contains(&who.browser)
            || stale
        {
            return None;
        }
        let (out, out_receiver) = mpsc::unbounded_channel();
        let (stale, stale_receiver) = mpsc::unbounded_channel();
        let follower = Follower {
            who,
            watching: None,
            project: None,
            out,
            stale,
            unread: Arc::default(),
            gone: CancellationToken::new(),
            following: HashSet::new(),
            held: false,
            takes_parts: false,
            owed: None,
        };
        let inbox = Inbox {
            out: out_receiver,
            unread: Arc::clone(&follower.unread),
            gone: follower.gone.clone(),
            stale: stale_receiver,
        };
        follower.push(welcome);
        state.last_tab += 1;
        let id = state.last_tab;
        state.tabs.insert(id, follower);
        let tab = Tab {
            hub: Arc::clone(self),
            id,
        };
        Some((tab, inbox))
    }

    /// Says goodbye to every tab, and takes no new one.
    pub(crate) fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        for tab in state.tabs.values() {
            let _ = tab.out.send(Out::Close(Some(close_code::AWAY)));
        }
    }

    /// Marked whenever the workspace may have changed.
    pub(crate) fn changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// Has the workspaces read again, for what changes them and is not told by the core.
    pub(crate) fn mark_changed(&self) {
        self.changed.send_replace(());
    }

    pub(crate) fn items_rev(&self) -> u32 {
        self.lock().items_rev
    }

    pub(crate) fn files_rev(&self) -> u32 {
        self.lock().files_rev
    }

    pub(crate) fn pages_rev(&self) -> u32 {
        self.lock().pages_rev
    }

    pub(crate) fn tables_rev(&self) -> u32 {
        self.lock().tables_rev
    }

    pub(crate) fn routines_rev(&self) -> u32 {
        self.lock().routines_rev
    }

    pub(crate) fn automations_rev(&self) -> u32 {
        self.lock().automations_rev
    }

    pub(crate) fn flows_rev(&self) -> u32 {
        self.lock().flows_rev
    }

    pub(crate) fn memory_rev(&self) -> u32 {
        self.lock().memory_rev
    }

    pub(crate) fn mail_rev(&self) -> u32 {
        self.lock().mail_rev
    }

    pub(crate) fn calendar_rev(&self) -> u32 {
        self.lock().calendar_rev
    }

    pub(crate) fn skills_rev(&self) -> u32 {
        self.lock().skills_rev
    }

    pub(crate) fn connectors_rev(&self) -> u32 {
        self.lock().connectors_rev
    }

    /// How many conversations have a bot at work, and how many wait for the person.
    pub(crate) fn busy(&self) -> (usize, usize) {
        let state = self.lock();
        (state.working.len(), state.asking.len())
    }

    /// Who is working, in which conversation.
    pub(crate) fn working(&self) -> Vec<Live> {
        self.lock()
            .working
            .iter()
            .map(|(conversation_id, activity)| Live {
                conversation_id: conversation_id.clone(),
                activity: activity.clone(),
            })
            .collect()
    }

    /// The projects some tab looks at, each with who looks, once for each person.
    pub(crate) fn watched(&self) -> Vec<(ProjectId, Who)> {
        let state = self.lock();
        let mut seen = HashSet::new();
        state
            .tabs
            .values()
            .filter_map(|tab| Some((tab.project.clone()?, &tab.who)))
            .filter(|(project, who)| seen.insert((project.clone(), who.person.clone())))
            .map(|(project, who)| (project, who.clone()))
            .collect()
    }

    /// Tells the tabs of a person about the workspace of a project, when it is not what they have.
    pub(crate) fn show_workspace(
        &self,
        project: &ProjectId,
        person: &PersonId,
        began: Instant,
        listing: Listing,
    ) {
        self.lock()
            .keep_workspace((project.clone(), person.clone()), began, listing);
    }

    /// The workspace of a project as a person sees it, when the one kept was read from `since` on,
    /// and when it was.
    pub(crate) fn read_since(
        &self,
        project: &ProjectId,
        person: &PersonId,
        since: Instant,
    ) -> Option<(Instant, Listing)> {
        let state = self.lock();
        let kept = state.workspaces.get(&(project.clone(), person.clone()));
        kept.filter(|(began, _)| *began >= since).cloned()
    }

    /// Ends the tabs of a browser at once, and lets no other of it in. `spare` is left to say
    /// goodbye by itself.
    pub(crate) fn cut(&self, browser: &BrowserId, spare: &Tab) {
        let mut state = self.lock();
        state.ended.insert(browser.clone());
        state.drop_tabs(|id, who| who.browser == *browser && id != spare.id);
    }

    /// Ends the tabs of a person whose role is now `role`: they come back with it.
    /// `spare` is left to answer what it asked, and then closes by itself.
    pub(crate) fn change_role(&self, person: &PersonId, role: Role, spare: Option<&Tab>) {
        let mut state = self.lock();
        state.roles.insert(person.clone(), role);
        state
            .drop_tabs(|id, who| who.person == *person && spare.is_none_or(|spare| id != spare.id));
    }

    /// Ends the tabs of browsers that are gone with their person, for good.
    pub(crate) fn expel(&self, browsers: &[BrowserId]) {
        let mut state = self.lock();
        state.ended.extend(browsers.iter().cloned());
        state.drop_tabs(|_, who| browsers.contains(&who.browser));
    }

    /// Who has a tab open, each with the conversation one of them looks at.
    pub(crate) fn present(&self) -> HashMap<PersonId, Option<ConversationId>> {
        let mut present = HashMap::new();
        for tab in self.lock().tabs.values() {
            let at: &mut Option<ConversationId> =
                present.entry(tab.who.person.clone()).or_default();
            if at.is_none() {
                at.clone_from(&tab.watching);
            }
        }
        present
    }
}

impl State {
    /// Cuts the tabs `gone` says.
    fn drop_tabs(&mut self, gone: impl Fn(u64, &Who) -> bool) {
        self.tabs.retain(|id, tab| {
            let cut = gone(*id, &tab.who);
            if cut {
                tab.gone.cancel();
            }
            !cut
        });
        self.forget_unwatched();
    }

    /// Keeps a workspace, and tells the tabs that look at it when it is not what they have.
    fn keep_workspace(&mut self, key: (ProjectId, PersonId), began: Instant, listing: Listing) {
        let had = self.workspaces.get(&key).map(|kept| &kept.1.whole);
        if had != Some(&listing.whole) {
            self.send_each(|tab| {
                let looks = tab.project.as_ref() == Some(&key.0) && tab.who.person == key.1;
                looks.then(|| tab.next_of(&listing))
            });
        }
        self.workspaces.insert(key, (began, listing));
    }

    /// A workspace no tab looks at would go stale unnoticed.
    fn forget_unwatched(&mut self) {
        let tabs = &self.tabs;
        self.workspaces.retain(|(project, person), _| {
            tabs.values()
                .any(|tab| tab.project.as_ref() == Some(project) && tab.who.person == *person)
        });
    }

    fn publish(&mut self, conversation_id: ConversationId, change: &Change) {
        self.seq += 1;
        match change {
            // Each of those who recorded here is told of their own alone, under one number.
            Change::Attachments { attachments, .. }
                if attachments.iter().any(|one| one.recorded.is_some()) =>
            {
                let mut makers: Vec<PersonId> = Vec::new();
                for recorded in attachments.iter().filter_map(|one| one.recorded.as_ref()) {
                    if !makers.contains(&recorded.by) {
                        makers.push(recorded.by.clone());
                    }
                }
                let but = |person: Option<&PersonId>| {
                    let mut seen = attachments.clone();
                    seen.retain(|one| match person {
                        Some(person) => one.theirs(person),
                        None => one.recorded.is_none(),
                    });
                    Change::Attachments {
                        conversation_id: conversation_id.clone(),
                        attachments: seen,
                    }
                };
                for maker in &makers {
                    let change = but(Some(maker));
                    self.hand_out(conversation_id.clone(), &change, Whose::Of(maker.clone()));
                }
                let change = but(None);
                self.hand_out(conversation_id, &change, Whose::Not(makers));
            }
            _ => self.hand_out(conversation_id, change, Whose::All),
        }
    }

    /// Sends a change, numbered as the latest, and keeps it for a tab that reconnects.
    fn hand_out(&mut self, conversation_id: ConversationId, change: &Change, whose: Whose) {
        let seq = self.seq;
        let frame = frame(&Stamped { seq, change });
        let for_guests = change.for_guests();
        self.send_where(&frame, |tab| {
            !tab.held
                && tab.may_hear(for_guests)
                && whose.includes(&tab.who.person)
                && tab.following.contains(&conversation_id)
        });
        self.kept_bytes += frame.len();
        self.kept.push_back(Kept {
            seq,
            conversation_id,
            frame,
            for_guests,
            whose,
        });
        while self.kept.len() > KEPT_CHANGES || self.kept_bytes > KEPT_BYTES {
            let Some(oldest) = self.kept.pop_front() else {
                break;
            };
            self.kept_bytes -= oldest.frame.len();
            self.forgotten.insert(oldest.conversation_id, oldest.seq);
        }
    }

    /// Drops what was kept of a conversation whose past changed, so that no tab gets the words
    /// that left it, and has whoever follows it read it anew.
    fn read_anew(&mut self, conversation_id: &ConversationId) {
        self.seq += 1;
        let mut bytes = 0;
        self.kept.retain(|change| {
            let of = change.conversation_id == *conversation_id;
            if of {
                bytes += change.frame.len();
            }
            !of
        });
        self.kept_bytes -= bytes;
        self.forgotten.insert(conversation_id.clone(), self.seq);
        for tab in self.tabs.values() {
            if tab.following.contains(conversation_id) {
                // Failing means the connection is ending.
                let _ = tab.stale.send(conversation_id.clone());
            }
        }
    }

    /// Whether every change of a conversation after `seq` is still kept.
    fn keeps_since(&self, conversation_id: &ConversationId, seq: u64) -> bool {
        let forgotten = self.forgotten.get(conversation_id);
        seq >= self.lost && forgotten.is_none_or(|latest| seq >= *latest)
    }

    /// Sends a frame to the tabs that want it, and cuts the ones too far behind.
    fn send_where(&mut self, frame: &Utf8Bytes, wants: impl Fn(&Follower) -> bool) {
        self.send_each(|tab| wants(tab).then(|| frame.clone()));
    }

    /// Sends each tab its own frame, if it has one, and cuts the ones too far behind.
    fn send_each(&mut self, mut frame_for: impl FnMut(&mut Follower) -> Option<Utf8Bytes>) {
        self.tabs.retain(|_, tab| {
            let Some(frame) = frame_for(tab) else {
                return true;
            };
            if tab.is_behind() {
                tab.gone.cancel();
                return false;
            }
            tab.push(frame);
            true
        });
    }
}

impl Tab {
    /// Tells it from every other tab of this run.
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn send(&self, frame: Utf8Bytes) {
        self.sender().send(frame);
    }

    /// For what answers the tab later, from elsewhere.
    pub(crate) fn sender(&self) -> Sender {
        Sender {
            hub: Arc::clone(&self.hub),
            id: self.id,
        }
    }

    /// Notes what the tab has on screen.
    pub(crate) fn watching(&self, conversation_id: Option<ConversationId>) {
        if let Some(tab) = self.hub.lock().tabs.get_mut(&self.id) {
            tab.watching = conversation_id;
        }
    }

    /// Has the tab look at a project, starting from this workspace of it.
    pub(crate) fn watch(&self, project: ProjectId, began: Instant, listing: Listing) {
        let mut state = self.hub.lock();
        let Some(tab) = state.tabs.get_mut(&self.id) else {
            return;
        };
        // Out of those told below, to be told once, also when nothing changed.
        tab.project = None;
        let key = (project.clone(), tab.who.person.clone());
        state.keep_workspace(key, began, listing.clone());
        if let Some(tab) = state.tabs.get_mut(&self.id) {
            tab.project = Some(project);
            // A list of another project is owed no more.
            tab.owed = None;
            let frame = tab.first_of(&listing);
            tab.push(frame);
        }
        state.forget_unwatched();
    }

    pub(crate) fn takes_parts(&self) {
        if let Some(tab) = self.hub.lock().tabs.get_mut(&self.id) {
            tab.takes_parts = true;
        }
    }

    /// Tells the tab the next part of its list, and the whole of it after the last one when it
    /// changed meanwhile.
    pub(crate) fn more(&self) {
        let mut state = self.hub.lock();
        let State {
            tabs, workspaces, ..
        } = &mut *state;
        let Some(tab) = tabs.get_mut(&self.id) else {
            return;
        };
        let Some(owed) = &mut tab.owed else {
            return;
        };
        let part = owed.parts.get(owed.told).cloned();
        owed.told += 1;
        let (over, changed) = (owed.told >= owed.parts.len(), owed.changed);
        if let Some(part) = part {
            tab.push(part);
        }
        if !over {
            return;
        }
        tab.owed = None;
        let key = tab
            .project
            .clone()
            .map(|project| (project, tab.who.person.clone()));
        let kept = key.and_then(|key| workspaces.get(&key));
        if let Some((_, listing)) = kept.filter(|_| changed) {
            tab.push(listing.whole.clone());
        }
    }

    /// Ends the connection after everything already on its way.
    pub(crate) fn close(&self, code: Option<u16>) {
        if let Some(tab) = self.hub.lock().tabs.get(&self.id) {
            let _ = tab.out.send(Out::Close(code));
        }
    }

    /// Stops the changes while something is read for this tab. [`Tab::release`] lets them flow.
    pub(crate) fn hold(&self, conversation_ids: &[ConversationId]) -> Moment {
        let mut state = self.hub.lock();
        let open = state
            .open
            .iter()
            .filter(|(_, (conversation_id, _))| conversation_ids.contains(conversation_id))
            .map(|(message_id, (_, text))| (message_id.clone(), text.clone()))
            .collect();
        if let Some(tab) = state.tabs.get_mut(&self.id) {
            tab.held = true;
        }
        Moment {
            seq: state.seq,
            open,
        }
    }

    /// Sends what was read at the moment `seq`, then every change since it, and from now on
    /// follows the conversations in `follow` too.
    ///
    /// Returns `false`, doing nothing, when changes since then are already forgotten: it has to be
    /// held and read again.
    pub(crate) fn release(
        &self,
        seq: u64,
        follow: &[ConversationId],
        frames: &[Utf8Bytes],
    ) -> bool {
        let mut guard = self.hub.lock();
        let state = &mut *guard;
        let Some(tab) = state.tabs.get(&self.id) else {
            return true;
        };
        let mut followed = tab.following.iter().chain(follow);
        if !followed.all(|conversation_id| state.keeps_since(conversation_id, seq)) {
            return false;
        }
        let Some(tab) = state.tabs.get_mut(&self.id) else {
            return true;
        };
        if tab.is_behind() {
            tab.gone.cancel();
            return true;
        }
        tab.held = false;
        tab.following.extend(follow.iter().cloned());
        for frame in frames {
            tab.push(frame.clone());
        }
        replay(&state.kept, tab, |conversation_id| {
            tab.following.contains(conversation_id).then_some(seq)
        });
        true
    }

    /// Takes conversations up again where the tab left them: sends the changes of each after its
    /// number, and follows it. Returns the ones for which not all of them are kept.
    pub(crate) fn resume(&self, seen: &HashMap<ConversationId, u64>) -> HashSet<ConversationId> {
        let mut guard = self.hub.lock();
        let state = &mut *guard;
        let (kept, lost): (HashSet<_>, HashSet<_>) =
            seen.keys().cloned().partition(|conversation_id| {
                let seq = seen.get(conversation_id).copied().unwrap_or_default();
                seq <= state.seq && state.keeps_since(conversation_id, seq)
            });
        if let Some(tab) = state.tabs.get_mut(&self.id) {
            replay(&state.kept, tab, |conversation_id| {
                kept.contains(conversation_id)
                    .then(|| seen.get(conversation_id).copied())
                    .flatten()
            });
            tab.following.extend(kept);
        }
        lost
    }
}

/// Hands frames to a tab, if it is still there.
#[derive(Debug)]
pub(crate) struct Sender {
    hub: Arc<Hub>,
    id: u64,
}

impl Sender {
    pub(crate) fn send(&self, frame: Utf8Bytes) {
        if let Some(tab) = self.hub.lock().tabs.get(&self.id) {
            tab.push(frame);
        }
    }

    /// Sound not worth waiting for: a tab that is behind loses it.
    pub(crate) fn sound(&self, frame: Vec<u8>) {
        if let Some(tab) = self.hub.lock().tabs.get(&self.id)
            && tab.unread.load(Ordering::Relaxed) < SOUND_UNREAD_BYTES
        {
            tab.unread.fetch_add(frame.len(), Ordering::Relaxed);
            // Failing means the connection is ending.
            let _ = tab.out.send(Out::Sound(frame));
        }
    }
}

/// Sends the kept changes that come after the number `after` gives for their conversation.
fn replay(kept: &VecDeque<Kept>, tab: &Follower, after: impl Fn(&ConversationId) -> Option<u64>) {
    for change in kept {
        if tab.may_hear(change.for_guests)
            && change.whose.includes(&tab.who.person)
            && after(&change.conversation_id).is_some_and(|seq| change.seq > seq)
        {
            tab.push(change.frame.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use anarchy_core::{Activity, ActivityState};
    use anarchy_store::{AgentId, Arrangement, StepKind};
    use anyhow::{Context, Result};
    use serde_json::Value;

    use super::*;

    fn join(hub: &Arc<Hub>) -> Option<(Tab, Inbox)> {
        let who = Who {
            browser: BrowserId::random(),
            person: PersonId::owner(),
            role: Role::Owner,
            answers: true,
        };
        hub.join("{}".into(), who)
    }

    struct Watcher {
        tab: Tab,
        inbox: Inbox,
    }

    impl Watcher {
        fn join(hub: &Arc<Hub>) -> Result<Self> {
            let (tab, inbox) = join(hub).context("no room")?;
            let mut watcher = Self { tab, inbox };
            watcher.read()?;
            Ok(watcher)
        }

        /// Everything received and not yet looked at.
        fn read(&mut self) -> Result<Vec<Value>> {
            let mut frames = Vec::new();
            while let Ok(out) = self.inbox.out.try_recv() {
                if let Out::Frame(frame) = out
                    && !frame.is_empty()
                {
                    frames.push(serde_json::from_str(&frame)?);
                }
            }
            Ok(frames)
        }

        fn follow(&self, conversation_id: &ConversationId) {
            let moment = self.tab.hold(std::slice::from_ref(conversation_id));
            self.tab
                .release(moment.seq, std::slice::from_ref(conversation_id), &[]);
        }
    }

    /// A hub with one tab, and the ids of an answer in a conversation.
    fn watched() -> Result<(Arc<Hub>, Watcher, ConversationId, MessageId)> {
        let hub = Hub::new();
        let watcher = Watcher::join(&hub)?;
        Ok((hub, watcher, ConversationId::random(), MessageId::random()))
    }

    fn message(id: &MessageId, text: &str, open: bool) -> Message {
        Message {
            open,
            ..Message::plain(id.clone(), Some(AgentId::random()), 1, text.to_owned())
        }
    }

    fn start(hub: &Hub, conversation_id: &ConversationId, message_id: &MessageId) {
        hub.apply(Event::Message {
            conversation_id: conversation_id.clone(),
            message: Box::new(message(message_id, "", true)),
        });
    }

    fn say(hub: &Hub, conversation_id: &ConversationId, message_id: &MessageId, text: &str) {
        hub.apply(Event::Text {
            conversation_id: conversation_id.clone(),
            message_id: message_id.clone(),
            text: text.to_owned(),
        });
    }

    fn texts(frames: &[Value]) -> String {
        frames
            .iter()
            .filter(|frame| frame["type"] == "text")
            .filter_map(|frame| frame["text"].as_str())
            .collect()
    }

    #[test]
    fn a_held_tab_gets_what_was_read_and_then_every_change_since() -> Result<()> {
        let (hub, mut watcher, conversation_id, message_id) = watched()?;
        start(&hub, &conversation_id, &message_id);
        say(&hub, &conversation_id, &message_id, "um ");

        let moment = watcher.tab.hold(std::slice::from_ref(&conversation_id));
        say(&hub, &conversation_id, &message_id, "dois");
        assert!(watcher.read()?.is_empty());
        let mut read = [message(&message_id, "stale draft", true)];
        moment.settle(&mut read);
        watcher.tab.release(
            moment.seq,
            std::slice::from_ref(&conversation_id),
            &["{}".into()],
        );

        assert_eq!(read[0].text, "um ");
        let frames = watcher.read()?;
        assert_eq!(frames.len(), 2);
        assert_eq!(texts(&frames), "dois");
        Ok(())
    }

    #[test]
    fn what_started_after_the_moment_is_read_empty() {
        let moment = Moment {
            seq: 0,
            open: HashMap::new(),
        };
        let mut read = [message(&MessageId::random(), "draft", true)];

        moment.settle(&mut read);

        assert_eq!((read[0].text.as_str(), read[0].open), ("", true));
    }

    #[test]
    fn each_conversation_resumes_by_what_was_forgotten_of_it() -> Result<()> {
        let hub = Hub::new();
        let (busy, quiet) = (ConversationId::random(), ConversationId::random());
        let message_id = MessageId::random();
        start(&hub, &quiet, &message_id);
        let seen = hub.lock().seq;
        say(&hub, &quiet, &message_id, "resto");
        let left_quiet = hub.lock().seq;
        let mut watcher = Watcher::join(&hub)?;

        let lost = watcher.tab.resume(&HashMap::from([(quiet.clone(), seen)]));
        assert!(lost.is_empty());
        assert_eq!(texts(&watcher.read()?), "resto");

        for _ in 0..=KEPT_CHANGES {
            say(&hub, &busy, &MessageId::random(), ".");
        }
        watcher.read()?;
        let mut back = Watcher::join(&hub)?;
        let ahead = hub.lock().seq + 1;
        let lost = back.tab.resume(&HashMap::from([
            (quiet.clone(), left_quiet),
            (busy.clone(), seen),
            (ConversationId::random(), ahead),
        ]));

        assert_eq!(lost.len(), 2);
        assert!(lost.contains(&busy) && !lost.contains(&quiet));
        assert!(back.read()?.is_empty());
        Ok(())
    }

    #[test]
    fn what_was_forgotten_is_read_again() -> Result<()> {
        let (hub, mut watcher, conversation_id, message_id) = watched()?;
        watcher.follow(&conversation_id);
        let moment = watcher.tab.hold(std::slice::from_ref(&conversation_id));

        hub.start_over();

        assert!(!watcher.tab.release(moment.seq, &[], &[]));
        assert_eq!(watcher.inbox.stale.try_recv()?, conversation_id);
        hub.apply(Event::Closed {
            conversation_id: conversation_id.clone(),
            message_id,
            next: None,
            spent: None,
            took_ms: None,
        });
        assert_eq!(watcher.inbox.stale.try_recv()?, conversation_id);
        Ok(())
    }

    #[test]
    fn a_tab_too_far_behind_is_cut() -> Result<()> {
        let (hub, watcher, conversation_id, message_id) = watched()?;
        watcher.follow(&conversation_id);

        let piece = "a".repeat(1024 * 1024);
        for _ in 0..=UNREAD_BYTES / piece.len() + 1 {
            say(&hub, &conversation_id, &message_id, &piece);
        }

        assert!(watcher.inbox.gone.is_cancelled());
        assert!(hub.lock().tabs.is_empty());
        Ok(())
    }

    #[test]
    fn the_order_of_a_person_reaches_only_their_tabs() -> Result<()> {
        let hub = Hub::new();
        let mut owner = Watcher::join(&hub)?;
        let bia = Who {
            browser: BrowserId::random(),
            person: PersonId::random(),
            role: Role::Viewer,
            answers: true,
        };
        let person = bia.person.clone();
        let (_tab, mut inbox) = hub.join("".into(), bia).context("no room")?;

        hub.apply(Event::Arranged {
            person,
            arrangement: Arrangement::default(),
        });

        assert!(owner.read()?.is_empty());
        let mut told = String::new();
        while let Ok(Out::Frame(frame)) = inbox.out.try_recv() {
            told.push_str(&frame);
        }
        assert!(told.contains(r#""type":"arranged""#), "{told}");
        Ok(())
    }

    #[test]
    fn there_is_a_limit_of_tabs() -> Result<()> {
        let hub = Hub::new();
        let tabs = (0..MOST_TABS)
            .map(|_| Watcher::join(&hub))
            .collect::<Result<Vec<_>>>()?;

        assert!(join(&hub).is_none());
        drop(tabs);
        assert!(join(&hub).is_some());
        Ok(())
    }

    /// Catches an icon by the clock that does not tell a bot at work from one that waits for the
    /// person, or goes on counting one that ended.
    #[test]
    fn who_works_and_who_waits_for_the_person_are_counted() {
        let hub = Hub::new();
        let (first, second) = (ConversationId::random(), ConversationId::random());
        let doing = |conversation_id: &ConversationId, state: Option<ActivityState>| {
            let agent_id = AgentId::random();
            hub.apply(Event::Activities {
                conversation_id: conversation_id.clone(),
                activities: state
                    .map(|state| Activity { agent_id, state })
                    .into_iter()
                    .collect(),
                waiting: Vec::new(),
            });
        };
        let working = ActivityState::Working {
            since: 1,
            step: None,
        };
        let asking = ActivityState::Waiting {
            since: 1,
            message_id: MessageId::random(),
            kind: StepKind::Command,
            target: String::new(),
        };

        doing(&first, Some(working));
        assert_eq!(hub.busy(), (1, 0));
        doing(&second, Some(asking));
        assert_eq!(hub.busy(), (1, 1));
        doing(&first, None);
        doing(&second, None);
        assert_eq!(hub.busy(), (0, 0));
    }
}
