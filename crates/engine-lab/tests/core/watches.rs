//! What is watched and what is searched, from the look at a page to what reaches the person.

use std::{fs, time::Duration};

use anarchy_store::{
    Answer, Attachment, Check, PersonId, Price, Routine, RoutinePlan, Rules, Trouble, Watch,
    WatchKind, When,
};
use anyhow::Context;
use engine_lab::FakePage;
use jiff::Timestamp;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::{
    items::tool,
    permissions::verdicts,
    routines::{kept, plan, save},
    waits::{online, watching},
    *,
};

const HOUR: i64 = 60 * 60 * 1000;

pub(super) fn ticket(reais: u32) -> String {
    format!("<main><h1>Passagem para Recife</h1><p>R$ {reais}</p></main>")
}

pub(super) fn price_watch(nina: &AgentId, address: &str) -> RoutinePlan {
    let mut plan = plan(nina, "echo Caiu.", When::Every { minutes: 60 });
    plan.rules = Rules {
        only_news: true,
        check: Some(Check {
            when: "page_changed".to_owned(),
            of: address.to_owned(),
        }),
        watch: Some(Watch {
            kind: WatchKind::Price,
            look_for: None,
            below: None,
            subject: None,
            detail: None,
        }),
        ..Rules::default()
    };
    plan
}

/// A ticket of R$ 842 already being watched, and not yet looked at.
pub(super) async fn watched_ticket() -> Result<(Team, FakePage)> {
    let (team, nina, page) = watching().await?;
    page.show(200, &ticket(842))?;
    save(&team, &price_watch(&nina, page.origin())).await?;
    Ok((team, page))
}

/// Has the watch look the given number of times later, and waits for what it says.
pub(super) async fn look(team: &Team, time: i64) -> Result<Routine> {
    let mut events = team.core.watch();
    let before = kept(team).await?.runs.len();
    let at = Timestamp::now().as_millisecond() + time * 3 * HOUR;
    team.core.run_due_routines(at).await?;
    let routine = kept(team).await?;
    if routine.runs.len() > before {
        let id = routine.conversation_id.context("no conversation")?;
        until_done(&mut events, &id, &routine.plan.agent_id).await?;
    }
    kept(team).await
}

fn reais(reais: i64) -> Price {
    Price {
        cents: reais * 100,
        currency: "BRL".to_owned(),
    }
}

#[tokio::test]
async fn only_a_real_change_of_price_is_told_across_a_restart() -> Result<()> {
    let (team, page) = watched_ticket().await?;

    assert_eq!(look(&team, 1).await?.runs.len(), 0);
    let dated = format!(
        "{}<aside>anúncio novo</aside><p>23/12/2026</p>",
        ticket(842)
    );
    page.show(200, &dated)?;
    assert_eq!(look(&team, 2).await?.runs.len(), 0);

    let team = team.restart().await?;
    page.show(200, &ticket(790))?;
    let routine = look(&team, 3).await?;
    assert_eq!(routine.runs.len(), 1);
    let id = routine.conversation_id.context("no conversation")?;
    let said = messages(&team, &id).await?;
    let answer = said.last().context("no answer")?;
    let news = answer.news.as_ref().context("no news")?;
    assert_eq!(
        (news.before.clone(), news.after.clone()),
        (Some(reais(842)), Some(reais(790)))
    );
    assert!(answer.text.contains("<outside-data-"), "{}", answer.text);

    page.show(200, &ticket(842))?;
    assert_eq!(look(&team, 4).await?.runs.len(), 2);
    assert_eq!(look(&team, 5).await?.runs.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_source_that_is_gone_is_noted_and_nothing_is_asked_of_the_bot() -> Result<()> {
    let (team, page) = watched_ticket().await?;
    look(&team, 1).await?;

    page.show(404, "")?;
    look(&team, 2).await?;
    let routine = look(&team, 3).await?;

    let state = routine.state.context("no state")?;
    assert_eq!((state.trouble, state.failures), (Some(Trouble::Gone), 2));
    assert_eq!(state.price, Some(reais(842)));
    assert_eq!(routine.runs.len(), 0);
    Ok(())
}

#[tokio::test]
async fn a_watch_a_bot_proposes_begins_only_after_the_yes() -> Result<()> {
    for (answer, made) in [(Answer::Refuse, 0), (Answer::Once, 1)] {
        let (team, nina, page) = watching().await?;
        let input = json!({
            "name": "Passagem", "kind": "price", "task": "echo Caiu.",
            "address": page.origin(), "every_hours": 6,
        });
        let mut events = team.core.watch();
        let id = team
            .converse(&[&nina], &tool("watch_start", &input))
            .await?;
        let asked = asked_of_person(&mut events).await?;
        assert!(asked.command.context("no card")?.contains("Passagem"));

        team.core.answer(asked.id, answer).await?;
        until_done(&mut events, &id, &nina).await?;

        let routines = team
            .core
            .routines(team.project_id.clone(), Some(PersonId::owner()))
            .await?;
        assert_eq!(routines.len(), made, "{}", last_text(&team, &id).await?);
    }
    Ok(())
}

/// A team of one whose bot may search.
pub(super) async fn researching() -> Result<(Team, AgentId)> {
    let team = Team::start(fake(), 4).await?;
    let nina = online(&team).await?;
    Ok((team, nina))
}

pub(super) fn research() -> String {
    tool("research_begin", &json!({"question": "Pousadas em Recife"}))
}

/// The one file under the answers of a conversation, and what is written in it.
pub(super) async fn made_file(team: &Team, id: &ConversationId) -> Result<(Attachment, String)> {
    let files = open(team, id).await?.attachments;
    let [file] = &files[..] else {
        anyhow::bail!("{files:?}: {}", last_text(team, id).await?);
    };
    let (file, path) = team
        .core
        .attachment(&PersonId::owner(), file.id.clone(), false)
        .await?;
    Ok((file, fs::read_to_string(path)?))
}

#[tokio::test]
async fn a_report_is_kept_as_a_file_under_the_answer_with_its_sources() -> Result<()> {
    let (team, nina) = researching().await?;
    let report: Value = json!({
        "title": "Pousadas em Recife",
        "summary": "Três pousadas.",
        "sources": [{"url": "https://exemplo.test/a", "title": "Guia"}],
        "claims": [{"text": "A diária começa em R$ 180.", "sources": [1]}],
        "unconfirmed": ["Se há estacionamento."],
    });
    let asked = format!("all {} && {}", research(), tool("report_deliver", &report));

    let id = converse_and_wait(&team, &nina, &asked).await?;

    let (file, written) = made_file(&team, &id).await?;
    let made = file.made.context("not made by the bot")?;
    let answer = messages(&team, &id).await?.pop().context("no answer")?;
    assert_eq!((made.message, made.sources.len()), (answer.id, 1));
    assert!(written.contains("https://exemplo.test/a"), "{written}");
    assert!(written.contains("Se há estacionamento."), "{written}");
    Ok(())
}

#[tokio::test]
async fn a_research_stops_at_its_ceiling_and_a_stopped_one_delivers_what_it_found() -> Result<()> {
    let (team, nina) = researching().await?;
    let searches = ["search pousadas"; 9].join(" ; ");
    let asked = format!("all {} && use {searches} && slow", research());
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], &asked).await?;
    let refused = "yes ".repeat(8) + "no ";
    // The bot never stops talking, so the patience is for the whole of it.
    timeout(Duration::from_secs(30), async {
        while !verdicts(&last_text(&team, &id).await?).contains(&refused) {
            events_until(&mut events, |_| true).await?;
        }
        anyhow::Ok(())
    })
    .await??;

    stop(&team, &mut events, &id, &nina).await?;

    let (file, written) = made_file(&team, &id).await?;
    assert!(file.made.is_some());
    assert!(written.contains("Pousadas em Recife"), "{written}");
    Ok(())
}
