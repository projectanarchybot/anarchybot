//! The tools by which a bot has something written into the page it has open. It names no site and
//! is told no value: the server looks at where the page is and writes what the person kept for it.

use std::sync::{Arc, OnceLock};

use anarchy_browser::{Details, Fill, Filled, Unfilled, Want, site_of_address};
use anarchy_engine::{Action, Bill, OfferedTool, SiteAsk, SiteDeed, ToolReply, text_property};
use anarchy_store::{
    AgentId, CertificateSecret, ConversationId, PastCeiling, PersonId, PersonalData, SecondChange,
    SitePassword, SitePasswordId, TurnId,
};
use serde::Deserialize;

use super::{cents_in, entering::PersonCall, password_id, user_of};
use crate::{Inner, log, pay_alone::Alone, prompt, toolbox::asker_of, vault::Secret};

pub(crate) const TOOLS: [&str; 5] = [
    "site_sign_in",
    "site_new_password",
    "site_pay",
    "site_fill_details",
    "site_certificate",
];
const PASSWORD_LENGTH: usize = 20;
/// The kinds of character a new password has one of each of. None that reads as another.
const KINDS: [&[u8]; 4] = [
    b"ABCDEFGHJKLMNPQRSTUVWXYZ",
    b"abcdefghijkmnpqrstuvwxyz",
    b"23456789",
    b"-_!@#$%",
];
const NOBODY: &str = "this acts for one person, and this turn answers several";
const NO_PAGE: &str =
    "Open the page of the site first, and get to where it is typed. It takes https.";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(crate) enum SiteRequest {
    #[serde(rename = "site_sign_in")]
    SignIn {},
    #[serde(rename = "site_new_password")]
    NewPassword { user: Option<String> },
    #[serde(rename = "site_pay")]
    Pay {},
    #[serde(rename = "site_fill_details")]
    FillDetails {},
    #[serde(rename = "site_certificate")]
    Certificate {
        /// Where the certificate is asked, when not by the page shown.
        address: Option<String>,
        why: Option<String>,
        /// `person` or `company`, when the person keeps both.
        of: Option<String>,
    },
}

/// The tools as they are offered. They never change.
pub(crate) fn site_tools() -> Vec<OfferedTool> {
    let tool = |name, description, properties: &[_]| {
        OfferedTool::new(name, description, properties, &[]).rare()
    };
    vec![
        tool(
            TOOLS[0],
            "Signs in on the page your browser shows, for the person: fills the password they \
             keep for this site, or asks them for it in the conversation. You never see it. Use \
             it instead of asking for a password or handing the browser over, and call it again \
             when the page then asks for a sign-in code: it writes the code, or calls the \
             person.",
            &[],
        ),
        tool(
            TOOLS[1],
            "For a new account on the page your browser shows: makes a strong password, keeps it \
             for the person and writes it in the fields. You never see it. It does not send the \
             form.",
            &[(
                "user",
                text_property("The name or e-mail of the new account"),
            )],
        ),
        tool(
            TOOLS[2],
            "Pays on the page your browser shows with the card the person keeps. They see the \
             site and the amount and say yes, or no, to each purchase, also when the amount \
             cannot be read on the page. Over a ceiling they set on the card, nothing is asked.",
            &[],
        ),
        tool(
            TOOLS[3],
            "Fills the name, phone, e-mail and address of the person into the empty fields of the \
             page your browser shows. It does not send the form.",
            &[],
        ),
        tool(
            TOOLS[4],
            "Enters a site with the digital certificate the person keeps (e-CPF or e-CNPJ), from \
             the page your browser shows. They see whose certificate, which site and why, and say \
             yes or no to each entry. After the yes, press the button or open the address that \
             asks for it, within 5 minutes: it goes to that site only, once. You never see it. It \
             signs no document.",
            &[
                (
                    "address",
                    text_property(
                        "The https address that asks for the certificate, when it is not that of \
                         the page shown",
                    ),
                ),
                (
                    "why",
                    text_property("What the entry is for, as the person is told it"),
                ),
                (
                    "of",
                    text_property("`person` or `company`, when they keep one of each"),
                ),
            ],
        ),
    ]
}

/// Whose browser a turn uses, and for whom it writes.
#[derive(Debug)]
pub(crate) struct SiteDesk {
    pub(crate) inner: Arc<Inner>,
    pub(crate) turn: Option<TurnId>,
    pub(crate) conversation: ConversationId,
    pub(crate) agent: AgentId,
}

pub(super) fn failed(what: &str, error: &crate::CoreError) -> String {
    log(what, error);
    "It could not be done.".to_owned()
}

fn unwritten(error: Unfilled) -> String {
    if let Unfilled::Browser(error) = &error {
        log("could not write into a page", error);
    }
    format!("Nothing was written: {error}. Read the page again.")
}

/// A password made here, with one of each kind of character.
fn new_password() -> Option<Secret> {
    let all = KINDS.concat();
    // Bytes beyond the last whole turn of the characters are drawn again, so that none is likelier.
    let fair = 256 - 256 % all.len();
    let mut password = String::with_capacity(PASSWORD_LENGTH);
    let mut bytes = [0; 64];
    loop {
        getrandom::fill(&mut bytes).ok()?;
        for byte in bytes.map(usize::from) {
            if byte < fair {
                password.push(char::from(all[byte % all.len()]));
            }
            if password.len() == PASSWORD_LENGTH {
                let each = KINDS
                    .iter()
                    .all(|kind| password.bytes().any(|one| kind.contains(&one)));
                if each {
                    return Some(Secret::new(password));
                }
                password.clear();
            }
        }
    }
}

/// Which certificate it is, as the person reads it before saying yes.
fn shown_as(kept: &CertificateSecret) -> String {
    match kept.holder.as_str() {
        "person" => format!("{} · e-CPF", kept.name),
        "company" => format!("{} · e-CNPJ", kept.name),
        _ => kept.name.clone(),
    }
}

impl SiteDesk {
    /// The window and the profile of the browser this turn uses now.
    pub(super) async fn names(&self) -> Result<(String, String), String> {
        let person = self.person().await?;
        let profile = self.inner.browser_profile(&self.agent, Some(&person)).await;
        let profile = profile.map_err(|error| format!("Nothing was done: {error}."))?;
        Ok((self.conversation.to_string(), profile))
    }

    async fn person(&self) -> Result<PersonId, String> {
        asker_of(&self.inner, self.turn, NOBODY)
            .await
            .map_err(|_| format!("Nothing was done: {NOBODY}."))
    }

    async fn site(&self) -> Result<String, String> {
        let (conversation, agent) = self.names().await?;
        let shown = self.inner.browsers.site_shown(&conversation, &agent).await;
        shown.ok_or_else(|| NO_PAGE.to_owned())
    }

    pub(super) async fn survey(
        &self,
        site: &str,
        want: Want,
    ) -> Result<anarchy_browser::Survey, String> {
        let (conversation, agent) = self.names().await?;
        let browsers = &self.inner.browsers;
        browsers
            .survey(&conversation, &agent, site, want)
            .await
            .map_err(unwritten)
    }

    pub(super) async fn fill(&self, site: &str, fill: Fill<'_>) -> Result<Filled, String> {
        let (conversation, agent) = self.names().await?;
        let browsers = &self.inner.browsers;
        browsers
            .fill(&conversation, &agent, site, fill)
            .await
            .map_err(unwritten)
    }

    /// Notes on a password kept that this bot wrote it just now.
    pub(super) async fn used(&self, id: SitePasswordId) {
        let store = &self.inner.store;
        let (agent, conversation) = (self.agent.clone(), Some(self.conversation.clone()));
        let noted = store.site_password_used(id, agent, conversation, crate::now());
        if let Err(error) = noted.await {
            log("could not keep when a password was used", &error);
        }
    }

    async fn details(&self, person: PersonId) -> Result<PersonalData, String> {
        let data = self.inner.store.personal_data(person).await;
        let data = data.map_err(|error| failed("could not read details", &error.into()))?;
        if data == PersonalData::default() {
            return Err(
                "The person gave no details. Ask them for what the page needs, or to \
                 fill in \"Seus dados\" in the settings."
                    .to_owned(),
            );
        }
        Ok(data)
    }

    /// The amount the page asks for, `None` when it cannot be read, with what it would pay when
    /// there is no doubt of it. Or why the person cannot even be asked to pay it.
    async fn payable(
        &self,
        person: PersonId,
        site: &str,
    ) -> Result<(Option<String>, Option<Bill>), String> {
        let inner = &self.inner;
        let unread = |error: &crate::CoreError| failed("could not look for a card", error);
        let day = inner.paying_day(person.clone()).await;
        let day = day.map_err(|error| unread(&error.into()))?;
        let card = inner.store.card_ceilings(person, day).await;
        let Some((ceilings, spent)) = card.map_err(|error| unread(&error.into()))? else {
            return Err(
                "The person keeps no card. Hand the browser over for them to pay.".to_owned(),
            );
        };
        let survey = self.survey(site, Want::Card).await?;
        let cents = cents_in(&ceilings.currency, survey.amount.as_deref());
        let (which, most) = match ceilings.holds(spent, cents) {
            None => return Ok((survey.amount, survey.bill)),
            Some(PastCeiling::Each(most)) => ("each purchase", most),
            Some(PastCeiling::Day(most)) => ("a day", most),
        };
        Err(format!(
            "Nothing was asked: this purchase is over the ceiling the person set for {which}, \
             {}.{:02} {}. Tell them so. Only they can change it, in the card in the settings.",
            most / 100,
            most % 100,
            ceilings.currency
        ))
    }

    /// The certificate this bot may ask to use for the person, while it is good.
    async fn certificate(
        &self,
        person: PersonId,
        of: Option<String>,
    ) -> Result<CertificateSecret, String> {
        let store = &self.inner.store;
        let kept = store.certificate_secret(person, self.agent.clone(), of);
        let kept = kept
            .await
            .map_err(|error| failed("could not look for a certificate", &error.into()))?;
        let kept = kept.ok_or(
            "The person keeps no such certificate that you may use. They send one, and say \
             which bots may use it, in the passwords of the settings.",
        )?;
        if kept.until <= crate::now() {
            return Err(
                "The certificate kept is over. The person has to send a new one.".to_owned(),
            );
        }
        Ok(kept)
    }

    /// Lends the certificate that was said yes to, to the page of this bot, for one entry.
    async fn lend(
        &self,
        person: PersonId,
        site: &str,
        said_yes_to: Option<String>,
        of: Option<String>,
    ) -> Result<(&'static str, String), String> {
        let kept = self.certificate(person, of).await?;
        if said_yes_to != Some(shown_as(&kept)) {
            return Err("The certificate changed just now. Try again.".to_owned());
        }
        let identity = self.inner.identity_of(&kept);
        let identity = identity.map_err(|error| failed("could not open a certificate", &error))?;
        let (conversation, agent) = self.names().await?;
        let browsers = &self.inner.browsers;
        browsers
            .lend_certificate(&conversation, &agent, identity, site)
            .await
            .map_err(unwritten)?;
        // Noted once it is lent: from here on the site may have it.
        let store = &self.inner.store;
        let noted = store.certificate_used(
            kept.id,
            self.agent.clone(),
            self.conversation.clone(),
            site.to_owned(),
            crate::now(),
        );
        if let Err(error) = noted.await {
            log("could not note the use of a certificate", &error);
        }
        let reading = browsers.reading(&conversation, &agent).await;
        Ok((
            "The certificate is ready for one entry at that site: press the button or open the \
             address that asks for it now. The page now:",
            reading.map_err(unwritten)?,
        ))
    }

    /// What a use would do, as the policy judges it, or why it cannot be done at all.
    pub(crate) async fn judge(&self, request: &SiteRequest) -> Result<Action, String> {
        let person = self.person().await?;
        let mut site = self.site().await?;
        let inner = &self.inner;
        let (mut amount, mut bill) = (None, None);
        let (deed, ask) = match request {
            SiteRequest::SignIn {} => {
                let unread = |error| failed("could not look for a password", &error);
                let kept = inner
                    .store
                    .site_secret(person.clone(), site.clone(), self.agent.clone())
                    .await
                    .map_err(|error| unread(error.into()))?;
                // Whether there is one to write, and whether the person says yes to each use.
                let (kept, asks) = match kept {
                    Some(one) => {
                        let asks = inner.store.asks_each_use(one.id).await;
                        (true, asks.map_err(|error| unread(error.into()))?)
                    }
                    None => {
                        let outside = inner.outside_login(&person, &self.agent, &site);
                        (outside.await.map_err(unread)?.is_some(), false)
                    }
                };
                let ask = match kept {
                    true if asks => SiteAsk::Yes,
                    true => SiteAsk::Nothing,
                    false if self.survey(&site, Want::SignIn).await?.password => SiteAsk::Form,
                    false => {
                        return Err(
                            "You may use no password of this site, and this page has no \
                             field of password. Get to where it is typed and try again."
                                .to_owned(),
                        );
                    }
                };
                (SiteDeed::SignIn, ask)
            }
            SiteRequest::NewPassword { .. } => {
                if inner.unkept.has(&self.conversation) {
                    return Err("Nothing is kept in this conversation.".to_owned());
                }
                if !self.survey(&site, Want::NewPassword).await?.password {
                    return Err("This page has no field of a new password.".to_owned());
                }
                (SiteDeed::NewPassword, SiteAsk::Nothing)
            }
            SiteRequest::Pay {} => {
                (amount, bill) = self.payable(person, &site).await?;
                (SiteDeed::Pay, SiteAsk::Form)
            }
            SiteRequest::FillDetails {} => {
                self.details(person.clone()).await?;
                self.survey(&site, Want::Details).await?;
                let known = inner.store.knows_site(person, site.clone()).await;
                let known =
                    known.map_err(|error| failed("could not read the sites", &error.into()))?;
                let ask = if known {
                    SiteAsk::Nothing
                } else {
                    SiteAsk::Yes
                };
                (SiteDeed::Details, ask)
            }
            SiteRequest::Certificate { address, of, .. } => {
                if let Some(address) = address {
                    site = site_of_address(address).ok_or("This is no address of a site.")?;
                }
                if !site.starts_with("https://") {
                    return Err("A certificate only goes to a site with https.".to_owned());
                }
                let kept = self.certificate(person, of.clone()).await?;
                amount = Some(shown_as(&kept));
                (SiteDeed::Certificate, SiteAsk::Yes)
            }
        };
        Ok(Action::Site {
            deed,
            site,
            ask,
            amount,
            bill: bill.map(Box::new),
        })
    }

    /// Does what was judged, and allowed. `called` is set when only the person can go on.
    pub(crate) async fn run(
        &self,
        request: SiteRequest,
        judged: Action,
        called: &OnceLock<PersonCall>,
        alone: Option<Alone>,
    ) -> ToolReply {
        if let Some(alone) = alone {
            return self.pay(judged, alone).await;
        }
        match self.done(request, judged, called).await {
            Ok((said, page)) => ToolReply::done(format!("{said}\n{}", prompt::marked(&page))),
            Err(why) => ToolReply::failed(why),
        }
    }

    /// Pays with the card kept and no yes of the person, as what they chose lets it.
    async fn pay(&self, judged: Action, alone: Alone) -> ToolReply {
        let ready = async {
            let Action::Site { site, amount, .. } = judged else {
                return Err("It was not looked at.".to_owned());
            };
            let person = self.person().await?;
            let card = self.inner.card_of(person).await;
            let card = card.map_err(|error| failed("could not open a card", &error))?;
            let card = card.ok_or("The person keeps no card.")?;
            Ok((site, amount, card, self.names().await?))
        };
        let (site, amount, (card, number), (window, profile)) = match ready.await {
            Ok(ready) => ready,
            Err(why) => {
                self.inner.not_paid(alone).await;
                return ToolReply::failed(why);
            }
        };
        let fill = Fill::Card {
            number: number.expose(),
            holder: &card.holder,
            expiry: &card.expiry,
            code: alone.code.as_ref().map_or("", Secret::expose),
            amount: amount.as_deref(),
            alone: Some(&alone.bill),
        };
        let filled = self
            .inner
            .browsers
            .fill(&window, &profile, &site, fill)
            .await;
        match filled {
            Ok(Filled { sent: true, page }) => {
                let told = self
                    .inner
                    .went(&self.conversation, &window, &profile, alone)
                    .await;
                let told = told.unwrap_or_else(|| {
                    "The card was sent, and the page now asks the person for a code: hand the \
                     browser over."
                        .to_owned()
                });
                ToolReply::done(format!("{told}\n{}", prompt::marked(&page)))
            }
            Ok(Filled { page, .. }) => {
                self.inner.not_paid(alone).await;
                ToolReply::failed(format!(
                    "The card was written and nothing was sent, so nothing was paid.\n{}",
                    prompt::marked(&page)
                ))
            }
            // What became of it is not known, so it stays counted.
            Err(Unfilled::Browser(error)) => {
                log("could not tell whether a card was paid", &error);
                ToolReply::failed(
                    "It is not known whether this was paid. Read the page and tell the person \
                     what it says.",
                )
            }
            Err(error) => {
                self.inner.not_paid(alone).await;
                ToolReply::failed(unwritten(error))
            }
        }
    }

    /// What is said of it, and the page as it is after.
    async fn done(
        &self,
        request: SiteRequest,
        judged: Action,
        called: &OnceLock<PersonCall>,
    ) -> Result<(&'static str, String), String> {
        let Action::Site {
            deed,
            site,
            ask,
            amount,
            ..
        } = judged
        else {
            // It could not be judged: looking again says why.
            self.judge(&request).await?;
            return Err("The page changed just now. Try again.".to_owned());
        };
        // What was typed in the form of the request is in the page already.
        if ask == SiteAsk::Form {
            let (conversation, agent) = self.names().await?;
            let reading = self.inner.browsers.reading(&conversation, &agent).await;
            return Ok((
                "The person filled it in. The page now:",
                reading.map_err(unwritten)?,
            ));
        }
        let person = self.person().await?;
        match deed {
            SiteDeed::SignIn => self.sign_in(person, &site, called).await,
            SiteDeed::NewPassword => {
                let user = match request {
                    SiteRequest::NewPassword { user } => user,
                    _ => None,
                };
                self.create(person, &site, user.unwrap_or_default()).await
            }
            SiteDeed::Details => self.write_details(person, site, ask).await,
            SiteDeed::Certificate => {
                let of = match request {
                    SiteRequest::Certificate { of, .. } => of,
                    _ => None,
                };
                self.lend(person, &site, amount, of).await
            }
            // A payment is only ever done by the form of its request.
            SiteDeed::Pay => Err("Nothing was paid.".to_owned()),
        }
    }

    /// Makes a password, keeps it and only then writes it.
    async fn create(
        &self,
        person: PersonId,
        site: &str,
        named: String,
    ) -> Result<(&'static str, String), String> {
        let survey = self.survey(site, Want::NewPassword).await?;
        let user = if survey.user.is_empty() {
            named
        } else {
            survey.user
        };
        let user = user_of(&user).map_err(|_| "This name cannot be used.".to_owned())?;
        if user.is_empty() {
            return Err("Say the name or e-mail of the new account in `user`.".to_owned());
        }
        let store = &self.inner.store;
        let kept = store.site_passwords(person.clone()).await;
        let kept = kept.map_err(|error| failed("could not read passwords", &error.into()))?;
        if kept.iter().any(|one| one.site == site && one.user == user) {
            return Err(
                "A password of this site is already kept for that name: use \
                 site_sign_in."
                    .to_owned(),
            );
        }
        let password = new_password().ok_or("It could not be done.")?;
        let id = SitePasswordId::random();
        let vault = self.inner.accounts.vault();
        let sealed = vault
            .and_then(|vault| vault.seal(&password_id(&id), &password))
            .map_err(|error| failed("could not seal a password", &error))?;
        let entry = SitePassword {
            id: id.clone(),
            site: site.to_owned(),
            user: user.clone(),
            agent_ids: vec![self.agent.clone()],
            second: Default::default(),
            used: None,
        };
        let second = SecondChange::default();
        store
            .put_site_password(person.clone(), entry, Some(sealed), second, crate::now())
            .await
            .map_err(|error| failed("could not keep a password", &error.into()))?;
        self.inner.cover_kept().await;
        let kept_as = id.clone();
        let fill = Fill::NewPassword {
            user: &user,
            password: password.expose(),
        };
        match self.fill(site, fill).await {
            Ok(filled) => {
                self.used(kept_as).await;
                Ok((
                    "A strong password was made, kept for the person and written. Check the rest \
                     of the form and create the account. The page now:",
                    filled.page,
                ))
            }
            Err(why) => {
                // Nothing was written, so there is nothing to remember.
                if let Err(error) = store.remove_site_password(person, id).await {
                    log("could not forget a password", &error);
                }
                Err(why)
            }
        }
    }

    async fn write_details(
        &self,
        person: PersonId,
        site: String,
        ask: SiteAsk,
    ) -> Result<(&'static str, String), String> {
        let data = self.details(person.clone()).await?;
        if ask == SiteAsk::Yes
            && let Err(error) = self.inner.store.know_site(person, site.clone()).await
        {
            log("could not keep a site", &error);
        }
        let details = Details {
            name: &data.name,
            phone: &data.phone,
            email: &data.email,
            street: &data.street,
            city: &data.city,
            region: &data.region,
            postcode: &data.postcode,
        };
        let filled = self.fill(&site, Fill::Details(details)).await?;
        Ok((
            "The details were written. Check them before sending. The page now:",
            filled.page,
        ))
    }
}

#[cfg(test)]
mod tests {
    use anarchy_engine::tool_use;
    use anyhow::{Context, Result};
    use serde_json::json;

    use super::*;

    #[test]
    fn every_tool_offered_is_understood() {
        let tools = site_tools();
        assert_eq!(tools.len(), TOOLS.len());
        for tool in tools {
            let parsed = tool_use::<SiteRequest>(&tool.name, json!({}));
            assert!(parsed.is_ok(), "{}: {parsed:?}", tool.name);
        }
    }

    #[test]
    fn a_new_password_is_long_and_mixed() -> Result<()> {
        let first = new_password().context("none")?;
        let second = new_password().context("none")?;

        assert_eq!(first.expose().len(), PASSWORD_LENGTH);
        for kind in KINDS {
            assert!(first.expose().bytes().any(|one| kind.contains(&one)));
        }
        assert_ne!(first.expose(), second.expose());
        Ok(())
    }
}
