//! Two servers of the account agreeing by themselves that one keeps the copies of the other. The
//! person chooses it by its name. What locks the copies goes from one to the other inside the
//! connection between them, which the bridge and the service never read, and both keep it.

use std::sync::Arc;

use anarchy_core::{CoreError, Secret, copy_address};
use anarchy_line::Peer;
use anarchy_store::{Peered, PlaceKind};
use anarchy_tools::Place;
use anyhow::{Context as _, Result, ensure};
use axum::{
    Extension, Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use super::CopyKey;
use crate::{
    App, access,
    access::Door,
    anywhere::{Brought, Dialled, Link, plain_label},
    apps, https,
    relocating::{admitted, unreachable},
};

pub(crate) const GREET: &str = "/peer/copies/hello";
pub(crate) const AGREE: &str = "/peer/copies";

#[derive(Serialize, Deserialize)]
pub(crate) struct Greeting {
    brought: Brought,
}

#[derive(Serialize, Deserialize)]
struct Answered {
    proof: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Agreement {
    brought: Brought,
    /// What the copies are locked with.
    key: String,
    /// What the person calls the computer that sends them.
    label: String,
}

/// `POST /peer/copies/hello`: shows that this is the computer the pass is to.
pub(crate) async fn greet(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    Json(said): Json<Greeting>,
) -> Response {
    if admitted(&app, door, &said.brought).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match app.anywhere.answer(&said.brought.pass) {
        Ok(proof) => Json(Answered { proof }).into_response(),
        Err(error) => {
            tracing::warn!(%error, "could not answer another computer of the account");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `POST /peer/copies`: from now on the copies of the computer that asks are kept here.
pub(crate) async fn agree(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    Json(said): Json<Agreement>,
) -> Response {
    let Some(pass) = admitted(&app, door, &said.brought) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let key = Secret::new(said.key);
    let Some(asking) = CopyKey::read(key.expose()).and_then(|key| key.asking().ok()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let from = Peered {
        name: String::new(),
        label: plain_label(said.label),
        key: pass.from,
    };
    let label = from.label.clone();
    let hash = access::hash(&asking).to_vec();
    match app.core.keep_copies_of(from, &key, hash).await {
        Ok(()) => {
            app.core.copies_agreed(label, true);
            Json(true).into_response()
        }
        Err(CoreError::Busy) => StatusCode::CONFLICT.into_response(),
        Err(error) => apps::failed(&error),
    }
}

/// A connection to `peer` that showed it is the computer the pass was made for, and its key.
async fn greeted(app: &App, peer: &Peer) -> Result<(Dialled, String)> {
    let mut line = app.anywhere.dial(peer).await?;
    let greeting = Greeting {
        brought: app.anywhere.pass_to(peer).await?,
    };
    let (_, said) = line.post::<Answered>(GREET, None, &greeting).await?;
    let said = said.context("it did not answer the greeting")?;
    let shown = app.anywhere.answered(&greeting.brought.pass, &said.proof);
    let key = shown.context("it did not show it is that computer")?;
    Ok((line, key))
}

/// The same computer as the one copies were sent to by that name, or one of another name.
fn known(pinned: &Peered, name: &str, key: &str) -> bool {
    pinned.name != name || pinned.key == key
}

fn address(peer: &Peer) -> String {
    format!("https://{}", https::authority(&peer.name, peer.port))
}

/// Has the computer of the account called `server` keep the copies of this one.
pub(crate) async fn choose(app: &App, server: &str) -> Result<(), CoreError> {
    let peer = app.peer(server).await?;
    let (mut line, shown) = greeted(app, &peer)
        .await
        .map_err(|error| unreachable(&error))?;
    let pinned = app.core.copies_server().await?;
    if !known(&pinned, &peer.name, &shown) {
        return Err(CoreError::Invalid("this is not the server chosen before"));
    }
    // The same computer keeps the key the person may have written down.
    let kept = match pinned.name == peer.name {
        true => app.core.copies_key(false).await?,
        false => None,
    };
    let key = match kept {
        Some(key) => key,
        None => Secret::new(CopyKey::new_text().map_err(|_| CoreError::Crypto)?),
    };
    let asking = CopyKey::read(key.expose()).and_then(|key| key.asking().ok());
    let asking = Secret::new(asking.ok_or(CoreError::Crypto)?.to_string());
    let brought = app.anywhere.pass_to(&peer).await;
    let agreement = Agreement {
        brought: brought.map_err(|error| unreachable(&error))?,
        key: key.expose().to_owned(),
        label: app.anywhere.greeting().map_or_else(String::new, |it| it.0),
    };
    let (status, _) = line
        .post::<bool>(AGREE, None, &agreement)
        .await
        .map_err(|error| unreachable(&error))?;
    match status {
        200 => {}
        409 => return Err(CoreError::Busy),
        _ => return Err(CoreError::Offline),
    }
    let label = match peer.label.is_empty() {
        true => peer.name.clone(),
        false => peer.label.clone(),
    };
    let address = address(&peer);
    let to = Peered {
        name: peer.name,
        label: label.clone(),
        key: shown,
    };
    app.core
        .send_copies_to_server(to, address, asking, &key)
        .await?;
    app.core.copies_agreed(label, false);
    app.copies.wake();
    Ok(())
}

/// The place that the computer chosen before is, once it shows it is still that one.
pub(super) async fn reach(app: &App, to: &Peered, asking: &str) -> Result<Place> {
    let peer = app.peer(&to.name).await?;
    let (line, shown) = greeted(app, &peer).await?;
    ensure!(shown == to.key, "that name is of another computer now");
    let address = copy_address(PlaceKind::Server, &address(&peer))?;
    let asking = Zeroizing::new(asking.to_owned());
    Ok(Place::server(Link(Mutex::new(line)), address, asking))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer put in the place of the one chosen, under its name, is not sent anything.
    #[test]
    fn a_name_already_chosen_keeps_the_key_it_showed() {
        let pinned = Peered {
            name: "home1.lab.test".to_owned(),
            label: "Casa".to_owned(),
            key: "first".to_owned(),
        };

        assert!(known(&pinned, "home1.lab.test", "first"));
        assert!(!known(&pinned, "home1.lab.test", "second"));
        assert!(known(&pinned, "home2.lab.test", "second"));
        assert!(known(&Peered::default(), "home1.lab.test", "first"));
    }
}
