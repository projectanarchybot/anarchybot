//! Paying without asking: what a person chose for a bot, whether one press may go by it, and
//! what is told once it went. Only a person writes the choice, on the screen, and only what the
//! server read of a page is weighed against it: no words of a page or of a bot.

use anarchy_browser::{Want, allows_site};
use anarchy_engine::Bill;
use anarchy_store::{
    Agent, AgentId, ApprovalId, Autonomy, CARD_CURRENCIES, CardCode, Cause, ConversationId,
    Language, PayAlone, Paying, PersonId, Receipt, Sight, StartedTurn, TurnId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Core, CoreError, Event, Inner, log,
    notices::{Happened, money},
    sites::{MOST_CENTS, short_site},
    trusting::named_sites,
    vault::Secret,
};

/// Longer than this, what a bot says is bought is cut.
const LONGEST_WHAT: usize = 80;
const BAD_AMOUNT: &str = "this cannot be a ceiling";
const NO_CODE: &str = "type the code on the back of the card";

/// The choice of a person for a bot, as their screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PayChoice {
    #[serde(flatten)]
    pub up_to: PayAlone,
    /// Whether the bot may use the card the person keeps.
    pub card: bool,
}

/// The same, as the screen saves it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PutPayAlone {
    pub currency: String,
    pub each_limit: i64,
    pub day_limit: i64,
    pub sites: Vec<String>,
    pub card: bool,
    /// The code on the back of the card. Absent, the one kept stays.
    pub code: Option<Secret>,
}

/// A payment that goes with no yes, counted already.
#[derive(Debug)]
pub(crate) struct Alone {
    id: ApprovalId,
    pub(crate) bill: Bill,
    cents: i64,
    /// What is left of the day after it.
    left: i64,
    person: PersonId,
    agent_id: AgentId,
    turn: TurnId,
    /// What the bot said is bought, only to be shown.
    what: String,
    /// The code on the back of the card, when the card kept pays.
    pub(crate) code: Option<Secret>,
}

/// What a bot says of the button it presses, as the words of what is bought.
pub(crate) fn what_is_bought(input: &Value) -> String {
    let said = input["question"].as_str().unwrap_or_default();
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    said.trim_end_matches('?')
        .chars()
        .take(LONGEST_WHAT)
        .collect()
}

fn code_id(agent_id: &AgentId, person: &PersonId) -> String {
    format!("pay-alone:{agent_id}:{person}")
}

impl Core {
    /// What `person` chose for a bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pay_alone(
        &self,
        person: PersonId,
        agent_id: AgentId,
    ) -> Result<Option<PayChoice>, CoreError> {
        let kept = self.inner.store.pay_alone(agent_id, person).await?;
        Ok(kept.map(|(up_to, code)| PayChoice {
            up_to,
            card: code.is_some(),
        }))
    }

    /// Writes what `person` chose for a bot, or takes it off, which holds from the next press.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot, an amount or a site cannot be used, or the card is to be
    /// used and there is none or no code of it.
    pub async fn set_pay_alone(
        &self,
        person: PersonId,
        agent_id: AgentId,
        chosen: Option<PutPayAlone>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let chosen = match chosen {
            Some(put) => Some(inner.checked_choice(&person, &agent_id, put).await?),
            None => None,
        };
        inner.store.set_pay_alone(agent_id, person, chosen).await?;
        // A process started ahead was told what it may do as it was.
        inner.engines.forget_warm();
        Ok(())
    }
}

impl Inner {
    async fn checked_choice(
        &self,
        person: &PersonId,
        agent_id: &AgentId,
        put: PutPayAlone,
    ) -> Result<(PayAlone, CardCode), CoreError> {
        let amounts = [put.each_limit, put.day_limit];
        let holds = CARD_CURRENCIES.contains(&put.currency.as_str())
            && amounts
                .into_iter()
                .all(|cents| (1..=MOST_CENTS).contains(&cents));
        if !holds {
            return Err(CoreError::Invalid(BAD_AMOUNT));
        }
        let up_to = PayAlone {
            currency: put.currency,
            each_limit: put.each_limit,
            day_limit: put.day_limit,
            sites: named_sites(&put.sites)?,
        };
        if !put.card {
            return Ok((up_to, CardCode::None));
        }
        if self.store.card(person.clone()).await?.is_none() {
            return Err(CoreError::Invalid("there is no card kept"));
        }
        let Some(code) = put.code else {
            let kept = self
                .store
                .pay_alone(agent_id.clone(), person.clone())
                .await?;
            return match kept {
                Some((_, Some(_))) => Ok((up_to, CardCode::Same)),
                _ => Err(CoreError::Invalid(NO_CODE)),
            };
        };
        let digits = code.expose();
        if !(3..=4).contains(&digits.len()) || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(CoreError::Invalid(NO_CODE));
        }
        let vault = self.accounts.vault()?;
        let sealed = vault.seal(&code_id(agent_id, person), &code)?;
        Ok((up_to, CardCode::New(sealed)))
    }

    /// What a bot is told when the person it answers lets it pay alone: nothing otherwise.
    pub(crate) async fn pays_brief(&self, agent: &Agent, person: Sight) -> String {
        let Some(person) = person else {
            return String::new();
        };
        if matches!(agent.profile.autonomy, Autonomy::Read | Autonomy::Careful) {
            return String::new();
        }
        let kept = self.store.pay_alone(agent.id.clone(), person).await;
        let (up_to, code) = match kept {
            Ok(Some(kept)) => kept,
            Ok(None) => return String::new(),
            Err(error) => {
                log("could not read whether a bot pays alone", &error);
                return String::new();
            }
        };
        let amount = |cents| money(&up_to.currency, cents, Language::En);
        let sites = match up_to.sites.is_empty() {
            true => String::new(),
            false => format!(", only at {}", up_to.sites.join(", ")),
        };
        let card = match code {
            Some(_) => ", also with their card by site_pay",
            None => "",
        };
        format!(
            "\n\nThe person lets you finish a purchase or a booking without asking, up to {} at \
             a time and {} a day{sites}{card}. Press the button that pays as usual and name what \
             is bought, in a few words of theirs, in `question`: the server reads the page and \
             asks them itself when it must. After it pays, say what, where and how much. Compare \
             before buying only when asked to.",
            amount(up_to.each_limit),
            amount(up_to.day_limit),
        )
    }

    /// Counts a payment of `turn` that what its person chose lets go without asking. `card` is
    /// set when it is the card kept that pays. `None`: the person is asked, as always.
    pub(crate) async fn pays_alone(
        &self,
        turn: &StartedTurn,
        bill: &Bill,
        card: bool,
        what: &str,
    ) -> Option<Alone> {
        self.counted_alone(turn, bill, card, what)
            .await
            .unwrap_or_else(|error| {
                log("could not see whether a bot pays alone", &error);
                None
            })
    }

    async fn counted_alone(
        &self,
        turn: &StartedTurn,
        bill: &Bill,
        card: bool,
        what: &str,
    ) -> Result<Option<Alone>, CoreError> {
        // Only what a person asked for just now, in their own words.
        let asked_now = !turn.alone
            && !turn.routine
            && !turn.only_news
            && turn.errand.is_none()
            && turn.step.is_none()
            && turn.meeting.is_none()
            && turn.wake.is_none();
        if !asked_now
            || self.unkept.has(&turn.conversation_id)
            || !self.store.asked_by_hand(turn.id).await?
        {
            return Ok(None);
        }
        let Some(person) = self.store.turn_asker(turn.id).await? else {
            return Ok(None);
        };
        let agent_id = turn.agent.id.clone();
        let limits = self.store.bot_limits(Some(person.clone())).await?;
        if limits.unused.contains(&agent_id) || limits.use_only.contains(&agent_id) {
            return Ok(None);
        }
        let kept = self.store.pay_alone(agent_id.clone(), person.clone());
        let Some((_, code)) = kept.await? else {
            return Ok(None);
        };
        let code = match (card, code) {
            (false, _) => None,
            (true, Some(sealed)) => {
                let vault = self.accounts.vault()?;
                Some(vault.unseal(&code_id(&agent_id, &person), &sealed)?)
            }
            (true, None) => return Ok(None),
        };
        let Ok(cents) = i64::try_from(bill.cents) else {
            return Ok(None);
        };
        let paying = Paying {
            id: ApprovalId::random(),
            agent_id: agent_id.clone(),
            person: person.clone(),
            turn: turn.id,
            day: self.paying_day(person.clone()).await?,
            currency: bill.currency.to_owned(),
            cents,
            site: bill.site.clone(),
        };
        let id = paying.id.clone();
        let site = bill.site.clone();
        let left = self.store.reserve_payment(paying, move |chosen| {
            chosen.sites.is_empty() || allows_site(&chosen.sites, &site)
        });
        Ok(left.await?.map(|left| Alone {
            id,
            bill: bill.clone(),
            cents,
            left,
            person,
            agent_id,
            turn: turn.id,
            what: self.store.mask().apply(what).into_owned(),
            code,
        }))
    }

    /// Gives back what was counted of a payment that was certainly never pressed.
    pub(crate) async fn not_paid(&self, alone: Alone) {
        if let Err(error) = self.store.release_payment(alone.id).await {
            log("could not give back what was not paid", &error);
        }
    }

    /// Tells of a press that paid, unless the bank now asks a code of the person: then nothing
    /// says it was paid, and it stays counted.
    pub(crate) async fn went(
        &self,
        conversation_id: &ConversationId,
        window: &str,
        profile: &str,
        alone: Alone,
    ) -> Option<String> {
        if let Some(site) = self.browsers.site_shown(window, profile).await {
            let survey = self.browsers.survey(window, profile, &site, Want::Code);
            if survey.await.is_ok_and(|found| found.code > 0) {
                return None;
            }
        }
        Some(self.paid(conversation_id.clone(), alone).await)
    }

    /// Tells of a payment that went: under the answer, by a notice and among what was done. Gives
    /// what the bot is told of it.
    async fn paid(&self, conversation_id: ConversationId, alone: Alone) -> String {
        let receipt = Receipt {
            agent_id: alone.agent_id.clone(),
            currency: alone.bill.currency.to_owned(),
            cents: alone.cents,
            left: alone.left,
            what: alone.what,
            site: short_site(&alone.bill.site),
        };
        match self.store.add_receipt(alone.turn, &receipt).await {
            Ok(Some((conversation_id, message_id, card))) => self.tell(Event::Carded {
                conversation_id,
                message_id,
                card: Box::new(card),
            }),
            Ok(None) => {}
            Err(error) => log("could not show what was paid", &error),
        }
        self.notices.happened(Happened::Paid {
            conversation_id,
            person: alone.person.clone(),
            receipt: receipt.clone(),
        });
        let language = self.language_of(alone.person).await;
        let language = language.unwrap_or(Language::Pt);
        let title = format!(
            "{} · {}",
            money(&receipt.currency, receipt.cents, language),
            receipt.site
        );
        let turn = Some(alone.turn);
        self.keep_deed(turn, alone.agent_id, "paid", title, Cause::Alone, None)
            .await;
        format!(
            "You paid {} at {} without asking, as the person chose. In your answer say what you \
             bought, where and how much. {} is left of today.",
            money(&receipt.currency, receipt.cents, Language::En),
            receipt.site,
            money(&receipt.currency, receipt.left, Language::En),
        )
    }
}
