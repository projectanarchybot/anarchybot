//! The limits of every account, what is kept of them for the person, and the spare engine.

use std::time::Duration;

use anarchy_core::{AccountLimit, LimitState, Settings};
use anarchy_store::{
    AccountId, ConversationId, Month, RoutineModel, Spare, SwitchWhy, Switched, When,
};
use jiff::Timestamp;

use super::{
    accounts::{add_account, root},
    routines::{plan, save},
    *,
};

/// What Claude Code answers, with a window of five hours used to `used` that renews at `resets_at`.
pub(super) fn claude_answer(used: u32, resets_at: &str) -> String {
    format!(
        r#"{{"subscription_type": "max", "rate_limits": {{
            "five_hour": {{"utilization": {used}, "resets_at": "{resets_at}"}},
            "seven_day": {{}},
            "model_scoped": [{{"display_name": "Fable", "utilization": 100}}]
        }}}}"#
    )
}

/// What Codex answers: a plan, a window of five hours and nothing of when it renews.
const CODEX_ANSWER: &str = r#"{"rateLimits": {
    "planType": "plus",
    "primary": {"usedPercent": 40, "windowDurationMins": 300}
}}"#;

const FAR: &str = "2100-01-01T00:00:00Z";

/// An account signed in with its tool, which answers about its limits with `told`.
pub(super) async fn signed_in(
    team: &Team,
    engine: Engine,
    name: &str,
    told: &str,
) -> Result<AccountId> {
    let id = AccountId::random();
    team.core
        .put_account(id.clone(), engine, name, None)
        .await?;
    // Looking at the accounts makes their folders.
    team.core.account_statuses(true).await?;
    let folder = account_folder(team, &id)?;
    fs::write(folder.join("limits.json"), told)?;
    fs::write(folder.join("signed-in"), "")?;
    team.core.account_statuses(true).await?;
    Ok(id)
}

pub(super) fn account_folder(team: &Team, id: &AccountId) -> Result<PathBuf> {
    Ok(root(team)?.join("accounts").join(id.to_string()))
}

fn times_asked(team: &Team, id: &AccountId) -> Result<usize> {
    let record = account_folder(team, id)?.join("asked-limits");
    Ok(fs::read_to_string(record)?.lines().count())
}

pub(super) async fn limit_of(team: &Team, id: &AccountId) -> Result<AccountLimit> {
    let all = team.core.account_limits().await?;
    all.into_iter()
        .find(|one| one.id == id.to_string())
        .context("the account is not told")
}

/// A team that waits this long for a tool, and asks it again after this long.
async fn timed(answer_within: Duration, asked_every: Duration) -> Result<Team> {
    Team::start_with(fake(), 4, |settings: &mut Settings| {
        settings.limits_answer_within = answer_within;
        settings.limits_asked_every = asked_every;
    })
    .await
}

fn used(limit: &AccountLimit) -> Vec<(Option<&str>, Option<u64>, Option<f64>)> {
    let windows = limit.windows.iter();
    windows
        .map(|one| (one.name.as_deref(), one.minutes, one.used_percent))
        .collect()
}

#[tokio::test]
async fn each_account_tells_its_own_windows_and_is_asked_once_a_minute() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let first = signed_in(&team, Engine::Claude, "One", &claude_answer(25, FAR)).await?;
    let second = signed_in(&team, Engine::Claude, "Two", &claude_answer(100, FAR)).await?;
    let codex = signed_in(&team, Engine::Codex, "Three", CODEX_ANSWER).await?;

    let one = limit_of(&team, &first).await?;
    let two = limit_of(&team, &second).await?;
    let three = limit_of(&team, &codex).await?;

    assert_eq!(one.plan.as_deref(), Some("max"));
    assert_eq!(one.state, LimitState::Fine);
    // What was not told is unknown, never nothing nor all.
    assert_eq!(
        used(&one),
        [
            (None, Some(300), Some(25.0)),
            (None, Some(10_080), None),
            (Some("Fable"), None, Some(100.0)),
        ]
    );
    assert!(matches!(two.state, LimitState::Limited { until: Some(_) }));
    assert_eq!(three.plan.as_deref(), Some("plus"));
    assert_eq!(used(&three), [(None, Some(300), Some(40.0))]);
    assert_eq!(three.windows[0].resets_at, None);
    for id in [&first, &second, &codex] {
        assert_eq!(times_asked(&team, id)?, 1);
    }
    Ok(())
}

#[tokio::test]
async fn a_tool_that_never_answers_leaves_what_was_seen() -> Result<()> {
    let team = timed(Duration::from_secs(2), Duration::ZERO).await?;
    let claude = signed_in(&team, Engine::Claude, "One", &claude_answer(25, FAR)).await?;
    let codex = signed_in(&team, Engine::Codex, "Two", "silent").await?;
    let seen = limit_of(&team, &claude).await?;

    fs::write(
        account_folder(&team, &claude)?.join("limits.json"),
        "silent",
    )?;
    let kept = limit_of(&team, &claude).await?;
    let never = limit_of(&team, &codex).await?;

    assert!(kept.stale);
    assert_eq!(kept.windows, seen.windows);
    assert!(never.stale);
    assert_eq!((never.state, never.windows.len()), (LimitState::Unknown, 0));
    Ok(())
}

/// Saves a routine of the agent, runs it by hand and returns what is told from then on.
async fn run_a_routine(team: &Team, agent: &AgentId) -> Result<Receiver<Event>> {
    let routine = plan(agent, "echo Nada de novo.", When::Call);
    save(team, &routine).await?;
    let events = team.core.watch();
    team.core.run_routine(routine.id, PersonId::owner()).await?;
    Ok(events)
}

/// A fifth of an account of Claude that is nearly at its limit, which renews in a moment, kept for
/// the person.
async fn keep_for_the_person(team: &Team) -> Result<()> {
    let soon = Timestamp::from_millisecond(Timestamp::now().as_millisecond() + 4000)?;
    let account = signed_in(
        team,
        Engine::Claude,
        "Work",
        &claude_answer(90, &soon.to_string()),
    )
    .await?;
    team.core.use_account(account.clone()).await?;
    team.core.set_kept_percent(20).await?;
    limit_of(team, &account).await?;
    Ok(())
}

/// Where the routine that ran writes.
async fn kept_conversation(team: &Team) -> Result<ConversationId> {
    let routines = team
        .core
        .routines(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    routines
        .into_iter()
        .find_map(|one| one.conversation_id)
        .context("no conversation")
}

/// Waits for the routine to be held back, and says where it writes.
async fn held_back(
    team: &Team,
    events: &mut Receiver<Event>,
    agent: &AgentId,
) -> Result<ConversationId> {
    let id = kept_conversation(team).await?;
    let kept = |state: &ActivityState| matches!(state, ActivityState::Paused { kept: true, .. });
    until_state(events, &id, agent, kept).await?;
    Ok(id)
}

#[tokio::test]
async fn what_is_kept_for_the_person_holds_the_rest_until_the_limit_renews() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    keep_for_the_person(&team).await?;

    // The person goes on.
    converse_and_wait(&team, &nina, "echo oi").await?;
    let mut events = run_a_routine(&team, &nina).await?;
    let id = held_back(&team, &mut events, &nina).await?;
    until_done(&mut events, &id, &nina).await?;

    assert_eq!(messages(&team, &id).await?.len(), 2);
    assert_eq!(last_text(&team, &id).await?, "Nada de novo.");
    Ok(())
}

#[tokio::test]
async fn what_is_kept_is_weighed_for_the_model_of_the_routine_not_of_the_bot() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Codex, 4).await?;
    keep_for_the_person(&team).await?;

    let mut routine = plan(&nina, "echo Nada de novo.", When::Call);
    routine.rules.model = Some(RoutineModel {
        engine: Engine::Claude,
        model: "haiku".to_owned(),
        effort: None,
    });
    save(&team, &routine).await?;
    let mut events = team.core.watch();
    team.core.run_routine(routine.id, PersonId::owner()).await?;
    held_back(&team, &mut events, &nina).await?;
    Ok(())
}

#[tokio::test]
async fn a_limit_of_the_day_stops_the_next_turn() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    team.core.set_day_limit(Some(0.1)).await?;

    let mut events = team.core.watch();
    team.send(&id, "echo mais").await?;

    let over = |state: &ActivityState| matches!(state, ActivityState::Limit { of_day: true, .. });
    until_state(&mut events, &id, &nina, over).await?;
    Ok(())
}

#[tokio::test]
async fn the_use_is_told_by_where_it_went() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    converse_and_wait(&team, &nina, "echo oi").await?;
    let mut events = run_a_routine(&team, &nina).await?;
    events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;

    let month = Month {
        name: Timestamp::now().to_string().chars().take(7).collect(),
        offset_minutes: 0,
    };
    let usage = team.core.usage(month, None).await?;

    let turns: u32 = usage.sources.iter().map(|one| one.turns).sum();
    assert_eq!((usage.sources.len(), turns), (2, 2));
    Ok(())
}

/// A team whose Nina works with a key of its own, so that the spare one can be asked.
async fn with_spare(engine: Engine, model: &str) -> Result<(Team, AgentId)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let work = add_account(&team, Engine::Claude, "Work").await?;
    team.core.use_account(work).await?;
    if engine == Engine::Codex {
        let spare = add_account(&team, engine, "Spare").await?;
        team.core.use_account(spare).await?;
    }
    let spare = Spare {
        engine,
        model: model.to_owned(),
    };
    team.core.set_spare(Some(spare)).await?;
    Ok((team, nina))
}

async fn last_switch(team: &Team, id: &ConversationId) -> Result<Option<Switched>> {
    let last = messages(team, id).await?.pop();
    Ok(last.and_then(|message| message.switched))
}

#[tokio::test]
async fn the_spare_engine_answers_when_nothing_was_done_and_the_first_is_tried_again() -> Result<()>
{
    let cases = [
        ("down fake", Engine::Claude, "other", "Work"),
        ("down fake", Engine::Codex, "fake-codex", "Spare"),
        ("spent fake", Engine::Codex, "fake-codex", "Spare"),
    ];
    for (asked, engine, model, account) in cases {
        let (team, nina) = with_spare(engine, model).await?;

        let id = converse_and_wait(&team, &nina, asked).await?;

        assert_eq!(last_text(&team, &id).await?, model, "{asked} {engine:?}");
        let spared = Switched {
            account: account.to_owned(),
            why: SwitchWhy::Spare,
        };
        assert_eq!(last_switch(&team, &id).await?, Some(spared));

        // The first one is asked again: the reply is its own, or all it has to catch up with.
        let again = ask(&team, &id, &nina, "echo dois").await?;
        assert!(again.contains("dois"), "{again}");
        let back = Switched {
            account: "Work".to_owned(),
            why: SwitchWhy::Back,
        };
        assert_eq!(last_switch(&team, &id).await?, Some(back));
    }
    Ok(())
}

#[tokio::test]
async fn the_spare_engine_is_not_asked_once_something_was_done() -> Result<()> {
    let (team, nina) = with_spare(Engine::Claude, "other").await?;
    let mut events = team.core.watch();

    let id = team.converse(&[&nina], "down fake echo x >> marks").await?;

    let waits = |state: &ActivityState| matches!(state, ActivityState::Paused { down: true, .. });
    until_state(&mut events, &id, &nina, waits).await?;
    assert_eq!(last_text(&team, &id).await?, "did ");
    Ok(())
}
