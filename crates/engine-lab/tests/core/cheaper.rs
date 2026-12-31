//! What makes an answer cost less and come sooner: long results of tools cut on the way in,
//! routines answered together, engines started ahead and where the time of an answer went.

use std::{collections::HashSet, time::Duration};

use anarchy_store::{
    PageDraft, PageId, PersonId, Place, Routine, RoutinePlan, StepKind, TurnState, When,
};
use engine_lab::Team;
use rusqlite::Connection;
use serde_json::json;
use tokio::time::sleep;

use super::{
    assistant::started,
    routines::{plan, save},
    *,
};

/// Longer than a process that was going to start takes to be written down.
const SETTLED: Duration = Duration::from_millis(700);

fn database(team: &Team) -> Result<Connection> {
    Ok(Connection::open(team.database())?)
}

fn count(team: &Team, sql: &str) -> Result<i64> {
    Ok(database(team)?.query_row(sql, [], |row| row.get(0))?)
}

fn joined_turns(team: &Team) -> Result<i64> {
    count(team, "SELECT count(*) FROM turns WHERE joined IS NOT NULL")
}

#[tokio::test]
async fn a_long_result_goes_in_cut_and_the_rest_is_asked_for() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let lines: String = (0..1500)
        .map(|line| format!("linha número {line}\n"))
        .collect();
    let draft = PageDraft {
        id: PageId::random(),
        folder: String::new(),
        title: "Longa".to_owned(),
        text: format!("{lines}Aluguel vence dia 5.\n"),
        version: 0,
    };
    team.core
        .save_memory_page(team.project_id.clone(), draft, PersonId::owner())
        .await?;

    let id = converse_and_wait(&team, &nina, r#"tool read_memory {"title":"Longa"}"#).await?;
    let first = last_text(&team, &id).await?;
    assert!(first.contains("\"kept:1@"), "not cut: {}", first.len());
    assert!(!first.contains("Aluguel"), "{}", first.len());

    let find = json!({"query": "kept:1 aluguel"});
    send_and_wait(&team, &id, &nina, &format!("tool search_memory {find}")).await?;
    let found = last_text(&team, &id).await?;
    assert!(found.contains("Aluguel vence dia 5."), "{found}");

    // Another conversation reads nothing of it.
    let other = converse_and_wait(&team, &nina, &format!("tool search_memory {find}")).await?;
    let refused = last_text(&team, &other).await?;
    assert!(refused.starts_with("error:"), "{refused}");

    assert_eq!(count(&team, "SELECT count(*) FROM kept_results")?, 1);
    team.core.remove_conversation(id, PersonId::owner()).await?;
    assert_eq!(count(&team, "SELECT count(*) FROM kept_results")?, 0);
    Ok(())
}

/// Saves routines that run at the same minute, each in a new conversation, and runs them.
async fn run_at_once(team: &Team, plans: &[(RoutinePlan, PersonId)]) -> Result<()> {
    for (plan, by) in plans {
        team.core
            .save_routine(team.project_id.clone(), plan.clone(), by.clone())
            .await?;
    }
    let routines = routines_of_all(team).await?;
    let due = routines.iter().filter_map(|one| one.next).max();
    Ok(team.core.run_due_routines(due.context("never")?).await?)
}

/// Every routine, each asked of who sees it: what a person keeps to themselves is theirs alone.
async fn routines_of_all(team: &Team) -> Result<Vec<Routine>> {
    let names = team.core.person_names();
    let people = names.iter().map(|one| one.id.clone());
    let mut all: Vec<Routine> = Vec::new();
    for person in people.chain([PersonId::owner()]) {
        let project = team.project_id.clone();
        for one in team.core.routines(project, Some(person)).await? {
            if all.iter().all(|kept| kept.plan.id != one.plan.id) {
                all.push(one);
            }
        }
    }
    Ok(all)
}

/// Waits until every run ended, and says how, with the last text of its conversation.
async fn outcomes(team: &Team) -> Result<Vec<(String, TurnState, String)>> {
    for _ in 0..1000 {
        let routines = routines_of_all(team).await?;
        let ended = |state: TurnState| matches!(state, TurnState::Done | TurnState::Failed);
        if routines
            .iter()
            .all(|one| one.runs.first().is_some_and(|run| ended(run.status)))
        {
            let mut told = Vec::new();
            for one in routines {
                let status = one.runs[0].status;
                let id = one.conversation_id.context("no conversation")?;
                told.push((one.plan.name, status, last_text(team, &id).await?));
            }
            told.sort_by(|a, b| a.0.cmp(&b.0));
            return Ok(told);
        }
        sleep(Duration::from_millis(10)).await;
    }
    bail!("the routines did not end")
}

fn at_noon(agent: &AgentId, name: &str, task: &str) -> (RoutinePlan, PersonId) {
    let when = When::Clock {
        days: (1..=7).collect(),
        at: "12:00".to_owned(),
        month_day: None,
        month: None,
        also: Vec::new(),
    };
    let plan = RoutinePlan {
        name: name.to_owned(),
        place: Place::New,
        ..plan(agent, task, when)
    };
    (plan, PersonId::owner())
}

fn done(name: &str, text: &str) -> (String, TurnState, String) {
    (name.to_owned(), TurnState::Done, text.to_owned())
}

/// Two routines of one bot at noon, the second with this task, run when their time comes.
async fn two_at_noon(second: &str) -> Result<Team> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plans = [at_noon(&nina, "a", "echo um"), at_noon(&nina, "b", second)];
    run_at_once(&team, &plans).await?;
    Ok(team)
}

#[tokio::test]
async fn routines_due_together_are_one_request_with_an_answer_each() -> Result<()> {
    let team = two_at_noon("echo dois").await?;

    assert_eq!(outcomes(&team).await?, [done("a", "um"), done("b", "dois")]);
    assert_eq!(joined_turns(&team)?, 1);
    Ok(())
}

#[tokio::test]
async fn answers_that_cannot_be_told_apart_are_asked_one_by_one() -> Result<()> {
    let team = two_at_noon("tangle").await?;

    assert_eq!(outcomes(&team).await?, [done("a", "um"), done("b", "ok")]);
    assert_eq!(joined_turns(&team)?, 0);
    Ok(())
}

#[tokio::test]
async fn one_routine_that_fails_does_not_take_the_others() -> Result<()> {
    let team = two_at_noon("signed-out").await?;

    let ended = outcomes(&team).await?;
    assert_eq!(ended[0], done("a", "um"));
    assert_eq!(ended[1].1, TurnState::Failed, "{ended:?}");
    Ok(())
}

#[tokio::test]
async fn routines_answered_together_change_no_setting() -> Result<()> {
    let (team, new) = started().await?;
    let change = json!({"what": "mode", "to": "complete"});
    let task = format!("tool settings_change {change}");
    let plans = [
        at_noon(&new.bot.agent_id, "a", "echo um"),
        at_noon(&new.bot.agent_id, "b", &task),
    ];
    let mut events = team.core.watch();

    run_at_once(&team, &plans).await?;

    // Put to run by itself, where no message of a person asked for it either.
    let asked = asked_of_person(&mut events).await?;
    assert_eq!(asked.kind, StepKind::Adjust);
    assert!(team.core.modes().await?.iter().all(|one| !one.advanced));
    assert_eq!(joined_turns(&team)?, 0);
    Ok(())
}

/// Runs both and asserts that each was asked and answered by itself.
async fn each_by_itself(team: &Team, plans: &[(RoutinePlan, PersonId)]) -> Result<()> {
    run_at_once(team, plans).await?;
    assert_eq!(outcomes(team).await?, [done("a", "um"), done("b", "dois")]);
    assert_eq!(joined_turns(team)?, 0);
    Ok(())
}

#[tokio::test]
async fn those_of_two_people_are_never_one_request() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let bia = joined(&team, "Bia").await?;

    let mut hers = at_noon(&nina, "b", "echo dois");
    hers.1 = bia;

    each_by_itself(&team, &[at_noon(&nina, "a", "echo um"), hers]).await
}

#[tokio::test]
async fn one_with_a_check_first_runs_by_itself() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    fs::write(team.folder().join("conta.txt"), "")?;

    let mut checked = at_noon(&nina, "b", "echo dois");
    checked.0.rules.check = Some(anarchy_store::Check {
        when: "file_exists".to_owned(),
        of: "conta.txt".to_owned(),
    });
    let other = at_noon(&nina, "a", "echo um");
    save(&team, &other.0).await?;

    each_by_itself(&team, &[other, checked]).await
}

/// A file in the folder an agent works in, where each process of the tool writes its id.
struct Starts(PathBuf);

impl Starts {
    fn record(folder: &Path) -> Result<Self> {
        let file = folder.join(RECORD_STARTS);
        fs::write(&file, "")?;
        Ok(Self(file))
    }

    fn ids(&self) -> Result<Vec<String>> {
        Ok(fs::read_to_string(&self.0)?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    async fn until(&self, count: usize) -> Result<Vec<String>> {
        for _ in 0..500 {
            let ids = self.ids()?;
            if ids.len() >= count {
                return Ok(ids);
            }
            sleep(Duration::from_millis(10)).await;
        }
        bail!("{count} processes did not start: {:?}", self.ids()?)
    }
}

/// A bot whose engine starts as soon as a conversation of it is open.
async fn quick_to_start() -> Result<(Team, AgentId)> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.ahead.after = Duration::from_millis(10);
    })
    .await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    Ok((team, nina))
}

#[tokio::test]
async fn a_conversation_kept_open_has_its_engine_started_only_with_memory_to_spare() -> Result<()> {
    let (team, nina) = quick_to_start().await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let team = team.restart().await?;
    let starts = Starts::record(&team.folder())?;

    team.memory_to_spare(false);
    let held = team.core.open_ahead(id.clone(), PersonId::owner());
    sleep(SETTLED).await;
    assert_eq!(starts.ids()?, Vec::<String>::new());
    drop(held);

    team.memory_to_spare(true);
    let _held = team.core.open_ahead(id.clone(), PersonId::owner());
    let ahead = starts.until(1).await?;
    send_and_wait(&team, &id, &nina, "pid").await?;
    assert_eq!(last_text(&team, &id).await?, ahead[0]);
    Ok(())
}

#[tokio::test]
async fn an_account_at_its_limit_starts_nothing_ahead() -> Result<()> {
    let (team, nina) = quick_to_start().await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "quota 3600 true").await?;
    events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    let team = team.restart().await?;
    let starts = Starts::record(&team.folder())?;
    team.memory_to_spare(true);

    let _held = team.core.open_ahead(id, PersonId::owner());
    sleep(SETTLED).await;

    assert_eq!(starts.ids()?, Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn the_next_conversation_of_the_assistant_takes_the_spare_engine() -> Result<()> {
    let (team, new) = started().await?;
    let agents = team.core.agents().await?;
    let folder = agents[0].profile.folder.clone().context("no folder")?;
    let starts = Starts::record(Path::new(&folder))?;

    // Without word of the memory, nothing is kept for later.
    converse_and_wait(&team, &new.bot.agent_id, "echo oi").await?;
    sleep(SETTLED).await;
    assert_eq!(starts.ids()?.len(), 1);

    team.memory_to_spare(true);
    converse_and_wait(&team, &new.bot.agent_id, "echo oi").await?;
    let ids = starts.until(3).await?;
    let next = converse_and_wait(&team, &new.bot.agent_id, "pid").await?;

    assert_eq!(last_text(&team, &next).await?, ids[2]);
    Ok(())
}

#[tokio::test]
async fn a_bot_is_told_to_say_what_it_will_do_and_a_quick_answer_is_only_that() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;

    let id = converse_and_wait(&team, &nina, "told").await?;
    let told = last_text(&team, &id).await?;
    let quick = converse_and_wait(&team, &nina, "echo oi").await?;

    assert!(told.contains("Before your first slow tool"), "{told}");
    assert_eq!(last_text(&team, &quick).await?, "oi");
    Ok(())
}

#[tokio::test]
async fn the_times_of_an_answer_add_up_to_what_it_took() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 1).await?;
    let mut events = team.core.watch();
    let first = team.converse(&[&nina], "nap 300").await?;
    let second = team.converse(&[&nina], "echo oi").await?;
    let mut open: HashSet<ConversationId> = [first.clone(), second].into();
    events_until(&mut events, |event| {
        if let Event::Closed {
            conversation_id, ..
        } = event
        {
            open.remove(conversation_id);
        }
        open.is_empty()
    })
    .await?;

    // The time of the start is read just before the database puts its own on the line: one taken up
    // at once may have started a moment before it was put in line, and waited nothing.
    let apart = "SELECT count(*) FROM turns WHERE waited_ms + opened_ms + thought_ms + tools_ms
        + wrote_ms <> ended_at - min(queued_at, started_at)";
    assert_eq!(count(&team, apart)?, 0);
    let waited = "SELECT max(waited_ms) FROM turns";
    assert!(count(&team, waited)? >= 200);
    let before_words = "SELECT max(opened_ms + thought_ms) FROM turns";
    assert!(count(&team, before_words)? >= 300);
    // The screen is told the same of each answer.
    let answer = messages(&team, &first).await?.pop().context("no answer")?;
    let spent = answer.spent.context("no times")?;
    assert!(spent.opened + spent.thought >= 300, "{spent:?}");
    Ok(())
}
