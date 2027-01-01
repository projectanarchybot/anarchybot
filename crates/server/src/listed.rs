//! A long list of conversations sent in parts, to a tab that said it takes them: first what its
//! first screen shows, then the rest as it asks, so that what the person does goes in between.

use std::{collections::HashSet, sync::Arc};

use anarchy_store::{AgentId, ConversationId};
use axum::extract::ws::Utf8Bytes;

use crate::wire::{Live, Notice, Summary, Workspace, frame};

/// The most recent conversations that go at once: more than a screen shows.
pub(crate) const FIRST: usize = 60;
/// How many each later part holds, about 16 KB.
const PART: usize = 50;

/// The workspace of a person as it is sent: whole, and in parts when its list is long.
#[derive(Debug, Clone)]
pub(crate) struct Listing {
    pub(crate) whole: Utf8Bytes,
    /// The same with the list cut to what the first screen shows. Absent when nothing is cut.
    pub(crate) head: Option<Utf8Bytes>,
    /// What was cut, in the order it is told.
    pub(crate) rest: Arc<[Utf8Bytes]>,
}

impl From<Utf8Bytes> for Listing {
    fn from(whole: Utf8Bytes) -> Self {
        Self {
            whole,
            head: None,
            rest: Arc::default(),
        }
    }
}

/// Which of a list, the most recent first, the first screen shows: the most recent, the
/// conversations of several bots, the one each bot opens, its main one, and what waits for the
/// person, is at work or was marked to be read.
fn shown(conversations: &[Summary], live: &[Live], unread: &[String]) -> Vec<bool> {
    let mut opened: HashSet<&AgentId> = HashSet::new();
    let at_work: HashSet<&ConversationId> = live.iter().map(|one| &one.conversation_id).collect();
    let unread: HashSet<&str> = unread.iter().map(String::as_str).collect();
    conversations
        .iter()
        .enumerate()
        .map(|(at, one)| {
            let opens = match one.agent_ids.as_slice() {
                [alone] => opened.insert(alone),
                several => !several.is_empty(),
            };
            at < FIRST
                || opens
                || one.first
                || one.waiting > 0
                || at_work.contains(&one.id)
                || unread.contains(one.id.as_str())
        })
        .collect()
}

/// The workspace whole, and cut when its list is longer than the first screen.
pub(crate) fn listing(mut workspace: Workspace<'_>, unread: &[String]) -> Listing {
    let first = shown(&workspace.conversations, &workspace.live, unread);
    let whole = frame(&Notice::Workspace {
        workspace: &workspace,
    });
    let mut later = first.iter().filter(|first| !**first).count();
    if later == 0 {
        return whole.into();
    }
    // Older than this, what a screen already had and is not told again here still stands.
    let cut = workspace
        .conversations
        .get(FIRST - 1)
        .map(|one| one.updated_at);
    let mut first = first.into_iter();
    let (head, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut workspace.conversations)
        .into_iter()
        .partition(|_| first.next().unwrap_or(true));
    workspace.conversations = head;
    workspace.rest = later;
    workspace.cut = cut;
    let head = frame(&Notice::Workspace {
        workspace: &workspace,
    });
    let rest = rest
        .chunks(PART)
        .map(|conversations| {
            later -= conversations.len();
            frame(&Notice::Listed {
                conversations,
                rest: later,
            })
        })
        .collect();
    Listing {
        whole,
        head: Some(head),
        rest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(at: usize, agents: &[&str]) -> anyhow::Result<Summary> {
        Ok(Summary {
            id: serde_json::from_value(format!("c{at}").into())?,
            title: String::new(),
            agent_ids: agents
                .iter()
                .map(|agent| serde_json::from_value((*agent).into()))
                .collect::<Result<_, _>>()?,
            latest: String::new(),
            waiting: 0,
            folder_id: None,
            updated_at: 0,
            first: false,
            photo: None,
        })
    }

    /// Left for later, what the first screen shows would appear late and move the rest.
    #[test]
    fn what_the_first_screen_shows_is_never_left_for_later() -> anyhow::Result<()> {
        let mut list = (0..FIRST + 8)
            .map(|at| summary(at, &[]))
            .collect::<anyhow::Result<Vec<_>>>()?;
        list[FIRST] = summary(FIRST, &["nina"])?;
        list[FIRST + 1] = summary(FIRST + 1, &["nina"])?;
        list[FIRST + 2] = summary(FIRST + 2, &["nina", "ivo"])?;
        list[FIRST + 3].waiting = 1;
        list[FIRST + 4].first = true;
        let unread = [format!("c{}", FIRST + 5)];

        let shown = shown(&list, &[], &unread);

        let after: Vec<bool> = shown[FIRST..].to_vec();
        assert_eq!(after, [true, false, true, true, true, true, false, false]);
        assert!(shown[..FIRST].iter().all(|one| *one));
        Ok(())
    }
}
