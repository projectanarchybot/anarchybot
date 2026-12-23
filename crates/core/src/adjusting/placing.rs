//! Pinning and ordering by conversation: the bots, the groups and the apps of the menu, each list
//! as the screen of the person shows it.

use std::{fmt::Write as _, sync::Arc};

use anarchy_store::{AgentId, Arrangeable, Move, PersonId, StoreError, plain};
use serde_json::{Value, json};

use super::{Of, Setting, apply::Current};
use crate::{CoreError, Inner};

/// What a move is asked with, besides `last`.
const BEFORE: &str = "before ";

const KINDS: [(Arrangeable, &str); 3] = [
    (Arrangeable::Bot, "bot"),
    (Arrangeable::Group, "group"),
    (Arrangeable::App, "app"),
];

/// One line of a list.
struct Spot {
    id: String,
    name: String,
    pinned: bool,
}

/// A list, and how many lines that never move stand ahead of it.
struct Shelf {
    spots: Vec<Spot>,
    lead: usize,
}

impl Shelf {
    fn find(&self, wanted: &str) -> Option<usize> {
        let wanted = bare(wanted);
        self.spots.iter().position(|one| bare(&one.name) == wanted)
    }
}

/// A name as it is compared: whoever asks writes `E-mail` for the key `email`.
fn bare(name: &str) -> String {
    name.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(plain)
        .collect()
}

fn kind_name(kind: Arrangeable) -> &'static str {
    KINDS
        .iter()
        .find(|(one, _)| *one == kind)
        .map_or("", |(_, name)| name)
}

/// `bot:<id>`, as a change keeps which one it was of.
fn parts(target: Option<&str>) -> Result<(Arrangeable, &str), CoreError> {
    let found = target.and_then(|target| {
        let (kind, id) = target.split_once(':')?;
        let (kind, _) = KINDS.iter().find(|(_, name)| *name == kind)?;
        Some((*kind, id))
    });
    found.ok_or(CoreError::Invalid("say which one"))
}

fn gone() -> CoreError {
    CoreError::Invalid("there is no such one")
}

/// The value asked for a move, as it is kept: `last`, or `before:<name>`.
pub(super) fn wanted_place(asked: &str) -> Result<String, CoreError> {
    let asked = asked.trim();
    if asked.eq_ignore_ascii_case("last") {
        return Ok("last".to_owned());
    }
    match asked.split_at_checked(BEFORE.len()) {
        Some((start, name)) if start.eq_ignore_ascii_case(BEFORE) => {
            Ok(format!("before:{}", name.trim()))
        }
        _ => Err(CoreError::Invalid("say `before <name>` or `last`")),
    }
}

impl Inner {
    /// The main bot of a person.
    pub(crate) async fn assistant_of(
        &self,
        person: &PersonId,
    ) -> Result<Option<AgentId>, CoreError> {
        let modes = self.store.modes().await?;
        let mode = modes.into_iter().find(|mode| mode.person_id == *person);
        Ok(mode.and_then(|mode| mode.assistant_id))
    }

    /// The apps of the menu that may move: as kept, or as the browser it is asked from shows them.
    fn menu_of(&self, of: &Of, kept: Vec<String>) -> Vec<String> {
        if !kept.is_empty() {
            return kept;
        }
        let look = of.browser.as_ref().and_then(|one| self.devices.look(one));
        look.map(|look| look.menu).unwrap_or_default()
    }

    async fn shelf(&self, of: &Of, kind: Arrangeable) -> Result<Shelf, CoreError> {
        let arrangement = self.store.arrangement(of.person.clone()).await?;
        Ok(match kind {
            Arrangeable::Bot => {
                let main = self.assistant_of(&of.person).await?;
                let unused = self.store.bot_limits(Some(of.person.clone())).await?.unused;
                let mut spots: Vec<Spot> = self
                    .store
                    .agents()
                    .await?
                    .into_iter()
                    .filter(|one| !one.removed && !unused.contains(&one.id))
                    .filter(|one| Some(&one.id) != main.as_ref())
                    .map(|one| {
                        let id = one.id.to_string();
                        let pinned = arrangement
                            .bots
                            .iter()
                            .any(|kept| kept.pinned && kept.id == id);
                        Spot {
                            name: one.profile.name,
                            id,
                            pinned,
                        }
                    })
                    .collect();
                spots.sort_by_key(|one| {
                    let at = arrangement.bots.iter().position(|kept| kept.id == one.id);
                    at.unwrap_or(arrangement.bots.len())
                });
                Shelf {
                    spots,
                    lead: usize::from(main.is_some()),
                }
            }
            Arrangeable::Group => {
                let person = Some(of.person.clone());
                let conversations = self.store.conversations(of.project.clone(), person).await?;
                let mut spots: Vec<Spot> = conversations
                    .into_iter()
                    .filter(|one| one.folder_id.is_none() && one.conversation.agent_ids.len() > 1)
                    .map(|one| {
                        let id = one.conversation.id.to_string();
                        Spot {
                            pinned: arrangement.groups.contains(&id),
                            name: one.conversation.title,
                            id,
                        }
                    })
                    .collect();
                spots.sort_by_key(|one| {
                    let at = arrangement.groups.iter().position(|kept| *kept == one.id);
                    at.unwrap_or(arrangement.groups.len())
                });
                Shelf { spots, lead: 0 }
            }
            Arrangeable::App => {
                let menu = self.menu_of(of, arrangement.apps);
                let spots = menu
                    .into_iter()
                    .map(|key| Spot {
                        id: key.clone(),
                        name: key,
                        pinned: true,
                    })
                    .collect();
                // Home is always the first of the menu.
                Shelf { spots, lead: 1 }
            }
            // What a bot made is pinned on its page, and what waits to be read is marked on its
            // line: neither by name in a conversation.
            Arrangeable::Made | Arrangeable::Unread => Shelf {
                spots: Vec::new(),
                lead: 0,
            },
        })
    }

    /// Which one a name is of, as `bot:<id>`. Only a bot and a group can be pinned.
    pub(super) async fn placed_target(
        &self,
        setting: Setting,
        of: &Of,
        which: Option<&str>,
    ) -> Result<String, CoreError> {
        let which = which.ok_or(CoreError::Invalid("say which one by its name"))?;
        let mut names = Vec::new();
        for (kind, name) in KINDS {
            if setting == Setting::Pin && kind == Arrangeable::App {
                continue;
            }
            let shelf = self.shelf(of, kind).await?;
            if let Some(at) = shelf.find(which) {
                return Ok(format!("{name}:{}", shelf.spots[at].id));
            }
            names.extend(shelf.spots.into_iter().map(|one| one.name));
        }
        Err(CoreError::Store(StoreError::Refused(format!(
            "nothing by that name can be moved, and the main bot is always first. These can: {}",
            names.join("; ")
        ))))
    }

    /// Where one is: `on:2` or `off:3` for a pin, `at:3` for a place, counted from the top.
    pub(super) async fn placed_now(
        &self,
        setting: Setting,
        of: &Of,
        target: Option<&str>,
    ) -> Result<Current, CoreError> {
        let (kind, id) = parts(target)?;
        let shelf = self.shelf(of, kind).await?;
        let at = shelf
            .spots
            .iter()
            .position(|one| one.id == id)
            .ok_or_else(gone)?;
        let spot = &shelf.spots[at];
        let place = at + 1 + shelf.lead;
        let value = if setting == Setting::Pin {
            format!("{}:{place}", super::apply::switched(spot.pinned))
        } else {
            format!("at:{place}")
        };
        let next = shelf.spots.get(at + 1).map(|one| &one.id);
        Ok(Current {
            value,
            name: Some(match kind {
                Arrangeable::App => format!("app:{}", spot.name),
                _ => spot.name.clone(),
            }),
            kept: Some(json!({"pinned": spot.pinned, "before": next})),
        })
    }

    /// Moves one by the function of the screen. `kept` is where it was, to give it back.
    pub(super) async fn move_placed(
        self: &Arc<Self>,
        setting: Setting,
        of: &Of,
        target: Option<&str>,
        value: &str,
        kept: Option<&Value>,
    ) -> Result<(), CoreError> {
        let (kind, id) = parts(target)?;
        let core = self.as_core();
        let shelf = self.shelf(of, kind).await?;
        if kind == Arrangeable::App {
            let menu = shelf.spots.iter().map(|one| one.id.clone()).collect();
            core.start_menu(of.person.clone(), menu).await?;
        }
        let (pinned, before) = if let Some(kept) = kept {
            let pinned = kept["pinned"].as_bool().unwrap_or_default();
            (pinned, kept["before"].as_str().map(str::to_owned))
        } else if setting == Setting::Pin {
            // One that is unpinned goes to the top of the others.
            let first = shelf.spots.iter().find(|one| !one.pinned && one.id != id);
            let pinned = value == "on";
            let before = first.filter(|_| !pinned).map(|one| one.id.clone());
            (pinned, before)
        } else if let Some(name) = value.strip_prefix("before:") {
            let at = shelf.find(name).ok_or(CoreError::Invalid(
                "there is nothing by that name in the same list",
            ))?;
            let next = &shelf.spots[at];
            // Among the bots, it takes the side of the one it goes ahead of.
            let pinned = kind != Arrangeable::Bot || next.pinned;
            (pinned, Some(next.id.clone()))
        } else {
            (kind != Arrangeable::Bot, None)
        };
        let moved = Move {
            kind,
            id: id.to_owned(),
            pinned,
            before,
        };
        core.arrange(of.person.clone(), moved).await
    }

    /// The lists as they stand, for the tool that finds.
    pub(super) async fn told_places(&self, of: &Of) -> Result<String, CoreError> {
        let mut told = String::new();
        for (kind, _) in KINDS {
            let shelf = self.shelf(of, kind).await?;
            let lines: Vec<_> = shelf
                .spots
                .iter()
                .map(|one| match one.pinned && kind != Arrangeable::App {
                    true => format!("{} (pinned)", one.name),
                    false => one.name.clone(),
                })
                .collect();
            if !lines.is_empty() {
                let _ = writeln!(told, "{}s, in order: {}", kind_name(kind), lines.join("; "));
            }
        }
        Ok(told)
    }
}
