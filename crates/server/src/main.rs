//! `anarchy-bot`: starts the server and prints the link to open.

mod cli;
mod desktop;

use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, IsTerminal as _, Write as _},
    iter::Peekable,
    net::{IpAddr, Ipv4Addr},
    path::{self, Path, PathBuf},
    process::ExitCode,
    sync::Mutex,
};

use anarchy_engine::acp::{BRIDGE_COMMAND, tools_bridge};
use anarchy_platform::{files, process, program, signals};
use anarchy_server::{
    AnywhereSetting, Autostart, Awake, Config, CopyFrom, GuardPace, Https, IMAGE_PROGRAM, INTERNET,
    IncludedAi, PING_EVERY, Packaged, Plan, Programs, ReportsSetting, SCHEMA_VERSION, Server,
    Uninstall, Updates, UsageMapSetting, back_up, check, end_visits, export, fetch_update,
    finish_removal, guard, guard_if_watching, hand_over, hand_to_kept, link, restore_elsewhere,
    restore_taken_out, run_apart, try_out, usage_map_choice, use_numbers, visit_link,
};
use anarchy_store::StoreError;
use anyhow::{Context, Result, bail};
use tokio::runtime::Builder;
use zeroize::Zeroizing;

const USAGE: &str = "usage: anarchy-bot [--port 4317] [--data <folder>] [--project <folder>] \
    [--claude <program>] [--codex <program>]
                   [--files <folder>] [--listen 127.0.0.1] [--address https://team.example.com] [--web <folder>]
                   [--preview-port 4318] [--preview-address https://preview.example.com]
                   [--shell <program>] [--find <program>]
                   [--assistant <folder>]
                   [--accounts <folder>] [--sign-in-with <command>] [--keys-only] [--search-tools]
                   [--included-ai <address> --included-ai-token <file>]
                   [--browser <program>] [--browser-data <folder>] [--no-browser-sandbox]
                   [--voice <program>]
                   [--tools <folder>] [--run-tools-with <program>] [--managed [--updater <folder>]]
                   [--domain team.example.com|203.0.113.5 [--certificate <file> --certificate-key <file>]]
       anarchy-bot start|open|stop|code [the options above]
       anarchy-bot setup
           where it was installed, changes the installation; everywhere, ends saying where to sign in
       anarchy-bot autostart on|off [the options above]
       anarchy-bot status|welcome|logs|update|uninstall            where it was installed
       anarchy-bot account [claude|codex]
           signs in a tool of the bots, with a link and a drawing for the camera
       anarchy-bot service [the options above]                     on Windows, as a service
       anarchy-bot health [--port 4317]
       anarchy-bot link [--data <folder>] [--address http://127.0.0.1:4317]
       anarchy-bot link --visit <5 to 240 minutes> [--data <folder>] [--address http://127.0.0.1:4317]
           lets whoever follows it, once, help with the server without reading anything, for that
           long; only who runs commands on this machine can make it
       anarchy-bot link --end-visits [--data <folder>]
       anarchy-bot use [--data <folder>]
           the messages sent in each of the last 35 days, in numbers alone
       anarchy-bot map [on|off] [--data <folder>]
       anarchy-bot backup [--data <folder>] [--files <folder>]
       anarchy-bot restore <backup, copy taken out or address of the copies> [--data <folder>]
                           [--files <folder>]
       anarchy-bot export <file> [--data <folder>] [--files <folder>] [--project <folder>]
       anarchy-bot schema
       anarchy-bot tools-bridge
       anarchy-bot try --data <folder>";
/// What the program ends with when a backup was written by a newer version of it.
const NEWER: u8 = 3;
const PORT: u16 = 4317;

fn main() -> ExitCode {
    // A copy of this program that stands for one of the bots' does only that.
    if let Some(done) = run_apart() {
        return done;
    }
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match cli::log_file(&args) {
        Some(log) => tracing_subscriber::fmt()
            .with_writer(Mutex::new(log))
            .with_ansi(false)
            .init(),
        None => tracing_subscriber::fmt().with_writer(io::stderr).init(),
    }
    // Before the runtime: the service of Windows makes its own.
    if let Some(done) = cli::run(&args) {
        return done;
    }
    match Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime.block_on(async {
            if let Some(done) = desktop::run(&args).await {
                return done;
            }
            run()
                .await
                .map_or_else(|error| failed(&error), |()| ExitCode::SUCCESS)
        }),
        Err(error) => failed(&error.into()),
    }
}

/// The whole chain of causes, in the one line a person reads.
fn failed(error: &anyhow::Error) -> ExitCode {
    eprintln!("anarchy-bot: {error:#}");
    if matches!(error.downcast_ref(), Some(StoreError::Newer { .. })) {
        ExitCode::from(NEWER)
    } else {
        ExitCode::FAILURE
    }
}

async fn run() -> Result<()> {
    let words: Vec<OsString> = env::args_os().skip(1).collect();
    // In a container the program of the image runs the newer one kept in the data, if there is one.
    // The word of which one that is stays after a kept one starts again by it.
    if in_a_container()
        && installed_program().ok() == env::current_exe().ok()
        && !words.iter().any(|word| word == "--keys-only")
    {
        hand_to_kept(&words);
    }
    let mut args = words.into_iter().peekable();
    // Run by the system, as who may write the program, when the server asked for a newer one.
    if args.next_if(|first| first == "fetch-update").is_some() {
        let test = args.next_if(|word| word == "--test").is_some();
        let [into] = options(["--into"], args)?;
        let into = PathBuf::from(into.context(USAGE)?);
        println!("{}", fetch_update(&into, test).await);
        return Ok(());
    }
    if args.next_if(|first| first == "backup").is_some() {
        let [data, files] = options(["--data", "--files"], args)?;
        let (data, files) = kept_at(data, files)?;
        return back_up(&data, files.as_deref());
    }
    if args.next_if(|first| first == "restore").is_some() {
        return put_back(args).await;
    }
    if args.next_if(|first| first == "export").is_some() {
        return write_export(args);
    }
    if args.next_if(|first| first == "schema").is_some() {
        println!("{SCHEMA_VERSION}");
        return Ok(());
    }
    // Run by the program of before a change, to watch over the new one.
    if args.next_if(|first| first == "guard").is_some() {
        return watch_over(args).await;
    }
    // Run by another tool, to reach ours.
    if args.next_if(|first| first == BRIDGE_COMMAND).is_some() {
        return Ok(tools_bridge().await?);
    }
    // How a new version is tried before it takes the place of the one that runs.
    if args.next_if(|first| first == "try").is_some() {
        let [data] = options(["--data"], args)?;
        return try_out(&or_default(data.map(PathBuf::from))?);
    }
    if args.next_if(|first| first == "link").is_some() {
        return make_link(args);
    }
    if args.next_if(|first| first == "use").is_some() {
        let [data] = options(["--data"], args)?;
        println!("{}", use_numbers(&or_default(data.map(PathBuf::from))?)?);
        return Ok(());
    }
    // In the words of either language, as the lines that tell of it are in both.
    if args
        .next_if(|first| first == "map" || first == "mapa")
        .is_some()
    {
        return choose_map(args);
    }
    if args.next_if(|first| first == "health").is_some() {
        let certificate = match (args.next(), args.next(), args.next()) {
            (None, ..) => check(cli::installed::place(cli::installed::note().as_ref())?.port),
            (Some(option), Some(value), None) if option == "--port" => check(port(&value)?),
            _ => bail!("{USAGE}"),
        }?;
        if let Some(certificate) = certificate {
            println!("certificate: {certificate}");
        }
        return Ok(());
    }
    if let Some(again) = serve(env::args_os().skip(1).collect()).await? {
        again.hand_over();
        process::restart(&again.program, &again.words).context("could not start again")?;
    }
    Ok(())
}

/// What starting again takes.
pub(crate) struct Again {
    program: PathBuf,
    data: PathBuf,
    files: Option<PathBuf>,
    words: Vec<OsString>,
}

impl Again {
    /// Leaves word for the one that starts that it was asked for, and not a fall.
    pub(crate) fn hand_over(&self) {
        hand_over(&self.data, self.files.as_deref(), &self.words);
    }
}

/// Runs the server with these options until it is asked to end. `Some` when it is to be started
/// again.
pub(crate) async fn serve(words: Vec<OsString>) -> Result<Option<Again>> {
    let service = words.first().is_some_and(|first| first == "service");
    let config = config(words.iter().skip(usize::from(service)).cloned())?;
    program::leave_start_folder();
    process::end_all_with_this()?;
    // Before anything of the data is opened: a removal that was asked is done, or done again.
    if let Some(left) = finish_removal(&config.data)? {
        left.take_program_away()?;
        return Ok(None);
    }
    let chosen =
        Some(config.data.clone()).filter(|data| program::default_data().as_ref() != Some(data));
    // Before it starts, so that it can be asked to end from the moment it answers.
    let mut stop = signals::Stop::listen(&config.data)?;
    // One kept in a container starts again by the program of the image, which checks it again.
    let program = installed_program()?;
    let (data, files) = (config.data.clone(), config.files.clone());
    // Before the data is opened: a version that does not get that far is watched over too.
    guard_if_watching(&data, &words);
    let server = Server::start(config).await?;
    if let Some(data) = chosen {
        warn_of_readers(&data);
    }
    // Whoever started it may read the link and close: that is no reason to end.
    let _ = writeln!(io::stdout(), "Open {}", server.link());
    // The link enters by itself. The digits are for what drives the program in a test.
    if was_set("ANARCHY_PRINT_CODE") {
        let _ = writeln!(io::stdout(), "or enter the code {}", server.code());
    }
    for line in server.usage_map_notice().into_iter().flatten() {
        let _ = writeln!(io::stdout(), "{line}");
    }
    let restart = tokio::select! {
        asked = stop.asked() => asked.map(|()| false)?,
        () = server.restart_asked() => true,
        () = server.quit_asked() => false,
    };
    server.shutdown().await;
    stop.keep_until_exit();
    Ok(restart.then_some(Again {
        program,
        data,
        files,
        words,
    }))
}

/// `guard --data <folder> -- <the words the server is started with>`
async fn watch_over(mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let (Some(option), Some(data), Some(end)) = (args.next(), args.next(), args.next()) else {
        bail!("{USAGE}");
    };
    if option != "--data" || end != "--" {
        bail!("{USAGE}");
    }
    let words: Vec<_> = args.collect();
    guard(Path::new(&data), &words, GuardPace::default()).await
}

/// `link [--visit <minutes>] [--data <folder>] [--address <address>]`, beside the running server: a
/// link that enters it once, as its owner within two minutes, or as a visit for those minutes.
/// `link --end-visits [--data <folder>]` ends every visit.
fn make_link(args: impl Iterator<Item = OsString>) -> Result<()> {
    let mut args = args.peekable();
    if args.next_if(|first| first == "--end-visits").is_some() {
        let [data] = options(["--data"], args)?;
        return end_visits(&or_default(data.map(PathBuf::from))?);
    }
    let [data, address, visit] = options(["--data", "--address", "--visit"], args)?;
    let data = or_default(data.map(PathBuf::from))?;
    let address = match address {
        Some(address) => text("--address", address)?,
        None => cli::installed::place(cli::installed::note().as_ref())?.address,
    };
    let made = match visit {
        Some(minutes) => {
            let minutes = minutes.to_str().and_then(|minutes| minutes.parse().ok());
            let minutes = minutes.context("--visit takes a number of minutes")?;
            visit_link(&data, &address, minutes)?
        }
        None => link(&data, &address)?,
    };
    println!("{made}");
    Ok(())
}

/// `map [on|off] [--data <folder>]`: whether this server says once a day that it exists.
fn choose_map(mut args: Peekable<impl Iterator<Item = OsString>>) -> Result<()> {
    let on = match args.next_if(|word| !word.to_string_lossy().starts_with("--")) {
        None => None,
        Some(word) => match word.to_str() {
            Some("on" | "ligar") => Some(true),
            Some("off" | "desligar") => Some(false),
            _ => bail!("say on or off"),
        },
    };
    let [data] = options(["--data"], args)?;
    for line in usage_map_choice(&or_default(data.map(PathBuf::from))?, on)? {
        println!("{line}");
    }
    Ok(())
}

/// `restore <backup> [--data <folder>] [--files <folder>]`, with the server stopped. The backup
/// may be a copy taken out by the screen, whose password is asked when it has one. In place of a
/// file, the address of where the copies are kept brings the latest one back from there.
async fn put_back(mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let what = args.next().context(USAGE)?;
    let [data, files] = options(["--data", "--files"], args)?;
    let (data, files) = kept_at(data, files)?;
    let files = files.as_deref();
    let address = what
        .to_str()
        .filter(|what| what.starts_with("https://") || what.starts_with("http://"));
    let restored = match address {
        Some(address) => restore_elsewhere(&data, files, &copy_from(address)?).await?,
        None => restore_taken_out(&data, files, Path::new(&what), || {
            typed("ANARCHY_COPY_PASSWORD", "Password of the copy")
        })?,
    };
    match restored {
        Some(aside) => println!("Restored. What was there is at {}", aside.display()),
        None => println!("Restored."),
    }
    Ok(())
}

/// What opens the copies of a place. Never taken from the command line, where others read it.
fn copy_from(address: &str) -> Result<CopyFrom> {
    // Another server has no path; a bucket is named after its address.
    let bucket = address
        .split_once("://")
        .is_some_and(|(_, rest)| rest.trim_end_matches('/').contains('/'));
    let (region, access_key, secret) = if bucket {
        (
            env::var("ANARCHY_COPY_REGION").unwrap_or_else(|_| "us-east-1".to_owned()),
            asked("ANARCHY_COPY_ACCESS_KEY", "Access key")?.to_string(),
            asked("ANARCHY_COPY_SECRET", "Secret key")?,
        )
    } else {
        // A server of the account needs the key of the copies alone.
        let secret = env::var("ANARCHY_COPY_SECRET").unwrap_or_default();
        (String::new(), String::new(), Zeroizing::new(secret))
    };
    Ok(CopyFrom {
        address: address.to_owned(),
        region,
        access_key,
        secret,
        key: asked("ANARCHY_COPY_KEY", "Key of the copies")?,
    })
}

/// [`typed`] without the spaces that come with a key pasted.
fn asked(variable: &str, what: &str) -> Result<Zeroizing<String>> {
    Ok(Zeroizing::new(typed(variable, what)?.trim().to_owned()))
}

/// From the environment, or typed when asked: as it is, which a password has to be.
fn typed(variable: &str, what: &str) -> Result<Zeroizing<String>> {
    if let Ok(value) = env::var(variable) {
        return Ok(Zeroizing::new(value));
    }
    eprint!("{what}: ");
    // Typed at a terminal, a key does not stay on the screen.
    let mut line = if io::stdin().is_terminal() {
        Zeroizing::new(rpassword::read_password()?)
    } else {
        let mut line = Zeroizing::new(String::new());
        io::stdin().read_line(&mut line)?;
        line
    };
    let ended = line.trim_end_matches(['\r', '\n']).len();
    line.truncate(ended);
    Ok(line)
}

/// `export <file> [--data <folder>] [--files <folder>] [--project <folder>]`, beside the running
/// server or not.
fn write_export(mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let into = PathBuf::from(args.next().context(USAGE)?);
    let [data, files, project] = options(["--data", "--files", "--project"], args)?;
    let (data, files) = kept_at(data, files)?;
    let project = project.as_deref().map(Path::new);
    export(&data, files.as_deref(), project, &into, say)?;
    println!("Written to {}", into.display());
    Ok(())
}

/// What goes, and what has to be done again in the new place.
fn say(plan: &Plan) {
    let megabytes = plan.bytes.div_ceil(1_000_000);
    println!(
        "{} files, up to {megabytes} MB before compressing.",
        plan.files
    );
    for folder in &plan.folders {
        println!(
            "  {} -> /projects/{} ({:?})",
            folder.from, folder.to, folder.carried
        );
    }
    println!(
        "Left out: {} folders made again from the rest (node_modules, target), {} links that \
         lead out, {} unreadable.",
        plan.rebuilt, plan.links, plan.unreadable
    );
    println!("Accounts of Claude and Codex do not go: sign in or type their keys again.");
    let typed = &plan.typed_again;
    for (what, names) in [
        ("Secrets", &typed.secrets),
        ("Passwords of sites", &typed.passwords),
        ("Keys of services", &typed.services),
        ("Connectors", &typed.connectors),
        (
            "Call addresses of routines and automations",
            &typed.routines,
        ),
        ("Sealed fields of", &typed.items),
    ] {
        if !names.is_empty() {
            println!("To type again. {what}: {}", names.join(", "));
        }
    }
    if let Some(tail) = &typed.card {
        println!("To type again. Card ending in: {tail}");
    }
    for (what, name) in [
        ("Telegram", &typed.bot),
        ("WhatsApp", &typed.number),
        ("Copy kept elsewhere", &typed.elsewhere),
    ] {
        if let Some(name) = name {
            println!("To connect again. {what}: {name}");
        }
    }
}

/// The data and the attachments a command is about: what it was told, or else what the installer
/// wrote down, whose attachments go with its data alone.
fn kept_at(data: Option<OsString>, files: Option<OsString>) -> Result<(PathBuf, Option<PathBuf>)> {
    let usual = data
        .is_none()
        .then(|| cli::installed::note().and_then(|note| note.files))
        .flatten();
    let files = files.map(PathBuf::from).or(usual);
    Ok((or_default(data.map(PathBuf::from))?, files))
}

/// The values given to these options, the only ones there may be.
fn options<const N: usize>(
    names: [&str; N],
    mut args: impl Iterator<Item = OsString>,
) -> Result<[Option<OsString>; N]> {
    let mut values = [const { None }; N];
    while let Some(option) = args.next() {
        let value = args.next().context(USAGE)?;
        let at = names.iter().position(|name| option == *name);
        values[at.context(USAGE)?] = Some(value);
    }
    Ok(values)
}

fn config(args: impl Iterator<Item = OsString>) -> Result<Config> {
    let given: Vec<OsString> = args.collect();
    let mut args = given.iter().cloned();
    let mut at = PORT;
    let mut listen = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut address = None;
    let mut preview_port = None;
    let mut preview_address = None;
    let mut shell = program::default_shell();
    let mut find = PathBuf::from("find");
    let mut data = None;
    let mut kept = None;
    let mut project = PathBuf::from(".");
    let mut assistant = None;
    let mut web = None;
    let mut claude = PathBuf::from("claude");
    let mut codex = PathBuf::from("codex");
    let mut accounts = None;
    let mut sign_in_with = None;
    let mut keys_only = false;
    let mut included_address = None;
    let mut included_token = None;
    let mut search_tools = false;
    let mut managed = false;
    let mut updater = None;
    let mut browser = None;
    let mut browser_data = None;
    let mut browser_sandbox = true;
    let mut voice = None;
    let mut domain = None;
    let mut certificate = None;
    let mut certificate_key = None;
    let mut tools = None;
    let mut tool_runner = None;
    while let Some(option) = args.next() {
        if option == "--no-browser-sandbox" {
            if !in_a_container() {
                bail!("--no-browser-sandbox is only for inside a container");
            }
            browser_sandbox = false;
            continue;
        }
        if option == "--keys-only" {
            keys_only = true;
            continue;
        }
        if option == "--search-tools" {
            search_tools = true;
            continue;
        }
        if option == "--managed" {
            managed = true;
            continue;
        }
        let Some(value) = args.next() else {
            bail!("{USAGE}");
        };
        match option.to_str() {
            Some("--browser") => browser = Some(named(value)?),
            Some("--browser-data") => browser_data = Some(path::absolute(value)?),
            Some("--voice") => voice = Some(named(value)?),
            Some("--domain") => domain = Some(text("--domain", value)?),
            Some("--certificate") => certificate = Some(path::absolute(value)?),
            Some("--certificate-key") => certificate_key = Some(path::absolute(value)?),
            Some("--tools") => tools = Some(path::absolute(value)?),
            Some("--run-tools-with") => tool_runner = Some(named(value)?),
            // Of before the accounts: what an older installation wrote down for every start.
            Some("--tailscale") => {}
            Some("--port") => at = port(&value)?,
            Some("--listen") => {
                let given = value.to_str().and_then(|value| value.parse().ok());
                listen = given.context("--listen takes an address like 0.0.0.0")?;
            }
            Some("--address") => address = Some(text("--address", value)?),
            Some("--preview-port") => preview_port = Some(port(&value)?),
            Some("--preview-address") => {
                preview_address = Some(text("--preview-address", value)?);
            }
            Some("--shell") => shell = named(value)?,
            Some("--find") => find = named(value)?,
            Some("--updater") => updater = Some(path::absolute(value)?),
            // Whole, since the program may not stay in the folder it was started in.
            Some("--data") => data = Some(path::absolute(value)?),
            Some("--files") => kept = Some(path::absolute(value)?),
            Some("--project") => project = value.into(),
            Some("--assistant") => assistant = Some(path::absolute(value)?),
            Some("--web") => web = Some(path::absolute(value)?),
            Some("--claude") => claude = named(value)?,
            Some("--codex") => codex = named(value)?,
            Some("--accounts") => accounts = Some(path::absolute(value)?),
            Some("--sign-in-with") => sign_in_with = Some(text("--sign-in-with", value)?),
            Some("--included-ai") => included_address = Some(text("--included-ai", value)?),
            Some("--included-ai-token") => included_token = Some(path::absolute(value)?),
            _ => bail!("{USAGE}"),
        }
    }
    let files = match (&certificate, &certificate_key) {
        (Some(chain), Some(key)) => Some((chain.as_path(), key.as_path())),
        (None, None) => None,
        _ => bail!("--certificate and --certificate-key go together"),
    };
    let https = match domain {
        Some(domain) => Some(Https::new(&domain, files)?),
        None if files.is_some() => bail!("--certificate goes with --domain"),
        None => None,
    };
    let included_ai = match (included_address, included_token) {
        (Some(address), Some(token_file)) => Some(IncludedAi {
            address,
            token_file,
        }),
        (None, None) => None,
        _ => bail!("--included-ai and --included-ai-token go together"),
    };
    // Where the bots have a user of their own, a browser found by itself would run as the server.
    let found = match (&browser, &tool_runner) {
        (None, Some(_)) => None,
        _ => anarchy_browser::find(browser.as_deref()),
    };
    if browser.is_some() && found.is_none() {
        bail!("there is no program at what --browser names");
    }
    // A container, and a server that was installed, are started by what runs them.
    let ours_to_start = !managed && !in_a_container();
    let autostart = if !ours_to_start {
        None
    } else {
        Some(Autostart {
            program: env::current_exe()?,
            options: desktop::kept_options(&given)?,
        })
    };
    let awake = if ours_to_start {
        Awake::of_this_computer()
    } else {
        None
    };
    let data = or_default(data)?;
    Ok(Config {
        uninstall: uninstall_of(&data, managed, updater.as_deref()),
        autostart,
        awake,
        internet: INTERNET.map(str::to_owned).to_vec(),
        browser: found,
        browser_releases: Some(anarchy_core::BROWSER_RELEASES.to_owned()),
        browser_data,
        browser_sandbox,
        voice: voice.or_else(voice_beside),
        port: at,
        listen,
        address,
        preview_port,
        preview_address,
        shell,
        find,
        data,
        files: kept,
        project: path::absolute(project)?,
        assistant,
        home: program::home_folder(),
        web,
        programs: Programs { claude, codex },
        accounts,
        sign_in_with,
        keys_only,
        included_ai,
        tools,
        tool_runner,
        // Run by the user of the bots, who cannot reach what is kept in the data.
        tool_bridge: installed_program().ok(),
        search_tools,
        ping_every: PING_EVERY,
        telegram_api: None,
        whatsapp_api: None,
        slack_api: None,
        discord_api: None,
        google: None,
        vault_programs: None,
        found_servers: env::var_os("ANARCHY_FOUND_SERVERS").map(PathBuf::from),
        push_service: None,
        updates: Updates {
            // The hosted ones, where customers bring their keys, are changed by who hosts them.
            contained: in_a_container() && keys_only,
            in_volume: in_a_container() && !keys_only,
            managed,
            updater,
            packaged: packaged(),
            ..Updates::default()
        },
        anywhere: account_service(),
        usage_map: UsageMapSetting {
            off: was_set("ANARCHY_NO_MAP"),
            ..UsageMapSetting::default()
        },
        reports: ReportsSetting {
            off: was_set("ANARCHY_NO_REPORTS"),
            ..ReportsSetting::default()
        },
        maker: None,
        https,
    })
}

/// The program as it was installed: in a container that runs a newer one kept in its data, the one
/// of the image.
fn installed_program() -> io::Result<PathBuf> {
    match env::var_os(IMAGE_PROGRAM) {
        Some(image) => Ok(image.into()),
        None => env::current_exe(),
    }
}

/// How a package of the system installed this program, when one did.
fn packaged() -> Option<Packaged> {
    let kind = cli::installed::note()?.package?;
    let downloads = program::home_folder().map(|home| home.join("Downloads"));
    Some(Packaged {
        kind,
        downloads: downloads.filter(|folder| folder.is_dir()),
        opener: None,
    })
}

/// How this program is taken away when its owner removes the server on the screen. On a server
/// installed for all, by the system that changes it, where there is one. On the computer of a
/// person, by the installer, only for the server it installed. Elsewhere it stays.
fn uninstall_of(data: &Path, managed: bool, updater: Option<&Path>) -> Uninstall {
    // The service of a server may not take its own program away: it asks who may.
    if managed {
        return Uninstall {
            by_system: updater.is_some(),
            ..Uninstall::default()
        };
    }
    let Some(note) = cli::installed::note() else {
        return Uninstall::default();
    };
    let installed = default_data().is_ok_and(|usual| usual == data) && !in_a_container();
    Uninstall {
        installer: note.installer.filter(|_| installed),
        ..Uninstall::default()
    }
}

/// Whether whoever started it set this variable to something but 0.
fn was_set(variable: &str) -> bool {
    env::var_os(variable).is_some_and(|value| !value.is_empty() && value != "0")
}

/// With the service of accounts, unless `ANARCHY_NO_ACCOUNTS` keeps the server out of it.
fn account_service() -> AnywhereSetting {
    AnywhereSetting {
        off: was_set("ANARCHY_NO_ACCOUNTS"),
        ..AnywhereSetting::default()
    }
}

/// The voice program that is shipped beside this one.
fn voice_beside() -> Option<PathBuf> {
    let name = format!("anarchy-voice{}", env::consts::EXE_SUFFIX);
    let beside = env::current_exe().ok()?.with_file_name(name);
    beside.is_file().then_some(beside)
}

/// Docker and Podman leave one of these.
fn in_a_container() -> bool {
    ["/.dockerenv", "/run/.containerenv"]
        .iter()
        .any(|mark| Path::new(mark).exists())
}

fn port(value: &OsStr) -> Result<u16> {
    let port = value.to_str().and_then(|port| port.parse().ok());
    port.context("the port is a number up to 65535")
}

fn text(option: &str, value: OsString) -> Result<String> {
    value
        .into_string()
        .ok()
        .with_context(|| format!("{option} takes text"))
}

/// A folder of the person's choosing may be open to others, who would read what is in it.
fn warn_of_readers(data: &Path) {
    if let Some(others) = files::others_who_read(data) {
        eprintln!("warning: {} may be read by {others}", data.display());
    }
}

/// A name is looked for in `PATH`. A path has to hold from any folder, since agents run in theirs.
fn named(value: OsString) -> Result<PathBuf> {
    let program = PathBuf::from(value);
    if program.components().count() > 1 {
        Ok(path::absolute(program)?)
    } else {
        Ok(program)
    }
}

fn or_default(data: Option<PathBuf>) -> Result<PathBuf> {
    data.map_or_else(default_data, Ok)
}

fn default_data() -> Result<PathBuf> {
    cli::installed::note()
        .and_then(|note| note.data)
        .or_else(program::default_data)
        .context("say where to keep the data with --data")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An installation of before wrote it down for every start, and has to open after an update.
    #[test]
    fn an_option_of_before_is_let_pass() -> Result<()> {
        let written = ["--tailscale", "tailscale", "--data"].map(OsString::from);
        let data = env::temp_dir().into_os_string();

        config(written.into_iter().chain([data]))?;

        Ok(())
    }

    /// Catches a server run by the system being told a way by hand to take its program away: it
    /// has none, and the screen says that the program stays.
    #[test]
    fn a_server_run_by_the_system_keeps_its_program() {
        let how = uninstall_of(Path::new("data"), true, None);

        assert!(how.installer.is_none() && !how.by_system);
    }

    /// Catches the button leaving on the machine the program of a server that has who may take it
    /// away.
    #[test]
    fn a_server_the_system_changes_is_taken_away_by_it() {
        let how = uninstall_of(Path::new("data"), true, Some(Path::new("updates")));

        assert!(how.by_system && how.installer.is_none());
    }
}
