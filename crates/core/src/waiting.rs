//! What a bot left for later: coming back at a time, or when something happens. The one clock of
//! the server looks at what is due, and opens a turn in the same conversation, which goes through
//! the queue, the permissions and the limits as any other.

pub(crate) mod conditions;
pub(crate) mod tools;

use std::{fmt::Write, sync::Arc};

use anarchy_store::{PersonId, Sight, Wait, WaitId, Woken};
use jiff::tz::TimeZone;
use tokio::task::JoinSet;

use self::conditions::{Condition, Of, Onlooker, period};
use crate::{Core, CoreError, Event, Inner, items::schedule, log, now, prompt::marked};

/// Said only to a bot that is woken, never in what every turn carries.
const STILL_NEEDED: &str = "\nFirst check it is still needed: if it was done or dropped since, say \
    so and stop.";

impl Core {
    /// What the bots are still to come back to for a person, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waits(&self, sight: Sight) -> Result<Vec<Wait>, CoreError> {
        match sight {
            Some(person) => Ok(self.inner.store.waits(person).await?),
            None => Ok(Vec::new()),
        }
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn cancel_wait(&self, by: PersonId, id: WaitId) -> Result<(), CoreError> {
        self.inner.store.cancel_wait(by, id).await?;
        self.inner.rescheduled.notify_one();
        Ok(())
    }

    /// Looks at what is due at a time. The server does it by itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn run_waits(&self, at: i64) -> Result<(), CoreError> {
        let mut looks = JoinSet::new();
        self.inner.run_waits(at, &mut looks).await?;
        looks.join_all().await;
        Ok(())
    }
}

impl Inner {
    /// What is asked of the web is left to `looks`, so that the clock never waits for it.
    pub(crate) async fn run_waits(
        self: &Arc<Self>,
        at: i64,
        looks: &mut JoinSet<()>,
    ) -> Result<(), CoreError> {
        for wait in self.store.claim_waits(at, period).await? {
            let web = Condition::named(&wait.watch).is_ok_and(|one| one.of == Of::Page);
            let inner = Arc::clone(self);
            let keeping = async move {
                if let Err(error) = inner.keep(wait, at).await {
                    log("could not keep what was left for later", &error);
                }
            };
            if web {
                looks.spawn(keeping);
            } else {
                keeping.await;
            }
        }
        Ok(())
    }

    /// Wakes whoever waits, when what was awaited happened or its time is over.
    async fn keep(&self, wait: Wait, at: i64) -> Result<(), CoreError> {
        let (zone, _) = self.zone_of(Some(wait.person_id.clone())).await?;
        if wait.watch.is_empty() {
            let told = returned(&zone, &wait);
            return self.wake_up(&wait, told, at).await;
        }
        let condition = Condition::named(&wait.watch)?;
        let folder = self
            .store
            .work_folder(wait.conversation_id.clone(), wait.agent_id.clone());
        let onlooker = Onlooker {
            person: wait.person_id.clone(),
            folder: folder.await?,
        };
        let look = self
            .look_at(
                condition,
                &wait.target,
                &onlooker,
                wait.seen.as_deref(),
                false,
            )
            .await?;
        if look.holds {
            return self.wake_up(&wait, happened(&wait, &look.found), at).await;
        }
        if at >= wait.ends_at {
            return self.wake_up(&wait, expired(&zone, &wait), at).await;
        }
        let next = period(&wait.watch).map_or(wait.ends_at, |period| {
            at.saturating_add(period).min(wait.ends_at)
        });
        self.store.keep_waiting(wait.id, next, look.seen).await?;
        Ok(())
    }

    async fn wake_up(&self, wait: &Wait, told: String, at: i64) -> Result<(), CoreError> {
        // One that waited may have nothing left to do, which costs less to find than to do.
        let told = format!("{told}{STILL_NEEDED}");
        let order = self.order.lock().await;
        let Woken::Started(agent_ids) = self.store.wake(wait.id.clone(), told, at).await? else {
            return Ok(());
        };
        self.tell(Event::Team {
            conversation_id: wait.conversation_id.clone(),
            agent_ids,
        });
        drop(order);
        self.follow_up(&wait.conversation_id).await;
        Ok(())
    }
}

fn hour(zone: &TimeZone, at: i64) -> String {
    schedule::local(zone, at)
        .map(|time| time.strftime("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

fn returned(zone: &TimeZone, wait: &Wait) -> String {
    format!(
        "Nobody wrote: you set yourself to come back here at {}. Answer the person with what \
         your note asks.\nYour note: {}",
        hour(zone, wait.ends_at),
        wait.note
    )
}

fn happened(wait: &Wait, found: &str) -> String {
    let mut told = format!(
        "Nobody wrote: what you were waiting for happened ({} {}).",
        wait.watch, wait.target
    );
    if !found.is_empty() {
        // Writing to a string never fails.
        let _ = write!(told, "\n{}", marked(found));
    }
    let _ = write!(told, "\nWhat you set to do then: {}", wait.note);
    told
}

fn expired(zone: &TimeZone, wait: &Wait) -> String {
    format!(
        "Nobody wrote: you were waiting for {} {} until {}, and it did not happen. Tell the \
         person, or do what still makes sense.\nWhat you set to do: {}",
        wait.watch,
        wait.target,
        hour(zone, wait.ends_at),
        wait.note
    )
}

/// How far ahead anything may be left, so that all of it ends.
const FARTHEST: i64 = 30 * 24 * 60 * 60 * 1000;

/// The instant of a local date and hour still ahead.
fn ahead(zone: &TimeZone, text: &str) -> Result<i64, CoreError> {
    let at = schedule::typed(zone, text).and_then(|(_, at)| at);
    let at = at.ok_or(CoreError::Invalid(
        "say the date and hour as YYYY-MM-DDTHH:MM",
    ))?;
    let now = now();
    if at <= now || at > now.saturating_add(FARTHEST) {
        return Err(CoreError::Invalid(
            "say a time ahead, at most 30 days from now",
        ));
    }
    Ok(at)
}
