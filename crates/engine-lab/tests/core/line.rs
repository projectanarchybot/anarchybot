//! Many accounts in a line: the order of the person, going on by a key at a limit and coming
//! back, and that no signed-in plan is ever left for another by itself.

use std::{fs, time::Duration};

use anarchy_store::{AccountId, Choices, SwitchWhy, Switched};
use anyhow::Context;
use tokio::time::sleep;

use super::{accounts::add_account, accounts::root, *};

/// An account with its own sign-in, signed in as the person would do it.
async fn add_plan(team: &Team, engine: Engine, name: &str) -> Result<AccountId> {
    let id = AccountId::random();
    team.core
        .put_account(id.clone(), engine, name, None)
        .await?;
    team.core.account_statuses(true).await?;
    let folder = root(team)?.join("accounts").join(id.to_string());
    fs::write(folder.join("signed-in"), "")?;
    Ok(id)
}

async fn going_on_by_key(team: &Team) -> Result<()> {
    let choices = Choices {
        auto_switch: true,
        auto_wait: false,
    };
    Ok(team.core.set_choices(choices).await?)
}

/// The line of an engine, by name, and which of it is in use.
async fn line(team: &Team, engine: Engine) -> Result<(Vec<String>, AccountId)> {
    let statuses = team.core.account_statuses(false).await?;
    let of_engine: Vec<_> = statuses
        .into_iter()
        .map(|one| one.account)
        .filter(|one| one.engine == engine)
        .collect();
    let chosen = of_engine.iter().find(|one| one.chosen);
    let chosen = chosen.context("none in use")?.id.clone();
    Ok((of_engine.into_iter().map(|one| one.name).collect(), chosen))
}

fn done(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Done { .. })
}

fn stopped_at_limit(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Failed(failure) if failure.kind == FailureKind::QuotaExceeded)
}

/// How often a conversation was told that who answers changed, and to whom.
async fn told(team: &Team, id: &ConversationId) -> Result<Vec<Switched>> {
    let messages = messages(team, id).await?;
    Ok(messages
        .into_iter()
        .filter_map(|one| one.switched)
        .collect())
}

/// Says something that reaches a limit, which comes back in `seconds`, and waits for a state.
async fn hit(
    team: &Team,
    agent: &AgentId,
    seconds: u32,
    wanted: fn(&ActivityState) -> bool,
) -> Result<ConversationId> {
    let mut events = team.core.watch();
    let id = team
        .converse(&[agent], &format!("quota {seconds} echo x"))
        .await?;
    until_state(&mut events, &id, agent, wanted).await?;
    Ok(id)
}

#[tokio::test]
async fn a_new_account_goes_to_the_end_and_the_order_is_kept() -> Result<()> {
    let engine = Engine::Claude;
    let team = Team::start(fake(), 4).await?;
    let first = AccountId::first(engine);
    let mut ids = Vec::new();
    for name in ["Zeta", "Alfa", "Meio"] {
        ids.push(add_account(&team, engine, name).await?);
    }
    assert_eq!(line(&team, engine).await?.0, ["", "Zeta", "Alfa", "Meio"]);

    team.core
        .move_account(ids[2].clone(), Some(first.clone()))
        .await?;
    team.core.move_account(ids[0].clone(), None).await?;
    assert_eq!(line(&team, engine).await?.0, ["Meio", "", "Alfa", "Zeta"]);

    team.core.remove_account(ids[2].clone()).await?;
    add_account(&team, engine, "Meio").await?;
    assert_eq!(line(&team, engine).await?.0, ["", "Alfa", "Zeta", "Meio"]);

    // The other tool has a line of its own.
    let elsewhere = AccountId::first(Engine::Codex);
    let across = team.core.move_account(ids[0].clone(), Some(elsewhere));
    assert!(across.await.is_err());

    let team = team.restart().await?;
    assert_eq!(line(&team, engine).await?.0, ["", "Alfa", "Zeta", "Meio"]);
    Ok(())
}

#[tokio::test]
async fn no_signed_in_plan_is_left_for_another_by_itself() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        add_plan(&team, engine, "Estudos").await?;
        going_on_by_key(&team).await?;

        let id = hit(&team, &nina, 60, stopped_at_limit).await?;

        assert_eq!(line(&team, engine).await?.1, AccountId::first(engine));
        assert_eq!(told(&team, &id).await?, [], "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn the_key_goes_on_and_gives_the_place_back_when_the_plan_renews() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        add_plan(&team, engine, "Estudos").await?;
        let key = add_account(&team, engine, "Reserva").await?;
        going_on_by_key(&team).await?;

        let id = hit(&team, &nina, 3, done).await?;

        // Past the other signed-in plan, straight to the key, and told once.
        assert_eq!(line(&team, engine).await?.1, key, "{engine:?}");
        let expected = Switched {
            account: "Reserva".to_owned(),
            why: SwitchWhy::Limit,
        };
        assert_eq!(told(&team, &id).await?, [expected], "{engine:?}");
        assert!(last_text(&team, &id).await?.starts_with("resumed: "));

        sleep(Duration::from_secs(4)).await;
        ask(&team, &id, &nina, "echo depois").await?;
        assert_eq!(line(&team, engine).await?.1, AccountId::first(engine));
        assert_eq!(told(&team, &id).await?.len(), 2, "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn two_that_reach_the_limit_at_once_change_once() -> Result<()> {
    let engine = Engine::Claude;
    let (team, nina, ivo) = team_of_two(4).await?;
    let key = add_account(&team, engine, "Reserva").await?;
    going_on_by_key(&team).await?;
    let mut events = team.core.watch();
    let mut other = team.core.watch();

    let first = team.converse(&[&nina], "quota 60 sleep 1").await?;
    let second = team.converse(&[&ivo], "quota 60 sleep 1").await?;
    until_done(&mut events, &first, &nina).await?;
    until_done(&mut other, &second, &ivo).await?;

    assert_eq!(line(&team, engine).await?.1, key);
    for id in [first, second] {
        assert_eq!(told(&team, &id).await?.len(), 1);
    }
    Ok(())
}

#[tokio::test]
async fn a_key_with_no_room_leaves_everything_waiting() -> Result<()> {
    let engine = Engine::Claude;
    let (team, nina) = team_of_one(engine, 4).await?;
    let key = add_account(&team, engine, "Reserva").await?;
    team.core.use_account(key).await?;
    hit(&team, &nina, 60, stopped_at_limit).await?;
    team.core.use_account(AccountId::first(engine)).await?;
    going_on_by_key(&team).await?;

    hit(&team, &nina, 60, stopped_at_limit).await?;

    assert_eq!(line(&team, engine).await?.1, AccountId::first(engine));
    Ok(())
}

#[tokio::test]
async fn the_ceiling_of_money_holds_what_the_key_would_go_on_with() -> Result<()> {
    let engine = Engine::Claude;
    let (team, nina) = team_of_one(engine, 4).await?;
    add_account(&team, engine, "Reserva").await?;
    going_on_by_key(&team).await?;
    team.core.set_day_limit(Some(0.25)).await?;

    let barred = |state: &ActivityState| matches!(state, ActivityState::Limit { .. });
    hit(&team, &nina, 60, barred).await?;
    Ok(())
}

#[tokio::test]
async fn choosing_another_account_takes_up_what_the_limit_held() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let other = add_plan(&team, engine, "Estudos").await?;
        let id = hit(&team, &nina, 60, stopped_at_limit).await?;
        let mut events = team.core.watch();

        team.core.use_account(other).await?;

        until_done(&mut events, &id, &nina).await?;
        assert!(last_text(&team, &id).await?.starts_with("resumed: "));
    }
    Ok(())
}
