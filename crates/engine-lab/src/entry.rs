//! The service of accounts as a server sees it for "Entrar com", pretended: it stands in for our
//! one registration at every provider, whose secret only it has.

use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use anarchy_core::{Answering, Asking, CentralEntry};
use anarchy_line::{
    entry::{Grant, Offer, Offers, Provider, Tokens},
    telegram::{Begun, Made},
};
use anarchy_tools::OauthError;
use serde_json::Value;

use crate::FakeSignIn;

/// The one address registered at every provider.
pub const SERVICE_RETURN: &str = "https://conta.exemplo.com/oauth/return";
/// The id of our registration, which is public.
pub const SERVICE_CLIENT: &str = "ours";

/// The bot of the service that makes the bots of the people, pretended.
#[derive(Debug, Default)]
struct Maker {
    offered: bool,
    /// What was asked, as "Begin en" or "Collect".
    asked: Vec<String>,
    links: u32,
    made: Option<Made>,
    over: bool,
}

#[derive(Debug)]
pub struct PretendedEntry {
    provider: Arc<FakeSignIn>,
    out: AtomicBool,
    asked: Mutex<Vec<String>>,
    states: AtomicU32,
    maker: Mutex<Maker>,
}

impl PretendedEntry {
    #[must_use]
    pub fn new(provider: Arc<FakeSignIn>) -> Arc<Self> {
        Arc::new(Self {
            provider,
            out: AtomicBool::new(false),
            asked: Mutex::default(),
            states: AtomicU32::new(0),
            maker: Mutex::default(),
        })
    }

    fn maker(&self) -> MutexGuard<'_, Maker> {
        self.maker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts offering the bot of Telegram by one touch.
    pub fn offer_bot(&self) {
        self.maker().offered = true;
    }

    /// The person made their bot in Telegram.
    pub fn make_bot(&self, token: &str, user: i64) {
        self.maker().made = Some(Made {
            token: token.to_owned(),
            user,
        });
    }

    /// The link is over with no bot made.
    pub fn end_link(&self) {
        self.maker().over = true;
    }

    /// What was asked about bots, without the codes.
    #[must_use]
    pub fn asked_of_bots(&self) -> Vec<String> {
        self.maker().asked.clone()
    }

    /// # Errors
    ///
    /// Fails while the service is out.
    pub fn begin_bot(&self, language: &str) -> Result<Begun, OauthError> {
        if self.down() {
            return Err(OauthError::Unreachable);
        }
        let mut maker = self.maker();
        maker.asked.push(format!("Begin {language}"));
        maker.links += 1;
        maker.over = false;
        let code = format!("code-{}", maker.links);
        let open = format!("https://t.me/maker_bot?start={code}");
        Ok(Begun { code, open })
    }

    /// # Errors
    ///
    /// Fails while the service is out, or when the link is over.
    pub fn collect_bot(&self) -> Result<Option<Made>, OauthError> {
        if self.down() {
            return Err(OauthError::Unreachable);
        }
        let mut maker = self.maker();
        maker.asked.push("Collect".to_owned());
        match maker.over {
            true => Err(OauthError::Refused),
            false => Ok(maker.made.clone()),
        }
    }

    /// Stops, or starts again, answering.
    pub fn go_out(&self, out: bool) {
        self.out.store(out, Ordering::Release);
    }

    /// What was asked of it, as "github Refresh".
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }

    fn answer(&self, provider: Provider, grant: &Grant) -> Result<Option<Tokens>, OauthError> {
        if self.down() {
            return Err(OauthError::Unreachable);
        }
        let told = format!("{} {grant:?}", provider.as_str());
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(told);
        let granted = match grant {
            Grant::Code { code, verifier } => self.provider.redeem(code, verifier),
            Grant::Refresh { token } => self.provider.renew(token),
            Grant::Revoke { token } => {
                self.provider.take_back(token);
                return Ok(None);
            }
        };
        let granted = granted.ok_or(OauthError::Refused)?;
        let text = |name: &str| granted[name].as_str().map(str::to_owned);
        Ok(Some(Tokens {
            access: text("access_token").ok_or(OauthError::Unreadable)?,
            refresh: text("refresh_token"),
            expires_in: granted.get("expires_in").and_then(Value::as_u64),
            id_token: text("id_token"),
        }))
    }
}

impl CentralEntry for PretendedEntry {
    fn offers(&self) -> Option<Offers> {
        let offer = |provider| Offer {
            provider,
            client: SERVICE_CLIENT.to_owned(),
        };
        Some(Offers {
            redirect: SERVICE_RETURN.to_owned(),
            providers: Provider::ALL.map(offer).to_vec(),
            telegram: self.maker().offered,
        })
    }

    fn down(&self) -> bool {
        self.out.load(Ordering::Acquire)
    }

    fn state(&self, _back: &str) -> Option<String> {
        let next = self.states.fetch_add(1, Ordering::AcqRel);
        Some(format!("signed-by-the-server-{next}"))
    }

    fn ask(&self, provider: Provider, grant: Grant) -> Asking<'_> {
        let answer = self.answer(provider, &grant);
        Box::pin(async move { answer })
    }

    fn bot_begin(&self, _name: String, language: String) -> Answering<'_, Begun> {
        let answer = self.begin_bot(&language);
        Box::pin(async move { answer })
    }

    fn bot_collect(&self, _code: String) -> Answering<'_, Option<Made>> {
        let answer = self.collect_bot();
        Box::pin(async move { answer })
    }
}
