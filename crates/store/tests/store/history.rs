//! Finding what was said, and summing what a month took.

use anarchy_store::{Found, Month, PersonId, Usage};

use super::*;

fn spent(cost_usd: f64, cached_input: i64) -> Usage {
    Usage {
        input: 100,
        cached_input,
        output: 10,
        cost_usd: Some(cost_usd),
        estimated: false,
    }
}

fn words(found: &[Found]) -> Vec<&str> {
    found.iter().map(|one| one.matched.as_str()).collect()
}

#[tokio::test]
async fn messages_are_found_without_case_or_accents_and_by_the_start_of_the_last_word() -> Result<()>
{
    let fixture = Fixture::new().await?;
    fixture
        .send("A <b>COBRANÇA</b> sai duas vezes", &fixture.nina)
        .await?;

    for text in ["cobranca", "Cobrança sai", "duas cobr", "vezes c"] {
        let found = fixture
            .store
            .search(text, None, Some(PersonId::owner()))
            .await?;
        assert_eq!(found.len(), 1, "{text}");
    }
    for text in ["cobr duas", "", " - "] {
        assert!(
            fixture
                .store
                .search(text, None, Some(PersonId::owner()))
                .await?
                .is_empty(),
            "{text}"
        );
    }
    // A letter too many or too few is forgiven, since nothing is found as typed.
    for text in ["cobrancas", "obranca"] {
        let found = fixture
            .store
            .search(text, None, Some(PersonId::owner()))
            .await?;
        assert_eq!(words(&found), ["COBRANÇA"], "{text}");
    }
    let found = fixture
        .store
        .search("cobranca", None, Some(PersonId::owner()))
        .await?;
    let one = found.first().context("nothing")?;
    assert_eq!(
        (
            one.before.as_str(),
            one.matched.as_str(),
            one.after.as_str()
        ),
        ("A <b>", "COBRANÇA", "</b> sai duas vezes")
    );
    assert_eq!(one.title, "Pix");
    assert_eq!(one.agent_id, None);
    Ok(())
}

#[tokio::test]
async fn a_search_can_stay_in_one_project_and_the_newest_come_first() -> Result<()> {
    let fixture = Fixture::new().await?;
    let elsewhere = Project {
        id: ProjectId::random(),
        name: "loja".to_owned(),
        path: "/projetos/loja".to_owned(),
    };
    fixture.store.add_project(elsewhere.clone(), 2).await?;
    let other = Conversation {
        id: ConversationId::random(),
        project_id: elsewhere.id.clone(),
        title: "Loja".to_owned(),
        agent_ids: Vec::new(),
    };
    let later = NewMessage {
        at: 99,
        ..message("o primeiro cliente")
    };
    fixture
        .store
        .create_conversation(other, later, Vec::new())
        .await?;

    let everywhere = fixture
        .store
        .search("prim", None, Some(PersonId::owner()))
        .await?;
    let titles: Vec<_> = everywhere.iter().map(|one| one.title.as_str()).collect();
    assert_eq!(titles, ["Loja", "Pix"]);
    let here = fixture
        .store
        .search("prim", Some(elsewhere.id), Some(PersonId::owner()))
        .await?;
    assert_eq!(here.len(), 1);
    Ok(())
}

#[tokio::test]
async fn an_answer_is_found_as_it_is_written_and_as_it_ends() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.writing("rascunho").await?;
    fixture.finish(&turn, done("resposta pronta")).await?;

    assert!(
        fixture
            .store
            .search("rascunho", None, Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    assert_eq!(
        words(
            &fixture
                .store
                .search("pront", None, Some(PersonId::owner()))
                .await?
        ),
        ["pronta"]
    );
    Ok(())
}

#[tokio::test]
async fn a_message_found_long_ago_comes_with_everything_after_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let latest = fixture.two_latest_after_five().await?;
    let found = fixture
        .store
        .search("primeiro", None, Some(PersonId::owner()))
        .await?;
    let through = found.first().map(|one| one.message_id.clone());

    let older = fixture.before(&latest, through, 1).await?;

    assert_eq!(older.messages.len(), 3);
    assert_eq!(older.messages[0].text, "primeiro");
    assert!(!older.has_older);
    Ok(())
}

#[tokio::test]
async fn a_month_is_summed_by_day_and_by_agent_where_the_person_is() -> Result<()> {
    // 2026-12-01 at 01:00 in UTC, which in São Paulo is still November.
    const FIRST_OF_DECEMBER: i64 = 1_796_086_800_000;
    const DAY: i64 = 86_400_000;
    let fixture = Fixture::new().await?;
    let ran = |days: i64, usage: Usage| TurnEnd {
        at: FIRST_OF_DECEMBER + days * DAY,
        usage,
        ..done("pronto")
    };
    for (days, usage) in [(0, spent(1.0, 0)), (1, spent(2.0, 300)), (1, spent(4.0, 0))] {
        let turn = fixture.started().await?;
        fixture.finish(&turn, ran(days, usage)).await?;
        fixture.send("de novo", &fixture.nina).await?;
    }
    let month = |name: &str, offset_minutes| Month {
        name: name.to_owned(),
        offset_minutes,
    };

    let utc = fixture.store.usage(month("2026-12", 0), None).await?;
    assert_eq!(utc.days.len(), 31);
    assert_eq!(utc.days[..3], [1.0, 6.0, 0.0]);
    assert!((utc.spent_usd - 7.0).abs() < 1e-9);
    assert_eq!(utc.cached_share, Some(0.5));
    let nina = utc.agents.first().context("no agent")?;
    assert_eq!((nina.turns, utc.agents.len()), (3, 1));
    // Each one began at 15 and ended when told.
    assert_eq!(nina.took_ms, 3 * FIRST_OF_DECEMBER + 2 * DAY - 45);

    let behind = fixture.store.usage(month("2026-12", -180), None).await?;
    assert_eq!(behind.days[..2], [6.0, 0.0]);
    let november = fixture.store.usage(month("2026-11", -180), None).await?;
    assert_eq!(november.days.len(), 30);
    assert_eq!(november.days[29], 1.0);
    let empty = fixture.store.usage(month("2025-02", 0), None).await?;
    assert_eq!((empty.days.len(), empty.agents.len()), (28, 0));
    assert_eq!(empty.cached_share, None);
    Ok(())
}

#[tokio::test]
async fn the_first_screen_tells_where_a_bot_finished_and_what_it_was_called() -> Result<()> {
    let fixture = Fixture::new().await?;
    let project = fixture.conversation.project_id.clone();
    let turn = fixture.writing("feito").await?;
    let person = PersonId::owner();
    let before = fixture.store.home(project.clone(), person.clone()).await?;
    assert!(before.ready.is_empty());

    fixture.finish(&turn, done("feito")).await?;
    let home = fixture.store.home(project, person).await?;
    let ready: Vec<_> = home
        .ready
        .iter()
        .map(|one| (one.title.as_str(), &one.agent_id, one.at))
        .collect();
    assert_eq!(ready, [("Pix", &fixture.nina, 20)]);
    assert!(home.coming.is_empty());
    assert_eq!(home.calls_me, "");
    Ok(())
}
