//! What each person keeps to be written into pages: passwords of sites, a card and plain details.
//! Sealed values are opened only by the server, on the way to a page.

mod authenticator;
pub(crate) mod certificates;
pub(crate) mod entering;
mod forms;
mod mailed;
pub(crate) mod tools;

use anarchy_browser::{money_of, site_of_address};
use anarchy_store::{
    AgentId, CARD_CURRENCIES, CardKept, Ceilings, Certificate, PersonId, PersonalData, Sealed,
    SecondChange, SitePassword, SitePasswordId, SiteSecret, StoreError, can_hide,
};
pub use certificates::{CertificateProblem, PutCertificate};
pub(crate) use forms::short_site;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{Core, CoreError, Event, Inner, vault::Secret};
use authenticator::Key;

const LONGEST_USER: usize = 200;
const LONGEST_PASSWORD: usize = 1_000;
const LONGEST_DETAIL: usize = 200;
const LONGEST_HOLDER: usize = 80;
/// A hundred million of any currency: beyond it, a ceiling is a slip of the hand.
pub(crate) const MOST_CENTS: i64 = 10_000_000_000;
/// More than any browser exports by far.
const MOST_IMPORTED: usize = 5_000;

const BAD_SITE: &str = "this address cannot keep a password: it takes https";
const BAD_PASSWORD: &str = "this value cannot be used";
const BAD_KEY: &str = "this is not the key of an authenticator app";

/// What a person keeps, as their own screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kept {
    pub sites: Vec<SitePassword>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<CardKept>,
    pub details: PersonalData,
    /// The words this person hides.
    pub hidden: Vec<String>,
    pub certificates: Vec<Certificate>,
    /// Why the file just sent was not kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate_problem: Option<CertificateProblem>,
}

/// A password of a site as a person saves it.
#[derive(Debug)]
pub struct PutPassword {
    pub id: SitePasswordId,
    pub site: String,
    pub user: String,
    /// Absent, the one kept stays.
    pub password: Option<Secret>,
    pub agent_ids: Vec<AgentId>,
    /// The key of the authenticator app of the account. Empty takes away the one kept, absent
    /// leaves it.
    pub code_key: Option<Secret>,
    /// Whether the code that comes by e-mail is read. Absent leaves it as it is.
    pub by_mail: Option<bool>,
    /// Whether each use waits for a yes. Absent leaves it as it is.
    pub ask_each: Option<bool>,
}

/// One password brought from a browser.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Brought {
    pub site: String,
    pub user: String,
    pub password: Secret,
}

pub(crate) fn password_id(id: &SitePasswordId) -> String {
    format!("site:{id}")
}

/// What the key of the second step of a password is sealed for.
fn code_id(id: &SitePasswordId) -> String {
    format!("site-code:{id}")
}

fn card_id(owner: &PersonId) -> String {
    format!("card:{owner}")
}

fn user_of(user: &str) -> Result<String, CoreError> {
    let user = user.trim();
    if user.chars().count() > LONGEST_USER || user.contains(char::is_control) {
        return Err(CoreError::Invalid("this name cannot be used"));
    }
    Ok(user.to_owned())
}

fn check_password(password: &Secret) -> Result<(), CoreError> {
    if !(1..=LONGEST_PASSWORD).contains(&password.expose().len()) {
        return Err(CoreError::Invalid(BAD_PASSWORD));
    }
    Ok(())
}

/// Whether the digits are those of a card: enough of them, and the sum every card passes.
fn is_card(number: &str) -> bool {
    let sum: u32 = number
        .bytes()
        .rev()
        .enumerate()
        .map(|(place, byte)| {
            let digit = u32::from(byte.wrapping_sub(b'0'));
            match place % 2 {
                1 => digit * 2 / 10 + digit * 2 % 10,
                _ => digit,
            }
        })
        .sum();
    (13..=19).contains(&number.len())
        && number.bytes().all(|byte| byte.is_ascii_digit())
        && sum.is_multiple_of(10)
}

/// Whether it is written as MM/YY.
fn is_expiry(expiry: &str) -> bool {
    let two = |part: &str| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit());
    expiry.split_once('/').is_some_and(|(month, year)| {
        two(month)
            && two(year)
            && month
                .parse()
                .is_ok_and(|month: u8| (1..=12).contains(&month))
    })
}

impl Core {
    /// What this person keeps.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept_for_pages(&self, person: PersonId) -> Result<Kept, CoreError> {
        let store = &self.inner.store;
        Ok(Kept {
            sites: store.site_passwords(person.clone()).await?,
            card: store.card(person.clone()).await?.map(|(card, _)| card),
            hidden: store.hidden_words(person.clone()).await?,
            certificates: store.certificates(person.clone()).await?,
            certificate_problem: None,
            details: store.personal_data(person).await?,
        })
    }

    /// Creates or changes a password of a site. Without a value, keeps the one it has.
    ///
    /// # Errors
    ///
    /// Fails when something cannot be used, or the person already keeps one for that site and name.
    pub async fn put_site_password(
        &self,
        person: PersonId,
        put: PutPassword,
    ) -> Result<(), CoreError> {
        let PutPassword {
            id,
            site,
            user,
            password,
            agent_ids,
            code_key,
            by_mail,
            ask_each,
        } = put;
        let site = site_of_address(&site).ok_or(CoreError::Invalid(BAD_SITE))?;
        let password_to_keep = SitePassword {
            id: id.clone(),
            site,
            user: user_of(&user)?,
            agent_ids,
            second: Default::default(),
            used: None,
        };
        let sealed = match password {
            Some(value) => {
                check_password(&value)?;
                let vault = self.inner.accounts.vault()?;
                Some(vault.seal(&password_id(&id), &value)?)
            }
            None => None,
        };
        let key = match code_key {
            Some(key) if key.expose().trim().is_empty() => Some(None),
            Some(key) => {
                authenticator::read(key.expose()).ok_or(CoreError::Invalid(BAD_KEY))?;
                let vault = self.inner.accounts.vault()?;
                Some(Some(vault.seal(&code_id(&id), &key)?))
            }
            None => None,
        };
        let second = SecondChange {
            key,
            by_mail,
            ask_each,
        };
        let store = &self.inner.store;
        store
            .put_site_password(person, password_to_keep, sealed, second, crate::now())
            .await?;
        // What was written of it before says nothing of what was saved now.
        self.inner.entries.forget(&id);
        self.inner.cover_kept().await;
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_site_password(
        &self,
        person: PersonId,
        id: SitePasswordId,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_site_password(person, id).await?)
    }

    /// Keeps the passwords brought from a browser, over those of the same site and name. No bot
    /// may use a new one until the person says so. Returns how many could be kept.
    ///
    /// # Errors
    ///
    /// Fails when there are too many, or they cannot be saved.
    pub async fn import_site_passwords(
        &self,
        person: PersonId,
        brought: Vec<Brought>,
    ) -> Result<usize, CoreError> {
        if brought.len() > MOST_IMPORTED {
            return Err(CoreError::Invalid("these are too many at once"));
        }
        let kept = self.inner.store.site_passwords(person.clone()).await?;
        let mut ids: std::collections::HashMap<_, _> = kept
            .into_iter()
            .map(|one| ((one.site, one.user), one.id))
            .collect();
        let vault = self.inner.accounts.vault()?;
        let mut sealed = Vec::new();
        for one in brought {
            let (Some(site), Ok(user), Ok(())) = (
                site_of_address(&one.site),
                user_of(&one.user),
                check_password(&one.password),
            ) else {
                continue;
            };
            // A site and name written twice keeps the last.
            let id = ids
                .entry((site.clone(), user.clone()))
                .or_insert_with(SitePasswordId::random)
                .clone();
            let value = vault.seal(&password_id(&id), &one.password)?;
            sealed.push(SiteSecret {
                id,
                site,
                user,
                sealed: value,
            });
        }
        let count = sealed.len();
        let store = &self.inner.store;
        store
            .import_site_passwords(person, sealed, crate::now())
            .await?;
        self.inner.cover_kept().await;
        Ok(count)
    }

    /// Keeps the card of a person in place of the one before. Never the code on its back.
    ///
    /// # Errors
    ///
    /// Fails when it is not a card, or cannot be saved.
    pub async fn put_card(
        &self,
        person: PersonId,
        number: &Secret,
        holder: &str,
        expiry: &str,
    ) -> Result<(), CoreError> {
        let digits: String = number
            .expose()
            .chars()
            .filter(|c| !matches!(c, ' ' | '-'))
            .collect();
        let number = Secret::new(digits);
        let holder = holder.trim();
        let holds = (1..=LONGEST_HOLDER).contains(&holder.chars().count())
            && !holder.contains(char::is_control);
        if !is_card(number.expose()) || !holds || !is_expiry(expiry) {
            return Err(CoreError::Invalid("this card cannot be used"));
        }
        let card = CardKept {
            holder: holder.to_owned(),
            expiry: expiry.to_owned(),
            tail: number.tail(),
            // The ceilings stay as they are kept.
            ceilings: Ceilings::default(),
        };
        let sealed = self
            .inner
            .accounts
            .vault()?
            .seal(&card_id(&person), &number)?;
        let store = &self.inner.store;
        Ok(store.set_card(person, Some((card, sealed))).await?)
    }

    /// Sets the most the card may pay at once and in a day.
    ///
    /// # Errors
    ///
    /// Fails when a ceiling is no amount, or the person keeps no card.
    pub async fn set_card_ceilings(
        &self,
        person: PersonId,
        ceilings: Ceilings,
    ) -> Result<(), CoreError> {
        let amounts = [ceilings.each_limit, ceilings.day_limit];
        let holds = CARD_CURRENCIES.contains(&ceilings.currency.as_str())
            && amounts
                .into_iter()
                .flatten()
                .all(|cents| (1..=MOST_CENTS).contains(&cents));
        if !holds {
            return Err(CoreError::Invalid("this cannot be a ceiling"));
        }
        Ok(self.inner.store.set_card_ceilings(person, ceilings).await?)
    }

    /// Hides a word from all that is shown, or shows it again.
    ///
    /// # Errors
    ///
    /// Fails when it is no word that can be hidden, or the person hides as many as may be.
    pub async fn set_hidden_word(
        &self,
        person: PersonId,
        word: &str,
        hide: bool,
    ) -> Result<(), CoreError> {
        let word = word.trim().to_lowercase();
        if hide && !can_hide(&word) {
            return Err(CoreError::Invalid(
                "a hidden word is one word of 4 letters or more",
            ));
        }
        let store = &self.inner.store;
        store
            .set_hidden_word(person, word, hide, crate::now())
            .await?;
        // What a session was told is read again without it.
        self.inner.engines.forget_warm();
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_card(&self, person: PersonId) -> Result<(), CoreError> {
        Ok(self.inner.store.set_card(person, None).await?)
    }

    /// # Errors
    ///
    /// Fails when a field cannot be used, or they cannot be saved.
    pub async fn put_personal_data(
        &self,
        person: PersonId,
        mut data: PersonalData,
    ) -> Result<(), CoreError> {
        for field in [
            &mut data.name,
            &mut data.phone,
            &mut data.email,
            &mut data.street,
            &mut data.city,
            &mut data.region,
            &mut data.postcode,
        ] {
            field.truncate(field.trim_end().len());
            field.drain(..field.len() - field.trim_start().len());
            if field.chars().count() > LONGEST_DETAIL || field.contains(char::is_control) {
                return Err(CoreError::Invalid("this cannot be kept"));
            }
        }
        Ok(self.inner.store.set_personal_data(person, data).await?)
    }
}

impl Inner {
    /// The password a bot may write for a person on a site, opened.
    async fn password_for(
        &self,
        person: PersonId,
        site: String,
        agent_id: AgentId,
    ) -> Result<Option<(SitePasswordId, String, Secret)>, CoreError> {
        let Some(found) = self.store.site_secret(person, site, agent_id).await? else {
            return Ok(None);
        };
        let vault = self.accounts.vault()?;
        let value = vault.unseal(&password_id(&found.id), &found.sealed)?;
        Ok(Some((found.id, found.user, value)))
    }

    /// The key of the authenticator app kept with a password, opened.
    fn code_key(
        &self,
        id: &SitePasswordId,
        sealed: Option<&Sealed>,
    ) -> Result<Option<Key>, CoreError> {
        let Some(sealed) = sealed else {
            return Ok(None);
        };
        let text = self.accounts.vault()?.unseal(&code_id(id), sealed)?;
        Ok(authenticator::read(text.expose()))
    }

    /// The card of a person and its number, opened.
    async fn card_of(&self, person: PersonId) -> Result<Option<(CardKept, Secret)>, CoreError> {
        let Some((card, sealed)) = self.store.card(person.clone()).await? else {
            return Ok(None);
        };
        let number = self.accounts.vault()?.unseal(&card_id(&person), &sealed)?;
        Ok(Some((card, number)))
    }

    /// The day it is for a person, by which the ceiling of a day counts.
    pub(crate) async fn paying_day(&self, person: PersonId) -> Result<String, StoreError> {
        let (zone, _) = self.zone_of(Some(person)).await?;
        Ok(Timestamp::now().to_zoned_datetime(zone).date().to_string())
    }
}

/// The cents of an amount read on a page, when it is in the currency of the card. Another currency
/// is not converted: it counts as an amount not read.
fn cents_in(currency: &str, amount: Option<&str>) -> Option<i64> {
    let (of_amount, cents) = money_of(amount?)?;
    if of_amount != currency {
        return None;
    }
    i64::try_from(cents).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_and_its_date_are_told_from_what_is_not() {
        assert!(is_card("4111111111111111"));
        for other in ["4111111111111112", "411111", "4111 1111 1111 1111", ""] {
            assert!(!is_card(other), "{other}");
        }
        assert!(is_expiry("08/29"));
        for other in ["8/29", "13/29", "08/2029", "0829", ""] {
            assert!(!is_expiry(other), "{other}");
        }
    }
}
