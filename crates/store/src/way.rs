//! The program the way each person has it: the screen it opens on, the keys they changed, the
//! short sounds and the home screen as they arranged it.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{PersonId, Store, StoreError};

/// The sound heard when a bot finishes. Which notes each one is, only the screen knows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Chime {
    #[default]
    Bell,
    Drop,
    Ring,
}

impl Chime {
    fn is_default(&self) -> bool {
        *self == Self::Bell
    }
}

/// The server knows neither the pages nor the keys, so it only holds them to a size.
const LONGEST_WORD: usize = 40;
const MOST_KEYS: usize = 20;
const MOST_CARDS: usize = 30;

/// The home screen as a person arranged it. Both empty is as it comes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeWay {
    /// The cards in the order given. One that is not here keeps its own place.
    pub order: Vec<String>,
    pub hidden: Vec<String>,
}

impl HomeWay {
    fn is_default(&self) -> bool {
        self.order.is_empty() && self.hidden.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OwnWay {
    /// The key of the app that opens on entering. Empty for the home screen.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub opens: String,
    /// Only the keys that differ from how they come: what they do, and what is pressed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sounds: bool,
    /// Kept while the sounds are off, so that turning them on brings back the one chosen.
    #[serde(skip_serializing_if = "Chime::is_default")]
    pub sound: Chime,
    #[serde(skip_serializing_if = "HomeWay::is_default")]
    pub home: HomeWay,
}

/// What one change of the way carries: only what it names is touched, so that two changes made
/// one right after the other never undo each other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OwnWayChange {
    /// Empty goes back to the home screen.
    pub opens: Option<String>,
    /// Without a combination, the key goes back to how it comes.
    pub keys: BTreeMap<String, Option<String>>,
    pub sounds: Option<bool>,
    pub sound: Option<Chime>,
    pub home: Option<HomeWay>,
}

impl OwnWay {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    fn with(mut self, change: OwnWayChange) -> Result<Self, StoreError> {
        let OwnWayChange {
            opens,
            keys,
            sounds,
            sound,
            home,
        } = change;
        if let Some(opens) = opens {
            self.opens = if opens == "inicio" {
                String::new()
            } else {
                opens
            };
        }
        for (action, combo) in keys {
            match combo {
                Some(combo) => self.keys.insert(action, combo),
                None => self.keys.remove(&action),
            };
        }
        self.sounds = sounds.unwrap_or(self.sounds);
        self.sound = sound.unwrap_or(self.sound);
        self.home = home.unwrap_or(self.home);
        self.checked()
    }

    fn checked(self) -> Result<Self, StoreError> {
        let short = |word: &String| word.len() <= LONGEST_WORD && word.is_ascii();
        let fits = short(&self.opens)
            && self.keys.len() <= MOST_KEYS
            && self.keys.iter().all(|(a, c)| short(a) && short(c))
            && [&self.home.order, &self.home.hidden]
                .iter()
                .all(|list| list.len() <= MOST_CARDS && list.iter().all(short));
        match fits {
            true => Ok(self),
            false => Err(StoreError::Refused("that does not fit".to_owned())),
        }
    }
}

/// How `person` has it. One that cannot be read is as it comes.
pub(crate) fn read(connection: &Connection, person: &PersonId) -> rusqlite::Result<OwnWay> {
    let sql = "SELECT way FROM preferences WHERE person_id = ?1";
    let kept: Option<String> = connection
        .prepare_cached(sql)?
        .query_row([person], |row| row.get(0))
        .optional()?;
    Ok(kept
        .and_then(|kept| serde_json::from_str(&kept).ok())
        .unwrap_or_default())
}

impl Store {
    /// Changes what `change` names, and says whether something did change. Read and written in
    /// one transaction.
    ///
    /// # Errors
    ///
    /// Fails when what is asked does not fit, or the database cannot be written.
    pub async fn change_way(
        &self,
        person: PersonId,
        change: OwnWayChange,
    ) -> Result<bool, StoreError> {
        let write = move |connection: &Connection| {
            let before = read(connection, &person)?;
            let after = before.clone().with(change)?;
            if after == before {
                return Ok(false);
            }
            // Only maps with keys that are not text fail, and there are none here.
            let kept = match after.is_default() {
                true => String::new(),
                false => serde_json::to_string(&after).unwrap_or_default(),
            };
            let sql = "INSERT INTO preferences (person_id, way) VALUES (?1, ?2)
                ON CONFLICT (person_id) DO UPDATE SET way = ?2";
            connection.execute(sql, params![person, kept])?;
            Ok(true)
        };
        self.writer.write(write).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    fn keys(pairs: &[(&str, Option<&str>)]) -> OwnWayChange {
        OwnWayChange {
            keys: pairs
                .iter()
                .map(|(a, c)| ((*a).to_owned(), c.map(str::to_owned)))
                .collect(),
            ..OwnWayChange::default()
        }
    }

    /// Catches a change that sends one thing and takes the others away with it.
    #[test]
    fn a_change_touches_only_what_it_names() -> Result<()> {
        let sounds = OwnWayChange {
            sounds: Some(true),
            ..OwnWayChange::default()
        };

        let way = OwnWay::default()
            .with(keys(&[("search", Some("C-J"))]))?
            .with(sounds)?
            .with(keys(&[("note", Some("C-S-M"))]))?;

        assert!(way.sounds);
        assert_eq!(way.keys.len(), 2);
        Ok(())
    }

    /// Catches the chosen sound being lost between two devices, or by who only turns the
    /// sounds off and on, as the phone does.
    #[test]
    fn the_chosen_sound_is_kept_through_off_and_on() -> Result<()> {
        let turned = |on| OwnWayChange {
            sounds: Some(on),
            ..OwnWayChange::default()
        };
        let chosen = OwnWayChange {
            sound: Some(Chime::Drop),
            ..turned(true)
        };

        let way = OwnWay::default()
            .with(chosen)?
            .with(turned(false))?
            .with(turned(true))?;
        let read: OwnWay = serde_json::from_str(&serde_json::to_string(&way)?)?;

        assert_eq!((read.sounds, read.sound), (true, Chime::Drop));
        Ok(())
    }

    #[test]
    fn a_key_without_a_combination_and_the_home_screen_go_back_to_how_they_come() -> Result<()> {
        let chosen = OwnWayChange {
            opens: Some("quadro".to_owned()),
            ..keys(&[("search", Some("C-J"))])
        };
        let back = OwnWayChange {
            opens: Some("inicio".to_owned()),
            ..keys(&[("search", None)])
        };

        let way = OwnWay::default().with(chosen)?.with(back)?;

        assert!(way.is_default(), "{way:?}");
        Ok(())
    }

    /// Catches a stranger filling the database through a preference.
    #[test]
    fn what_is_too_long_is_refused() {
        let long = "k".repeat(LONGEST_WORD + 1);
        let opens = OwnWayChange {
            opens: Some(long.clone()),
            ..OwnWayChange::default()
        };
        let cards = OwnWayChange {
            home: Some(HomeWay {
                order: vec!["a".to_owned(); MOST_CARDS + 1],
                hidden: Vec::new(),
            }),
            ..OwnWayChange::default()
        };

        for change in [opens, cards, keys(&[("search", Some(&long))])] {
            assert!(OwnWay::default().with(change).is_err());
        }
    }
}
