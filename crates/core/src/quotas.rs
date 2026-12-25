//! The usage limits of every account: what was last seen of them, kept in memory with the time it
//! was seen. A tool is asked when the person looks, and every turn tells what it can for free.

use std::{
    collections::HashMap,
    env,
    sync::{Arc, Mutex as SyncMutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_engine::{AccountLimits, EngineError, QuotaWindow, claude};
use anarchy_store::{Account, AccountId, Agent, Engine, Sealed, Via};
use serde::Serialize;
use tokio::{
    sync::Mutex,
    task::JoinSet,
    time::{Instant, timeout},
};

use crate::{
    AccountStatus, Core, CoreError, Event, Inner,
    limits::{FULL, UNTOLD_LIMIT, has_room},
    log, now,
};

/// The percent of a window from which nothing the person did not ask for is spent on them.
const NEARLY_FULL: f64 = 85.0;
/// Accounts asked at the same time. Each one may take a process.
const AT_ONCE: usize = 3;
/// The pace of a window says nothing before this part of it, in tenths, has gone by.
const TENTHS_BEFORE_A_PACE: i64 = 1;
const MINUTE_MS: i64 = 60 * 1000;

#[derive(Debug)]
pub(crate) struct Quotas {
    /// How long a tool has to answer.
    answer_within: Duration,
    /// An account is not asked again before this.
    asked_every: Duration,
    /// Held while asking, so that all who ask together share the answer.
    asking: Mutex<()>,
    seen: SyncMutex<HashMap<AccountId, Seen>>,
}

#[derive(Debug, Default)]
struct Seen {
    asked: Option<Instant>,
    /// The last question was not answered, so what is here is older than it.
    failed: bool,
    plan: Option<String>,
    /// Each with when it was seen.
    windows: Vec<(QuotaWindow, i64)>,
}

impl Seen {
    /// Puts what was just told over what was known of the same windows. What was not told this
    /// time stays as it was.
    fn merge(&mut self, windows: &[QuotaWindow], at: i64) {
        // One without a length or a name only says that something is full.
        for told in windows
            .iter()
            .filter(|told| told.minutes.is_some() || told.name.is_some())
        {
            match self.windows.iter_mut().find(|(one, _)| one.is_same(told)) {
                Some((one, seen_at)) => {
                    one.used_percent = told.used_percent.or(one.used_percent);
                    one.resets_at = told.resets_at.or(one.resets_at);
                    *seen_at = at;
                }
                None => self.windows.push((told.clone(), at)),
            }
        }
    }

    /// What is shown of every window now.
    fn shown(&self, now: i64) -> Vec<WindowLimit> {
        let windows = self.windows.iter();
        windows.map(|(one, at)| shown(one, *at, now)).collect()
    }

    /// The answer to a question, which tells every window there is.
    fn answered(&mut self, limits: AccountLimits, at: i64) {
        // An answer without any window is not news that there are none.
        self.failed = limits.windows.is_empty() && !self.windows.is_empty();
        self.plan = limits.plan.or(self.plan.take());
        if !self.failed {
            self.windows.clear();
            self.merge(&limits.windows, at);
        }
    }
}

/// How one account, or one service of models, stands with its limits.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountLimit {
    pub id: String,
    /// Absent for a service of models.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<Engine>,
    /// Empty while the person has given it none.
    pub name: String,
    /// Where a service of models answers, which tells whose it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    pub in_use: bool,
    /// It came with the server.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub included: bool,
    #[serde(flatten)]
    pub state: LimitState,
    pub windows: Vec<WindowLimit>,
    /// The last question was not answered: what is shown was seen before it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
    /// The end of the key, for an account that works with one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_end: Option<String>,
    /// What was spent with it this month, for one that works with a key and whose cost is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spent_usd: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub estimated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum LimitState {
    Fine,
    Limited {
        #[serde(skip_serializing_if = "Option::is_none")]
        until: Option<i64>,
    },
    SignedOut,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowLimit {
    /// What it limits, when it is not all of the account.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u64>,
    /// Absent when unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<i64>,
    pub seen_at: i64,
    /// When it would be all used at the pace seen, if that is before it renews.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runs_out_at: Option<i64>,
}

fn millis(seconds: u64) -> i64 {
    i64::try_from(seconds).map_or(i64::MAX, |seconds| seconds.saturating_mul(1000))
}

/// What is shown of a window now. One that renewed since it was seen has an unknown use.
fn shown(window: &QuotaWindow, seen_at: i64, now: i64) -> WindowLimit {
    let resets_at = window.resets_at.map(millis);
    let renewed = resets_at.is_some_and(|resets_at| resets_at <= now);
    let resets_at = resets_at.filter(|_| !renewed);
    let used_percent = window.used_percent.filter(|_| !renewed);
    WindowLimit {
        name: window.name.clone(),
        minutes: window.minutes,
        used_percent,
        resets_at,
        seen_at,
        runs_out_at: used_percent.zip(resets_at).zip(window.minutes).and_then(
            |((used, resets_at), minutes)| runs_out_at(used, resets_at, minutes, seen_at),
        ),
    }
}

/// An estimate from the pace inside the window, from its start to when it was seen.
fn runs_out_at(used: f64, resets_at: i64, minutes: u64, seen_at: i64) -> Option<i64> {
    let length = i64::try_from(minutes).ok()?.checked_mul(MINUTE_MS)?;
    let gone = seen_at.checked_sub(resets_at.checked_sub(length)?)?;
    let too_soon = gone.saturating_mul(10) < length.saturating_mul(TENTHS_BEFORE_A_PACE);
    if too_soon || used <= 0.0 || used >= FULL {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "an estimate in milliseconds of at most weeks"
    )]
    let left = (gone as f64 * (100.0 - used) / used) as i64;
    let at = seen_at.saturating_add(left);
    (at < resets_at).then_some(at)
}

/// The windows of the account as a whole that are used up to `percent`. A model or a bucket of
/// its own does not stop the rest.
fn used_to(windows: &[WindowLimit], percent: f64) -> impl Iterator<Item = &WindowLimit> {
    windows.iter().filter(move |window| {
        window.name.is_none() && window.used_percent.is_some_and(|used| used >= percent)
    })
}

fn key_end(key: Option<&Sealed>) -> Option<String> {
    key.map(|key| key.tail.clone())
        .filter(|end| !end.is_empty())
}

/// How an account stands, from what its tool said of it and what was seen of its windows.
fn state_of(status: &AccountStatus, windows: &[WindowLimit], now: i64) -> LimitState {
    let account = &status.account;
    if account.key.is_none() {
        if !status.installed {
            return LimitState::Unknown;
        }
        if !status.signed_in {
            return LimitState::SignedOut;
        }
    }
    let full: Vec<_> = used_to(windows, FULL).collect();
    if !full.is_empty() {
        let until = full.iter().filter_map(|window| window.resets_at).max();
        return LimitState::Limited { until };
    }
    // A limit a turn reached holds until something newer says otherwise.
    let newer = windows
        .iter()
        .any(|window| Some(window.seen_at) > account.limited_at && window.used_percent.is_some());
    if !has_room(account, now) && !newer {
        let until = account.resets_at.filter(|resets_at| *resets_at > now);
        return LimitState::Limited { until };
    }
    let known = windows.iter().any(|window| window.used_percent.is_some());
    if known || account.key.is_some() {
        LimitState::Fine
    } else {
        LimitState::Unknown
    }
}

impl Quotas {
    pub(crate) fn new(answer_within: Duration, asked_every: Duration) -> Self {
        Self {
            answer_within,
            asked_every,
            asking: Mutex::default(),
            seen: SyncMutex::default(),
        }
    }

    fn seen(&self) -> MutexGuard<'_, HashMap<AccountId, Seen>> {
        // Nothing done under this lock can panic.
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets what was seen of an account that is no longer the same.
    pub(crate) fn forget(&self, id: &AccountId) {
        self.seen().remove(id);
    }
}

impl Inner {
    /// What a turn told of the windows of the account it ran with.
    pub(crate) async fn note_limits(&self, id: &AccountId, windows: &[QuotaWindow]) {
        if windows.is_empty() {
            return;
        }
        self.quotas
            .seen()
            .entry(id.clone())
            .or_default()
            .merge(windows, now());
        self.hold(id).await;
    }

    /// Whether the account that would answer a short request for `agent` is close to a usage
    /// limit, as far as it was seen.
    pub(crate) async fn is_account_near(&self, agent: &Agent) -> Result<bool, CoreError> {
        let model = self
            .cheaper_model(agent)
            .unwrap_or_else(|| agent.profile.model.clone());
        let Via::Account(account) = self.store.via_of(agent.profile.engine, model).await? else {
            return Ok(false);
        };
        let at = now();
        let seen = self.quotas.seen();
        let windows = seen.get(&account.id).map(|seen| seen.shown(at));
        let windows = windows.unwrap_or_default();
        Ok(!has_room(&account, at) || used_to(&windows, NEARLY_FULL).next().is_some())
    }

    /// What the windows seen of an account mean for what starts next: the part kept for the
    /// person holds back what they did not ask for, and one that has little left is answered for
    /// by the spare one.
    async fn hold(&self, id: &AccountId) {
        let held = async {
            let choices = self.store.limit_choices().await?;
            let now = now();
            let windows = self.quotas.seen().get(id).map(|seen| seen.shown(now));
            let windows = windows.unwrap_or_default();
            let until = |percent_left: u8| {
                used_to(&windows, f64::from(100 - percent_left))
                    .map(|window| window.resets_at.unwrap_or(now + UNTOLD_LIMIT))
                    .max()
            };
            if choices.kept_percent > 0 {
                let kept = until(choices.kept_percent);
                self.store.hold_account(id.clone(), kept).await?;
            }
            let mut low = None;
            if let Some(spare) = choices.spare
                && choices.spare_at > 0
                && let Some(low_until) = until(choices.spare_at)
            {
                let via = self.store.via_of(spare.engine, spare.model).await?;
                if self.can_answer(&via).await {
                    low = Some(low_until);
                }
            }
            self.store.low_account(id.clone(), low).await
        };
        if let Err(error) = held.await {
            log("could not weigh a limit", &error);
        }
    }

    /// Looks again at every account seen, when what the person chose of limits changed.
    pub(crate) async fn weigh_limits(&self) {
        let seen: Vec<AccountId> = self.quotas.seen().keys().cloned().collect();
        for id in seen {
            self.hold(&id).await;
        }
    }

    async fn ask_tool(&self, account: &Account) -> Result<AccountLimits, EngineError> {
        if let Some(included) = self.engines.included().filter(|_| account.id.is_included()) {
            let told = included.limits(&self.connectors.http).await;
            return told.ok_or(EngineError::TimedOut { method: "limits" });
        }
        let access = self.account_access(account);
        self.engines
            .prepare(&access)
            .map_err(|error| self.engines.not_started(account.engine, error))?;
        let within = self.quotas.answer_within;
        match account.engine {
            Engine::Claude => {
                let launch = self.engines.launch(&access, env::temp_dir());
                claude::account_limits(&launch, within).await
            }
            Engine::Codex => {
                let asked = async { self.engines.codex(&access).await?.limits().await };
                timeout(within, asked)
                    .await
                    .map_err(|_| EngineError::TimedOut { method: "limits" })?
            }
            // No account is of the other tools.
            Engine::Acp => Ok(AccountLimits::default()),
        }
    }

    /// Asks the tool of each signed-in account that was not asked lately.
    async fn ask_limits(self: &Arc<Self>, statuses: &[AccountStatus]) {
        let _asking = self.quotas.asking.lock().await;
        let off = self.store.turned_off().await.unwrap_or_default();
        let due: Vec<_> = {
            let seen = self.quotas.seen();
            let lately = |id| {
                let asked = seen.get(id).and_then(|seen| seen.asked);
                asked.is_some_and(|asked| asked.elapsed() < self.quotas.asked_every)
            };
            statuses
                .iter()
                .filter(|status| status.signed_in && status.account.key.is_none())
                .filter(|status| !off.contains(status.account.id.as_str()))
                .filter(|status| !lately(&status.account.id))
                .map(|status| status.account.clone())
                .collect()
        };
        for some in due.chunks(AT_ONCE) {
            let mut asking = JoinSet::new();
            for account in some {
                let (inner, account) = (Arc::clone(self), account.clone());
                asking.spawn(async move {
                    let answer = inner.ask_tool(&account).await;
                    (account.id, answer)
                });
            }
            while let Some(asked) = asking.join_next().await {
                let Ok((id, answer)) = asked else {
                    continue;
                };
                {
                    let mut seen = self.quotas.seen();
                    let seen = seen.entry(id.clone()).or_default();
                    seen.asked = Some(Instant::now());
                    match answer {
                        Ok(limits) => seen.answered(limits, now()),
                        // What the tool wrote may name the person, and is not logged.
                        Err(_) => {
                            tracing::warn!(%id, "could not read the limits of an account");
                            seen.failed = true;
                        }
                    }
                }
                self.hold(&id).await;
            }
        }
    }
}

impl Core {
    /// How every account and service of models stands with its limits. A tool is asked when the
    /// account was not asked lately, which spends nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn account_limits(&self) -> Result<Vec<AccountLimit>, CoreError> {
        let inner = &self.inner;
        let statuses = self.account_statuses(false).await?;
        inner.ask_limits(&statuses).await;
        let now = now();
        let (providers, agents, spent) = tokio::try_join!(
            inner.store.providers(),
            inner.store.agents(),
            inner.store.spent_by_account(now),
        )?;
        let seen = inner.quotas.seen();
        let accounts = statuses.iter().map(|status| {
            let account = &status.account;
            let seen = seen.get(&account.id);
            let windows = seen.map(|seen| seen.shown(now)).unwrap_or_default();
            let spent = account.key.as_ref().map(|_| {
                let spent = spent.get(account.id.as_str());
                spent.map_or((0.0, false), |spent| (spent.usd, spent.estimated))
            });
            AccountLimit {
                id: account.id.to_string(),
                engine: Some(account.engine),
                name: account.name.clone(),
                address: None,
                plan: seen.and_then(|seen| seen.plan.clone()),
                in_use: account.chosen,
                included: account.id.is_included(),
                state: state_of(status, &windows, now),
                windows,
                stale: seen.is_some_and(|seen| seen.failed),
                key_end: key_end(account.key.as_ref()),
                spent_usd: spent.map(|(usd, _)| usd),
                estimated: spent.is_some_and(|(_, estimated)| estimated),
            }
        });
        // What a service of models charges is not known here, unless a turn of it ever says.
        let services = providers.iter().map(|provider| {
            let model = format!("@{}:", provider.id);
            let spent = spent.get(provider.id.as_str());
            AccountLimit {
                id: provider.id.to_string(),
                engine: None,
                name: provider.name.clone(),
                address: Some(provider.address.clone()),
                plan: None,
                in_use: agents
                    .iter()
                    .any(|agent| !agent.removed && agent.profile.model.starts_with(&model)),
                included: false,
                state: LimitState::Fine,
                windows: Vec::new(),
                stale: false,
                key_end: key_end(provider.key.as_ref()),
                spent_usd: spent.map(|spent| spent.usd),
                estimated: spent.is_some_and(|spent| spent.estimated),
            }
        });
        Ok(accounts.chain(services).collect())
    }

    /// Sets the part of every usage limit kept for the conversations of the person, in percent.
    ///
    /// # Errors
    ///
    /// Fails when it is more than all, or cannot be saved.
    pub async fn set_kept_percent(&self, percent: u8) -> Result<(), CoreError> {
        if percent > 100 {
            return Err(CoreError::Invalid("this is more than the whole limit"));
        }
        let inner = &self.inner;
        inner.store.set_kept_percent(percent).await?;
        let known: Vec<_> = inner.quotas.seen().keys().cloned().collect();
        for id in known {
            inner.hold(&id).await;
        }
        inner.wake.notify_one();
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// What the person decided about the limits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn limit_choices(&self) -> Result<anarchy_store::LimitChoices, CoreError> {
        Ok(self.inner.store.limit_choices().await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * MINUTE_MS;

    #[test]
    fn a_pace_is_told_only_after_a_tenth_and_when_it_ends_first() {
        // A window of five hours that renews at hour 5.
        let at = |used, seen_at| runs_out_at(used, 5 * HOUR, 300, seen_at);

        assert_eq!(at(50.0, HOUR), Some(2 * HOUR));
        assert_eq!(at(50.0, HOUR / 2 - 1), None);
        assert_eq!(at(10.0, HOUR), None, "it renews first");
        assert_eq!(at(0.0, HOUR), None);
        assert_eq!(at(100.0, HOUR), None);
    }

    #[test]
    fn a_window_that_renewed_has_an_unknown_use() {
        let window = QuotaWindow {
            name: None,
            minutes: Some(300),
            used_percent: Some(80.0),
            resets_at: Some(10),
        };

        let before = shown(&window, 0, 9_999);
        let after = shown(&window, 0, 10_000);

        assert_eq!(before.used_percent, Some(80.0));
        assert_eq!((after.used_percent, after.resets_at), (None, None));
    }
}
