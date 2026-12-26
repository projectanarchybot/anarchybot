//! Signing accounts in from the app, leaving them, and installing their programs, with the fake
//! tools.

use std::{
    io::{self, Write},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anarchy_core::{AccountEntry, EntryFailure, EntryStep, InstallFailure, InstallStep, Secret};
use anarchy_store::{AccountId, ProviderId};
use engine_lab::{Serving, install_fake};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};
use tracing_subscriber::{filter::LevelFilter, util::SubscriberInitExt};

use super::{
    accounts::root,
    in_day::{BROKEN, NEW, makers},
    *,
};

const CODE: &str = "the-code-9911";
/// The version the fake tool says it is.
const FAKE: &str = "9.9.9";
/// How often and how long what takes a while is looked at.
const LOOK: Duration = Duration::from_millis(10);
const LOOKS: usize = 1500;

/// A team whose tools are a fake of its own, so that a file beside it holds or refuses its
/// sign-ins alone.
async fn own_fake(adjust: impl FnOnce(&mut Settings)) -> Result<(Team, TempDir, PathBuf)> {
    let folder = tempfile::tempdir()?;
    let program = install_fake(fake(), folder.path(), "claude")?;
    let team = Team::start_with(&program, 4, adjust).await?;
    Ok((team, folder, program))
}

async fn new_account(team: &Team, engine: Engine) -> Result<AccountId> {
    let id = AccountId::random();
    team.core
        .put_account(id.clone(), engine, "Work", None)
        .await?;
    Ok(id)
}

/// A new account of a tool, with its sign-in just asked for.
async fn begun(team: &Team, engine: Engine) -> Result<(AccountId, AccountEntry)> {
    let id = new_account(team, engine).await?;
    let entry = team.core.enter_account(id.clone()).await?;
    Ok((id, entry))
}

/// A bot of Claude at work on a turn that ends only when stopped, with its conversation.
async fn at_work(team: &Team) -> Result<(ConversationId, AgentId)> {
    let nina = team.agent("Nina", Engine::Claude).await?;
    let mut events = team.core.watch();
    let conversation = team.converse(&[&nina], "wait").await?;
    let working = |state: &ActivityState| matches!(state, ActivityState::Working { .. });
    until_state(&mut events, &conversation, &nina, working).await?;
    Ok((conversation, nina))
}

/// A team that asks a site of ours for a Claude Code that starts, which is up while it is held.
async fn with_newest() -> Result<(Team, Serving, Vec<u8>)> {
    let program = fs::read(fake())?;
    let (site, _) = makers(FAKE, &program, program.clone()).await?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.tool_site = Some(site.origin.clone());
    })
    .await?;
    Ok((team, site, program))
}

async fn entry_at(team: &Team, id: &AccountId, wanted: EntryStep) -> Result<AccountEntry> {
    for _ in 0..LOOKS {
        let entry = team.core.account_entry(id).context("no sign-in is kept")?;
        if entry.step == wanted {
            return Ok(entry);
        }
        sleep(LOOK).await;
    }
    bail!("the sign-in never came to {wanted:?}");
}

async fn signed_in(team: &Team, id: &AccountId) -> Result<bool> {
    let accounts = team.core.account_statuses(true).await?;
    let account = accounts.into_iter().find(|one| &one.account.id == id);
    Ok(account.context("the account is gone")?.signed_in)
}

fn typed(code: &str) -> Secret {
    Secret::new(code.to_owned())
}

/// Whether any file under `folder` holds `text`.
fn written(folder: &Path, text: &str) -> Result<bool> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let found = if path.is_dir() {
            written(&path, text)?
        } else {
            // A file another program holds, as on Windows, is not one of ours to read.
            let held = fs::read(&path).unwrap_or_default();
            held.windows(text.len()).any(|part| part == text.as_bytes())
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl Write for Logged {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.extend_from_slice(part);
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn the_code_of_the_page_signs_the_account_in_and_is_written_nowhere() -> Result<()> {
    let logged = Logged::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(LevelFilter::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    // Of this thread, where all of the core of this test runs.
    let _capture = subscriber.set_default();
    let (team, _folder, _) = own_fake(|_| {}).await?;

    let (id, entry) = begun(&team, Engine::Claude).await?;
    assert_eq!(entry.step, EntryStep::Waiting);
    assert_eq!(entry.code, None);
    let address = entry.address.context("no page")?;
    assert!(
        address.starts_with("https://claude.ai/oauth/authorize?"),
        "{address}"
    );
    // Whoever comes back to it sees the same one.
    let again = team.core.enter_account(id.clone()).await?;
    assert_eq!(again.address.as_deref(), Some(address.as_str()));

    for wrong in ["", "two words"] {
        assert!(team.core.type_account_code(&id, &typed(wrong)).is_err());
    }
    let checking = team.core.type_account_code(&id, &typed(CODE))?;
    assert_eq!(checking.step, EntryStep::Checking);
    // One who types it too late finds nothing waiting.
    assert!(team.core.type_account_code(&id, &typed(CODE)).is_err());
    entry_at(&team, &id, EntryStep::Done).await?;
    assert!(signed_in(&team, &id).await?);

    let told = logged.0.lock().unwrap_or_else(PoisonError::into_inner);
    let told = String::from_utf8_lossy(&told);
    for secret in [CODE, "state=fake"] {
        assert!(!told.contains(secret), "{told}");
        assert!(!written(&root(&team)?, secret)?);
    }
    Ok(())
}

#[tokio::test]
async fn a_code_that_is_wrong_or_late_is_said_and_it_may_begin_again() -> Result<()> {
    let (team, _folder, _) = own_fake(|_| {}).await?;
    let (id, _) = begun(&team, Engine::Claude).await?;
    team.core.type_account_code(&id, &typed("spent"))?;
    entry_at(&team, &id, EntryStep::Failed(EntryFailure::Code)).await?;
    assert!(!signed_in(&team, &id).await?);
    let again = team.core.enter_account(id.clone()).await?;
    assert_eq!(again.step, EntryStep::Waiting);

    let team = team
        .restart_with(|settings| settings.entry_time = Duration::from_secs(1))
        .await?;
    // What ran ended with the server.
    assert!(team.core.account_entry(&id).is_none());
    team.core.enter_account(id.clone()).await?;
    entry_at(&team, &id, EntryStep::Failed(EntryFailure::Expired)).await?;
    Ok(())
}

#[tokio::test]
async fn a_sign_in_that_is_cancelled_is_gone() -> Result<()> {
    let (team, _folder, _) = own_fake(|_| {}).await?;
    let (id, _) = begun(&team, Engine::Claude).await?;
    team.core.stop_entry(&id);
    assert!(team.core.account_entry(&id).is_none());
    assert!(team.core.type_account_code(&id, &typed(CODE)).is_err());
    assert!(!signed_in(&team, &id).await?);
    Ok(())
}

#[tokio::test]
async fn codex_gives_the_code_to_type_on_its_page_and_is_waited_for() -> Result<()> {
    let (team, _folder, program) = own_fake(|_| {}).await?;
    let id = new_account(&team, Engine::Codex).await?;
    let hold = program.with_extension("hold");
    fs::write(&hold, "")?;

    let entry = team.core.enter_account(id.clone()).await?;
    let entry = if entry.code.is_some() {
        entry
    } else {
        // The page is named before the code is.
        sleep(Duration::from_millis(500)).await;
        entry_at(&team, &id, EntryStep::Waiting).await?
    };
    assert_eq!(
        entry.address.as_deref(),
        Some("https://auth.openai.com/codex/device")
    );
    assert_eq!(entry.code.as_deref(), Some("KD7F-4MQ2R"));
    assert!(team.core.type_account_code(&id, &typed(CODE)).is_err());

    fs::remove_file(&hold)?;
    entry_at(&team, &id, EntryStep::Done).await?;
    assert!(signed_in(&team, &id).await?);

    // Refused by the account.
    fs::write(program.with_extension("refuse"), "")?;
    team.core.enter_account(id.clone()).await?;
    entry_at(&team, &id, EntryStep::Failed(EntryFailure::Other)).await?;
    Ok(())
}

#[tokio::test]
async fn a_program_that_is_not_there_is_said_and_keys_alone_sign_nothing_in() -> Result<()> {
    let team = Team::start(Path::new("/no/such/program"), 1).await?;
    let (id, entry) = begun(&team, Engine::Claude).await?;
    assert_eq!(entry.step, EntryStep::Failed(EntryFailure::Missing));

    let team = team
        .restart_with(|settings| settings.keys_only = true)
        .await?;
    assert!(team.core.enter_account(id.clone()).await.is_err());
    assert!(team.core.leave_account(id).await.is_err());
    let claude: ProviderId = "claude".parse()?;
    assert!(team.core.install_tool(claude, None).is_err());
    Ok(())
}

#[tokio::test]
async fn an_account_is_left_once_who_answers_with_it_ended() -> Result<()> {
    let (team, _folder, _) = own_fake(|_| {}).await?;
    let (id, _) = begun(&team, Engine::Claude).await?;
    team.core.type_account_code(&id, &typed(CODE))?;
    entry_at(&team, &id, EntryStep::Done).await?;
    team.core.use_account(id.clone()).await?;
    let (conversation, nina) = at_work(&team).await?;

    let left = team.core.leave_account(id.clone());
    tokio::pin!(left);
    let still = timeout(Duration::from_millis(300), &mut left).await;
    assert!(still.is_err(), "it did not wait for the turn");
    assert!(signed_in(&team, &id).await?);

    team.core.stop(conversation, nina).await?;
    left.await?;
    assert!(!signed_in(&team, &id).await?);
    Ok(())
}

/// Asks for the newest Claude Code and waits until the installation is over, or failed.
async fn install(team: &Team) -> Result<Option<InstallFailure>> {
    team.core.install_tool("claude".parse()?, None)?;
    installed(team).await
}

async fn installed(team: &Team) -> Result<Option<InstallFailure>> {
    for _ in 0..LOOKS {
        match team.core.tools_status(false).await?.installing {
            None => return Ok(None),
            Some(one) if one.failed.is_some() => return Ok(one.failed),
            Some(_) => sleep(LOOK).await,
        }
    }
    bail!("the installation never ended");
}

/// The version of Claude Code in use, when it was put there from here, and the one that failed.
async fn claude(team: &Team) -> Result<(String, bool, Option<String>)> {
    let (_, tools) = team.core.tools_in_day().await?;
    let tool = tools.into_iter().find(|tool| tool.engine == Engine::Claude);
    let tool = tool.context("no tool told")?;
    Ok((tool.version, tool.changed_at.is_some(), tool.failed))
}

#[tokio::test]
async fn a_program_is_installed_and_a_version_that_does_not_start_leaves_the_one_before()
-> Result<()> {
    let (team, _site, program) = with_newest().await?;
    assert_eq!(install(&team).await?, None);
    assert_eq!(claude(&team).await?, (FAKE.to_owned(), true, None));

    let (broken, _) = makers(NEW, BROKEN, BROKEN.to_vec()).await?;
    let team = team
        .restart_with(|settings| settings.tool_site = Some(broken.origin.clone()))
        .await?;
    assert_eq!(install(&team).await?, Some(InstallFailure::Broken));
    let kept = (FAKE.to_owned(), true, Some(NEW.to_owned()));
    assert_eq!(claude(&team).await?, kept);
    // And it still answers.
    let nina = team.agent("Nina", Engine::Claude).await?;
    let conversation = converse_and_wait(&team, &nina, "echo ainda").await?;
    assert_eq!(last_text(&team, &conversation).await?, "ainda");

    // A download that stops half way changes nothing.
    let half = program[..program.len() / 2].to_vec();
    let (halved, _) = makers("99.1.0", &program, half).await?;
    let team = team
        .restart_with(|settings| settings.tool_site = Some(halved.origin.clone()))
        .await?;
    assert!(install(&team).await?.is_some());
    assert_eq!(claude(&team).await?, kept);
    Ok(())
}

#[tokio::test]
async fn an_installation_waits_for_the_turn_that_runs_and_may_be_stopped() -> Result<()> {
    let (team, _site, _) = with_newest().await?;
    let (conversation, nina) = at_work(&team).await?;

    let waits = async || -> Result<()> {
        team.core.install_tool("claude".parse()?, None)?;
        for _ in 0..LOOKS {
            let installing = team.core.tools_status(false).await?.installing;
            if installing.is_some_and(|one| one.step == InstallStep::Wait) {
                return Ok(());
            }
            sleep(LOOK).await;
        }
        bail!("the installation never waited");
    };
    waits().await?;
    team.core.stop_installing();
    assert_eq!(installed(&team).await?, None);
    assert!(!claude(&team).await?.1);

    waits().await?;
    team.core.stop(conversation, nina).await?;
    assert_eq!(installed(&team).await?, None);
    assert!(claude(&team).await?.1);
    Ok(())
}
