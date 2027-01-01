//! What the bot prepares for the server and one touch of the person does. The bot never does it:
//! a card is kept under the answer, only when the person asked in their own words, and whoever
//! may do it touches it once.

use std::{fmt::Write as _, future::Future, pin::Pin, sync::Arc};

use anarchy_store::{Adjusted, Adjustment, PersonId, Role};

use super::Setting;
use crate::{Core, CoreError, Event, Inner, log, now};

/// How long a card may be touched.
const CARD_LASTS_MS: i64 = 60 * 60 * 1000;
/// How a row of a card is told from a change.
const ROW: &str = "server:";

const WAITING: &str = "only a card that waits may be touched";

/// What the server is, asked only when somebody asks about it.
#[derive(Debug, Clone, Default)]
pub struct HouseState {
    pub version: String,
    /// A newer version that was found.
    pub latest: Option<String>,
    /// The program is changed where it is run, as the image of a container.
    pub contained: bool,
    pub copied_at: Option<i64>,
    pub copy_failed: bool,
    pub free: u64,
    pub total: u64,
    /// What may be freed: only what can be had again.
    pub cleanable: u64,
}

/// What of the server only the server knows.
pub trait House: Send + Sync + std::fmt::Debug {
    fn state(&self) -> Pin<Box<dyn Future<Output = Result<HouseState, CoreError>> + Send + '_>>;
}

/// What a card does once touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Update,
    Copy,
    Restart,
    FreeSpace,
    Repair,
    Install,
    MachineRestart,
    MachineCopy,
}

impl Deed {
    const ALL: [(Self, Setting); 8] = [
        (Self::Update, Setting::Update),
        (Self::Copy, Setting::CopyNow),
        (Self::Restart, Setting::Restart),
        (Self::FreeSpace, Setting::FreeSpace),
        (Self::Repair, Setting::Repair),
        (Self::Install, Setting::Install),
        (Self::MachineRestart, Setting::VpsRestart),
        (Self::MachineCopy, Setting::VpsCopy),
    ];

    pub(super) fn of(setting: Setting) -> Option<Self> {
        let found = Self::ALL.iter().find(|(_, of)| *of == setting);
        found.map(|(deed, _)| *deed)
    }

    fn of_row(row: &str) -> Option<Self> {
        let key = row.strip_prefix(ROW)?;
        Self::ALL
            .iter()
            .find(|(_, of)| of.key() == key)
            .map(|(deed, _)| *deed)
    }

    /// The name of the row of its card.
    pub(super) fn row(self) -> String {
        let of = Self::ALL.iter().find(|(deed, _)| *deed == self);
        format!("{ROW}{}", of.map_or("", |(_, setting)| setting.key()))
    }
}

/// A card that was touched and is to be carried out.
#[derive(Debug)]
pub struct Card {
    pub id: String,
    pub deed: Deed,
    /// What it is of: the version, the program or the machine.
    pub of: String,
}

/// How a card ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardEnd {
    Done,
    /// It may be touched again.
    Failed,
    /// What it was of is not so any more.
    Old,
}

impl CardEnd {
    fn state(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Old => "old",
        }
    }
}

/// A size as a person reads it.
fn gigabytes(bytes: u64) -> String {
    // Only for telling: a tenth of a gigabyte is enough.
    let tenths = bytes / 100_000_000;
    format!("{}.{} GB", tenths / 10, tenths % 10)
}

impl Inner {
    pub(super) async fn of_the_owner(&self, person: &PersonId) -> Result<(), CoreError> {
        match self.role_of(person).await? {
            Role::Owner => Ok(()),
            _ => Err(CoreError::Invalid(
                "this is only of the owner of the server",
            )),
        }
    }

    pub(super) async fn house_state(&self) -> Result<HouseState, CoreError> {
        let house = self.house.get();
        let house = house.ok_or(CoreError::Invalid("this server does not tell of itself"))?;
        house.state().await
    }

    /// How the server is, in one go, for the bot to tell.
    pub(super) async fn told_server(
        self: &Arc<Self>,
        person: &PersonId,
    ) -> Result<String, CoreError> {
        self.of_the_owner(person).await?;
        let state = self.house_state().await?;
        let zone = self.zone_and_today(person).await?.0;
        let mut told = format!("version {}", state.version);
        // Writing into a string never fails.
        if let Some(latest) = &state.latest {
            let _ = write!(told, ", a newer one is out: {latest}");
        }
        let copied = state.copied_at.and_then(|at| {
            let at = jiff::Timestamp::from_millisecond(at).ok()?;
            Some(
                at.to_zoned_datetime(zone.clone())
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string(),
            )
        });
        let _ = write!(told, "; last copy {}", copied.as_deref().unwrap_or("none"));
        if state.copy_failed {
            told.push_str(" (the last try failed)");
        }
        let _ = write!(
            told,
            "; {} free of {}, {} can be freed",
            gigabytes(state.free),
            gigabytes(state.total),
            gigabytes(state.cleanable)
        );
        if self.pause.on() {
            told.push_str("; every bot is paused");
        }
        for account in self.as_core().account_limits().await? {
            let name = match (account.name.is_empty(), account.engine) {
                (false, _) => account.name,
                (true, Some(engine)) => engine.name().to_owned(),
                (true, None) => account.id,
            };
            let _ = write!(told, "\naccount {name}");
            if account.in_use {
                told.push_str(", in use");
            }
            for window in account.windows {
                if let Some(used) = window.used_percent {
                    let _ = write!(told, ", {used:.0}% of a limit used");
                }
            }
        }
        Ok(told)
    }
}

impl Core {
    /// What of the server tells about it.
    pub fn set_house(&self, house: Arc<dyn House>) {
        // Set once, as the server starts.
        let _ = self.inner.house.set(house);
    }

    /// What `person` said to a card: gives it back to be carried out when they said yes and it
    /// still holds, once however many touches.
    ///
    /// # Errors
    ///
    /// Fails when there is no such card, the person may not do it, or it was answered already.
    pub async fn take_card(
        &self,
        person: &PersonId,
        id: String,
        yes: bool,
    ) -> Result<Option<Card>, CoreError> {
        let inner = &self.inner;
        let adjusted = inner.store.adjustment(id.clone()).await?;
        let deed = Deed::of_row(&adjusted.shown.setting).ok_or(CoreError::Invalid(WAITING))?;
        if inner.role_of(person).await? < Role::Owner {
            return Err(CoreError::Invalid("your role does not reach this"));
        }
        let waits = matches!(adjusted.shown.after.as_deref(), None | Some("failed"));
        if !waits {
            return Err(CoreError::Invalid(WAITING));
        }
        let old = now().saturating_sub(adjusted.at) > CARD_LASTS_MS;
        if !yes || old {
            let state = if old { "old" } else { "no" };
            self.settle(id, state, adjusted).await?;
            return Ok(None);
        }
        // Of two touches at once, one takes it.
        if !inner.store.claim_card(id.clone()).await? {
            return Err(CoreError::Invalid(WAITING));
        }
        let of = adjusted.target.clone().unwrap_or_default();
        self.show_card(adjusted, "going");
        Ok(Some(Card { id, deed, of }))
    }

    /// Says how a card that was taken ended.
    pub async fn end_card(&self, id: String, end: CardEnd) {
        let ended = async {
            let adjusted = self.inner.store.adjustment(id.clone()).await?;
            self.settle(id, end.state(), adjusted).await
        };
        if let Err(error) = ended.await {
            log("could not say how a card ended", &error);
        }
    }

    async fn settle(
        &self,
        id: String,
        state: &'static str,
        adjusted: Adjusted,
    ) -> Result<(), CoreError> {
        self.inner.store.settle_card(id, state).await?;
        self.show_card(adjusted, state);
        Ok(())
    }

    fn show_card(&self, adjusted: Adjusted, state: &str) {
        let mut shown: Adjustment = adjusted.shown;
        shown.after = Some(state.to_owned());
        self.inner.tell(Event::Adjusted {
            conversation_id: adjusted.conversation_id,
            message_id: adjusted.message_id,
            adjustment: shown,
        });
    }

    /// Carries out, in the background, a card that the core does by itself: installing a program
    /// and what is of the provider of the machine. Any other is the server's.
    pub fn carry_card(&self, card: Card) {
        let inner = Arc::clone(&self.inner);
        self.inner.spawn(async move {
            let done = match card.deed {
                Deed::Install => inner.install_extra(&card.of).await,
                Deed::MachineRestart => match card.of.parse() {
                    Ok(id) => inner.restart_machine(id).await,
                    Err(_) => Err(CoreError::Invalid("no such machine")),
                },
                Deed::MachineCopy => match card.of.parse() {
                    Ok(id) => inner.copy_machine(id).await,
                    Err(_) => Err(CoreError::Invalid("no such machine")),
                },
                _ => return,
            };
            let end = match done {
                Ok(()) => CardEnd::Done,
                Err(error) => {
                    log("a card could not be carried out", &error);
                    CardEnd::Failed
                }
            };
            inner.as_core().end_card(card.id, end).await;
        });
    }
}
