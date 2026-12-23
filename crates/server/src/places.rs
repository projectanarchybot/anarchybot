//! Where the server is reached from: what the screen shows of it, turning the private network on
//! and off, and bringing another device in.

use std::{sync::Arc, time::Instant};

use serde::Serialize;

use crate::{
    App,
    access::{PAIR_LASTS, host_of},
    https::Report,
    session::{Session, reply},
    tailnet::{PrivateNetwork, Trouble},
    wire::{Command, Payload},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Places {
    /// The address at the computer of the server.
    local: String,
    private: PrivateNetwork,
    /// The name of the address given at the start, of a server of one's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    own: Option<String>,
    /// Of the certificate, when the program serves HTTPS itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    certificate: Option<Report>,
    /// Turning the private network off takes the code of the window from here.
    needs_code: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Pairing {
    /// To be typed on the other device.
    code: String,
    /// How long both are good.
    seconds: u64,
    /// The link that brings the other device in, when there is an address it can reach.
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

impl Session {
    pub(crate) fn places(&self, request: u64, command: Command) {
        match command {
            Command::Places => self.places_later(request, None),
            Command::SetPrivate { on, code } => {
                // Turning it on takes the code from anyone, as it opens the server to more.
                let allowed = if on {
                    self.proven(code)
                } else {
                    self.prove(code)
                };
                match allowed {
                    Ok(()) => self.places_later(request, Some(on)),
                    Err(refused) => self.answer(request, Err(refused)),
                }
            }
            Command::Pair => self.answer(request, self.pair().map(Some).map_err(Into::into)),
            // The connection brings no other here.
            _ => {}
        }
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
    fn places_later(&self, request: u64, turn: Option<bool>) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        let needs_code = self.needs_code();
        self.app.spawn(async move {
            let trouble = match turn {
                Some(on) => turned(&app, on).await.err(),
                None => None,
            };
            let access = &app.access;
            let mut private = app.tailnet.look(access.private().is_some()).await;
            // What did not work now says more than how it is.
            private.trouble = trouble.or(private.trouble);
            let places = Places {
                local: access.local().to_owned(),
                private,
                own: access.given().and_then(host_of).map(str::to_owned),
                certificate: app.certificates.as_ref().map(|one| one.report()),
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
