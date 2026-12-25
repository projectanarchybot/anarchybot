//! The alarms of a phone, as the bots reach them: the phone of whoever asked, what it says back,
//! and what is said when it says nothing.

use std::time::Duration;

use anarchy_core::{Alarm, AlarmAnswer, AlarmAsk, AlarmProblem, PHONE_APP};
use anarchy_store::{AlarmAskId, BrowserId};
use serde_json::json;

use super::{items::tool, *};

/// Short, so that a phone that is off does not hold the tests.
const PATIENCE: Duration = Duration::from_secs(2);

async fn team_with_phones() -> Result<(Team, AgentId)> {
    let team = Team::start_with(fake(), 4, |settings| settings.alarm_wait = PATIENCE).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    Ok((team, nina))
}

async fn phone(team: &Team, key: u8) -> Result<BrowserId> {
    Ok(team
        .core
        .add_browser([key; 32], PHONE_APP.to_owned())
        .await?)
}

/// What a phone that does what it is asked answers, for the phones in `up`. The others say
/// nothing, as one that is off.
fn answering(team: &Team, up: Vec<BrowserId>) -> impl Future<Output = Vec<AlarmAsk>> {
    // Watched from now, before what will ask is begun.
    let mut events = team.core.watch();
    async move {
        let mut asked = Vec::new();
        while let Ok(event) = events.recv().await {
            match event {
                Event::AlarmAsked {
                    browser,
                    asked: one,
                } if up.contains(&browser) => {
                    asked.push(one.ask.clone());
                    let answer = does(&one.ask);
                    let _ = team.core.alarm_done(&browser, &one.id, answer);
                }
                Event::Closed { .. } => break,
                _ => {}
            }
        }
        asked
    }
}

fn does(ask: &AlarmAsk) -> AlarmAnswer {
    let alarm = |id: &str| Alarm {
        id: id.to_owned(),
        when: "2026-12-25 07:30".to_owned(),
        label: "Feira".to_owned(),
    };
    let (problem, alarms) = match ask {
        AlarmAsk::Set { at: Some(at), .. } if at == "00:00" => (Some(AlarmProblem::Past), vec![]),
        AlarmAsk::Set { .. } | AlarmAsk::List => (None, vec![alarm("a1")]),
        AlarmAsk::Remove { alarm: id } => (None, vec![alarm(id)]),
    };
    AlarmAnswer { problem, alarms }
}

#[tokio::test]
async fn a_bot_sets_lists_and_takes_away_the_alarms_of_the_phone() -> Result<()> {
    let (team, nina) = team_with_phones().await?;
    let mine = phone(&team, 1).await?;
    let set = tool("alarm_set", &json!({"at": "07:30", "label": "Feira"}));

    let asked = answering(&team, vec![mine.clone()]);
    let (asked, id) = tokio::join!(asked, converse_and_wait(&team, &nina, &set));
    let id = id?;

    let said = last_text(&team, &id).await?;
    assert!(
        said.contains("Set on the phone for 2026-12-25 07:30"),
        "{said}"
    );
    assert_eq!(
        asked,
        [AlarmAsk::Set {
            at: Some("07:30".to_owned()),
            minutes: None,
            label: "Feira".to_owned()
        }]
    );
    let list = tool("alarm_list", &json!({}));
    let asked = answering(&team, vec![mine.clone()]);
    let (_, listed) = tokio::join!(asked, ask(&team, &id, &nina, &list));
    let listed = listed?;
    assert!(listed.contains("Feira (id a1)"), "{listed}");
    let remove = tool("alarm_remove", &json!({"id": "a1"}));
    let asked = answering(&team, vec![mine]);
    let (_, removed) = tokio::join!(asked, ask(&team, &id, &nina, &remove));
    let removed = removed?;
    assert!(removed.contains("Taken away"), "{removed}");
    Ok(())
}

#[tokio::test]
async fn a_phone_that_is_off_is_said_and_one_on_takes_its_place() -> Result<()> {
    let (team, nina) = team_with_phones().await?;
    let first = phone(&team, 1).await?;
    // Only the first is on: the one used last is asked first, and either may be it.
    let second = phone(&team, 2).await?;
    let timer = tool("alarm_set", &json!({"minutes": 5}));
    let asked = answering(&team, vec![first.clone()]);
    let (_, id) = tokio::join!(asked, converse_and_wait(&team, &nina, &timer));
    let id = id?;

    let said = last_text(&team, &id).await?;
    assert!(said.contains("Set on the phone"), "{said}");
    let asked = answering(&team, vec![]);
    let (_, said) = tokio::join!(asked, ask(&team, &id, &nina, &timer));
    let said = said?;
    assert!(said.contains("No phone of the person answered"), "{said}");
    // Nothing is left to be done by one that comes back.
    assert!(team.core.alarm_asks(&first).is_empty());
    assert!(team.core.alarm_asks(&second).is_empty());
    Ok(())
}

#[tokio::test]
async fn what_the_phone_refuses_is_said() -> Result<()> {
    let (team, nina) = team_with_phones().await?;
    let mine = phone(&team, 1).await?;
    let past = tool("alarm_set", &json!({"at": "00:00"}));

    let asked = answering(&team, vec![mine]);
    let (_, id) = tokio::join!(asked, converse_and_wait(&team, &nina, &past));

    let said = last_text(&team, &id?).await?;
    assert!(said.contains("already passed"), "{said}");
    Ok(())
}

#[tokio::test]
async fn an_alarm_reaches_no_phone_of_another_person_and_only_the_one_asked_answers() -> Result<()>
{
    let (team, nina) = team_with_phones().await?;
    let owners = phone(&team, 1).await?;
    let bia = joined(&team, "Bia").await?;
    let asked = answering(&team, vec![owners]);

    // Bia has no phone, and the owner's is not theirs to set.
    let set = tool("alarm_set", &json!({"minutes": 1}));
    let done = async {
        let (mut events, id) = begun_by(&team, &nina, &bia, &set).await?;
        until_done(&mut events, &id, &nina).await?;
        anyhow::Ok(id)
    };
    let (asked, id) = tokio::join!(asked, done);
    let id = id?;

    let said = last_text(&team, &id).await?;
    // Without a phone the bot is not even given the tool.
    assert!(said.contains("There is no such tool"), "{said}");
    assert_eq!(asked, []);
    let other = BrowserId::random();
    let ask = AlarmAskId::random();
    assert!(
        team.core
            .alarm_done(&other, &ask, AlarmAnswer::default())
            .is_err()
    );
    Ok(())
}
