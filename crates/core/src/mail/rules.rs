//! The rules that separate what arrives: who it is from and a word of it say where it goes. A
//! server of e-mail does the finding, so that what was tried is what happens. A rule only moves:
//! nothing is ever removed by one, and it moves each message once.

use std::{collections::HashMap, sync::Arc};

use anarchy_store::{MailAccount, MailRule, MailRuleId, PersonId};
use anarchy_tools::Criterion;
use jiff::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use super::{
    Session,
    reading::{INBOX, Place, Reference, headers},
    refused,
    sorting::{destination, usable_folder},
};
use crate::{Core, CoreError, Event, Inner, log, now};

const MOST_RULES: u32 = 50;
const LONGEST_SENDER: usize = 200;
const LONGEST_WORD: usize = 100;
/// How far back a rule is tried, and what it may move of what already arrived.
const BACK_DAYS: i64 = 30;
/// Messages moved by one rule at a time.
const MOST_MOVED: usize = 500;

/// A rule as it is written.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct RuleInput {
    /// A part of who it is from.
    pub sender: String,
    /// A part of its words.
    pub word: String,
    /// Where what matches goes.
    pub folder: String,
    /// Also move what already arrived in the days a rule is tried on.
    pub arrived: bool,
}

/// A rule as the person reads it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleShown {
    pub id: MailRuleId,
    pub sender: String,
    pub word: String,
    pub folder: String,
}

/// The rule as it may be kept, or why not.
fn checked(input: RuleInput) -> Result<RuleInput, CoreError> {
    let sender = input.sender.trim().to_owned();
    let word = input.word.trim().to_owned();
    let folder = input.folder.trim().to_owned();
    let one_line =
        |text: &str, most: usize| text.chars().count() <= most && !text.contains(char::is_control);
    if !one_line(&sender, LONGEST_SENDER) || !one_line(&word, LONGEST_WORD) {
        return Err(CoreError::Invalid("the text is too long"));
    }
    if sender.is_empty() && word.is_empty() {
        return Err(CoreError::Invalid("say who it is from or a word of it"));
    }
    if !usable_folder(&folder) || folder.eq_ignore_ascii_case(INBOX) {
        return Err(CoreError::Invalid("these cannot be moved there"));
    }
    Ok(RuleInput {
        sender,
        word,
        folder,
        arrived: input.arrived,
    })
}

/// The first day a rule is tried on, as a server of e-mail writes it.
fn since() -> String {
    let back = Timestamp::from_millisecond(now())
        .unwrap_or_default()
        .checked_sub((BACK_DAYS * 24).hours());
    back.unwrap_or_default().strftime("%d-%b-%Y").to_string()
}

fn criteria<'a>(sender: &'a str, word: &'a str, first: Criterion<'a>) -> Vec<Criterion<'a>> {
    let mut all = vec![first];
    all.extend((!sender.is_empty()).then_some(Criterion::From(sender)));
    all.extend((!word.is_empty()).then_some(Criterion::Text(word)));
    all
}

impl Inner {
    /// Moves to the folder of a rule the newest of the inbox that match, leaving alone what a rule
    /// moved before. The inbox is open to be changed, and stays so. Returns the number each moved
    /// one had, with where it is now.
    async fn file_by(
        self: &Arc<Self>,
        account: &MailAccount,
        session: &mut Session,
        rule: &MailRule,
        first: Criterion<'_>,
    ) -> Result<HashMap<u32, Reference>, CoreError> {
        let wanted = criteria(&rule.sender, &rule.word, first);
        let uids = session.search(&wanted).await.map_err(refused)?;
        let newest = &uids[uids.len().saturating_sub(MOST_MOVED)..];
        if newest.is_empty() {
            return Ok(HashMap::new());
        }
        let found = session.headers(newest).await.map_err(refused)?;
        let ids: HashMap<u32, Option<String>> = found
            .iter()
            .map(|one| (one.uid, headers(&one.bytes).message_id))
            .collect();
        let claimed = self
            .store
            .claim_ruled(
                account.id.clone(),
                ids.values().flatten().cloned().collect(),
                now(),
            )
            .await?;
        // One with no name cannot be remembered; it gets a new number once moved all the same.
        let moving: Vec<u32> = found
            .iter()
            .map(|one| one.uid)
            .filter(|uid| match ids.get(uid) {
                Some(Some(id)) => claimed.contains(id),
                _ => true,
            })
            .collect();
        if moving.is_empty() {
            return Ok(HashMap::new());
        }
        let to = destination(session, &rule.folder).await?;
        session.move_to(&moving, &to).await.map_err(refused)?;
        let selected = session.select(&to, false).await.map_err(refused)?;
        let mut moved = HashMap::new();
        for uid in moving {
            let Some(Some(id)) = ids.get(&uid) else {
                continue;
            };
            let found = session.search(&[Criterion::MessageId(id)]).await;
            if let Some(new) = found.map_err(refused)?.last() {
                let reference = Reference {
                    account: account.id.to_string(),
                    place: Place::Folder(rule.folder.clone()),
                    uid_validity: selected.uid_validity,
                    uid: *new,
                };
                moved.insert(uid, reference);
            }
        }
        session.select(INBOX, true).await.map_err(refused)?;
        Ok(moved)
    }

    /// Applies each rule of the person to what arrived after `last` in the open inbox. A rule that
    /// fails leaves what it was to move where it is, and the others go on.
    pub(super) async fn separate(
        self: &Arc<Self>,
        account: &MailAccount,
        session: &mut Session,
        rules: &[MailRule],
        last: u32,
    ) -> HashMap<u32, Reference> {
        let mut moved = HashMap::new();
        for rule in rules {
            match self
                .file_by(account, session, rule, Criterion::After(last))
                .await
            {
                Ok(found) => moved.extend(found),
                Err(error) => log("could not separate what arrived", &error),
            }
        }
        moved
    }
}

impl Core {
    /// The rules of a person, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_rules(&self, person: PersonId) -> Result<Vec<RuleShown>, CoreError> {
        let rules = self.inner.store.mail_rules(person).await?;
        let mask = self.inner.store.mask();
        Ok(rules
            .into_iter()
            .map(|mut rule| {
                for text in [&mut rule.sender, &mut rule.word, &mut rule.folder] {
                    mask.hide(text);
                }
                RuleShown {
                    id: rule.id,
                    sender: rule.sender,
                    word: rule.word,
                    folder: rule.folder,
                }
            })
            .collect())
    }

    /// How many of the last 30 days a rule would take, in every account.
    ///
    /// # Errors
    ///
    /// Fails when the rule cannot be, or a server does not answer.
    pub async fn try_mail_rule(
        &self,
        person: PersonId,
        rule: RuleInput,
    ) -> Result<usize, CoreError> {
        // The folder is chosen later: what matches does not depend on it.
        let rule = checked(RuleInput {
            folder: "x".to_owned(),
            ..rule
        })?;
        let inner = &self.inner;
        let since = since();
        let mut count = 0;
        for account in inner.mail_accounts_of(person, None).await? {
            let mut session = inner.session(&account).await?;
            session.select(INBOX, false).await.map_err(refused)?;
            let wanted = criteria(&rule.sender, &rule.word, Criterion::Since(&since));
            count += session.search(&wanted).await.map_err(refused)?.len();
            session.done(inner);
        }
        Ok(count)
    }

    /// Keeps a rule, making its folder in each account, and moves what already arrived when asked.
    ///
    /// # Errors
    ///
    /// Fails when the rule cannot be, there are too many, or a server does not take the folder.
    pub async fn add_mail_rule(&self, person: PersonId, rule: RuleInput) -> Result<(), CoreError> {
        let rule = checked(rule)?;
        let inner = &self.inner;
        let accounts = inner.mail_accounts_of(person.clone(), None).await?;
        for account in &accounts {
            let mut session = inner.session(account).await?;
            destination(&mut session, &rule.folder).await?;
            session.done(inner);
        }
        let kept = MailRule {
            id: MailRuleId::random(),
            person_id: person,
            sender: rule.sender,
            word: rule.word,
            folder: rule.folder,
            created_at: now(),
        };
        inner.store.add_mail_rule(kept.clone(), MOST_RULES).await?;
        if rule.arrived {
            let since = since();
            for account in &accounts {
                let mut session = inner.session(account).await?;
                session.select(INBOX, true).await.map_err(refused)?;
                inner
                    .file_by(account, &mut session, &kept, Criterion::Since(&since))
                    .await?;
                session.done(inner);
            }
        }
        inner.tell(Event::Mail);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person has no such rule.
    pub async fn remove_mail_rule(
        &self,
        person: PersonId,
        id: MailRuleId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_mail_rule(person, id).await?;
        self.inner.tell(Event::Mail);
        Ok(())
    }
}
