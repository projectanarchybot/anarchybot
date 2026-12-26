//! What a person looked at and what they did not: what was seen goes down in the other places, and
//! an answer nobody looked at for a while is told once more where the person asked.

use std::{sync::Arc, time::Instant};

use anarchy_store::{ConversationId, NoticeWay, PersonId, UnreadAnswer};

use super::{Kind, Notice, PROGRAM};
use crate::{CoreError, Event, Inner, log, now};

/// How long an answer may stay unread before it is told once more.
const READ_WITHIN: i64 = 30 * 60 * 1000;

impl Inner {
    /// A person looked at a conversation: their pages are told, its notices go down and nothing
    /// of it is left to remind.
    pub(super) fn seen(
        self: &Arc<Self>,
        person: PersonId,
        conversation_id: ConversationId,
        viewer: u64,
    ) {
        self.tell(Event::Looked {
            person: person.clone(),
            conversation_id: conversation_id.clone(),
            viewer,
        });
        let inner = Arc::clone(self);
        self.spawn(async move {
            if let Err(error) = inner.take_down(&person, &conversation_id).await {
                log("could not take down what was seen", &error);
            }
        });
    }

    /// Keeps an answer to be reminded in Telegram to whoever asked for it, the owner when a
    /// routine did. One already given to them in the chat itself was read there.
    pub(super) async fn await_read(
        &self,
        notice: &Notice,
        answered: &[(NoticeWay, PersonId)],
    ) -> Result<(), CoreError> {
        let of_an_answer = matches!(
            notice.kind,
            Kind::Answered | Kind::Failed | Kind::RoutineFailed
        );
        let (true, Some(conversation_id), Some(agent_id)) =
            (of_an_answer, &notice.conversation_id, &notice.agent_id)
        else {
            return Ok(());
        };
        if !self.store.notice_preferences().await?.remind_unread {
            return Ok(());
        }
        let chats = self.store.chats().await?;
        let tied = chats.iter().filter(|chat| chat.way == NoticeWay::Telegram);
        let people = tied.map(|chat| chat.person.clone()).collect();
        let asker = self
            .store
            .conversation_asker(conversation_id.clone())
            .await?;
        let asker = asker.unwrap_or_else(PersonId::owner);
        for person in self.hearing(notice, people).await? {
            let shown = self
                .notices
                .presence()
                .saw(&person, conversation_id, Instant::now());
            let there = answered.contains(&(NoticeWay::Telegram, person.clone()));
            if shown || there || person != asker {
                continue;
            }
            let due = now() + READ_WITHIN;
            self.store
                .await_read(person, conversation_id.clone(), agent_id.clone(), due)
                .await?;
            self.rescheduled.notify_one();
        }
        Ok(())
    }

    /// Reminds of what was not read by `at`, once each.
    pub(crate) async fn tell_unread(&self, at: i64) -> Result<(), CoreError> {
        for unread in self.store.take_unread(at).await? {
            self.remind_unread(unread).await?;
        }
        Ok(())
    }

    async fn remind_unread(&self, unread: UnreadAnswer) -> Result<(), CoreError> {
        let preferences = self.store.notice_preferences().await?;
        let chats = self.store.chats().await?;
        let chat = chats
            .iter()
            .find(|chat| chat.way == NoticeWay::Telegram && chat.person == unread.person);
        let Some(chat) = chat.filter(|_| preferences.remind_unread) else {
            return Ok(());
        };
        let who = self.agent_name(&unread.agent_id).await?;
        // Muting what routines tell covers the reminder of it too.
        let routine_id = self.last_routine(Some(&unread.conversation_id)).await?;
        let mut notice = Notice {
            routine: routine_id.is_some(),
            routine_id,
            conversation_id: Some(unread.conversation_id),
            agent_id: Some(unread.agent_id),
            about: unread.said,
            person: Some(unread.person.clone()),
            ..Notice::of(
                Kind::Unread,
                if who.is_empty() {
                    PROGRAM.to_owned()
                } else {
                    who
                },
            )
        };
        self.store.mask().hide(&mut notice.about);
        // What they may not see any more, and what they turned off, is not reminded.
        let may = self.hearing(&notice, vec![unread.person.clone()]).await?;
        if may.is_empty() || self.kept_from(&notice, unread.person, "telegram").await? {
            return Ok(());
        }
        self.notify_chat(chat, &notice, preferences.with_text, false)
            .await
    }
}
