//! The answers only the person a request is for can give: what they write goes straight to the
//! page, and their yes is never one of those that voice, Telegram or "always" can say.

use anarchy_browser::{Fill, Unfilled, site_of_address};
use anarchy_store::{
    Answer, ApprovalId, Asked, PersonId, SecondChange, SitePassword, SitePasswordId, StepKind,
    StoreError,
};

use super::{cents_in, check_password, password_id, user_of};
use crate::{Core, CoreError, Inner, vault::Secret};

const GONE: &str = "this request is no longer waiting";
const NOT_YOURS: &str = "only the person it is for can answer this";

/// A request for something to be written, ready to be done for who answers it.
struct Form {
    asked: Asked,
    person: PersonId,
    site: String,
}

/// The site a request names: the scheme is left out when it is `https`.
fn full_site(target: &str) -> Option<String> {
    site_of_address(target)
}

/// What a request says of a site, which [`full_site`] reads back.
pub(crate) fn short_site(site: &str) -> String {
    site.strip_prefix("https://").unwrap_or(site).to_owned()
}

fn unwritten(error: Unfilled) -> CoreError {
    match error {
        Unfilled::Amount => CoreError::Store(StoreError::Changed),
        Unfilled::NoPage => CoreError::Invalid("there is no page open"),
        Unfilled::Held => CoreError::Invalid("the person has the browser"),
        Unfilled::OtherSite => CoreError::Invalid("the page is of another site now"),
        Unfilled::NoFields | Unfilled::Moved => {
            CoreError::Invalid("the fields changed or are hidden")
        }
        Unfilled::AsksNew => CoreError::Invalid(
            "the page asks for a new password, so the kept one was not written: tell the person",
        ),
        Unfilled::Insecure => CoreError::Invalid("the form would send it without encryption"),
        Unfilled::Browser(_) => CoreError::Invalid("the browser could not do this"),
    }
}

impl Inner {
    /// Refuses the yes that is not given in the form of its request, by who may give it.
    pub(crate) async fn may_answer(
        &self,
        id: &ApprovalId,
        answer: Answer,
        by: Option<&PersonId>,
    ) -> Result<(), CoreError> {
        if answer == Answer::Refuse {
            return Ok(());
        }
        // One answered already stands as it is.
        let Some((turn, asked)) = self.store.waiting_request(id.clone()).await? else {
            return Ok(());
        };
        match asked.approval.kind {
            StepKind::SignIn | StepKind::Pay | StepKind::Location => Err(CoreError::Invalid(
                "this is written in the form of the request",
            )),
            // A certificate takes one yes for one entry, of the person whose it is.
            StepKind::Details | StepKind::Password | StepKind::Certificate => {
                let person = by.cloned().unwrap_or_else(PersonId::owner);
                let is_theirs = self.store.turn_asker(turn).await? == Some(person);
                if answer != Answer::Once || !is_theirs {
                    return Err(CoreError::Invalid(NOT_YOURS));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    async fn form(
        &self,
        id: &ApprovalId,
        kind: StepKind,
        by: Option<&PersonId>,
    ) -> Result<Form, CoreError> {
        let Some((turn, asked)) = self.store.waiting_request(id.clone()).await? else {
            return Err(CoreError::Invalid(GONE));
        };
        if asked.approval.kind != kind {
            return Err(CoreError::Invalid(GONE));
        }
        let person = by.cloned().unwrap_or_else(PersonId::owner);
        if self.store.turn_asker(turn).await? != Some(person.clone()) {
            return Err(CoreError::Invalid(NOT_YOURS));
        }
        let site = full_site(&asked.approval.target).ok_or(CoreError::Invalid(GONE))?;
        Ok(Form {
            asked,
            person,
            site,
        })
    }

    async fn write_form(&self, form: &Form, fill: Fill<'_>) -> Result<(), CoreError> {
        let conversation = form.asked.conversation_id.to_string();
        let agent = self
            .browser_profile(&form.asked.agent_id, Some(&form.person))
            .await?;
        let browsers = &self.browsers;
        browsers
            .fill(&conversation, &agent, &form.site, fill)
            .await
            .map_err(unwritten)?;
        Ok(())
    }

    /// Keeps what the person wrote in a form for the next time, for the bot that asked.
    async fn keep_password(
        &self,
        form: &Form,
        user: String,
        password: &Secret,
    ) -> Result<(), CoreError> {
        let kept = self.store.site_passwords(form.person.clone()).await?;
        let found = kept
            .into_iter()
            .find(|one| one.site == form.site && one.user == user);
        let mut entry = found.unwrap_or_else(|| SitePassword {
            id: SitePasswordId::random(),
            site: form.site.clone(),
            user,
            agent_ids: Vec::new(),
            second: Default::default(),
            used: None,
        });
        if !entry.agent_ids.contains(&form.asked.agent_id) {
            entry.agent_ids.push(form.asked.agent_id.clone());
        }
        let sealed = self
            .accounts
            .vault()?
            .seal(&password_id(&entry.id), password)?;
        let second = SecondChange::default();
        let store = &self.store;
        let id = entry.id.clone();
        store
            .put_site_password(
                form.person.clone(),
                entry,
                Some(sealed),
                second,
                crate::now(),
            )
            .await?;
        // The bot that asked had it written just now.
        let agent = form.asked.agent_id.clone();
        let conversation = Some(form.asked.conversation_id.clone());
        store
            .site_password_used(id, agent, conversation, crate::now())
            .await?;
        self.cover_kept().await;
        Ok(())
    }
}

impl Core {
    /// Writes the name and password a person gave into the page that asked for them, and keeps
    /// them only when they say so.
    ///
    /// # Errors
    ///
    /// Fails when the request is not theirs to answer or nothing could be written: the request
    /// then goes on waiting.
    pub async fn sign_in(
        &self,
        id: ApprovalId,
        user: &str,
        password: Secret,
        keep: bool,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let form = inner.form(&id, StepKind::SignIn, by.as_ref()).await?;
        let user = user_of(user)?;
        check_password(&password)?;
        let fill = Fill::SignIn {
            user: &user,
            password: password.expose(),
            code: None,
        };
        inner.write_form(&form, fill).await?;
        if keep && !inner.unkept.has(&form.asked.conversation_id) {
            inner.keep_password(&form, user, &password).await?;
        }
        inner.settle_request(id, Answer::Once, by).await
    }

    /// The yes to one purchase, with the code on the back of the card, which is used and
    /// forgotten.
    ///
    /// # Errors
    ///
    /// Fails when the request is not theirs to answer, the purchase would pass a ceiling of the
    /// card, the page no longer asks for the amount they saw, or nothing could be written: the
    /// request then goes on waiting.
    pub async fn pay(
        &self,
        id: ApprovalId,
        code: Secret,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let form = inner.form(&id, StepKind::Pay, by.as_ref()).await?;
        let digits = code.expose();
        if !(3..=4).contains(&digits.len()) || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(CoreError::Invalid("this is not the code of a card"));
        }
        let (card, number) = inner
            .card_of(form.person.clone())
            .await?
            .ok_or(CoreError::Invalid("there is no card kept"))?;
        let amount = form.asked.approval.command.as_deref();
        let day = inner.paying_day(form.person.clone()).await?;
        // Counted before it is written, so that two said yes to at once never pass together.
        let cents = cents_in(&card.ceilings.currency, amount);
        let counted = inner
            .store
            .count_payment(form.person.clone(), id.clone(), day, cents);
        if counted.await?.is_some() {
            return Err(CoreError::Invalid(
                "this purchase is over the ceiling of the card",
            ));
        }
        let fill = Fill::Card {
            number: number.expose(),
            holder: &card.holder,
            expiry: &card.expiry,
            code: digits,
            amount,
            alone: None,
        };
        if let Err(error) = inner.write_form(&form, fill).await {
            inner.store.uncount_payment(id).await?;
            return Err(error);
        }
        inner.settle_request(id, Answer::Once, by).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_names_its_site_and_reads_it_back() {
        for site in ["https://loja.example", "http://localhost:5173"] {
            assert_eq!(full_site(&short_site(site)).as_deref(), Some(site));
        }
        assert_eq!(short_site("https://loja.example"), "loja.example");
    }
}
