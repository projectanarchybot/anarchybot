//! A bot in a group of Telegram: it answers when called by its name, only in a group its person
//! allowed, and there it is as for a guest. Nothing said there is written down: only the last
//! lines are held in memory, to answer what comes next.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_store::{Agent, NoticeWay, PersonId, TelegramGroup};
use anarchy_tools::{Bot, GroupSaid, Messenger};

use super::inbound::OLDEST;
use crate::{Core, CoreError, Inner, limit::Limit, log, mention, now, prompt::one_line};

/// Answers a group gets in an hour, however many call.
const AN_HOUR: u32 = 30;
/// Lines of a group held to answer the next one.
const HELD: usize = 10;
/// Groups whose lines are held at once.
const MOST_HELD: usize = 100;
const LONGEST_HEARD: usize = 2_000;

/// What the groups share while the server runs.
#[derive(Debug)]
pub(crate) struct Groups {
    asked: Limit,
    lines: Mutex<HashMap<String, VecDeque<String>>>,
}

impl Default for Groups {
    fn default() -> Self {
        Self {
            asked: Limit::within(AN_HOUR, Duration::from_secs(60 * 60)),
            lines: Mutex::default(),
        }
    }
}

impl Groups {
    /// Adds a line of a group and gives the talk as it stands.
    fn heard(&self, chat: &str, line: String) -> String {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        if lines.len() >= MOST_HELD && !lines.contains_key(chat) {
            lines.clear();
        }
        let held = lines.entry(chat.to_owned()).or_default();
        held.push_back(line);
        if held.len() > HELD {
            held.pop_front();
        }
        Vec::from_iter(held.iter().map(String::as_str)).join("\n")
    }
}

impl Core {
    /// The groups of Telegram a bot was called in by this person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telegram_groups(&self, person: PersonId) -> Result<Vec<TelegramGroup>, CoreError> {
        Ok(self.inner.store.telegram_groups(person).await?)
    }

    /// Lets the bots of a person answer in a group, or no more.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such group.
    pub async fn allow_group(
        &self,
        person: PersonId,
        chat: String,
        allowed: bool,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.allow_group(person, chat, allowed).await?)
    }
}

impl Inner {
    /// Which bot a line of a group calls: one of `team` by its name, or the helper of the person
    /// when only the bot of Telegram itself is called.
    async fn called_in_group(
        &self,
        said: &GroupSaid,
        username: &str,
        person: &PersonId,
    ) -> Result<Option<Agent>, CoreError> {
        let team = self.team_of(Some(person.clone())).await?;
        let named = mention::named(&said.text, &team);
        if let Some(first) = named.first() {
            return Ok(team.into_iter().find(|agent| agent.id == *first));
        }
        let at = format!("@{username}").to_lowercase();
        let calls_it = said.text.to_lowercase().contains(&at)
            || said
                .replies_to
                .as_deref()
                .is_some_and(|replied| replied.eq_ignore_ascii_case(username));
        match calls_it {
            true => Ok(Some(self.helper_of(person).await?)),
            false => Ok(None),
        }
    }

    /// Hears a line of a group. Whatever it asks for is only ever answered in words.
    pub(super) async fn hear_group(
        self: &Arc<Self>,
        bot: &Bot,
        username: &str,
        said: GroupSaid,
    ) -> Result<(), CoreError> {
        let way = NoticeWay::Telegram;
        if said.at.is_some_and(|at| now() - at > OLDEST)
            || self.store.seen(way, said.key.clone()).await?
        {
            return Ok(());
        }
        // In Telegram the chat of one person has the number of that person.
        let tied = self.store.chat_of_user(way, said.user.clone()).await?;
        if let Some(tied) = &tied
            && self
                .called_in_group(&said, username, &tied.person)
                .await?
                .is_some()
        {
            // So that it shows up on their screen, where it is allowed or not.
            let title = one_line(&said.title).chars().take(100).collect();
            self.store
                .seen_group(said.chat.clone(), tied.person.clone(), title, now())
                .await?;
        }
        self.store.mark_seen(way, said.key.clone(), now()).await?;
        let Some(person) = self.store.group_allowed_by(said.chat.clone()).await? else {
            return Ok(());
        };
        let Some(called) = self.called_in_group(&said, username, &person).await? else {
            return Ok(());
        };
        let resting = self.pause.on()
            || called.retired
            || called.paused_until.is_some_and(|until| until > now());
        let groups = &self.notices.groups;
        if resting || groups.asked.admit(&said.chat, Instant::now()).is_err() {
            return Ok(());
        }
        let heard: String = one_line(&said.text).chars().take(LONGEST_HEARD).collect();
        let talk = groups.heard(&said.chat, format!("{}: {heard}", one_line(&said.name)));
        let (inner, telegram) = (Arc::clone(self), bot.clone());
        // Off the line of updates, which goes on being heard meanwhile.
        self.spawn(async move {
            if let Err(error) = inner
                .answer_group(&telegram, &called, &said.chat, &talk)
                .await
            {
                log("could not answer a group", &error);
            }
        });
        Ok(())
    }

    async fn answer_group(
        &self,
        telegram: &Bot,
        bot: &Agent,
        chat: &str,
        talk: &str,
    ) -> Result<(), CoreError> {
        let Some(_place) = self.desks.place().await else {
            return Ok(());
        };
        let place = "a group of Telegram";
        let (answer, _) = self.answer_stranger(bot, place, None, talk).await?;
        let answer = answer.ok_or(CoreError::Unanswered)?;
        let line = format!("you ({}): {}", bot.profile.name, one_line(&answer));
        self.notices.groups.heard(chat, line);
        if let Err(error) = telegram.send(chat, &answer, &[]).await {
            log("could not say something in a group", &error);
        }
        Ok(())
    }
}
