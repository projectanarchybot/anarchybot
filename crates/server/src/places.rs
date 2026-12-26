//! Where the server is reached from: what the screen shows of it, turning the private network on
//! and off, and bringing another device in.

use std::{sync::Arc, time::Instant};

use serde::Serialize;

use crate::{
    App,
    access::{PAIR_LASTS, host_of},
    anywhere::{self, AccountPlace, Sensitive},
    desk::Refused,
    house::{self, Network},
    https::Report,
    session::{Session, reply},
    tailnet::{PrivateNetwork, Trouble},
    wire::{AccountCommand, Command, Payload, Reason},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Places {
    /// The address at the computer of the server.
    local: String,
    private: PrivateNetwork,
    /// Of the house. Absent where it cannot be reached from, such as a container.
    #[serde(skip_serializing_if = "Option::is_none")]
    network: Option<Network>,
    /// The name of the address given at the start, of a server of one's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    own: Option<String>,
    /// Of the certificate, when the program serves HTTPS itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    certificate: Option<Report>,
    /// The account of the service. Absent while the program has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<AccountPlace>,
    /// Turning the private network off takes the code of the window from here.
    needs_code: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Pairing {
    /// To be typed on the other device.
    pub(crate) code: String,
    /// How long both are good.
    pub(crate) seconds: u64,
    /// The link that brings the other device in, when there is an address it can reach.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) url: Option<String>,
}

/// One that is turned on and off from the screen.
#[derive(Debug, Clone, Copy)]
enum Address {
    Private,
    House,
}

impl Session {
    pub(crate) fn places(&self, request: u64, command: Command) {
        match command {
            Command::Places => self.places_later(request, None),
            Command::SetPrivate { on, code } => self.turn(request, Address::Private, on, code),
            Command::SetNetwork { on, code } => self.turn(request, Address::House, on, code),
            Command::Pair => self.answer(request, self.pair().map(Some).map_err(Into::into)),
            Command::Account(command) => self.account(request, command),
            // The connection brings no other here.
            _ => {}
        }
    }

    fn account(&self, request: u64, command: AccountCommand) {
        match command {
            AccountCommand::JoinAccount { code } => self.join_account(request, code),
            AccountCommand::JoinedAccount { grant } => {
                let taken = self.app.anywhere.granted(&self.who.browser, grant);
                let done = taken
                    .then_some(())
                    .ok_or(Refused::As(Reason::Invalid, "nothing to join with that"));
                self.account_done(request, done);
            }
            AccountCommand::CancelJoin => {
                self.app.anywhere.cancel();
                self.places_later(request, None);
            }
            AccountCommand::LeaveAccount { code } => self.leave_account(request, code),
            AccountCommand::ConfirmPerson { action } => {
                let back = host_of(&self.at.origin).unwrap_or_default();
                let asked = self
                    .app
                    .anywhere
                    .ask_person(&self.who.browser, action, back);
                let asked = match asked {
                    Ok(Some(url)) => Ok(Some(Payload::Link(url))),
                    Ok(None) => Err(Refused::As(Reason::Offline, "there is no internet")),
                    Err(error) => {
                        tracing::warn!(error = %format!("{error:#}"), "the person is not asked");
                        Err(Refused::As(
                            Reason::Invalid,
                            "it cannot be confirmed from here",
                        ))
                    }
                };
                self.answer(request, asked);
            }
            AccountCommand::SetAccountSure { on, code } => {
                let done = self.prove(code, Sensitive::SetAccountSure).and_then(|()| {
                    self.app.anywhere.set_sure(on).map_err(|error| {
                        tracing::warn!(error = %format!("{error:#}"), "the choice was not kept");
                        Refused::As(Reason::Server, "the choice was not kept")
                    })
                });
                self.account_done(request, done);
            }
            AccountCommand::AnswerArrival { id, yes } => {
                // Already gone is as good as answered.
                self.app.anywhere.door.answer(&id, yes, Instant::now());
                anywhere::changed(&self.app);
                self.answer(request, Ok(None));
            }
        }
    }

    /// How the account stands now, or why what was asked of it did not go through.
    fn account_done(&self, request: u64, done: Result<(), Refused>) {
        match done {
            Ok(()) => self.places_later(request, None),
            Err(refused) => self.answer(request, Err(refused)),
        }
    }

    fn turn(&self, request: u64, address: Address, on: bool, code: Option<String>) {
        let action = match address {
            Address::Private => Sensitive::SetPrivate,
            Address::House => Sensitive::SetNetwork,
        };
        match self.allowed_to_turn(on, code, action) {
            Ok(()) => self.places_later(request, Some((address, on))),
            Err(refused) => self.answer(request, Err(refused)),
        }
    }

    /// Putting this computer in an account is asked by a page of the computer itself, which the
    /// site sends back to with what only it can use; from a server with no browser, the terminal
    /// asks. It takes the code of the window where the computer is open to others besides.
    fn join_account(&self, request: u64, code: Option<String>) {
        if !self.at.here {
            let why = "join from the computer itself, or from its terminal";
            return self.answer(request, Err(Refused::As(Reason::Invalid, why)));
        }
        // With no account yet, there is nothing but the window to confirm by.
        let allowed = if self.needs_code() {
            self.window_code(code)
        } else {
            Ok(())
        };
        let joined = allowed.and_then(|()| {
            let back = host_of(&self.at.origin).unwrap_or_default();
            let asked = self.app.anywhere.join(&self.who.browser, back);
            asked.map_err(|error| {
                tracing::warn!(error = %format!("{error:#}"), "joining was not asked");
                Refused::As(Reason::Server, "joining was not asked")
            })
        });
        self.account_done(request, joined);
    }

    fn leave_account(&self, request: u64, code: Option<String>) {
        let left = self.prove(code, Sensitive::LeaveAccount).and_then(|()| {
            self.app.anywhere.leave().map_err(|error| {
                tracing::warn!(error = %format!("{error:#}"), "the account was not left");
                Refused::As(Reason::Server, "the account was not left")
            })
        });
        if left.is_ok() {
            // Refused from now, whether or not the bridge is reached.
            anywhere::reached_at(&self.app, None);
            anywhere::changed(&self.app);
        }
        self.account_done(request, left);
    }

    fn pair(&self) -> Result<Payload, anarchy_core::CoreError> {
        let access = &self.app.access;
        let paired = access.pair(Instant::now());
        let (code, link) = paired.map_err(|_| anarchy_core::CoreError::Crypto)?;
        let url = access
            .outside()
            .map(|origin| format!("{origin}/enter?pair={link}"));
        Ok(Payload::Pairing(Pairing {
            code,
            seconds: PAIR_LASTS.as_secs(),
            url,
        }))
    }

    /// Turns the private network as asked, and tells how it all is. Its program may take a
    /// while, and the tab goes on meanwhile.
    fn places_later(&self, request: u64, turn: Option<(Address, bool)>) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        let needs_code = self.needs_code();
        let browser = self.who.browser.clone();
        self.app.spawn(async move {
            let (mut trouble, mut barrier) = (None, None);
            match turn {
                Some((Address::Private, on)) => trouble = turned(&app, on).await.err(),
                Some((Address::House, on)) => barrier = house::turn(&app, on).await,
                None => {}
            }
            let access = &app.access;
            let mut private = app.tailnet.look(access.private().is_some()).await;
            // What did not work now says more than how it is.
            private.trouble = trouble.or(private.trouble);
            let network = app.house.look().await;
            let network = network.map(|network| network.failing(barrier));
            // The page that asked to join waits to hear where to go.
            app.anywhere.link_for(&browser).await;
            let places = Places {
                local: access.local().to_owned(),
                private,
                network,
                own: access.given().and_then(host_of).map(str::to_owned),
                certificate: app.certificates.as_ref().map(|one| one.report()),
                account: app.anywhere.place(&browser),
                needs_code,
            };
            sender.send(reply(request, Ok(Some(Payload::Places(places)))));
        });
    }
}

pub(crate) async fn turned(app: &Arc<App>, on: bool) -> Result<(), Trouble> {
    if on {
        let origin = app.tailnet.turn_on().await?;
        let certifying = (Arc::clone(app), origin.clone());
        app.access.set_private(Some(origin));
        app.spawn(async move {
            let (app, origin) = certifying;
            if let Some(name) = host_of(&origin) {
                app.tailnet.certify(name).await;
            }
        });
        Ok(())
    } else {
        // Refused from now, whether or not its program turns it off.
        app.access.set_private(None);
        app.tailnet.turn_off().await
    }
}
