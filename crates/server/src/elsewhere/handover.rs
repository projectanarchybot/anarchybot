//! Giving the copy that is kept here, and what locks it, to an empty server of the same account,
//! once the owner of this one says so. The server that made the copy may be gone, which is when
//! it is needed most: nothing of it is asked for.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::CoreError;
use anarchy_line::ServerPass;
use anarchy_store::{Peered, StoreError};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use tokio::task::spawn_blocking;

use super::receive;
use crate::{
    App, access,
    access::Door,
    anywhere::{Brought, changed, plain_label},
    apps,
    happened::What,
    relocating::admitted,
};

pub(crate) const HELD: &str = "/peer/copies/held";
pub(crate) const ASK: &str = "/peer/copies/ask";
pub(crate) const TAKE: &str = "/peer/copies/take";
pub(crate) const TAKEN: &str = "/peer/copies/taken";

/// How long the owner has to answer.
const ASKS_FOR: Duration = Duration::from_secs(15 * 60);
/// How long the one allowed has to take what locks the copy.
const ALLOWED_FOR: Duration = Duration::from_secs(60 * 60);

#[derive(Serialize, Deserialize)]
pub(crate) struct Holding {
    pub(crate) brought: Brought,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Held {
    /// That this is the computer the pass is to.
    pub(crate) proof: String,
    pub(crate) copy: Option<KeptCopy>,
}

/// The latest whole copy kept here.
#[derive(Serialize, Deserialize)]
pub(crate) struct KeptCopy {
    /// What the person calls the computer it is of.
    pub(crate) label: String,
    pub(crate) at: i64,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Asking {
    pub(crate) brought: Brought,
    /// What the person calls the computer that asks.
    pub(crate) label: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Noted {
    pub(crate) proof: String,
    /// What the one that asked shows to hear the answer.
    pub(crate) session: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Taken {
    /// None while the owner did not answer.
    pub(crate) yes: Option<bool>,
    /// What locks the copies, only with a yes.
    pub(crate) key: Option<String>,
}

/// An asking that waits for the owner, as the screen is told.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CopyAsked {
    id: String,
    /// What the person calls the computer that asks.
    label: String,
    /// And the one it takes the place of, whose copy it is.
    replaces: String,
}

#[derive(Debug)]
struct Ask {
    shown: CopyAsked,
    /// The key of the computer that asks.
    from: String,
    /// The key of the one whose copy is asked for.
    of: String,
    session: [u8; 32],
    until: Instant,
    yes: Option<bool>,
}

/// The one asking at a time.
#[derive(Debug, Default)]
pub(crate) struct Asks(Mutex<Option<Ask>>);

impl Asks {
    fn current(&self) -> MutexGuard<'_, Option<Ask>> {
        // Nothing done under this lock can panic halfway.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that `from` asks for the copy of `of`. False while another computer waits for its
    /// answer.
    fn open(
        &self,
        shown: CopyAsked,
        from: String,
        of: String,
        session: [u8; 32],
        now: Instant,
    ) -> bool {
        let mut ask = self.current();
        let taken = ask
            .as_ref()
            .is_some_and(|ask| ask.from != from && ask.yes.is_none() && now < ask.until);
        if !taken {
            *ask = Some(Ask {
                shown,
                from,
                of,
                session,
                until: now + ASKS_FOR,
                yes: None,
            });
        }
        !taken
    }

    /// Takes the answer of the owner to the asking of `id`, once. The label of who asked.
    fn answer(&self, id: &str, yes: bool, now: Instant) -> Option<String> {
        let mut ask = self.current();
        let ask = ask
            .as_mut()
            .filter(|ask| ask.shown.id == id && ask.yes.is_none() && now < ask.until)?;
        ask.yes = Some(yes);
        if yes {
            ask.until = now + ALLOWED_FOR;
        }
        Some(ask.shown.label.clone())
    }

    /// The answer so far to who shows `session`. None when nothing of it waits any more.
    fn answered(&self, session: &[u8; 32], now: Instant) -> Option<Option<bool>> {
        let ask = self.current();
        let ask = ask
            .as_ref()
            .filter(|ask| ask.session == *session && now < ask.until)?;
        Some(ask.yes)
    }

    /// Ends the asking of `session`, once the one allowed has the whole copy: who it is, and
    /// whose place it takes.
    fn taken(&self, session: &[u8; 32], now: Instant) -> Option<(String, Peered)> {
        let mut ask = self.current();
        let ask =
            ask.take_if(|ask| ask.session == *session && ask.yes == Some(true) && now < ask.until)?;
        let new = Peered {
            name: String::new(),
            label: ask.shown.label,
            key: ask.from,
        };
        Some((ask.of, new))
    }

    pub(crate) fn waiting(&self) -> Option<CopyAsked> {
        let ask = self.current();
        let ask = ask
            .as_ref()
            .filter(|ask| ask.yes.is_none() && Instant::now() < ask.until)?;
        Some(ask.shown.clone())
    }
}

/// The latest whole copy kept here, with what locks it still at hand.
async fn held(app: &App) -> Result<Option<KeptCopy>, CoreError> {
    if app.core.copies_key(true).await?.is_none() {
        return Ok(None);
    }
    let label = app.core.copies_state().await?.keeps;
    let folder = app.copies.received.clone();
    let at = spawn_blocking(move || receive::latest(&folder)).await;
    let at = at.ok().and_then(Result::ok).flatten();
    Ok(at.map(|at| KeptCopy { label, at }))
}

/// Who came with a pass, and the proof that this is the computer it is to.
pub(super) fn greeted(
    app: &App,
    door: Option<Extension<Door>>,
    brought: &Brought,
) -> Result<(ServerPass, String), Response> {
    let pass =
        admitted(app, door, brought).ok_or_else(|| StatusCode::UNAUTHORIZED.into_response())?;
    let proof = app.anywhere.answer(&brought.pass).map_err(|error| {
        tracing::warn!(%error, "could not answer another computer of the account");
        StatusCode::INTERNAL_SERVER_ERROR.into_response()
    })?;
    Ok((pass, proof))
}

/// `POST /peer/copies/held`: what is kept here, by its name and date only.
pub(crate) async fn holds(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    Json(said): Json<Holding>,
) -> Response {
    let (_, proof) = match greeted(&app, door, &said.brought) {
        Ok(greeted) => greeted,
        Err(refusal) => return refusal,
    };
    match held(&app).await {
        Ok(copy) => Json(Held { proof, copy }).into_response(),
        Err(error) => apps::failed(&error),
    }
}

/// `POST /peer/copies/ask`: puts before the owner that a computer asks for the copy.
pub(crate) async fn ask(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    Json(said): Json<Asking>,
) -> Response {
    let (pass, proof) = match greeted(&app, door, &said.brought) {
        Ok(greeted) => greeted,
        Err(refusal) => return refusal,
    };
    let copy = match held(&app).await {
        Ok(Some(copy)) => copy,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(error) => return apps::failed(&error),
    };
    let of = match app.core.copies_sender().await {
        Ok(sender) => sender.key,
        Err(error) => return apps::failed(&error),
    };
    let (Ok(id), Ok(session)) = (access::random_hex::<8>(), access::random_hex::<32>()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let shown = CopyAsked {
        id,
        label: plain_label(said.label),
        replaces: copy.label,
    };
    let (label, hash) = (shown.label.clone(), access::hash(&session));
    if !app
        .copies
        .asks
        .open(shown, pass.from, of, hash, Instant::now())
    {
        return StatusCode::CONFLICT.into_response();
    }
    changed(&app);
    app.core.backup_is_asked(label, ASKS_FOR);
    Json(Noted { proof, session }).into_response()
}

/// The hash of what who asked shows, only as it comes by the name.
fn session_of(door: Option<Extension<Door>>, headers: &HeaderMap) -> Option<[u8; 32]> {
    let by_name = door.is_some_and(|Extension(door)| door == Door::Anywhere);
    let session = apps::bearer(headers).filter(|_| by_name)?;
    Some(access::hash(session))
}

/// `POST /peer/copies/taken`: the whole copy is there. Who has it takes the place of the one it
/// is of, and of no other.
pub(crate) async fn taken(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    headers: HeaderMap,
) -> Response {
    let session = session_of(door, &headers);
    let allowed = session.and_then(|session| app.copies.asks.taken(&session, Instant::now()));
    let Some((of, new)) = allowed else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match app.core.replace_copies_sender(of, new).await {
        Ok(()) => Json(true).into_response(),
        Err(CoreError::Busy) => StatusCode::CONFLICT.into_response(),
        Err(error) => apps::failed(&error),
    }
}

/// `POST /peer/copies/take`: the answer of the owner, and with a yes what locks the copy, inside
/// the connection between the two computers.
pub(crate) async fn take(
    State(app): State<Arc<App>>,
    door: Option<Extension<Door>>,
    headers: HeaderMap,
) -> Response {
    let refused = || StatusCode::UNAUTHORIZED.into_response();
    let Some(session) = session_of(door, &headers) else {
        return refused();
    };
    let Some(yes) = app.copies.asks.answered(&session, Instant::now()) else {
        return refused();
    };
    let mut taken = Taken { yes, key: None };
    if yes == Some(true) {
        match app.core.copies_key(true).await {
            Ok(Some(key)) => taken.key = Some(key.expose().to_owned()),
            Ok(None) => return StatusCode::NOT_FOUND.into_response(),
            Err(error) => return apps::failed(&error),
        }
    }
    Json(taken).into_response()
}

/// What the owner of this server says of the asking on the screen.
pub(crate) fn answer(app: &App, id: &str, yes: bool) -> Result<(), CoreError> {
    let server = app
        .copies
        .asks
        .answer(id, yes, Instant::now())
        .ok_or(CoreError::Store(StoreError::NotFound("asking")))?;
    if yes {
        app.history.note(What::CopyHandedOver { server });
    }
    changed(app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(id: &str) -> CopyAsked {
        CopyAsked {
            id: id.to_owned(),
            label: "Reserva".to_owned(),
            replaces: "Casa".to_owned(),
        }
    }

    /// Catches a yes that nobody gave, one that outlives its time, and a second computer taking
    /// the place of one that waits for its answer.
    #[test]
    fn only_the_owner_lets_the_one_that_asked_take_it_and_only_for_a_while() {
        let asks = Asks::default();
        let now = Instant::now();
        assert!(asks.open(shown("1"), "a".to_owned(), "old".to_owned(), [1; 32], now));
        assert!(!asks.open(shown("2"), "b".to_owned(), "old".to_owned(), [2; 32], now));
        assert_eq!(asks.answered(&[1; 32], now), Some(None));
        assert_eq!(asks.answered(&[2; 32], now), None);
        assert_eq!(asks.answer("2", true, now), None);

        assert_eq!(asks.answer("1", true, now).as_deref(), Some("Reserva"));
        // Said once: no second answer undoes or repeats it.
        assert_eq!(asks.answer("1", false, now), None);
        assert_eq!(asks.answered(&[1; 32], now), Some(Some(true)));
        assert_eq!(asks.answered(&[1; 32], now + ALLOWED_FOR), None);
        // Only who has the yes takes the place of the other, once.
        assert!(asks.taken(&[2; 32], now).is_none());
        let place = asks.taken(&[1; 32], now).map(|(of, new)| (of, new.key));
        assert_eq!(place, Some(("old".to_owned(), "a".to_owned())));
        assert!(asks.taken(&[1; 32], now).is_none());

        assert!(asks.open(shown("3"), "b".to_owned(), "old".to_owned(), [3; 32], now));
        assert!(asks.taken(&[3; 32], now).is_none());
        assert_eq!(asks.answer("3", true, now + ASKS_FOR), None);
        assert!(asks.open(
            shown("4"),
            "a".to_owned(),
            "old".to_owned(),
            [4; 32],
            now + ASKS_FOR
        ));
    }
}
