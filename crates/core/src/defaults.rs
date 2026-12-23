//! What a bot has when nothing else was chosen for it, and the change of it for many at once. A bot
//! follows the default while what it has is the same; one that was given something of its own keeps
//! it. Nothing here gives a bot more than the owner can give it one by one.

use anarchy_store::{Agent, AgentId, Autonomy, Engine, KeptDefaults, Profile};
use serde::{Deserialize, Serialize};

use crate::{Core, CoreError, Event, log};

/// What answers for a bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub engine: Engine,
    pub model: String,
}

/// What a bot may do with files, from the least to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileUse {
    None,
    Read,
    /// Asks before each change: "Pergunta sempre" in the page of the bot.
    Careful,
    Ask,
    /// Changes them without asking. Never chosen for many at once.
    Act,
}

/// What one bot has, of what has a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ways {
    pub account: Account,
    pub web: bool,
    pub files: FileUse,
}

impl Ways {
    fn of(profile: &Profile) -> Self {
        let files = match profile.autonomy {
            _ if !profile.tools.files => FileUse::None,
            Autonomy::Read => FileUse::Read,
            Autonomy::Careful => FileUse::Careful,
            Autonomy::Ask => FileUse::Ask,
            Autonomy::Act => FileUse::Act,
        };
        Self {
            account: Account {
                engine: profile.engine,
                model: profile.model.clone(),
            },
            web: profile.tools.web,
            files,
        }
    }

    fn get(&self, way: &Way) -> Way {
        match way {
            Way::Account(_) => Way::Account(self.account.clone()),
            Way::Web(_) => Way::Web(self.web),
            Way::Files(_) => Way::Files(self.files),
        }
    }

    fn set(&mut self, way: Way) {
        match way {
            Way::Account(account) => self.account = account,
            Way::Web(web) => self.web = web,
            Way::Files(files) => self.files = files,
        }
    }
}

/// One thing of a bot and what it is to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "way", content = "value", rename_all = "lowercase")]
pub enum Way {
    Account(Account),
    Web(bool),
    Files(FileUse),
}

impl Way {
    /// Whether it gives more than `before` did.
    fn looser_than(&self, before: &Way) -> bool {
        match (self, before) {
            (Self::Web(now), Self::Web(before)) => *now && !*before,
            (Self::Files(now), Self::Files(before)) => now > before,
            _ => false,
        }
    }

    fn apply(&self, profile: &mut Profile) {
        match self {
            Self::Account(account) => {
                profile.engine = account.engine;
                profile.model.clone_from(&account.model);
            }
            Self::Web(web) => profile.tools.web = *web,
            Self::Files(files) => {
                profile.tools.files = *files != FileUse::None;
                profile.autonomy = match files {
                    FileUse::None => profile.autonomy,
                    FileUse::Read => Autonomy::Read,
                    FileUse::Careful => Autonomy::Careful,
                    FileUse::Ask => Autonomy::Ask,
                    FileUse::Act => Autonomy::Act,
                };
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotWays {
    pub agent_id: AgentId,
    #[serde(flatten)]
    pub ways: Ways,
}

/// How many bots follow each thing of the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Followers {
    pub account: usize,
    pub web: usize,
    pub files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotDefaults {
    pub current: Ways,
    pub follow: Followers,
    pub bots: Vec<BotWays>,
    /// The last change can be taken back.
    pub can_undo: bool,
}

/// What the last change replaced.
#[derive(Debug, Serialize, Deserialize)]
struct Undo {
    default: Ways,
    way: Way,
    bots: Vec<(AgentId, Way)>,
}

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_defaults(&self) -> Result<BotDefaults, CoreError> {
        let kept = self.inner.store.bot_defaults().await?;
        let bots = self.bots_with_ways().await?;
        let current = current_of(&kept, &bots);
        let follow = Followers {
            account: bots
                .iter()
                .filter(|(_, ways)| ways.account == current.account)
                .count(),
            web: bots
                .iter()
                .filter(|(_, ways)| ways.web == current.web)
                .count(),
            files: bots
                .iter()
                .filter(|(_, ways)| ways.files == current.files)
                .count(),
        };
        let bots = bots
            .into_iter()
            .map(|(agent, ways)| BotWays {
                agent_id: agent.id,
                ways,
            })
            .collect();
        Ok(BotDefaults {
            current,
            follow,
            bots,
            can_undo: kept.undo.is_some(),
        })
    }

    /// Changes one thing of the default. The bots that follow it change with it when that gives
    /// them no more than they had; the bots in `also` change whatever they had, each one picked by
    /// the person.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be chosen for a bot, or the database cannot be written.
    pub async fn set_bot_default(&self, way: Way, also: Vec<AgentId>) -> Result<(), CoreError> {
        if way == Way::Files(FileUse::Act) {
            return Err(CoreError::Invalid(
                "to act without asking is chosen for one bot at a time",
            ));
        }
        let kept = self.inner.store.bot_defaults().await?;
        let bots = self.bots_with_ways().await?;
        let default = current_of(&kept, &bots);
        let before = default.get(&way);
        let looser = way.looser_than(&before);
        let mut changed = Vec::new();
        for (agent, ways) in bots {
            let has = ways.get(&way);
            let follows = has == before && !looser;
            if has == way || !(follows || also.contains(&agent.id)) {
                continue;
            }
            let mut profile = agent.profile;
            way.apply(&mut profile);
            // One that cannot be saved as it is, as its folder is gone, does not stop the others.
            match self.update_agent(agent.id.clone(), profile).await {
                Ok(()) => changed.push((agent.id, has)),
                Err(error) => log("could not change a bot with the others", &error),
            }
        }
        let mut current = default.clone();
        current.set(way.clone());
        let undo = Undo {
            default,
            way,
            bots: changed,
        };
        self.keep_defaults(&current, Some(&undo)).await
    }

    /// Takes the last change back, of the default and of the bots it changed. A bot changed again
    /// since keeps what it was given.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn undo_bot_default(&self) -> Result<(), CoreError> {
        let kept = self.inner.store.bot_defaults().await?;
        let Some(undo) = kept
            .undo
            .and_then(|undo| serde_json::from_str::<Undo>(&undo).ok())
        else {
            return Ok(());
        };
        let bots = self.bots_with_ways().await?;
        for (agent, ways) in bots {
            let Some((_, had)) = undo.bots.iter().find(|(id, _)| *id == agent.id) else {
                continue;
            };
            if ways.get(&undo.way) != undo.way {
                continue;
            }
            let mut profile = agent.profile;
            had.apply(&mut profile);
            // One that can no longer be what it was, as its account is gone, stays as it is.
            if let Err(error) = self.update_agent(agent.id, profile).await {
                log("could not take back the change of a bot", &error);
            }
        }
        self.keep_defaults(&undo.default, None).await
    }

    async fn bots_with_ways(&self) -> Result<Vec<(Agent, Ways)>, CoreError> {
        let agents = self.inner.store.agents().await?;
        let bots = agents.into_iter().filter(|agent| !agent.removed);
        Ok(bots
            .map(|agent| {
                let ways = Ways::of(&agent.profile);
                (agent, ways)
            })
            .collect())
    }

    async fn keep_defaults(&self, current: &Ways, undo: Option<&Undo>) -> Result<(), CoreError> {
        let kept = KeptDefaults {
            // Only text, numbers and lists, which always become JSON.
            current: serde_json::to_string(current).ok(),
            undo: undo.and_then(|undo| serde_json::to_string(undo).ok()),
        };
        self.inner.store.set_bot_defaults(kept).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

/// The default that was chosen, or else what most bots have, thing by thing.
fn current_of(kept: &KeptDefaults, bots: &[(Agent, Ways)]) -> Ways {
    if let Some(kept) = kept
        .current
        .as_deref()
        .and_then(|kept| serde_json::from_str(kept).ok())
    {
        return kept;
    }
    Ways {
        account: most(bots.iter().map(|(_, ways)| &ways.account)).unwrap_or(Account {
            engine: Engine::Claude,
            model: "sonnet".to_owned(),
        }),
        web: most(bots.iter().map(|(_, ways)| &ways.web)).unwrap_or(false),
        // Acting without asking is never what a new choice starts from.
        files: most(bots.iter().map(|(_, ways)| &ways.files))
            .unwrap_or(FileUse::Ask)
            .min(FileUse::Ask),
    }
}

/// The value that comes up the most, and of those the first.
fn most<'a, T: PartialEq + Clone + 'a>(values: impl Iterator<Item = &'a T> + Clone) -> Option<T> {
    let mut best: Option<(&T, usize)> = None;
    for value in values.clone() {
        let times = values.clone().filter(|other| *other == value).count();
        if best.is_none_or(|(_, most)| times > most) {
            best = Some((value, times));
        }
    }
    best.map(|(value, _)| value.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_more_web_and_more_files_is_looser() {
        let account = |model: &str| {
            Way::Account(Account {
                engine: Engine::Claude,
                model: model.to_owned(),
            })
        };

        assert!(Way::Web(true).looser_than(&Way::Web(false)));
        assert!(!Way::Web(false).looser_than(&Way::Web(true)));
        assert!(Way::Files(FileUse::Ask).looser_than(&Way::Files(FileUse::Read)));
        assert!(!Way::Files(FileUse::None).looser_than(&Way::Files(FileUse::Ask)));
        // A bot that always asks is given more by the default that asks sometimes.
        assert!(Way::Files(FileUse::Ask).looser_than(&Way::Files(FileUse::Careful)));
        assert!(!account("opus").looser_than(&account("sonnet")));
    }

    #[test]
    fn the_first_of_the_most_common_wins() {
        assert_eq!(most([2, 1, 1, 2].iter()), Some(2));
        assert_eq!(most([3, 1, 1].iter()), Some(1));
        assert_eq!(most(std::iter::empty::<&u8>()), None);
    }
}
