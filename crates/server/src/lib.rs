//! Puts the team behind HTTP and a WebSocket.

mod access;
mod account_entry;
mod alone;
mod anywhere;
mod apart;
mod apps;
mod attachments;
mod awake;
mod backgrounds;
mod backups;
mod browsing;
mod bundle;
mod by_the_clock;
mod calls;
mod cards;
mod care;
mod carrying;
mod checkup;
mod connection;
mod contract;
mod desk;
mod downloads;
mod elsewhere;
mod entry;
mod errors;
mod extension;
mod faces;
mod figures;
mod files;
mod fixing;
mod flow_forms;
mod folders;
mod form_page;
mod general;
mod going_back;
mod group;
mod happened;
mod health;
mod help;
mod home;
mod house;
mod http;
mod https;
mod hub;
mod inside;
mod kept;
mod links;
mod listed;
mod listeners;
mod live_pages;
mod lockout;
mod mail;
mod maker;
mod meetings;
mod moving;
mod named;
mod noting;
mod numbers;
mod oauth;
mod own_data;
mod people;
mod places;
mod prepared;
mod preview;
mod programs;
mod public;
mod pulse;
mod record;
mod relocating;
mod removal;
mod reports_out;
mod roles;
mod server_name;
mod session;
mod settings;
mod setup;
mod shelf;
mod site_window;
mod space;
mod talking;
mod team_care;
mod terminal;
mod ties;
mod tools;
mod updating;
mod usage_map;
mod veil;
mod visits;
mod voice;
mod wire;
mod workspace;

use std::{
    env,
    future::Future,
    net::{IpAddr, SocketAddr},
    path::{self, Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use anarchy_core::{
    AccountFolders, CentralEntry, Core, Included, Limit, Settings, Vault, WhyOut, files_in, now,
};
use anarchy_platform::{files::create_private_folder, program, relayed};
use anarchy_store::{PersonId, Store};
use anyhow::{Context, Result, anyhow, ensure};
use axum::{
    Extension,
    http::{HeaderValue, Uri},
    serve::{ListenerExt, TapIo},
};
use tokio::{
    net::TcpListener,
    sync::Mutex,
    task::JoinHandle,
    time::{sleep, timeout},
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use zeroize::Zeroizing;

use crate::elsewhere::carried::{self, Shut};

pub use anarchy_core::Programs;
pub use anywhere::{AnywhereSetting, Setup, TestService, lending::Lent, set_up};
pub use apart::run_apart;
pub use awake::{Awake, LOOK_EVERY};
pub use elsewhere::CopyFrom;
pub use figures::Figures;
pub use fixing::{Outside, look_outside};
pub use health::check;
pub use https::{CertificateSource, Https};
pub use links::{code, link};
pub use moving::{Carried, Plan, PlanFolder};
pub use numbers::use_numbers;
pub use removal::{Left, Uninstall, finish_removal, installer_run};
pub use reports_out::ReportsSetting;
pub use setup::{Autostart, INTERNET};
pub use updating::{
    Alive, GuardPace, IMAGE_PROGRAM, fetch_update, guard, guard_if_watching, hand_over,
    hand_to_kept, running_since,
};
pub use usage_map::UsageMapSetting;
pub use visits::{end_visits, visit_link};

use access::{Access, Door};
use anywhere::Anywhere;
use backups::Backups;
use files::Screen;
use home::Home;
use hub::Hub;
use moving::{Moving, Source};
use preview::Preview;
use terminal::Terminals;

pub const PING_EVERY: Duration = Duration::from_secs(20);
const DATABASE: &str = "anarchy.db";
const VAULT_KEY: &str = "vault.key";
/// Where Codex keeps its own things, apart from the person's.
const BACKUPS: &str = "backups";
/// What each turn may need of the memory of the machine, to say how many run together.
const MEMORY_PER_TURN: u64 = 2 * 1024 * 1024 * 1024;
/// How long the connections have to end when the server stops.
const GOODBYE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
pub struct Config {
    /// 0 picks a free one.
    pub port: u16,
    /// Who can reach the port: this machine only, unless there is something in front of the server.
    pub listen: IpAddr,
    /// Where people reach the server when it is not by this machine, like `https://team.example.com`.
    pub address: Option<String>,
    /// The port of the preview. The one after the server's when absent, or a free one when that
    /// is 0 too.
    pub preview_port: Option<u16>,
    /// Where people reach the preview when the server has an `address`. Without it, the preview
    /// is then off.
    pub preview_address: Option<String>,
    /// The shell of the terminals.
    pub shell: PathBuf,
    /// The `find` that lists what listens. It runs as whoever the apps being made run as.
    pub find: PathBuf,
    /// Where the database, the vault key and the backups are kept.
    pub data: PathBuf,
    /// Where the attached files are kept, when not inside `data`. Whoever may read its parent
    /// may read them.
    pub files: Option<PathBuf>,
    /// The folder the agents work in, the first one shown.
    pub project: PathBuf,
    /// The folder of the assistant of the person, when not inside `data`.
    pub assistant: Option<PathBuf>,
    /// Shown and typed as `~`.
    pub home: Option<PathBuf>,
    /// The built files of the screen. Those inside the program when absent.
    pub web: Option<PathBuf>,
    pub programs: Programs,
    /// Where the accounts added by the person keep their things, when the tools run as another
    /// user, who then makes that folder. Inside `data` when absent.
    pub accounts: Option<PathBuf>,
    /// What the command shown for signing an account in begins with, when the person cannot just
    /// run the tool.
    pub sign_in_with: Option<String>,
    /// The tools work with API keys alone, and signing in to them is not offered.
    pub keys_only: bool,
    /// The AI account the server is started with.
    pub included_ai: Option<IncludedAi>,
    /// Where the other tools are installed, instead of inside the data folder.
    pub tools: Option<PathBuf>,
    /// Starts the other tools as the user of the agents.
    pub tool_runner: Option<PathBuf>,
    /// The program that carries our tools to the other ones, which is this one.
    pub tool_bridge: Option<PathBuf>,
    /// See [`anarchy_core::Settings::search_tools`].
    pub search_tools: bool,
    /// How often an open tab is asked for a sign of life. [`PING_EVERY`] unless testing.
    pub ping_every: Duration,
    /// Another address of the Telegram bot API, to test with.
    pub telegram_api: Option<String>,
    /// Another address of the WhatsApp Cloud API, to test with.
    pub whatsapp_api: Option<String>,
    /// Another address of the Slack API, to test with.
    pub slack_api: Option<String>,
    /// Another address of the Discord API, to test with.
    pub discord_api: Option<String>,
    /// Other places of Google, to test with.
    pub google: Option<anarchy_core::GooglePlaces>,
    /// Where the programs of the password vaults are, instead of `PATH`, to test with.
    pub vault_programs: Option<PathBuf>,
    /// Where the e-mail and calendar servers of any address are said to be, to test with.
    pub found_servers: Option<PathBuf>,
    /// An origin taken for a push service besides those of the browsers, and for the address
    /// that waits for signs of life besides those of the web, to test with.
    pub push_service: Option<String>,
    /// The Chromium agents are given. Without one, none of them has a browser.
    pub browser: Option<PathBuf>,
    /// Where one is downloaded from when there is none. `None` downloads nothing.
    pub browser_releases: Option<String>,
    /// Where the profiles of the browser are kept, when not inside `data`.
    pub browser_data: Option<PathBuf>,
    /// Off only inside a container.
    pub browser_sandbox: bool,
    /// The program that hears and speaks. Without one, nothing is offered to talk with.
    pub voice: Option<PathBuf>,
    pub updates: Updates,
    /// HTTPS by the program itself, for one name. Its origin is then the `address`.
    pub https: Option<Https>,
    /// The program as it starts with the computer, where it may be made to.
    pub autostart: Option<Autostart>,
    /// How the computer is kept from sleeping. `None` where it is not for the program to hold.
    pub awake: Option<Awake>,
    /// Saying once a day that the server exists.
    pub usage_map: UsageMapSetting,
    /// Sending on to who makes the program what people report.
    pub reports: ReportsSetting,
    /// Another place of who makes the program, of this machine, to test with.
    pub maker: Option<String>,
    /// Reaching this computer from anywhere with an account.
    pub anywhere: AnywhereSetting,
    /// What is reached to tell whether there is internet.
    pub internet: Vec<String>,
    /// How this server is taken off the machine, when its owner asks on the screen.
    pub uninstall: Uninstall,
}

/// Where the AI account that comes with the server answers, and the file with its token.
#[derive(Debug, Clone)]
pub struct IncludedAi {
    pub address: String,
    pub token_file: PathBuf,
}

/// How the program changes itself.
#[derive(Debug, Clone, Default)]
pub struct Updates {
    /// The file of this program. The one that runs when absent.
    pub program: Option<PathBuf>,
    /// Another place of the releases, of this machine, to test with.
    pub releases: Option<String>,
    /// The public keys that sign those, in the place of the ones the program carries.
    pub keys: Option<String>,
    /// The same for the list of the store.
    pub list_keys: Option<String>,
    /// Inside a container whose program is changed only with its image.
    pub contained: bool,
    /// The program belongs to whoever installed it on the server, and this one may not write it.
    pub managed: bool,
    /// Where the system answers, on a server where it changes the program when asked.
    pub updater: Option<PathBuf>,
    /// Inside a container that keeps a newer program in its data.
    pub in_volume: bool,
    /// A package of the system installed the program, and is what writes over it.
    pub packaged: Option<Packaged>,
    /// How long those who are there are warned before it starts again. Two minutes when not said.
    pub warning: Option<Duration>,
}

/// How a newer version gets to a program that a package of the system installed: its package is
/// downloaded, checked, and given to the installer of the system, which asks the person.
#[derive(Debug, Clone)]
pub struct Packaged {
    /// `deb` or `rpm`.
    pub kind: &'static str,
    /// Where the package is left for the installer of the system, which may not read the data.
    pub downloads: Option<PathBuf>,
    /// What opens it, in the place of the system's own. To test with.
    pub opener: Option<PathBuf>,
}

/// What the parts of a running server share.
pub(crate) struct App {
    core: Core,
    hub: Arc<Hub>,
    access: Access,
    backups: Backups,
    copies: elsewhere::Copies,
    moving: Moving,
    /// The one address that downloads what is a person's.
    own_data: downloads::Once<PersonId>,
    carrying: carrying::Carrying,
    /// Where the links made beside the server wait.
    links: PathBuf,
    calls: Limit,
    guesses: public::Guesses,
    downloads: public::Downloads,
    letterbox: form_page::Letterbox,
    visitors: site_window::Visitors,
    home: Home,
    screen: Screen,
    terminals: Arc<Terminals>,
    viewers: browsing::Viewers,
    preview: Arc<Preview>,
    find: PathBuf,
    /// What the page may do, for each address of the server that shows a preview.
    policies: Vec<(String, HeaderValue)>,
    /// Tells this run of the server from any other.
    run: String,
    /// Connections and what is done on their behalf.
    tasks: TaskTracker,
    stop: CancellationToken,
    /// Held while a workspace is read and handed over.
    showing: Mutex<workspace::Showing>,
    ping_every: Duration,
    /// Where the database is, and where a new version is made ready.
    data: PathBuf,
    program: updating::Program,
    usage_map: usage_map::UsageMap,
    reports_out: reports_out::ReportsOut,
    /// The one of the bots, when the machine has one.
    browser: Option<PathBuf>,
    autostart: Option<Autostart>,
    clock: by_the_clock::ByTheClock,
    awake: Option<awake::Keeper>,
    internet: Vec<String>,
    /// Inside a container.
    contained: bool,
    /// What its computer calls itself, when that means something.
    computer_name: Option<String>,
    /// Whether programs of this computer may be added.
    programs: programs::ProgramsPlace,
    /// Pictures from outside are loaded without a touch.
    loads_outside: AtomicBool,
    seen: general::Seen,
    /// Those of the HTTPS of the program, when it serves it.
    certificates: Option<Arc<https::Certificates>>,
    anywhere: Arc<Anywhere>,
    /// A move to another computer of the account, and what comes from one.
    relocating: relocating::Relocating,
    /// The folder the projects are in, absolute.
    projects: PathBuf,
    /// What runs a program as who the bots work as, on a server.
    runner: Option<PathBuf>,
    /// What takes room on the disk.
    folders: space::Folders,
    /// How going back to a moment went, when it was asked before this start.
    went: Option<going_back::Went>,
    /// What happened to the server, in marks of its own.
    history: happened::History,
    /// "Consertar", while it looks and after.
    fixing: std::sync::Mutex<fixing::Run>,
    alone: alone::Alone,
    removal: removal::Removal,
    visits: visits::Visits,
    pulse: pulse::Pulse,
    figures: Figures,
    /// See [`Config::push_service`].
    tested_origin: Option<String>,
}

impl App {
    /// Does something in the background, given up when the server stops.
    fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.tasks
            .spawn(self.stop.clone().run_until_cancelled_owned(work));
    }
}

/// A server that is listening. [`Server::shutdown`] stops it in order.
pub struct Server {
    app: Arc<App>,
    stop: CancellationToken,
    serving: JoinHandle<std::io::Result<()>>,
    background: Vec<JoinHandle<()>>,
    previewing: Option<JoinHandle<std::io::Result<()>>>,
    /// The ports of HTTPS.
    encrypting: Vec<JoinHandle<()>>,
    /// Tells whoever watches over a new version that this one is up.
    alive: Option<Alive>,
}

impl Server {
    /// # Errors
    ///
    /// Fails when the data folder, the database, the project or the port cannot be used.
    pub async fn start(config: Config) -> Result<Self> {
        let screen = Screen::new(config.web).context("this program has no screen: use --web")?;
        let address = given_address(config.address.as_deref(), config.https.as_ref())?;
        private_folder(&config.data)?;
        updating::settle(&config.data, &config.updates);
        // Before the database is opened, which going back puts another in the place of.
        let went = going_back::at_start(
            &config.data,
            &kept_in(&config.data, config.files.as_deref()),
        );
        let resume_moved = relocating::at_start(&config.data, went);
        let projects = path::absolute(&config.project).context("the project has no path")?;
        // Opened first: it also keeps a second server away from the same data.
        let store = Store::open(&config.data.join(DATABASE)).context("could not open the data")?;
        // Only now too: the note is of the server that holds the data.
        let (pulse, fell) = pulse::Pulse::read(&config.data);
        // Only now: what another server is making is its own.
        moving::clear_left_over(&config.data).context("could not clear the data")?;
        let listener = listeners::listen(SocketAddr::new(config.listen, config.port))
            .with_context(|| format!("could not listen on port {}", config.port))?;
        let listening = listener.local_addr()?;
        let port = listening.port();
        let preview_address = preview_address(address.as_deref(), config.preview_address)?;
        // With an address of the web, the preview needs one of its own, or stays off.
        let previewed = address.is_none() || preview_address.is_some();
        let previews = if previewed {
            bind_preview(config.listen, config.preview_port, config.port, port).await?
        } else {
            None
        };
        let ports = match &config.https {
            Some(https) => Some(
                https::bind(https)
                    .with_context(|| format!("could not listen on port {}", https.port))?,
            ),
            None => None,
        };
        // Absolute, because the tools run from other folders.
        let data = path::absolute(&config.data)?;
        let contained = config.updates.contained || config.updates.in_volume;
        let anywhere = Arc::new(Anywhere::new(&config.anywhere, &data)?);
        let name = anywhere.name().map(|name| format!("https://{name}"));
        let closed_hosts = [&address, &preview_address, &name]
            .into_iter()
            .flatten()
            .filter_map(|address| Some(address.parse::<Uri>().ok()?.host()?.to_owned()))
            // Where devices of the same network reach it straight.
            .chain(house::address().map(|at| at.to_string()))
            .collect();
        let access = Access::new(port, address, ports.is_some(), data.join(links::FOLDER))?;
        let mut settings = Settings::new(config.programs, data.clone(), turns_at_once());
        if let Some(api) = config.telegram_api {
            settings.telegram_api = api;
        }
        if let Some(api) = config.whatsapp_api {
            settings.whatsapp_api = api;
        }
        if let Some(api) = config.slack_api {
            settings.slack_api = api;
        }
        if let Some(api) = config.discord_api {
            settings.discord_api = api;
        }
        if let Some(places) = config.google {
            settings.google = places;
        }
        settings.vault_programs = config.vault_programs;
        settings.found_servers = config.found_servers;
        settings.push_service.clone_from(&config.push_service);
        // In the tests, the same imitation stands for another system told of what ends and for an
        // AI of this machine.
        if let Some(origin) = &config.push_service {
            settings.watched_origin = Some(origin.clone());
            settings.local_ai = vec![("Ollama".to_owned(), format!("{origin}/local-ai/v1"))];
        }
        settings.address = access.is_public().then(|| access.address().to_owned());
        if let Some(files) = config.files {
            settings.files = files;
        }
        if let Some(assistant) = config.assistant {
            settings.assistant = assistant;
        }
        if let Some(path) = config.accounts {
            // Where the bots have an account of their own on Windows, what they keep is beside
            // the accounts the person added, and the server looks at their processes through them.
            if config.tool_runner.as_deref().is_some_and(relayed)
                && let Some(home) = path.parent()
            {
                settings.codex_home = home.join(".codex");
                settings.claude_home = Some(home.join(".claude"));
                anarchy_engine::look_through(config.find.clone());
            }
            settings.accounts = AccountFolders { path, owned: false };
        }
        settings.sign_in_with = config.sign_in_with;
        if let Some(tools) = config.tools {
            settings.tools = tools;
        }
        // A server that keeps the agents apart, or is reached from the web, is not the person's
        // computer.
        let programs = programs::ProgramsPlace::of_the_server(
            contained,
            config.tool_runner.is_some() || access.is_public(),
        );
        settings.programs_here = programs == programs::ProgramsPlace::Here;
        let runner = config.tool_runner.clone();
        settings.tool_runner = config.tool_runner;
        settings.tool_bridge = config.tool_bridge;
        settings.keys_only = config.keys_only;
        settings.included = config
            .included_ai
            .map(|ai| Included::read(&ai.address, &ai.token_file))
            .transpose()
            .context("the included AI cannot be used")?;
        settings.search_tools = config.search_tools;
        settings.public_only = access.is_public();
        // Only a build for tests takes every service of the store for one of this machine.
        if cfg!(debug_assertions)
            && let Ok(address) = env::var("ANARCHY_TEST_SERVICES")
        {
            settings.store_address = Some(address);
        }
        if let Some(profiles) = config.browser_data {
            settings.browsing.profiles = profiles;
        }
        let own = [
            Some(data.clone()),
            Some(settings.files.clone()),
            Some(settings.accounts.path.clone()),
            Some(settings.tools.clone()),
            Some(settings.browsing.profiles.clone()),
        ];
        let moving = Source {
            database: data.join(DATABASE),
            files: settings.files.clone(),
            own: own.into_iter().flatten().collect(),
            home: config.home.clone(),
            added: Vec::new(),
            root: None,
        };
        let attachments = settings.files.clone();
        let folders = space::Folders {
            data: data.clone(),
            files: vec![settings.files.clone(), data.join("documents")],
            backups: data.join(BACKUPS),
            voice: data.join("voice"),
            profiles: settings.browsing.profiles.clone(),
        };
        settings.voice = config.voice;
        let browser = config.browser.clone();
        settings.browsing.program = config.browser;
        settings.browsing.releases = config.browser_releases;
        settings.browsing.sandbox = config.browser_sandbox;
        settings.browsing.find.clone_from(&config.find);
        let mut own_ports: Vec<u16> = [Some(port), bound_to(previews.as_ref())?]
            .into_iter()
            .flatten()
            .collect();
        own_ports.extend(ports.iter().flat_map(https::Ports::numbers));
        own_ports.extend(anywhere.ports());
        settings.browsing.own_ports.clone_from(&own_ports);
        settings.browsing.closed_hosts = closed_hosts;
        let central = anywhere
            .exists()
            .then(|| anywhere::Central::new(Arc::clone(&anywhere)));
        settings.central = central
            .clone()
            .map(|central| central as Arc<dyn CentralEntry>);
        let vault = Vault::open(&config.data.join(VAULT_KEY))
            .context("could not open the key of the vault")?;
        let (core, events) = Core::start_watched(store, settings, Some(vault)).await?;
        first_project(&core, &config.project).await?;
        let loads_outside = AtomicBool::new(!core.pace().await?.outside_on_touch);
        let program = updating::Program::new(
            config.updates,
            data.join(updating::FOLDER),
            attachments.clone(),
        )?;
        program.restore_store_list(&core);
        let maker = config.maker.as_deref();
        let mut usage_map = usage_map::UsageMap::new(maker, &config.usage_map, contained)?;
        let reports_out = reports_out::ReportsOut::new(&config.reports, maker, contained)?;
        // Nothing is kept to be sent later.
        if !reports_out.on() {
            core.forget_reports_out().await?;
        }
        let first_start = core.usage_map_start(now(), config.usage_map.off).await?;
        if first_start && usage_map.exists() && core.usage_map().await?.on {
            usage_map.notice = Some(usage_map::notice());
        }

        let preview_port = bound_to(previews.as_ref())?;
        let pairs = preview_port.map_or_else(Vec::new, |preview_port| {
            preview_pairs(access.origins(), preview_address, preview_port)
        });
        let preview = Arc::new(Preview::new(pairs, own_ports, core.server_id()));
        let figures = Figures::default();
        figures.turn(core.figures_key().await?.is_some());
        let choice = core.terminal_choice().await?;
        let on = choice.unwrap_or(!access.is_public());
        let terminals = Terminals::new(config.shell, on, choice == Some(true));

        let hub = Hub::new();
        let stop = CancellationToken::new();
        // Before anything is served, so that files that cannot be used stop the start.
        let certificate = config
            .https
            .as_ref()
            .map(|https| https::current(https, data.join(https::FOLDER), stop.clone()))
            .transpose()?;
        let (certificates, renewing) = certificate.unzip();
        let changes = hub.changes();
        let following = tokio::spawn({
            let (hub, stop) = (Arc::clone(&hub), stop.clone());
            async move { hub.follow(events, stop).await }
        });
        let app = Arc::new(App {
            core,
            hub,
            policies: http::policies(access.origins(), &preview),
            terminals,
            viewers: browsing::Viewers::default(),
            preview,
            find: config.find,
            access,
            // Absolute, because it is shown to whoever restores from another folder.
            backups: Backups::new(data.join(BACKUPS)),
            copies: elsewhere::Copies::new(&data),
            moving: Moving::new(moving),
            own_data: downloads::Once::default(),
            carrying: carrying::Carrying::default(),
            visits: visits::Visits::new(&data),
            history: happened::History::new(&data),
            fixing: std::sync::Mutex::default(),
            alone: alone::Alone::default(),
            removal: removal::Removal::new(config.uninstall, attachments.clone()),
            links: data.join(links::FOLDER),
            calls: Limit::new(calls::CALLS_A_MINUTE),
            guesses: public::Guesses::default(),
            downloads: public::downloads(),
            letterbox: form_page::Letterbox::default(),
            visitors: site_window::Visitors::default(),
            home: Home::new(config.home),
            screen,
            run: uuid::Uuid::new_v4().simple().to_string(),
            tasks: TaskTracker::new(),
            stop: stop.clone(),
            showing: Mutex::default(),
            ping_every: config.ping_every,
            relocating: relocating::Relocating::new(&data),
            data,
            program,
            usage_map,
            reports_out,
            loads_outside,
            seen: general::Seen::default(),
            certificates,
            anywhere,
            projects,
            runner,
            folders,
            went,
            pulse,
            figures,
            tested_origin: config.push_service,
            browser,
            autostart: config.autostart,
            clock: by_the_clock::ByTheClock::default(),
            awake: config.awake.map(awake::Keeper::new),
            internet: config.internet,
            contained,
            computer_name: server_name::of_computer(contained),
            programs,
        });
        anarchy_platform::env::also_look_in(app.core.extras_folder());
        app.core
            .set_house(Arc::new(cards::ServerHouse(Arc::downgrade(&app))));
        let keeping = tokio::spawn(workspace::keep_current(
            Arc::clone(&app),
            changes,
            stop.clone(),
        ));
        let learning = Arc::clone(&app);
        app.spawn(async move { learning.core.keep_models_current().await });
        // Not given up halfway when the server stops: it ends by itself once between copies.
        app.tasks
            .spawn(backups::daily(Arc::clone(&app), stop.clone()));
        app.spawn(updating::by_itself(Arc::clone(&app), stop.clone()));
        app.spawn(updating::watch_replaced(Arc::clone(&app), stop.clone()));
        app.spawn(updating::prove_by_time(app.data.clone(), stop.clone()));
        if app.reports_out.on() {
            app.spawn(reports_out::keep_sending(Arc::clone(&app), stop.clone()));
        }
        app.spawn(care::watch(Arc::clone(&app), stop.clone()));
        app.core.go_by_homes(anywhere::through(&app));
        app.spawn(awake::keep(Arc::clone(&app)));
        if app.autostart.is_some() {
            app.spawn(by_the_clock::tell(Arc::clone(&app), stop.clone()));
        }
        app.spawn(visits::watch(Arc::clone(&app)));
        app.spawn(own_data::watch(Arc::clone(&app)));
        app.spawn(elsewhere::follow(Arc::clone(&app)));
        app.spawn(pulse::beat(Arc::clone(&app), stop.clone()));
        if app.anywhere.exists() {
            // Not given up halfway: it says goodbye by itself when the server stops.
            app.tasks
                .spawn(anywhere::run(Arc::clone(&app), stop.clone()));
        }
        if let Some(central) = central {
            app.spawn(anywhere::keep_entry(
                Arc::clone(&app),
                central,
                stop.clone(),
            ));
        }
        // What was paused to move is working again where it arrived.
        if resume_moved {
            app.core
                .resume_all()
                .await
                .context("could not go on after the move")?;
        }
        relocating::resume(&app);

        let previewing = previews.map(|listener| {
            let router = preview::router(Arc::clone(&app.preview));
            let serving = axum::serve(prompt_listener(listener), router)
                .with_graceful_shutdown(stop.clone().cancelled_owned());
            tokio::spawn(async move { serving.await })
        });
        let listener = prompt_listener(listener);
        let router = http::router(Arc::clone(&app));
        let mut background = vec![following, keeping];
        background.extend(renewing.map(tokio::spawn));
        let encrypting = match (ports, &app.certificates) {
            (Some(ports), Some(certificates)) => {
                let router = router.clone().layer(Extension(Door::Encrypted));
                ports.serve(router, certificates, &stop)
            }
            _ => Vec::new(),
        };
        let serving = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(stop.clone().cancelled_owned());
        let serving = tokio::spawn(async move { serving.await });
        let alive = match Alive::begin(&app.data, listening) {
            Ok(alive) => Some(alive),
            Err(error) => {
                tracing::warn!(%error, "a new version would not be watched over");
                None
            }
        };
        // Only a server that got this far has something to fall from.
        app.pulse.beat();
        for what in [
            app.went.map(going_back::Went::mark),
            app.pulse.came_back.clone(),
        ]
        .into_iter()
        .flatten()
        {
            app.history.note(what);
        }
        if let Some(fall) = fell {
            let why = match app.pulse.came_back {
                Some(happened::What::Out { why, .. }) => why,
                _ => WhyOut::Stopped,
            };
            app.core.came_back(fall.from, fall.to, why);
        }
        Ok(Self {
            app,
            stop,
            serving,
            background,
            previewing,
            encrypting,
            alive,
        })
    }

    /// What a terminal is told of the usage map, at the first start of a server that is on it.
    #[must_use]
    pub fn usage_map_notice(&self) -> Option<[&'static str; 2]> {
        self.app.usage_map.notice
    }

    /// The code that can be typed to enter.
    #[must_use]
    pub fn code(&self) -> String {
        self.app.access.code()
    }

    /// What the browsers go out by another computer of the account with, for the tests to
    /// measure it.
    #[doc(hidden)]
    #[must_use]
    pub fn through(&self) -> anarchy_browser::Through {
        anywhere::through(&self.app)
    }

    /// What to open in the browser.
    #[must_use]
    pub fn link(&self) -> String {
        self.app.access.link()
    }

    /// Ends once the person, or a new version, asks for the server to be started again.
    pub fn restart_asked(&self) -> impl Future<Output = ()> + 'static {
        self.app.program.restart.clone().cancelled_owned()
    }

    /// Ends once the person asks to stop it all from its page.
    pub fn quit_asked(&self) -> impl Future<Output = ()> + 'static {
        self.app.clock.quit_asked()
    }

    /// Tells the open tabs to close, cuts the running turns and closes the database.
    pub async fn shutdown(mut self) {
        // Its ending from here on is asked for, and no fall.
        if let Some(alive) = &self.alive {
            alive.goodbye();
        }
        self.app.hub.close();
        self.app.tasks.close();
        self.stop.cancel();
        self.app.preview.shutdown();
        self.app.terminals.shutdown().await;
        let ended = async {
            let _ = (&mut self.serving).await;
            if let Some(previewing) = &mut self.previewing {
                let _ = previewing.await;
            }
            for port in &mut self.encrypting {
                let _ = port.await;
            }
            self.app.tasks.wait().await;
        };
        if timeout(GOODBYE, ended).await.is_err() {
            tracing::warn!("some connections did not end in time");
            self.serving.abort();
            if let Some(previewing) = &self.previewing {
                previewing.abort();
            }
            // With them, what they were serving.
            for port in &self.encrypting {
                port.abort();
            }
        }
        for task in self.background {
            // Failing means it panicked, and then it holds nothing anymore.
            let _ = task.await;
        }
        // A connection that just ended may still be letting go of the server, and only the last to
        // hold it closes the data: left open, what starts in its place cannot open it.
        let alone = async {
            while Arc::strong_count(&self.app) > 1 {
                sleep(Duration::from_millis(5)).await;
            }
        };
        if timeout(GOODBYE, alone).await.is_err() {
            tracing::warn!("the data is still held, and is not closed");
        }
        let again = self.app.program.restart.is_cancelled();
        self.app.pulse.goodbye(again);
        if let Some(app) = Arc::into_inner(self.app) {
            app.core.shutdown().await;
        }
    }
}

/// How many turns run together when the person picked no number: what the processor and the
/// memory can take.
fn turns_at_once() -> usize {
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let held = anarchy_platform::machine::memory()
        .and_then(|memory| usize::try_from(memory / MEMORY_PER_TURN).ok());
    held.map_or(cores, |held| held.min(cores)).clamp(2, 8)
}

/// Opens the data of `data` as the server would, to try a new version on a copy of it.
///
/// # Errors
///
/// Fails when this program cannot use it.
pub fn try_out(data: &Path) -> Result<()> {
    Screen::new(None).context("this program has no screen")?;
    Store::open(&data.join(DATABASE))
        .context("could not open the data")?
        .close();
    Ok(())
}

/// Without it, small frames wait for one another.
///
/// The type says it is a listener of TCP, which is what lets a request tell where it came from.
fn prompt_listener(
    listener: TcpListener,
) -> TapIo<TcpListener, impl FnMut(&mut tokio::net::TcpStream) + Send + 'static> {
    listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::warn!(%error, "could not turn off the delay of a connection");
        }
    })
}

fn bound_to(listener: Option<&TcpListener>) -> std::io::Result<Option<u16>> {
    listener
        .map(|listener| Ok(listener.local_addr()?.port()))
        .transpose()
}

/// Where people reach the server, as given by `--address` or by the name the program serves.
fn given_address(address: Option<&str>, https: Option<&Https>) -> Result<Option<String>> {
    let address = address.map(access::address).transpose()?;
    let Some(https) = https else {
        return Ok(address);
    };
    let origin = https.origin();
    ensure!(
        address.is_none_or(|address| address == origin),
        "--address says another address than --domain"
    );
    Ok(Some(origin))
}

/// The origin of the preview when the server has an address of the web.
fn preview_address(address: Option<&str>, preview: Option<String>) -> Result<Option<String>> {
    let Some(preview) = preview else {
        return Ok(None);
    };
    let preview = access::address(&preview)?;
    let address = address.context("--preview-address goes with --address")?;
    // The same origin would let the pages of the app act as the person at the server.
    ensure!(
        preview != address,
        "--preview-address has to be another address than --address"
    );
    ensure!(
        preview.starts_with("https:") || !address.starts_with("https:"),
        "--preview-address has to be https, like --address"
    );
    Ok(Some(preview))
}

/// The port of the preview. One asked for has to work; the usual one may be taken, and then
/// there is no preview.
async fn bind_preview(
    listen: IpAddr,
    asked: Option<u16>,
    server_asked: u16,
    server_port: u16,
) -> Result<Option<TcpListener>> {
    if let Some(port) = asked {
        let listener = TcpListener::bind((listen, port)).await;
        return Ok(Some(
            listener.with_context(|| format!("could not listen on port {port}"))?,
        ));
    }
    // A free port for the server asks for a free one here too.
    let after = if server_asked == 0 {
        Some(0)
    } else {
        server_port.checked_add(1)
    };
    let Some(port) = after else {
        return Ok(None);
    };
    Ok(TcpListener::bind((listen, port))
        .await
        .inspect_err(|error| tracing::warn!(%error, port, "no preview: its port is taken"))
        .ok())
}

/// Which preview goes with each address of the server: the same name with the other port on this
/// machine, and the address given for it from elsewhere.
fn preview_pairs<'a>(
    mut origins: impl Iterator<Item = &'a String>,
    address: Option<String>,
    port: u16,
) -> Vec<(String, String)> {
    let public = address.and_then(|preview| Some((origins.next()?.clone(), preview)));
    let here = origins.filter_map(|origin| {
        let (name, _) = origin.rsplit_once(':')?;
        Some((origin.clone(), format!("{name}:{port}")))
    });
    public.into_iter().chain(here).collect()
}

/// Puts a backup in the place of the database of `data`, keeping the current one aside, and
/// returns where. Its attachments go back to `files`, the folder inside `data` when not given.
/// The server has to be stopped.
///
/// # Errors
///
/// Fails, changing nothing, when a server is running or the file cannot be restored.
pub fn restore(data: &Path, files: Option<&Path>, file: &Path) -> Result<Option<PathBuf>> {
    private_folder(data)?;
    anarchy_store::restore(&data.join(DATABASE), &kept_in(data, files), file, now())
        .with_context(|| format!("could not restore {}", file.display()))
}

/// [`restore`] from the latest copy kept somewhere else, on a machine that may have nothing yet.
///
/// # Errors
///
/// Fails, changing nothing, when the copy cannot be fetched or opened, or cannot be restored.
pub async fn restore_elsewhere(
    data: &Path,
    files: Option<&Path>,
    from: &CopyFrom,
) -> Result<Option<PathBuf>> {
    private_folder(data)?;
    let (database, fetched) = elsewhere::bring(data, from)
        .await
        .context("could not bring the copy back")?;
    let restored = restore(data, files, &database);
    discard(&fetched);
    restored
}

/// [`restore`] from a copy taken out by the screen as well. `password` is asked only when the
/// file is locked with one.
///
/// # Errors
///
/// Fails, changing nothing, when the file stays shut or cannot be restored.
pub fn restore_taken_out(
    data: &Path,
    files: Option<&Path>,
    file: &Path,
    password: impl FnOnce() -> Result<Zeroizing<String>>,
) -> Result<Option<PathBuf>> {
    private_folder(data)?;
    // Apart from where a running server opens one.
    let folder = data.join("restoring-copy");
    discard(&folder);
    let unread = || format!("could not read {}", file.display());
    let opened = match carried::open(file, None, &folder).with_context(unread)? {
        Err(Shut::NeedsPassword) => {
            carried::open(file, Some(&password()?), &folder).with_context(unread)?
        }
        opened => opened,
    };
    let restored = match opened {
        Ok(database) => restore(data, files, &database),
        // Not one taken out: a backup as the server writes it.
        Err(Shut::NotACopy) => restore(data, files, file),
        Err(Shut::WrongPassword) => Err(anyhow!("wrong password for {}", file.display())),
        Err(_) => Err(anyhow!("{} is damaged or not whole", file.display())),
    };
    discard(&folder);
    restored
}

/// Removes a folder a copy was opened into, when it is there.
fn discard(folder: &Path) {
    if let Err(error) = std::fs::remove_dir_all(folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not remove what was opened");
    }
}

/// Makes a backup of the database of `data` at once, with a server running or not, where the
/// daily ones are.
///
/// # Errors
///
/// Fails when there is no database at `data`, or the backup cannot be written.
pub fn back_up(data: &Path, files: Option<&Path>) -> Result<()> {
    let database = data.join(DATABASE);
    ensure!(database.is_file(), "there is no data at {}", data.display());
    anarchy_store::back_up(&database, &kept_in(data, files), &data.join(BACKUPS), now())
        .context("could not back up")
}

/// Turns saying that the server of `data` exists on or off, or neither, with it running or not.
/// Returns what a terminal is told of it, which is nothing while there is nowhere to tell.
///
/// # Errors
///
/// Fails when there is no database at `data` or it cannot be written.
pub fn usage_map_choice(data: &Path, on: Option<bool>) -> Result<Vec<&'static str>> {
    let database = data.join(DATABASE);
    ensure!(database.is_file(), "there is no data at {}", data.display());
    let kept = anarchy_store::choose_usage_map(&database, on)?;
    Ok(usage_map::told_on_a_terminal(on, kept))
}

/// Writes the file of a move of the team of `data` to `into`, which must not exist, with a server
/// running or not. `project` is taken along even when it is no project yet. `tell` hears what goes
/// before it starts.
///
/// # Errors
///
/// Fails, leaving no file, when there is no database at `data` or the file cannot be written.
pub fn export(
    data: &Path,
    files: Option<&Path>,
    project: Option<&Path>,
    into: &Path,
    tell: impl FnOnce(&Plan),
) -> Result<()> {
    let database = data.join(DATABASE);
    ensure!(database.is_file(), "there is no data at {}", data.display());
    let added = match project {
        Some(folder) => {
            let real = std::fs::canonicalize(folder)
                .with_context(|| format!("there is no folder at {}", folder.display()))?;
            let real = real.into_os_string().into_string().ok();
            Some(real.context("the name of the project is not text")?)
        }
        None => None,
    };
    let source = Source {
        database,
        files: kept_in(data, files),
        own: vec![path::absolute(data)?, kept_in(data, files)],
        home: program::home_folder(),
        added: added.into_iter().collect(),
        root: None,
    };
    moving::write_file(&source, into, tell)
        .with_context(|| format!("could not write {}", into.display()))
}

/// The version of the database this program writes: it takes any up to it.
pub const SCHEMA_VERSION: usize = anarchy_store::SCHEMA_VERSION;

/// Where the attached files are.
fn kept_in(data: &Path, files: Option<&Path>) -> PathBuf {
    files.map_or_else(|| files_in(data), Path::to_owned)
}

fn private_folder(folder: &Path) -> Result<()> {
    create_private_folder(folder).context("could not create the data folder")
}

/// Makes the project given at the start the one in use.
async fn first_project(core: &Core, folder: &Path) -> Result<()> {
    let unusable = || format!("{} cannot be used as the project", folder.display());
    let path = path::absolute(folder).with_context(unusable)?;
    let path = path.to_str().with_context(unusable)?;
    core.open_project(path).await.with_context(unusable)?;
    Ok(())
}
