//! The door: what every request has to show, and what every answer carries.

use std::sync::{Arc, atomic::Ordering};

use anarchy_core::{CLIENT_PATH, MOST_PHOTO, RETURN_PATH, Who};
use anarchy_store::{ConversationId, Role};
use axum::{
    Extension, Router,
    extract::{DefaultBodyLimit, Path, Request, State, WebSocketUpgrade},
    http::{HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};

use crate::{
    App,
    access::{self, Door, Place},
    apps, attachments, backgrounds, browsing, bundle, calls,
    carrying::{self, CARRIED},
    connection, contract, elsewhere, entry, extension, faces, figures, files,
    form_page::{self, FORMS},
    mail,
    moving::{self, EXPORT},
    noting, oauth,
    own_data::{self, MY_DATA},
    preview::Preview,
    public::{self, PUBLIC},
    relocating, settings,
    site_window::{self, WINDOWS},
    terminal, updating, voice,
    wire::{Me, Notice, frame},
};

/// The biggest frame a tab may send.
const LARGEST_FRAME: usize = 1024 * 1024;
/// The biggest piece of what is typed in a terminal.
const LARGEST_TYPED: usize = 64 * 1024;
/// The biggest body of a request besides a file: only a code is ever sent.
const LARGEST_BODY: usize = 1024;
/// A browser that came over HTTPS once does not come back without it for a year.
const KEEP_ENCRYPTED: HeaderValue = HeaderValue::from_static("max-age=31536000");

/// The same file the screen is tested with.
const CONTENT_SECURITY_POLICY: &str =
    include_str!("../../../web/content-security-policy.txt").trim_ascii_end();

const ENTER: &str = "/enter";
const LIVE: &str = "/live";
const SESSION: &str = "/session";
const FILES: &str = "/files";
/// The files of an e-mail, the ones that come and those put with a draft.
const MAIL_FILES: &str = "/mail-files";
const MAIL_ORIGINAL: &str = "/mail-original";
const APPROVALS: &str = "/approvals";
const DOCUMENTS: &str = "/documents";
/// The pictures of the connectors.
const CONNECTORS: &str = "/connectors/";
const SKILL_FILES: &str = "/skill-files";
const TRANSCRIPTS: &str = "/transcripts/";
const UPLOADS: &str = "/uploads";
const TERMINAL: &str = "/terminal/";
const HEAR: &str = "/hear";
const SPEAK: &str = "/speak/";
const LISTEN: &str = "/listen/";
/// The pieces of a meeting being noted.
const NOTING: &str = "/noting/";
const BROWSER: &str = "/browser/";
/// The photo behind a person's menu.
const BACKGROUND: &str = "/background";
/// The photos of the people.
const FACES: &str = "/faces/";
/// Where the extension of a person's browser speaks, with a key of its own.
const EXTENSION: &str = "/extension";
pub(crate) const HEALTH: &str = "/health";
/// Where outside services call the routines.
pub(crate) const CALL: &str = "/call";
/// Where a phone subscribes to the things with a date of one person.
pub(crate) const FEED: &str = "/feed";
/// Where WhatsApp calls.
const WHATSAPP: &str = "/whatsapp";
/// Where other programs ask the bots, with a key.
const APPS: &str = "/mcp";
/// Where another server of the person keeps its copies, with a key.
const COPIES: &str = "/copies";
/// The biggest thing an app may ask.
const LARGEST_ASK: usize = 128 * 1024;

/// What the page of the server may do, for someone at each of its addresses: the preview they
/// see is the only other origin it may show.
pub(crate) fn policies<'a>(
    origins: impl Iterator<Item = &'a String>,
    preview: &Preview,
) -> Vec<(String, HeaderValue)> {
    let policy = |origin: &String| {
        let frames = preview.origin_for(origin)?;
        let both = format!("frame-src {frames} 'self'");
        let policy = CONTENT_SECURITY_POLICY.replace("frame-src 'self'", &both);
        Some((origin.clone(), HeaderValue::from_str(&policy).ok()?))
    };
    origins.filter_map(policy).collect()
}

pub(crate) fn router(app: Arc<App>) -> Router {
    let sign_in = post(entry::sign_in).layer(DefaultBodyLimit::max(LARGEST_BODY));
    Router::new()
        .route(ENTER, get(entry::enter).post(entry::enter_app))
        .route(LIVE, get(live))
        .route("/terminal/{id}", get(terminal))
        .route("/browser/{id}", get(browser_of))
        .route(EXTENSION, get(extension::socket))
        .route(HEALTH, get(entry::health))
        .route(contract::PATH, get(contract::numbers))
        .route(
            updating::PATH,
            post(updating::asked).layer(DefaultBodyLimit::max(LARGEST_BODY)),
        )
        .route(updating::APP, get(updating::app_offered))
        .route(updating::APP_FILE, get(updating::app_file))
        .route(updating::APP_INSTALL, get(updating::app_install))
        .route("/figures", get(figures::numbers))
        .route(SESSION, sign_in.get(entry::session))
        // Read as it arrives and held to its own limit.
        .route(FILES, post(attachments::upload))
        .route("/files/{id}", get(attachments::download))
        .route("/files/{id}/pdf", get(attachments::slides))
        // Its name begins as the files' does, so that it is as private as they are.
        .route("/files-of/{conversation}/{message}", get(bundle::download))
        .route("/transcripts/{id}", get(attachments::transcript))
        .route("/approvals/{id}/picture", get(attachments::page_of_request))
        .route(DOCUMENTS, post(attachments::keep_document))
        .route("/documents/{id}", get(attachments::document))
        .route(MAIL_FILES, get(mail::file).post(mail::attach))
        .route(MAIL_ORIGINAL, get(mail::original))
        .route("/connectors/{id}/icon", get(settings::connector_icon))
        .route(SKILL_FILES, post(attachments::keep_skill_file))
        // In pieces, for what is big or the network may drop.
        .route(UPLOADS, post(attachments::begin))
        .route(
            "/uploads/{id}",
            get(attachments::sending)
                .put(attachments::piece)
                .delete(attachments::cancel),
        )
        .route("/uploads/{id}/done", post(attachments::done))
        .route(
            BACKGROUND,
            get(backgrounds::photo)
                .post(backgrounds::keep)
                .layer(DefaultBodyLimit::max(MOST_PHOTO)),
        )
        .route("/faces/{person}", get(faces::photo))
        .route("/faces/group/{id}", get(faces::of_group))
        .route(HEAR, post(voice::hear))
        .route("/noting/{id}/{number}", post(noting::piece))
        .route("/speak/{id}", get(voice::speak))
        .route("/speak/file/{id}", get(voice::speak_file))
        .route("/listen/{id}", get(voice::listen))
        .route("/speak/voice/{voice}", get(voice::sample))
        .route("/call/{id}", post(calls::call))
        .route(WHATSAPP, get(calls::whatsapp_check).post(calls::whatsapp))
        .route("/feed/{file}", get(calls::feed))
        .route(
            APPS,
            post(apps::mcp).layer(DefaultBodyLimit::max(LARGEST_ASK)),
        )
        .route(
            "/p/{token}",
            get(public::screen)
                .post(public::open)
                .layer(DefaultBodyLimit::max(LARGEST_BODY)),
        )
        .route("/p/{token}/{ticket}/{file}", get(public::download))
        .route(form_page::STYLE, get(form_page::style))
        .route(form_page::SCRIPT, get(form_page::script))
        .route(
            "/f/{token}",
            get(form_page::show)
                .post(form_page::send)
                // Read and held to its own limit, after what says whether to read at all.
                .layer(DefaultBodyLimit::disable()),
        )
        .route("/form-preview/{project}/{flow}", get(form_page::preview))
        .route(site_window::STYLE, get(site_window::style))
        .route(site_window::SCRIPT, get(site_window::script))
        .route("/s/{token}", get(site_window::begin))
        .route(
            "/s/{token}/{visit}",
            get(site_window::show)
                .post(site_window::say)
                .layer(DefaultBodyLimit::max(site_window::LARGEST_SENT)),
        )
        .route("/s/{token}/{visit}/person", post(site_window::call))
        .route(COPIES, get(elsewhere::list))
        .route(
            "/copies/{stamp}/{object}",
            get(elsewhere::read)
                .delete(elsewhere::remove)
                // Read after the key is seen, and held to the size of a part.
                .put(elsewhere::write)
                .layer(DefaultBodyLimit::max(elsewhere::LARGEST_PART)),
        )
        .route(&format!("{EXPORT}/{{secret}}"), get(moving::download))
        .route(&format!("{MY_DATA}/{{secret}}"), get(own_data::download))
        .route(CARRIED, post(carrying::bring))
        .route(&format!("{CARRIED}/{{secret}}"), get(carrying::download))
        .route(relocating::HELLO, post(relocating::hello))
        .route(
            relocating::PARTS,
            put(relocating::part).layer(DefaultBodyLimit::max(relocating::PART)),
        )
        .route(relocating::DONE, post(relocating::done))
        .route(elsewhere::GREET, post(elsewhere::greet))
        .route(elsewhere::AGREE, post(elsewhere::agree))
        .route(elsewhere::HELD, post(elsewhere::holds))
        .route(elsewhere::ASK, post(elsewhere::ask))
        .route(elsewhere::TAKE, post(elsewhere::take))
        .route(elsewhere::TAKEN, post(elsewhere::taken))
        .route(oauth::GO, get(oauth::go))
        .route(RETURN_PATH, get(oauth::returned))
        .route(CLIENT_PATH, get(oauth::client))
        // Where OpenRouter sends the browser back: the word in the address is the proof.
        .route("/oauth/openrouter/{state}", get(oauth::openrouter))
        .fallback(files::file)
        .layer(middleware::from_fn_with_state(Arc::clone(&app), guard))
        .with_state(app)
}

async fn guard(State(app): State<Arc<App>>, mut request: Request, next: Next) -> Response {
    let door = request.extensions().get::<Door>().copied();
    let at = app.access.place(request.headers(), door);
    let policy = at
        .as_ref()
        .and_then(|at| app.policies.iter().find(|(known, _)| *known == at.origin))
        .map_or(
            HeaderValue::from_static(CONTENT_SECURITY_POLICY),
            |(_, policy)| policy.clone(),
        );
    let policy = match app.loads_outside.load(Ordering::Relaxed) {
        true => with_pictures(policy),
        false => policy,
    };
    let mut response = match admit(&app, &mut request, at).await {
        Ok(()) => next.run(request).await,
        Err(refusal) => refusal,
    };
    let headers = response.headers_mut();
    // A file of the person has a stricter one of its own.
    headers
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(policy);
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-cache"));
    if matches!(door, Some(Door::Encrypted | Door::Anywhere)) {
        headers.insert(header::STRICT_TRANSPORT_SECURITY, KEEP_ENCRYPTED);
    }
    if door == Some(Door::Anywhere) {
        headers.insert(
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        );
    }
    response
}

/// The policy of a page that loads pictures from the web without a touch.
fn with_pictures(policy: HeaderValue) -> HeaderValue {
    let wider = policy
        .to_str()
        .ok()
        .map(|policy| policy.replace("img-src 'self'", "img-src 'self' https:"));
    wider
        .and_then(|wider| HeaderValue::from_str(&wider).ok())
        .unwrap_or(policy)
}

/// The page and its files are for anyone on this machine; the socket and the files of the person
/// are only for who entered; a routine is called, and a calendar subscribed to, with its own secret.
async fn admit(app: &App, request: &mut Request, at: Option<Place>) -> Result<(), Response> {
    let refuse = |status: StatusCode, why: &'static str| Err((status, why).into_response());
    let path = request.uri().path();
    let posting = *request.method() == Method::POST;
    let entering = path == SESSION && posting;
    // An app says who it is by its ticket, and sends no `Origin` as pages do. A page of another
    // site cannot send the type the handler asks for without being asked about first.
    let arriving = path == ENTER && posting;
    let updating = path == updating::PATH && posting;
    let in_pieces = path
        .strip_prefix(UPLOADS)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let changing = posting || matches!(*request.method(), Method::PUT | Method::DELETE);
    let uploading = (([
        FILES,
        DOCUMENTS,
        SKILL_FILES,
        HEAR,
        BACKGROUND,
        MAIL_FILES,
        CARRIED,
    ]
    .contains(&path)
        || path.starts_with(NOTING))
        && posting)
        || (in_pieces && changing);
    let reading = matches!(*request.method(), Method::GET | Method::HEAD);
    // A call and what WhatsApp sends come from an outside service, and a subscription from a
    // calendar of a phone, with no cookie and by whatever name they know the server. Each proves
    // itself with a secret.
    let under = |route: &str| {
        path.strip_prefix(route)
            .is_some_and(|rest| rest.starts_with('/'))
    };
    // So does whoever has the link of a page, whose routes look at no cookie.
    if (posting && under(CALL))
        || (reading && under(FEED))
        || (path == WHATSAPP && (posting || reading))
        || under(PUBLIC)
        || ((posting || reading) && under(FORMS))
        // And whoever a site shows the window of a bot to, who proves nothing and may do nothing.
        || ((posting || reading) && under(WINDOWS))
        || (posting && path == APPS)
        || path == COPIES
        || under(COPIES)
        // Another computer of the account, which proves itself with a pass of the service and
        // then with what that gave it.
        || (posting
            && [
                relocating::HELLO,
                relocating::DONE,
                elsewhere::GREET,
                elsewhere::AGREE,
                elsewhere::HELD,
                elsewhere::ASK,
                elsewhere::TAKE,
                elsewhere::TAKEN,
            ]
            .contains(&path))
        || (*request.method() == Method::PUT && path == relocating::PARTS)
    {
        return Ok(());
    }
    if !(entering || arriving || uploading || updating || reading) {
        return refuse(StatusCode::METHOD_NOT_ALLOWED, "Only reading is allowed.");
    }
    // What changes or follows something must come from the page of the server.
    let socket = path == LIVE || path.starts_with(TERMINAL) || path.starts_with(BROWSER);
    let from_page_only = socket || entering || uploading || updating;
    // Leaving for the sign-in of a connector is only for who entered. Coming back shows what only
    // that browser has, which is judged where it is read: the session is not sent from another site.
    let private = socket
        || updating
        || path.starts_with(updating::APP)
        || path.starts_with(FILES)
        || path.starts_with(DOCUMENTS)
        || path == MAIL_FILES
        || path == MAIL_ORIGINAL
        || path.starts_with(CONNECTORS)
        || path == SKILL_FILES
        || path.starts_with(TRANSCRIPTS)
        || in_pieces
        || path.starts_with(APPROVALS)
        || path == HEAR
        || path == BACKGROUND
        || path.starts_with(FACES)
        || path.starts_with(NOTING)
        || path.starts_with(SPEAK)
        || path.starts_with(LISTEN)
        || path.starts_with(EXPORT)
        || path.starts_with(CARRIED)
        || path.starts_with(MY_DATA)
        || path == oauth::GO
        || path.starts_with(form_page::PREVIEW);
    let headers = request.headers();
    let Some(at) = at else {
        return refuse(StatusCode::FORBIDDEN, "Unknown host.");
    };
    // The extension shows its key on the socket, not a cookie, and no page of the web can say it
    // is one.
    if path == EXTENSION {
        let from_extension = headers
            .get(header::ORIGIN)
            .and_then(|origin| origin.to_str().ok())
            .is_some_and(|origin| origin.starts_with("chrome-extension://"));
        return match from_extension {
            true => Ok(()),
            false => refuse(StatusCode::FORBIDDEN, "Unknown origin."),
        };
    }
    // Browsers send cookies to sockets opened by any page, but always say which page it was.
    let from_page = headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin == at.origin.as_str());
    // The computers of other people are under the same domain, which browsers take for the same
    // site: their pages may not reach what is private here, not even to show it.
    let from_beside = at.anywhere
        && headers
            .get("sec-fetch-site")
            .is_some_and(|site| site == "same-site" || site == "cross-site");
    if private && from_beside {
        return refuse(StatusCode::FORBIDDEN, "Unknown origin.");
    }
    if private {
        let who = access::who(app, headers, &at)
            .await
            .map_err(|error| entry::failed(&error))?;
        let Some(who) = who else {
            return Err(entry::CLOSED.into_response());
        };
        // A guest and whoever visits have the live connection alone, which holds the one to their
        // group and the other to what reads nothing. The app of a guest is theirs to update: it
        // is the same for everybody and says nothing of anyone.
        let narrow = matches!(who.role, Role::Guest | Role::Visitor);
        let open_to_narrow =
            path == LIVE || who.role == Role::Guest && path.starts_with(updating::APP);
        if narrow && !open_to_narrow || !narrow && who.role < least(path, uploading) {
            return refuse(StatusCode::FORBIDDEN, "Your role does not reach this.");
        }
        request.extensions_mut().insert(who);
    }
    if from_page_only && !from_page {
        return refuse(StatusCode::FORBIDDEN, "Unknown origin.");
    }
    request.extensions_mut().insert(at);
    Ok(())
}

/// The least role each private route takes, as `roles` does for the commands.
fn least(path: &str, uploading: bool) -> Role {
    if path.starts_with(TERMINAL)
        || path.starts_with(EXPORT)
        || path.starts_with(CARRIED)
        || path == oauth::GO
        || path == updating::PATH
    {
        // As `updateProgram` asks on the socket.
        Role::Owner
    // Their own photo is theirs who only reads too.
    } else if uploading && path != BACKGROUND
        || shows_a_page(path)
        || path.starts_with(form_page::PREVIEW)
    {
        Role::Member
    } else {
        Role::Viewer
    }
}

/// The browser of a conversation and the picture of the page of a request: who only looks neither
/// opens nor receives them.
fn shows_a_page(path: &str) -> bool {
    path.starts_with(BROWSER) || path.starts_with("/approvals/") && path.ends_with("/picture")
}

async fn live(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Extension(at): Extension<Place>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let me = (!who.person.is_owner()).then_some(Me {
        id: &who.person,
        // The screen shows whoever visits what it shows whoever only reads.
        role: match who.role {
            Role::Visitor => Role::Viewer,
            role => role,
        },
    });
    // An app too new to speak with this server says by name which one is to be updated. Whoever
    // visits is not told.
    let name = match who.role {
        Role::Visitor => None,
        _ => {
            let called = app.server_name().await.ok().flatten();
            called.or_else(|| app.anywhere.greeting().map(|(name, _)| name))
        }
    };
    let welcome = frame(&Notice::Welcome {
        run: &app.run,
        version: env!("CARGO_PKG_VERSION"),
        numbers: contract::NUMBERS,
        name: name.as_deref(),
        me,
    });
    let Some((tab, inbox)) = app.hub.join(welcome, who.clone()) else {
        return (StatusCode::SERVICE_UNAVAILABLE, "Too many tabs are open.").into_response();
    };
    let tracked = app.tasks.token();
    upgrade
        .max_message_size(LARGEST_FRAME)
        .max_frame_size(LARGEST_FRAME)
        .on_upgrade(move |socket| async move {
            connection::serve(app, socket, tab, inbox, who, at).await;
            drop(tracked);
        })
}

async fn terminal(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Some(terminal) = app.terminals.find(&who.browser, &id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let ping_every = app.ping_every;
    let tracked = app.tasks.token();
    upgrade
        .max_message_size(LARGEST_TYPED)
        .max_frame_size(LARGEST_TYPED)
        .on_upgrade(move |socket| async move {
            terminal::socket::serve(socket, terminal, ping_every).await;
            drop(tracked);
        })
}

async fn browser_of(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(conversation): Path<ConversationId>,
    upgrade: WebSocketUpgrade,
) -> Response {
    if app.core.reach(&who.person, &conversation).await.is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(viewer) = app
        .core
        .watch_browser(conversation.clone(), &who.person)
        .await
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let tracked = app.tasks.token();
    upgrade
        .max_message_size(LARGEST_FRAME)
        .max_frame_size(LARGEST_FRAME)
        .on_upgrade(move |socket| async move {
            browsing::serve(app, socket, viewer, conversation, who).await;
            drop(tracked);
        })
}
