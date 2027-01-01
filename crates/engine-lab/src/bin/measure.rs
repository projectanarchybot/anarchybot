//! Measures the latency of each layer, from the engine to the browser.
//!
//! ```text
//! measure overhead [max p95 in microseconds]    what the engine itself adds, with the fake tool
//! measure bridge [max p95 in microseconds]      what the line to a bridge adds, and what it takes
//! measure core [max p95 in microseconds]        what the core adds, with the fake tool
//! measure server [max p95 in microseconds]      what everything adds, up to the browser
//! measure search [max p95 in microseconds]      searching a hundred thousand messages, and
//!                                               counting them for `anarchy-bot use`
//! measure queue [max p95 in microseconds]       who goes next of a thousand turns in line
//! measure browser [max p95 in microseconds]     from a press on a page to its picture
//! measure brief                                 characters of memory every turn carries
//! measure recall                                what a bot is given without asking
//! measure hidden LIMIT_US                       taking the hidden text out of a page of 1 MB
//! measure words LIMIT_US                        hiding the chosen words in a text of 1 MB
//! measure claude <program> <model>              real turns: cold, live and prewarmed
//! measure codex <program>                       real turns: first and following
//! measure tool-search <program> <model>         a "hi" without and with the search for tools
//! measure signed-out claude|codex <program>     checks the protocol of a real tool, signed out
//! measure translate <codex>                     the real Codex by a Chat Completions service
//! measure moments                         what keeping every change adds to a write
//! measure copies                          what sending a copy of 1 GB elsewhere takes
//! measure figures LIMIT_NS                what counting one command adds to it
//! measure load LIMIT_US                   fifty people and twenty bots for a minute
//! measure tools <id>...                         installs real tools of our list, signed out
//! ```

#[path = "measure/agenda.rs"]
mod agenda;
#[path = "measure/bridge.rs"]
mod bridge;
#[path = "measure/brief.rs"]
mod brief;
#[path = "measure/browser.rs"]
mod browser;
#[path = "measure/clashes.rs"]
mod clashes;
#[path = "measure/copies.rs"]
mod copies;
#[path = "measure/hidden.rs"]
mod hidden;
#[path = "measure/listing.rs"]
mod listing;
#[path = "measure/load.rs"]
mod load;
#[path = "measure/moments.rs"]
mod moments;
#[path = "measure/queue.rs"]
mod queue;
#[path = "measure/recall.rs"]
mod recall;
#[path = "measure/recall_set.rs"]
mod recall_set;
#[path = "measure/search.rs"]
mod search;
#[path = "measure/tool_search.rs"]
mod tool_search;
#[path = "measure/tools.rs"]
mod tools;
#[path = "measure/translate.rs"]
mod translate;
#[path = "measure/words.rs"]
mod words;

use std::{
    hint::black_box,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anarchy_core::{Core, Event, Programs, Settings, choose};
use anarchy_engine::{
    ClaudePool, Conversation, EngineEvent, FailureKind, Launch, TurnStatus,
    claude::ClaudeConversation,
    codex::{CodexAccess, CodexConversation, CodexOptions, CodexServer},
};
use anarchy_server::{
    AnywhereSetting, Config, Figures, PING_EVERY, ReportsSetting, Server, Updates, UsageMapSetting,
};
use anarchy_store::{
    Agent, AgentId, Conversation as Stored, ConversationId, Engine, MessageId, NewMessage, Profile,
    Project, ProjectId, Store,
};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{
    Browser, FinishedTurn, Team, events_until, percentile, plain_claude, run_turn, unix_nanos,
    wire_profile,
};
use serde_json::json;
use tokio::sync::broadcast::Receiver;

const PROMPT: &str = "Say hello.";

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["overhead"] => overhead(None).await,
        ["overhead", limit] => overhead(Some(Duration::from_micros(limit.parse()?))).await,
        ["core"] => core(None).await,
        ["core", limit] => core(Some(Duration::from_micros(limit.parse()?))).await,
        ["server"] => server(None).await,
        ["server", limit] => server(Some(Duration::from_micros(limit.parse()?))).await,
        ["hidden", limit] => hidden::run(Duration::from_micros(limit.parse()?)),
        ["words", limit] => words::run(Duration::from_micros(limit.parse()?)),
        ["moments"] => moments::run().await,
        ["copies"] => copies::run().await,
        ["bridge"] => bridge::run(None).await,
        ["bridge", limit] => bridge::run(Some(Duration::from_micros(limit.parse()?))).await,
        ["figures", limit] => figures(Duration::from_nanos(limit.parse()?)),
        ["load", limit] => load::run(Duration::from_micros(limit.parse()?)).await,
        ["clashes"] => clashes::run(None).await,
        ["clashes", limit] => clashes::run(Some(Duration::from_micros(limit.parse()?))).await,
        ["search"] => search::run(None).await,
        ["search", limit] => search::run(Some(Duration::from_micros(limit.parse()?))).await,
        ["listing", kept, mode] => listing::run(kept.parse()?, mode == "parts").await,
        ["queue"] => queue::run(None).await,
        ["queue", limit] => queue::run(Some(Duration::from_micros(limit.parse()?))).await,
        ["browser"] => browser::run(None).await,
        ["browser", limit] => browser::run(Some(Duration::from_micros(limit.parse()?))).await,
        ["brief"] => brief::run(&fake_cli()?).await,
        ["recall"] => recall::run(&fake_cli()?).await,
        ["claude", program, model] => claude(Path::new(program), model).await,
        ["codex", program] => codex(Path::new(program)).await,
        ["tool-search", program, model] => tool_search::run(Path::new(program), model).await,
        ["translate", program] => translate::run(Path::new(program)).await,
        ["tools", ref ids @ ..] => tools::run(ids).await,
        ["signed-out", "claude", program] => signed_out_claude(Path::new(program)).await,
        ["signed-out", "codex", program] => signed_out_codex(Path::new(program)).await,
        _ => bail!("see the top of measure.rs for the commands"),
    }
}

/// Counting a command for the numbers of the server is next to nothing.
fn figures(limit: Duration) -> Result<()> {
    const COUNTS: u32 = 1_000_000;

    let figures = Figures::default();
    figures.turn(true);
    let frame = r#"{"request":1,"type":"items"}"#;
    let started = Instant::now();
    for _ in 0..COUNTS {
        figures.count(black_box(frame), black_box(Duration::from_micros(50)));
    }
    let each = started.elapsed() / COUNTS;
    println!("figures: to count one command {} ns", each.as_nanos());
    ensure!(each <= limit, "{each:?} is above {limit:?}");
    Ok(())
}

fn report(name: &str, time: Duration) {
    println!("{name:<44} {:>10.3} ms", time.as_secs_f64() * 1000.0);
}

fn report_turn(name: &str, turn: &FinishedTurn) -> Result<()> {
    ensure!(
        turn.outcome.status == TurnStatus::Completed,
        "{name}: {:?}",
        turn.outcome.status
    );
    let first = turn.first_text.context("the turn had no text")?;
    report(&format!("{name}, first text"), first);
    report(&format!("{name}, whole turn"), turn.total);
    Ok(())
}

async fn overhead(limit: Option<Duration>) -> Result<()> {
    const PIECES: usize = 2000;
    const FLOOD: u32 = 200_000;

    let fake = fake_cli()?;
    let cwd = std::env::temp_dir();
    let started = Instant::now();
    let mut claude = ClaudeConversation::start(plain_claude(&fake, &cwd, "fake"))?;
    run_turn(&mut claude, "echo oi").await?;
    report("claude: start and first turn", started.elapsed());

    let started = Instant::now();
    let server = CodexServer::start(&Launch::new(&fake, &cwd)).await?;
    let mut codex = server.open(&cwd, &CodexOptions::default()).await?;
    run_turn(&mut codex, "echo oi").await?;
    report("codex: start and first turn", started.elapsed());

    let mut slowest = Duration::ZERO;
    for (name, delays) in [
        ("claude", piece_delays(&mut claude, PIECES).await?),
        ("codex", piece_delays(&mut codex, PIECES).await?),
    ] {
        ensure!(delays.len() == PIECES, "{name} lost pieces of the answer");
        let name = format!("{name}: added to each piece");
        slowest = slowest.max(report_percentiles(&name, &delays, &[50, 95, 99])?);
    }

    let turn = run_turn(&mut claude, &format!("flood {FLOOD}")).await?;
    let per_second = f64::from(FLOOD) / turn.total.as_secs_f64();
    println!("claude: pieces per second, sent nonstop      {per_second:>10.0}");

    within(slowest, limit)
}

/// Reports the sample at each of `percents` of a sorted list, and returns the 95th.
fn report_percentiles(name: &str, sorted: &[Duration], percents: &[usize]) -> Result<Duration> {
    for &percent in percents {
        let sample = percentile(sorted, percent).context("no samples")?;
        report(&format!("{name}, p{percent}"), sample);
    }
    percentile(sorted, 95).context("no samples")
}

fn within(p95: Duration, limit: Option<Duration>) -> Result<()> {
    if let Some(limit) = limit {
        ensure!(p95 <= limit, "p95 of {p95:?} is above {limit:?}");
    }
    Ok(())
}

/// Time between the fake tool writing each piece and the engine delivering it, sorted.
async fn piece_delays(
    conversation: &mut impl Conversation,
    pieces: usize,
) -> Result<Vec<Duration>> {
    conversation.send(&format!("ticks {pieces}")).await?;
    let mut delays = Vec::with_capacity(pieces);
    loop {
        match conversation.next_event().await? {
            EngineEvent::Text(sent) => delays.push(since(&sent)?),
            EngineEvent::Done(_) => break,
            _ => {}
        }
    }
    delays.sort_unstable();
    Ok(delays)
}

/// Time since the fake tool wrote this piece.
fn since(piece: &str) -> Result<Duration> {
    let sent: u128 = piece.trim().parse()?;
    let nanos = unix_nanos().saturating_sub(sent);
    Ok(Duration::from_nanos(u64::try_from(nanos)?))
}

async fn core(limit: Option<Duration>) -> Result<()> {
    const PIECES: usize = 1000;
    const REQUESTS: usize = 100;

    let team = Team::start(&fake_cli()?, 4).await?;
    let mut slowest = Duration::ZERO;
    for (name, engine) in [("claude", Engine::Claude), ("codex", Engine::Codex)] {
        let agent = team.agent(name, engine).await?;
        let mut events = team.core.watch();
        // The first turn pays for the start of the process.
        let id = team.converse(&[&agent], "echo oi").await?;
        closed(&mut events).await?;

        team.send(&id, &format!("ticks {PIECES}")).await?;
        let mut delays = Vec::with_capacity(PIECES);
        let mut failure = None;
        events_until(&mut events, |event| {
            if let Event::Text { text, .. } = event {
                match since(text) {
                    Ok(delay) => delays.push(delay),
                    Err(error) => failure = Some(error),
                }
            }
            matches!(event, Event::Closed { .. })
        })
        .await?;
        if let Some(error) = failure {
            return Err(error);
        }
        ensure!(delays.len() == PIECES, "{name} lost pieces of the answer");
        delays.sort_unstable();
        let what = format!("core, {name}: added to each piece");
        slowest = slowest.max(report_percentiles(&what, &delays, &[50, 95, 99])?);

        let mut waits = Vec::with_capacity(REQUESTS);
        for _ in 0..REQUESTS {
            let started = Instant::now();
            team.send(&id, "echo oi").await?;
            events_until(&mut events, |event| matches!(event, Event::Text { .. })).await?;
            waits.push(started.elapsed());
            closed(&mut events).await?;
        }
        waits.sort_unstable();
        let what = format!("core, {name}: from send to first text");
        report_percentiles(&what, &waits, &[50, 95])?;
    }
    team.core.shutdown().await;
    open_a_long_conversation().await?;
    choose_who_answers()?;
    agenda::calendar().await?;
    within(slowest, limit)
}

async fn closed(events: &mut Receiver<Event>) -> Result<()> {
    events_until(events, |event| matches!(event, Event::Closed { .. })).await?;
    Ok(())
}

async fn open_a_long_conversation() -> Result<()> {
    const MESSAGES: u32 = 20_000;
    const OPENS: usize = 200;

    let folder = tempfile::tempdir()?;
    let path = folder.path().join("long.db");
    let store = Store::open(&path)?;
    let project = project(&store, "long").await?;
    let id = ConversationId::random();
    let conversation = Stored {
        id: id.clone(),
        project_id: project.id.clone(),
        title: "long".to_owned(),
        agent_ids: Vec::new(),
    };
    let message = |at| NewMessage {
        id: MessageId::random(),
        at,
        text: "a line of an ordinary message ".repeat(8),
        answered: None,
        by: None,
        quotes: Vec::new(),
        uses: Vec::new(),
    };
    store
        .create_conversation(conversation, message(0), Vec::new())
        .await?;
    for at in 1..MESSAGES {
        store
            .send(id.clone(), message(i64::from(at)), Vec::new())
            .await?;
    }
    store.close();

    let program = fake_cli()?;
    let programs = Programs {
        claude: program.clone(),
        codex: program,
    };
    let settings = Settings::new(programs, folder.path().to_owned(), 1);
    let core = Core::start(Store::open(&path)?, settings).await?;
    let mut times = Vec::with_capacity(OPENS);
    for _ in 0..OPENS {
        let started = Instant::now();
        let opened = core.open(id.clone(), 15).await?;
        times.push(started.elapsed());
        ensure!(opened.latest.messages.len() == 15 && opened.latest.has_older);
    }
    times.sort_unstable();
    report_percentiles("core: open 15 of 20000 messages", &times, &[50, 95])?;
    core.shutdown().await;
    Ok(())
}

/// Choosing among twenty agents who answers a long message has to stay under a millisecond.
fn choose_who_answers() -> Result<()> {
    const RUNS: usize = 200;

    let words = "revisa o servidor, as integracoes, as telas e o banco de dados ";
    let agents = (0..20)
        .map(|number| {
            let mut profile: Profile =
                serde_json::from_value(wire_profile(&format!("Agent{number}"), "claude"))?;
            "Escreve o servidor".clone_into(&mut profile.role);
            profile.instructions = words.repeat(300);
            Ok(Agent {
                id: AgentId::random(),
                profile,
                removed: false,
                retired: false,
                paused_until: None,
                persona: None,
                plain: false,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let present: Vec<&Agent> = agents.iter().collect();
    let text = words.repeat(1000);
    let mut times = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let started = Instant::now();
        black_box(choose(black_box(&text), &present, Some(&agents[0].id)));
        times.push(started.elapsed());
    }
    times.sort_unstable();
    let what = "core: choose who answers, 20 agents";
    let slow = report_percentiles(what, &times, &[50, 99])?;
    within(slow, Some(Duration::from_millis(1)))
}

/// A project of a made-up database.
async fn project(store: &Store, name: &str) -> Result<Project> {
    let project = Project {
        id: ProjectId::random(),
        name: name.to_owned(),
        path: format!("/{name}"),
    };
    store.add_project(project.clone(), 0).await?;
    Ok(project)
}

/// From the fake tool writing a piece to a tab receiving it, with the whole server in between.
async fn server(limit: Option<Duration>) -> Result<()> {
    const PIECES: usize = 2000;

    let folder = tempfile::tempdir()?;
    let server = Server::start(config(folder.path())?).await?;
    let mut browser = Browser::open(&server).await?;
    browser.next("workspace").await?;
    let create = json!({
        "type": "createAgent", "request": 1, "agentId": "nina",
        "profile": wire_profile("Nina", "claude"),
    });
    browser.say(&create).await?;
    let message = json!({"id": "asked", "text": format!("ticks {PIECES}")});
    let begin = json!({
        "type": "create", "request": 2, "conversationId": "measured",
        "agentIds": ["nina"], "message": message,
    });
    browser.say(&begin).await?;
    let mut delays = Vec::with_capacity(PIECES);
    while delays.len() < PIECES {
        let frame = browser.next("text").await?;
        delays.push(since(frame["text"].as_str().context("no text")?)?);
    }
    delays.sort_unstable();
    let p95 = report_percentiles("server: added to each piece", &delays, &[50, 95, 99])?;
    server.shutdown().await;
    within(p95, limit)
}

/// A server on a folder of its own, with the fake tool for both engines.
fn config(folder: &Path) -> Result<Config> {
    let fake = fake_cli()?;
    Ok(Config {
        port: 0,
        // Never the real service: who tries the accounts imitates one.
        anywhere: AnywhereSetting {
            off: true,
            ..AnywhereSetting::default()
        },
        usage_map: UsageMapSetting::default(),
        reports: ReportsSetting::default(),
        maker: None,
        listen: Ipv4Addr::LOCALHOST.into(),
        address: None,
        preview_port: None,
        preview_address: None,
        shell: "/bin/sh".into(),
        find: "find".into(),
        data: folder.join("data"),
        files: None,
        project: folder.to_owned(),
        assistant: None,
        home: None,
        web: Some(folder.to_owned()),
        programs: Programs {
            claude: fake.clone(),
            codex: fake,
        },
        accounts: None,
        sign_in_with: None,
        keys_only: false,
        included_ai: None,
        tools: None,
        tool_runner: None,
        tool_bridge: None,
        search_tools: false,
        ping_every: PING_EVERY,
        telegram_api: None,
        whatsapp_api: None,
        slack_api: None,
        discord_api: None,
        google: None,
        vault_programs: None,
        push_service: None,
        browser: None,
        browser_data: None,
        browser_sandbox: true,
        voice: None,
        updates: Updates::default(),
        https: None,
        autostart: None,
        awake: None,
        internet: Vec::new(),
    })
}

fn fake_cli() -> Result<PathBuf> {
    let name = format!("fake-cli{}", std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe()?.with_file_name(name);
    ensure!(program.exists(), "{} is missing", program.display());
    Ok(program)
}

async fn claude(program: &Path, model: &str) -> Result<()> {
    let cwd = std::env::temp_dir();
    let pool = ClaudePool::default();

    let options = plain_claude(program, &cwd, model);
    let started = Instant::now();
    let mut conversation = pool.checkout(options)?;
    let spawned = started.elapsed();
    let mut turn = run_turn(&mut conversation, PROMPT).await?;
    turn.first_text = turn.first_text.map(|first| first + spawned);
    turn.total += spawned;
    report_turn("claude cold", &turn)?;
    for number in 2..=3 {
        let turn = run_turn(&mut conversation, PROMPT).await?;
        report_turn(&format!("claude live, turn {number}"), &turn)?;
    }

    let options = plain_claude(program, &cwd, model);
    pool.prewarm(options.clone())?;
    // About the time someone takes to type a short message.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut conversation = pool.checkout(options)?;
    report_turn(
        "claude prewarmed",
        &run_turn(&mut conversation, PROMPT).await?,
    )
}

/// Starts the Codex server and opens one conversation, reporting how long each step takes.
async fn open_codex(program: &Path) -> Result<(CodexServer, CodexConversation)> {
    let cwd = std::env::temp_dir();
    let started = Instant::now();
    let server = CodexServer::start(&Launch::new(program, &cwd)).await?;
    report("codex: start", started.elapsed());
    let started = Instant::now();
    // On Windows the sandbox of Codex cannot keep reading to one folder, and it refuses to open
    // such a thread: what runs there is the one that asks for everything.
    let options = CodexOptions {
        access: if cfg!(windows) {
            CodexAccess::AskEverything
        } else {
            CodexAccess::default()
        },
        ..CodexOptions::default()
    };
    let conversation = server.open(&cwd, &options).await?;
    report("codex: open a conversation", started.elapsed());
    Ok((server, conversation))
}

async fn codex(program: &Path) -> Result<()> {
    let (server, mut conversation) = open_codex(program).await?;
    for number in 1..=3 {
        let turn = run_turn(&mut conversation, PROMPT).await?;
        report_turn(&format!("codex turn {number}"), &turn)?;
    }
    server.shutdown().await;
    Ok(())
}

async fn signed_out_claude(program: &Path) -> Result<()> {
    let options = plain_claude(program, &std::env::temp_dir(), "haiku");
    let started = Instant::now();
    let mut conversation = ClaudeConversation::start(options)?;
    let turn = run_turn(&mut conversation, PROMPT).await?;
    report("claude: signed-out turn, start included", started.elapsed());
    expect_signed_out(&turn)
}

async fn signed_out_codex(program: &Path) -> Result<()> {
    let (_server, mut conversation) = open_codex(program).await?;
    let turn = run_turn(&mut conversation, PROMPT).await?;
    report("codex: signed-out turn", turn.total);
    expect_signed_out(&turn)
}

fn expect_signed_out(turn: &FinishedTurn) -> Result<()> {
    match &turn.outcome.status {
        TurnStatus::Failed(failure) if failure.kind == FailureKind::SignedOut => {
            println!("recognized: {}", failure.message);
            Ok(())
        }
        other => bail!("expected a signed-out failure, got {other:?}"),
    }
}
