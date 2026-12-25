//! What changed in a release, in the words its owner wrote into the signed file. They are only
//! ever text on the screen, and only so many of them.

use serde::{Deserialize, Deserializer, Serialize};

/// More than this and nobody reads them.
const MOST: usize = 5;
const LONGEST_TITLE: usize = 80;
const LONGEST_TEXT: usize = 200;

/// The drawings an item may have. One of a release written for a later program is drawn as
/// `other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NoteIcon {
    Bell,
    Calendar,
    Chat,
    Clock,
    File,
    Folder,
    Globe,
    Image,
    Lock,
    Mail,
    Mic,
    Phone,
    Shield,
    Users,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChangeNote {
    pub(crate) icon: NoteIcon,
    pub(crate) title: String,
    pub(crate) text: String,
}

/// The same changes, in each of the languages of the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WhatChanged {
    #[serde(default)]
    pub(crate) pt: Vec<ChangeNote>,
    #[serde(default)]
    pub(crate) en: Vec<ChangeNote>,
}

impl WhatChanged {
    pub(crate) fn is_empty(&self) -> bool {
        self.pt.is_empty() && self.en.is_empty()
    }

    fn kept_short(mut self) -> Self {
        for list in [&mut self.pt, &mut self.en] {
            list.retain(|change| !change.title.trim().is_empty());
            list.truncate(MOST);
            for change in list {
                shorten(&mut change.title, LONGEST_TITLE);
                shorten(&mut change.text, LONGEST_TEXT);
            }
        }
        self
    }
}

fn shorten(text: &mut String, most: usize) {
    if let Some((at, _)) = text.char_indices().nth(most) {
        text.truncate(at);
    }
}

/// What is written another way, as by a program before the words had this shape, is no reason to
/// refuse the whole release: it only goes without them.
pub(crate) fn read<'de, D: Deserializer<'de>>(from: D) -> Result<WhatChanged, D::Error> {
    let written = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value::<WhatChanged>(written)
        .unwrap_or_default()
        .kept_short())
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use serde_json::json;

    use super::*;

    fn told(value: serde_json::Value) -> Result<WhatChanged> {
        Ok(read(value)?)
    }

    #[test]
    fn five_short_items_at_most_and_each_with_a_drawing_of_ours() -> Result<()> {
        let one = |icon: &str, title: &str| json!({"icon": icon, "title": title, "text": "t"});
        let mut items = vec![
            one("calendar", "a"),
            one("spaceship", "b"),
            one("file", " "),
        ];
        items.extend((0..6).map(|_| one("shield", &"é".repeat(100))));

        let changes = told(json!({"pt": items}))?;

        assert_eq!(changes.pt.len(), 5);
        assert_eq!(changes.pt[0].icon, NoteIcon::Calendar);
        assert_eq!(changes.pt[1].icon, NoteIcon::Other);
        assert_eq!(changes.pt[2].title.chars().count(), 80);
        assert!(changes.en.is_empty());
        Ok(())
    }

    #[test]
    fn words_written_another_way_are_left_out() -> Result<()> {
        for other in [json!("a"), json!({"pt": "a", "en": "b"}), json!(null)] {
            assert!(told(other)?.is_empty());
        }
        Ok(())
    }
}
