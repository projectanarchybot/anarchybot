//! What is worth telling a person who is away, decided in one place for every way of telling: a
//! request waiting for them, an answer that ended or failed, a routine that failed, the limit of
//! the month near its end, a thing whose time came. Nothing is sent about a conversation a visible tab is showing, and no notice carries text of one unless
//! the person turned that on.

mod telegram;
mod words;

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_store::{
    AgentId, ApprovalId, Asked, BrowserId, ConnectorError, ConversationId, FailureKind, Item,
    ItemId, Language, NoticeKinds, NoticePreferences, NoticeWay, PersonId, Proposed,
    PushSubscription, Sealed,
};
use anarchy_tools::{Delivery, Http, PushMessage, Subscription, VapidKey, text::clean};
use jiff::{Timestamp, civil::DateTime};
use sha2::{Digest, Sha256};
use tokio::sync::{Notify, mpsc};

pub(crate) use telegram::listen;
pub(crate) use words::{away_words, news_words};

use crate::{
    Core, CoreError, Inner,
    browsers::IDLE_END,
    items::{clock::insisting_medicine, schedule, stamp_of},
    log, now,
    vault::{Secret, hex},
};

/// What the key of the push services is sealed under. No secret nor engine key can have it.
const PUSH_KEY_ID: &str = "notices:push";
/// How much of what was said goes in a notice, when the person wants it.
const SNIPPET: usize = 120;
/// How long the push services keep a notice for a browser that is off. A request is kept only
/// while it can be answered.
const LASTING: Duration = Duration::from_secs(24 * 60 * 60);
/// The part of the limit of the month from which the person is told.
const NEAR_LIMIT: f64 = 0.8;
/// A reminder this long after its time says when it was.
const LATE: i64 = 5 * 60 * 1000;
/// Who tells what no agent or routine does.
const PROGRAM: &str = "anarchy";

/// Something that may be worth a notice.
#[derive(Debug)]
pub(crate) enum Happened {
    /// A request was made, or stands otherwise now.
    Asked(Box<Asked>),
    /// A turn ended by itself, well or not.
    Ended {
        conversation_id: ConversationId,
        agent_id: AgentId,
        failed: bool,
        routine: bool,
        text: String,
    },
    /// A routine turned itself off.
    RoutineOff {
        name: String,
        conversation_id: Option<ConversationId>,
    },
    /// The site a watch looks at stopped answering.
    WatchStopped {
        name: String,
        conversation_id: Option<ConversationId>,
    },
    /// An automation turned itself off.
    AutomationOff { name: String, too_often: bool },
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
    /// A turn cost this much, in dollars.
    Spent(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Request,
    Answered,
    Failed,
    RoutineFailed,
    WatchStopped,
    AutomationOff,
    TooOften,
    GaveUp(FailureKind),
    Away,
    NearLimit,
    LimitReached,
    Reminder,
    /// What quiet hours held, told once: how many.
    Held(u32),
}

impl Kind {
    fn wanted(self, kinds: NoticeKinds) -> bool {
        match self {
            Self::Request => kinds.requests,
            Self::Answered | Self::Failed => kinds.answers,
            Self::RoutineFailed
            | Self::WatchStopped
            | Self::AutomationOff
            | Self::TooOften
            | Self::GaveUp(_)
            | Self::Away => kinds.routines,
            Self::NearLimit | Self::LimitReached => kinds.limit,
            Self::Reminder => kinds.reminders,
            // Each of them was wanted when it was held.
            Self::Held(_) => true,
        }
    }
}

struct Notice {
    kind: Kind,
    conversation_id: Option<ConversationId>,
    /// The agent, the routine or the program.
    who: String,
    /// What was said or asked.
    about: String,
    approval_id: Option<ApprovalId>,
    /// The thing a reminder is about.
    item: Option<Reminded>,
    /// What would be changed, when the request is of a change.
    change: Option<Proposed>,
}

/// What a reminder says of its thing, besides the title.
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
    /// What was said or asked, as read in the language of these words.
    fn about_in(&self, words: &words::Words) -> Cow<'_, str> {
        match &self.change {
            Some(change) => Cow::Owned(telegram::visible(&words.change(change))),
            None => Cow::Borrowed(&self.about),
        }
    }

    /// What tells it from the others, and where it leads.
    fn place(&self) -> (String, String) {
        if let Some(item) = &self.item {
            return (item.id.to_string(), "#/".to_owned());
        }
        match (&self.conversation_id, self.kind) {
            (Some(id), _) => (id.to_string(), format!("#/conversa/{id}")),
            (None, Kind::NearLimit | Kind::LimitReached) => {
                ("limit".to_owned(), "#/uso".to_owned())
            }
            (None, Kind::AutomationOff | Kind::TooOften) => {
                ("automations".to_owned(), "#/automacoes".to_owned())
            }
            (None, Kind::Held(_)) => ("held".to_owned(), "#/".to_owned()),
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
    pub telegram: Option<TelegramStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramStatus {
    /// The user name of the bot.
    pub bot: String,
    pub tied: bool,
    /// What to type to the bot, while it is tied to nobody and the code still holds.
    pub code: Option<String>,
    /// Why nothing arrives.
    pub error: Option<ConnectorError>,
}

/// What the notices keep in memory.
#[derive(Debug)]
pub(crate) struct Notices {
    happened: mpsc::UnboundedSender<Happened>,
    /// The conversation each visible tab shows.
    viewing: Mutex<HashMap<u64, ConversationId>>,
    telegram: Mutex<telegram::State>,
    /// The bot was connected or forgotten.
    reconnected: Notify,
    http: Http,
    telegram_api: String,
    /// An origin taken for a push service besides those of the browsers, for tests.
    push_service: Option<String>,
}

impl Notices {
    pub(crate) fn new(
        http: Http,
        telegram_api: String,
        push_service: Option<String>,
    ) -> (Self, mpsc::UnboundedReceiver<Happened>) {
        let (happened, receiver) = mpsc::unbounded_channel();
        let notices = Self {
            happened,
            viewing: Mutex::default(),
            telegram: Mutex::default(),
            reconnected: Notify::new(),
            http,
            telegram_api,
            push_service,
        };
        (notices, receiver)
    }

    /// Never waits: what tells is in the middle of something.
    pub(crate) fn happened(&self, happened: Happened) {
        // Failing means the team is stopping.
        let _ = self.happened.send(happened);
    }

    fn viewing(&self) -> MutexGuard<'_, HashMap<u64, ConversationId>> {
        // Nothing done under this lock can panic.
        self.viewing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_watched(&self, conversation_id: &ConversationId) -> bool {
        self.viewing()
            .values()
            .any(|shown| shown == conversation_id)
    }
}

/// Sends what happens, one at a time, so that a request is never settled before it is sent.
pub(crate) async fn deliver(inner: Arc<Inner>, mut happened: mpsc::UnboundedReceiver<Happened>) {
    if let Err(error) = inner.drop_old_buttons().await {
        log("could not take old buttons away", &error);
    }
    while let Some(happened) = happened.recv().await {
        if let Err(error) = inner.tell_away(happened).await {
            log("could not send a notice", &error);
        }
    }
}

impl Inner {
    async fn tell_away(self: &Arc<Self>, happened: Happened) -> Result<(), CoreError> {
        let mut answered_on_telegram = false;
        let notice = match happened {
            Happened::Asked(asked) if asked.approval.answer.is_some() => {
                return self.settle_on_telegram(&asked).await;
            }
            Happened::Asked(asked) => Notice {
                kind: Kind::Request,
                who: self.agent_name(&asked.agent_id).await?,
                about: telegram::asked_for(&asked),
                conversation_id: Some(asked.conversation_id),
                approval_id: Some(asked.approval.id),
                item: None,
                change: asked.approval.change,
            },
            Happened::Ended {
                conversation_id,
                agent_id,
                failed,
                routine,
                text,
            } => {
                let who = self.agent_name(&agent_id).await?;
                answered_on_telegram = self
                    .answer_on_telegram(&conversation_id, &who, failed, &text)
                    .await?;
                Notice {
                    kind: match (failed, routine) {
                        (false, _) => Kind::Answered,
                        (true, false) => Kind::Failed,
                        (true, true) => Kind::RoutineFailed,
                    },
                    conversation_id: Some(conversation_id),
                    who,
                    about: text,
                    approval_id: None,
                    item: None,
                    change: None,
                }
            }
            Happened::RoutineOff {
                name,
                conversation_id,
            } => Notice {
                kind: Kind::RoutineFailed,
                conversation_id,
                who: name,
                about: String::new(),
                approval_id: None,
                item: None,
                change: None,
            },
            Happened::WatchStopped {
                name,
                conversation_id,
            } => Notice {
                kind: Kind::WatchStopped,
                conversation_id,
                who: name,
                about: String::new(),
                approval_id: None,
                item: None,
                change: None,
            },
            Happened::AutomationOff { name, too_often } => Notice {
                kind: if too_often {
                    Kind::TooOften
                } else {
                    Kind::AutomationOff
                },
                conversation_id: None,
                who: name,
                about: String::new(),
                approval_id: None,
                item: None,
                change: None,
            },
            Happened::RoutineGaveUp {
                name,
                conversation_id,
                failure,
            } => Notice {
                kind: Kind::GaveUp(failure),
                conversation_id: Some(conversation_id),
                who: name,
                about: String::new(),
                approval_id: None,
                item: None,
                change: None,
            },
            Happened::Away { conversation_id } => Notice {
                kind: Kind::Away,
                conversation_id,
                who: PROGRAM.to_owned(),
                about: String::new(),
                approval_id: None,
                item: None,
                change: None,
            },
            Happened::Spent(cost) => {
                let spending = self.store.spending(now()).await?;
                let limit = spending.limit_usd.unwrap_or(f64::INFINITY);
                let Some(kind) = reached(spending.used_usd - cost, spending.used_usd, limit) else {
                    return Ok(());
                };
                Notice {
                    kind,
                    conversation_id: None,
                    who: PROGRAM.to_owned(),
                    about: String::new(),
                    approval_id: None,
                    item: None,
                    change: None,
                }
            }
        };
        // One that keeps nothing is told of nowhere else: the notice would carry what was said.
        let quiet = notice
            .conversation_id
            .as_ref()
            .is_some_and(|id| self.notices.is_watched(id) || self.unkept.has(id));
        if quiet {
            return Ok(());
        }
        self.send_notice(&notice, answered_on_telegram).await
    }

    /// Tells of a thing whose time came: the browsers of its person, and the chat, which is the
    /// owner's, unless it is somebody else's. `time` is when it was to be told.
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
            kind: Kind::Reminder,
            conversation_id: None,
            who: clean(&item.title).into_owned(),
            about: item.text.clone(),
            approval_id: None,
            item: Some(Reminded {
                id: item.id.clone(),
                owner: item.owner.clone(),
                when: when.map(|at| at.to_zoned_datetime(zone).datetime()),
                late: now - was_for.min(time) > LATE,
                stamp: stamp_of(item),
                urgent: insisting_medicine(item),
            }),
            change: None,
        };
        self.send_notice(&notice, false).await
    }

    async fn send_notice(
        self: &Arc<Self>,
        notice: &Notice,
        answered_on_telegram: bool,
    ) -> Result<(), CoreError> {
        let preferences = self.store.notice_preferences().await?;
        if notice.kind.wanted(preferences.push) {
            self.push(notice, preferences.with_text, None).await?;
        }
        let of_another = notice
            .item
            .as_ref()
            .and_then(|item| item.owner.as_ref())
            .is_some_and(|owner| *owner != PersonId::owner());
        if notice.kind.wanted(preferences.telegram)
            && !answered_on_telegram
            && !of_another
            && !self
                .held_by_quiet(notice, PersonId::owner(), "telegram")
                .await?
        {
            self.notify_on_telegram(notice, preferences.with_text)
                .await?;
        }
        Ok(())
    }

    /// Whether the quiet hours of this person hold the notice for later, and then it is counted.
    /// A request waiting for their yes is never held.
    async fn held_by_quiet(
        &self,
        notice: &Notice,
        person: PersonId,
        way: &'static str,
    ) -> Result<bool, CoreError> {
        let urgent =
            notice.kind == Kind::Request || notice.item.as_ref().is_some_and(|item| item.urgent);
        if urgent {
            return Ok(false);
        }
        let Some(until) = self.quiet_of_until(&person, now()).await? else {
            return Ok(false);
        };
        self.store.hold_notice(person, way, until).await?;
        self.rescheduled.notify_one();
        Ok(true)
    }

    /// When the quiet hours of a person that hold at `at` end.
    async fn quiet_of_until(&self, person: &PersonId, at: i64) -> Result<Option<i64>, CoreError> {
        let quiet = self.store.person_time(person.clone()).await?.quiet;
        Ok(quiet.and_then(|quiet| schedule::quiet_until(&quiet, at)))
    }

    /// Tells what quiet hours that ended had held: one notice by each way of each person.
    pub(crate) async fn tell_held(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        for held in self.store.held_due(at).await? {
            // They may have been made longer meanwhile.
            if let Some(until) = self.quiet_of_until(&held.person, at).await? {
                self.store.release_held(held.person, until).await?;
                continue;
            }
            let notice = Notice {
                kind: Kind::Held(held.count),
                conversation_id: None,
                who: PROGRAM.to_owned(),
                about: String::new(),
                approval_id: None,
                item: None,
                change: None,
            };
            let with_text = self.store.notice_preferences().await?.with_text;
            if held.way == "telegram" {
                self.notify_on_telegram(&notice, with_text).await?;
            } else {
                self.push(&notice, with_text, Some(held.person.clone()))
                    .await?;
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
    /// person it is for, when it is not told by what the notice is about.
    async fn push(
        self: &Arc<Self>,
        notice: &Notice,
        with_text: bool,
        only: Option<PersonId>,
    ) -> Result<(), CoreError> {
        let of = only.or_else(|| notice.item.as_ref().and_then(|item| item.owner.clone()));
        let subscriptions = self.store.subscriptions(now() - IDLE_END, of).await?;
        if subscriptions.is_empty() {
            return Ok(());
        }
        let key = Arc::new(self.push_identity().await?);
        let mut quiet = HashMap::new();
        for (person, subscription) in subscriptions {
            // Counted once for a person, however many browsers they have.
            let held = match quiet.get(&person) {
                Some(held) => *held,
                None => {
                    let held = self.held_by_quiet(notice, person.clone(), "push").await?;
                    quiet.insert(person, held);
                    held
                }
            };
            if held {
                continue;
            }
            let payload = payload(notice, with_text, subscription.language);
            let inner = Arc::clone(self);
            let key = Arc::clone(&key);
            let topic = topic(&notice.place().0);
            let asking = notice.kind == Kind::Request;
            self.spawn(async move {
                inner
                    .push_one(&key, subscription, &payload, &topic, asking)
                    .await;
            });
        }
        Ok(())
    }

    async fn push_one(
        &self,
        key: &VapidKey,
        subscription: PushSubscription,
        payload: &str,
        topic: &str,
        asking: bool,
    ) {
        let PushSubscription {
            endpoint,
            p256dh,
            auth,
            ..
        } = subscription;
        let extra = self.notices.push_service.as_deref();
        let Ok(to) = Subscription::new(&endpoint, &p256dh, &auth, extra) else {
            return;
        };
        let message = PushMessage {
            payload: payload.as_bytes(),
            topic,
            lasting: if asking {
                self.approval_lifetime
            } else {
                LASTING
            },
        };
        match self.notices.http.push(key, &to, message).await {
            Ok(Delivery::Gone) => {
                if let Err(error) = self.store.forget_endpoint(endpoint).await {
                    log("could not forget a subscription that is gone", &error);
                }
            }
            // One the service could not take now is not tried again: the next one tells it.
            Ok(Delivery::Delivered | Delivery::Failed) => {}
            Err(error) => log("could not send a push message", &error),
        }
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

/// What the browser shows: who, what happened and, when wanted, how it begins.
fn payload(notice: &Notice, with_text: bool, language: Language) -> String {
    let (tag, url) = notice.place();
    serde_json::json!({
        "title": notice.who,
        "body": body(notice, with_text, words::of(language)),
        "tag": tag,
        "url": url,
    })
    .to_string()
}

/// What happened and, only when the person turned it on, how what was said begins.
fn body(notice: &Notice, with_text: bool, words: &words::Words) -> String {
    let happened = match notice.kind {
        Kind::Request => words.request,
        Kind::Answered => words.answered,
        Kind::Failed => words.failed,
        Kind::RoutineFailed => words.routine_failed,
        Kind::WatchStopped => words.watch_stopped,
        Kind::AutomationOff => words.automation_off,
        Kind::TooOften => words.too_often,
        Kind::GaveUp(failure) => words.gave_up_over(failure),
        Kind::Away => words.away,
        Kind::NearLimit => words.near_limit,
        Kind::LimitReached => words.limit_reached,
        Kind::Reminder => words.reminder,
        Kind::Held(count) => return words.held_back(count),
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
    /// Notes what a visible tab shows, by any number that tells it from the others. Nothing is
    /// sent about it meanwhile. Without a conversation, the tab shows none.
    pub fn watching(&self, viewer: u64, conversation_id: Option<ConversationId>) {
        let mut viewing = self.inner.notices.viewing();
        match conversation_id {
            Some(id) => viewing.insert(viewer, id),
            None => viewing.remove(&viewer),
        };
    }

    /// How the notices stand, for one browser.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used, or there is no vault to keep the key.
    pub async fn notices(&self, browser: &BrowserId) -> Result<NoticeStatus, CoreError> {
        let inner = &self.inner;
        let key = inner.push_identity().await?;
        let subscriptions = inner.store.subscriptions(now() - IDLE_END, None);
        let (preferences, subscriptions, telegram) = tokio::try_join!(
            inner.store.notice_preferences(),
            subscriptions,
            inner.store.telegram(),
        )?;
        Ok(NoticeStatus {
            preferences,
            push_key: key.public_key(),
            subscribed: subscriptions
                .iter()
                .any(|(_, one)| one.browser_id == *browser),
            telegram: telegram.map(|link| inner.telegram_status(link)),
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

    fn notice(kind: Kind, about: &str) -> Notice {
        Notice {
            kind,
            conversation_id: Some(ConversationId::random()),
            who: "Nina".to_owned(),
            about: about.to_owned(),
            approval_id: None,
            item: None,
            change: None,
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
