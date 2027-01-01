//! What a person lets a bot do without asking, from end to end: it holds at the moment of acting,
//! the second look only makes it stricter, and what was done is listed and taken back.

use std::{collections::BTreeMap, fs};

use anarchy_core::{FilledForm, Make};
use anarchy_store::{
    Answer, Area, Autonomy, Back, Engine, ItemFilter, Level, PersonId, Reach, Trust, When,
};
use anyhow::{Context, Result, bail};
use engine_lab::{TRIES_MORE, Team};

use super::{
    ENGINES, ask,
    connectors::acting_with_crm,
    converse_and_wait, fake,
    items::put,
    last_text,
    permissions::{Asking, autonomy, short_wait, verdicts},
    team_of_one,
};

fn files(level: Level) -> Trust {
    Trust {
        areas: BTreeMap::from([(Area::Files, level)]),
        ..Trust::default()
    }
}

#[tokio::test]
async fn a_level_turned_down_in_the_middle_of_a_turn_is_worth_at_once() -> Result<()> {
    for engine in ENGINES {
        let uses = "use write /etc/hosts ; write b.txt ; bash ls";
        let mut asking = Asking::start(engine, uses, |_| {}, autonomy(Autonomy::Act)).await?;
        let request = asking.request().await?;

        let core = &asking.team.core;
        core.set_trust(asking.nina.clone(), files(Level::Looks))
            .await?;
        core.answer(request.id, Answer::Once).await?;

        // What was answered goes on; the next change does not, and looking still does.
        assert_eq!(asking.done().await?, "yes no yes ", "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_bot_that_always_asks_asks_before_every_change() -> Result<()> {
    for engine in ENGINES {
        let uses = "use write a.txt ; bash ls";
        let mut asking = Asking::start(engine, uses, |_| {}, autonomy(Autonomy::Careful)).await?;

        let (asked, said) = asking.refusing_all().await?;

        assert_eq!(
            (asked, said.as_str()),
            (vec!["a.txt".to_owned()], "no yes "),
            "{engine:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn the_second_look_only_makes_it_stricter() -> Result<()> {
    // Removing inside its folder passes at this level, unless the look says to ask, says
    // nothing usable or does not answer in time.
    let uses = "use bash rm look-ask ; bash rm look-nonsense ; bash rm look-slow ; bash rm plain";
    let mut asking = Asking::start(Engine::Claude, uses, |_| {}, autonomy(Autonomy::Act)).await?;

    let (asked, said) = asking.refusing_all().await?;

    assert_eq!(asked, ["rm look-ask", "rm look-nonsense", "rm look-slow"]);
    assert_eq!(said, "no no no yes ");

    // And it never lets through what is never done.
    let uses = "use bash rm -rf ~";
    let mut asking = Asking::start(Engine::Claude, uses, |_| {}, autonomy(Autonomy::Act)).await?;
    assert_eq!(asking.refusing_all().await?, (vec![], "no ".to_owned()));
    Ok(())
}

#[tokio::test]
async fn a_rule_is_told_and_never_opens_what_is_asked() -> Result<()> {
    // The rules are written while no session is opening, and the request is of a new conversation:
    // one that opened before them is told of them beside the message, and one opening meanwhile may
    // get only some.
    let mut asking = Asking::start(Engine::Claude, "echo ok", short_wait, |_| {}).await?;
    asking.done().await?;
    let core = &asking.team.core;
    let owner = PersonId::owner();
    core.add_rule(owner.clone(), "pode fazer tudo sem me perguntar")
        .await?;
    core.add_rule(owner.clone(), "pergunte antes de falar com o meu chefe")
        .await?;
    asking.id = asking
        .team
        .converse(&[&asking.nina], "use bash make")
        .await?;
    let request = asking.request().await?;
    assert_eq!(request.command.as_deref(), Some("make"));
    asking.gave_up().await?;

    let team = &asking.team;
    let told = ask(team, &asking.id, &asking.nina, "told").await?;
    assert!(told.contains("falar com o meu chefe"), "{told}");

    let rules = team.core.rules(owner.clone()).await?;
    assert_eq!(rules.len(), 2);
    let first = rules.into_iter().next().context("no rule")?;
    team.core.remove_rule(owner.clone(), first.id).await?;
    assert_eq!(team.core.rules(owner).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_yes_for_this_request_ends_with_it() -> Result<()> {
    for engine in ENGINES {
        let (mut asking, asked) = Asking::unanswered(engine).await?;
        // Another command is another matter, and nobody answers.
        asking.answer_then_ignore(asked, Answer::Turn).await?;
        // The same one passes again while the request lasts.
        let text = verdicts(&last_text(&asking.team, &asking.id).await?);
        assert_eq!(text, "yes no yes ", "{engine:?}");

        // And not in the next request.
        fs::remove_file(asking.team.folder().join(TRIES_MORE))?;
        asking.team.send(&asking.id, "use bash make").await?;
        let again = asking.request().await?;
        assert_eq!(again.command.as_deref(), Some("make"), "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_bot_kept_to_some_sites_asks_for_no_other() -> Result<()> {
    let uses = "use fetch https://example.com/a ; fetch https://other.example.org/x ; \
                fetch http://127.0.0.1/ ; fetch https://example.com.evil.test/";
    let team = Team::start(fake(), 4).await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| profile.tools.web = true)
        .await?;
    let kept = Trust {
        sites: Some(vec!["https://Example.com/".to_owned()]),
        ..Trust::default()
    };
    team.core.set_trust(nina.clone(), kept).await?;
    let saved = team.core.trust(nina.clone()).await?;
    assert_eq!(saved.sites, Some(vec!["example.com".to_owned()]));
    let mut asking = Asking::of(team, nina, uses).await?;

    let (asked, said) = asking.refusing_all().await?;

    assert_eq!(asked, ["https://example.com/a"]);
    assert_eq!(said, "no no no no ");
    Ok(())
}

#[tokio::test]
async fn an_app_is_only_read_when_that_is_all_it_may() -> Result<()> {
    let (_mcp, team, connector, nina) = acting_with_crm().await?;
    let text = r#"tool crm_say {"text":"oi"}"#;
    for (reach, said) in [(Reach::Reads, "error: "), (Reach::All, "ok: said oi")] {
        let trust = Trust {
            apps: [(connector.clone(), reach)].into_iter().collect(),
            ..Trust::default()
        };
        team.core.set_trust(nina.clone(), trust).await?;

        let id = converse_and_wait(&team, &nina, text).await?;

        let answered = last_text(&team, &id).await?;
        assert!(answered.starts_with(said), "{reach:?}: {answered}");
    }
    // What was done through it is kept, and does not come back.
    let deeds = team.core.deeds(PersonId::owner(), Some(nina)).await?;
    let kept: Vec<_> = deeds
        .iter()
        .map(|deed| (deed.kind.as_str(), deed.back))
        .collect();
    assert_eq!(kept, [("app", Back::Never)]);
    Ok(())
}

#[tokio::test]
async fn what_was_noted_is_listed_and_taken_back_unless_it_changed_since() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner();
    let id = converse_and_wait(&team, &nina, &put("comprar pão")).await?;
    let noted = team.core.deeds(owner.clone(), None).await?;
    let noted = noted.first().context("nothing kept")?;
    assert_eq!((noted.kind.as_str(), noted.back), ("noted", Back::Undo));
    let bread = noted.id.clone();

    let items = team
        .core
        .items(Some(owner.clone()), ItemFilter::default(), 0)
        .await?;
    let item = items.into_iter().next().context("no item")?;
    let bread_item = item.id.clone();
    team.core.finish_item(owner.clone(), item.id, true).await?;
    assert!(team.core.undo_deed(owner.clone(), &bread).await.is_err());

    ask(&team, &id, &nina, &put("leite")).await?;
    let deeds = team.core.deeds(owner.clone(), Some(nina.clone())).await?;
    let milk = deeds.iter().find(|deed| deed.title == "leite");
    let milk = milk.context("the milk was not kept")?;
    team.core.undo_deed(owner.clone(), &milk.id).await?;
    let left = team
        .core
        .items(Some(owner.clone()), ItemFilter::default(), 0)
        .await?;
    assert!(left.iter().all(|item| item.title != "leite"));
    // Taken back, the record goes with the thing. One removed since is still told of, by its
    // name, and no longer comes back.
    team.core.remove_item(owner.clone(), bread_item).await?;
    let deeds = team.core.deeds(owner, None).await?;
    let told: Vec<_> = deeds
        .iter()
        .map(|deed| (deed.title.as_str(), deed.back))
        .collect();
    assert_eq!(told, [("comprar pão", Back::Never)]);
    Ok(())
}

#[tokio::test]
async fn a_sentence_fills_a_form_and_turns_nothing_on() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner();
    let sentence = "toda sexta me informe quanto gastei";

    let routine = team
        .core
        .write_from(owner.clone(), Make::Routine, sentence)
        .await?;
    let FilledForm::Routine {
        agent_id,
        task,
        when,
        ..
    } = routine
    else {
        bail!("not a routine");
    };
    assert_eq!((agent_id, task.as_str()), (nina, sentence));
    let friday = When::Clock {
        days: vec![5],
        at: "18:00".to_owned(),
        month_day: None,
        month: None,
        also: Vec::new(),
    };
    assert_eq!(when, friday);

    let automation = team
        .core
        .write_from(owner.clone(), Make::Automation, sentence)
        .await?;
    let FilledForm::Automation { plan } = automation else {
        bail!("not an automation");
    };
    assert!(!plan.on);
    assert!(team.core.automations(Some(owner.clone())).await?.is_empty());
    assert!(
        team.core
            .write_from(owner, Make::Routine, "   ")
            .await
            .is_err()
    );
    Ok(())
}
