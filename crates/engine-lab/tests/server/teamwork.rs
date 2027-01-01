//! More than one on a task, on the real server: what is handed in and who reads it, a bot that
//! works again, and what each notice says and how often.

use engine_lab::FakeAway;

use super::{
    notices::{SETTLED, away_and_tied, quiet_across_midnight},
    people::invite,
    *,
};

/// What the owner is told, once the task says what is waited for.
async fn team_where(tab: &mut Tab, id: &str, matches: impl Fn(&Value) -> bool) -> Result<Value> {
    timeout(PATIENCE, async {
        loop {
            let command = json!({"type": "taskTeam", "id": id});
            let team = tab.reply_to(command, "taskTeam").await?;
            if matches(&team) {
                return Ok(team);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await?
}

/// A task of the owner, on the board.
async fn task(owner: &mut Tab, agent: Option<&str>) -> Result<String> {
    let item = json!({"kind": "task", "title": "Festa", "stage": "todo", "agent": agent});
    let command = json!({"type": "saveItem", "item": item});
    let item = owner.reply_to(command, "item").await?;
    Ok(item["id"].as_str().context("no id")?.to_owned())
}

fn joins(id: &str, who: &str, bot: bool) -> Value {
    json!({"type": "joinTask", "id": id, "who": who, "bot": bot})
}

fn judge(delivery: &Value, approved: bool, why: &str) -> Value {
    json!({"type": "judge", "delivery": delivery["id"], "approved": approved, "why": why})
}

#[tokio::test]
async fn who_checks_reads_the_file_handed_in_and_nothing_else_of_that_person() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let mut bia = running.takes_part(&mut owner, "Bia").await?;
    let theo = running.takes_part(&mut owner, "Théo").await?;
    let given = running
        .document(&bia.cookie, "lista.txt", "34 nomes")
        .await?;
    let kept = running
        .document(&bia.cookie, "diario.txt", "só meu")
        .await?;

    let id = task(&mut owner, None).await?;
    owner.done(joins(&id, &bia.id, false)).await?;
    // Before it is handed in, it is Bia's alone.
    assert_eq!(
        running.documented(&running.cookie, &given).await?.status,
        404
    );

    bia.tab
        .done(json!({"type": "deliver", "id": id, "text": "Lista pronta", "documents": [given]}))
        .await?;
    let team = team_where(&mut owner, &id, |it| it["deliveries"][0].is_object()).await?;
    assert_eq!(team["checks"], true);
    assert_eq!(team["deliveries"][0]["name"], "Bia");
    assert_eq!(team["deliveries"][0]["files"][0]["name"], "lista.txt");

    let read = running.documented(&running.cookie, &given).await?;
    assert_eq!(read.status, 200);
    assert_eq!(read.body, "34 nomes");
    assert_eq!(
        running.documented(&running.cookie, &kept).await?.status,
        404
    );
    assert_eq!(running.documented(&theo.cookie, &given).await?.status, 404);

    owner.done(judge(&team["deliveries"][0], true, "")).await?;
    let team = team_where(&mut bia.tab, &id, |it| {
        it["deliveries"][0]["approved"] == true
    })
    .await?;
    assert_eq!(team["checks"], false);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_bot_sent_back_works_again_and_it_counts_in_how_it_does() -> Result<()> {
    let (running, mut owner, nina) = with_nina().await?;
    let (_bia, bia_id) = running.member(&mut owner, "Bia").await?;
    let id = task(&mut owner, Some("Nina")).await?;
    owner.done(joins(&id, &bia_id, false)).await?;
    owner.done(json!({"type": "startItem", "id": id})).await?;
    let team = team_where(&mut owner, &id, |it| it["deliveries"][0].is_object()).await?;
    let first = team["deliveries"][0].clone();
    assert_eq!(first["who"], nina.as_str());

    // The imitated tool says back what follows `echo`, so the words reach the next delivery.
    owner.done(judge(&first, false, "echo com a Carla")).await?;
    let again = |it: &Value| {
        let latest = &it["deliveries"][0];
        latest["id"] != first["id"] && latest["who"] == nina.as_str()
    };
    let team = team_where(&mut owner, &id, again).await?;
    let second = &team["deliveries"][0];
    let said = second["text"].as_str().context("no text")?;
    assert!(said.contains("com a Carla"), "{said}");

    let how = json!({"type": "performance", "period": "week"});
    let how = owner.reply_to(how, "performance").await?;
    let bot = how["bots"]
        .as_array()
        .and_then(|bots| bots.iter().find(|bot| bot["agentId"] == nina.as_str()))
        .context("no such bot")?;
    assert_eq!(bot["redone"], 1, "{bot}");
    running.server.shutdown().await;
    Ok(())
}

/// What was sent to the chat of the owner that has these words.
fn told(fake: &FakeAway, words: &str) -> usize {
    let said = fake.calls("sendMessage");
    let has = |one: &&Value| {
        one["text"]
            .as_str()
            .is_some_and(|text| text.contains(words))
    };
    said.iter().filter(has).count()
}

#[tokio::test]
async fn who_asks_to_come_in_and_who_came_in_are_told_once() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let mut asking = invite("Carla", "member");
    asking["asks"] = json!(true);
    // A link for two, so that the second is not told it was taken.
    let ends = jiff::Timestamp::now().as_millisecond() + 3_600_000;
    asking["places"] = json!(2);
    asking["endsAt"] = json!(ends);
    let token = Running::token(&mut team.tab, asking).await?;
    let host = team.running.host.clone();
    for name in ["Carla", "Davi"] {
        let answer = super::people::accept(&host, &token, name, "").await?;
        assert_eq!(answer.status, 202);
    }
    fake.called("sendMessage", 2).await?;

    let people = team
        .tab
        .reply_to(json!({"type": "people"}), "people")
        .await?;
    let request = people["requests"][0]["id"].clone();
    let answer = json!({"type": "answerJoin", "id": request, "yes": true});
    team.tab.done(answer.clone()).await?;
    team.tab.refused(answer).await?;
    fake.called("sendMessage", 3).await?;
    tokio::time::sleep(SETTLED).await;
    assert_eq!(told(&fake, "Pediu acesso"), 1, "one for both requests");
    assert_eq!(told(&fake, "Já tem acesso"), 1);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_limit_reached_is_asked_about_once_and_quiet_hours_hold_it() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let cookie = team.running.joined(&mut team.tab, "Bia", "member").await?;
    let (mut bia, me) = team.running.greeted(&cookie).await?;
    // The one of the tying, and the one of Bia coming in.
    fake.called("sendMessage", 2).await?;
    let limit = json!({"type": "setPersonLimit", "id": me["id"], "limitUsd": 0.1});
    team.tab.done(limit).await?;

    let conversation = new_id();
    let mut view = View::default();
    let first = create(&conversation, &team.nina, "echo um");
    bia.converse(&conversation, &mut view, first, 2).await?;

    let all = quiet_across_midnight(&[1, 2, 3, 4, 5, 6, 7])?;
    team.tab.done(json!({"type": "quiet", "set": all})).await?;
    bia.done(send(&conversation, "echo dois")).await?;
    bia.done(send(&conversation, "echo três")).await?;
    tokio::time::sleep(SETTLED).await;
    assert_eq!(fake.calls("sendMessage").len(), 2, "held in quiet hours");

    let none = quiet_across_midnight(&[])?;
    team.tab.done(json!({"type": "quiet", "set": none})).await?;
    // One notice held, though two requests ran into the limit.
    let held = fake.called("sendMessage", 3).await?;
    assert_eq!(held["text"], "anarchy: 1 aviso aguardou o fim do silêncio");
    tokio::time::sleep(SETTLED).await;
    assert_eq!(fake.calls("sendMessage").len(), 3);
    team.running.server.shutdown().await;
    Ok(())
}
