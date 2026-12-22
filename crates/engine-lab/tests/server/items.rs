//! The things of the assistant through the socket: whose they are, what comes back sealed and what
//! reaches the person when a time comes.

use super::{
    notices::{PERSON, away_and_tied, pressed},
    people::Joined,
    *,
};

/// A time that passed, so that its reminder is due at once.
const PAST: &str = "2020-01-01T09:00";

fn save(item: Value) -> Value {
    json!({"type": "saveItem", "item": item})
}

async fn saved(tab: &mut Tab, item: Value) -> Result<Value> {
    tab.reply_to(save(item), "item").await
}

async fn listed(tab: &mut Tab) -> Result<Vec<Value>> {
    let list = tab.reply_to(json!({"type": "items"}), "items").await?;
    Ok(list.as_array().context("no list")?.clone())
}

fn titles(items: &[Value]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|item| item["title"].as_str())
        .collect()
}

#[tokio::test]
async fn a_reminder_is_told_once_with_buttons_even_across_a_restart() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let item = json!({"kind": "task", "title": "Pagar a luz", "date": PAST, "remind": PAST});

    let item = saved(&mut team.tab, item).await?;
    // The first message is the one of the tying.
    let said = fake.called("sendMessage", 2).await?;

    let text = said["text"].as_str().context("no text")?;
    assert!(
        text.starts_with("Pagar a luz: Lembrete\nEra para 01/01"),
        "{text}"
    );
    let buttons = &said["reply_markup"]["inline_keyboard"];
    let labels: Vec<_> = (0..3)
        .filter_map(|index| buttons[0][index]["text"].as_str())
        .collect();
    assert_eq!(labels, ["Feito", "Em 1 hora", "Amanhã"]);

    team.running.server.shutdown().await;
    let running = Running::over(team.running.folders, PING_EVERY).await?;
    let mut tab = running.tab().await?;
    let done = &buttons[0][0]["callback_data"];
    fake.hear("callback_query", pressed(PERSON, &json!(2), done))
        .await?;

    let answered = fake.called("answerCallbackQuery", 1).await?;
    assert_eq!(answered["text"], "Anotado");
    let items = listed(&mut tab).await?;
    assert_eq!(items[0]["id"], item["id"]);
    assert!(items[0]["doneAt"].is_i64(), "{items:?}");
    assert_eq!(fake.calls("sendMessage").len(), 2);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_is_of_one_person_is_not_there_for_another() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let mine = json!({"kind": "task", "title": "surpresa da Bia"});
    let mine = saved(&mut owner, mine).await?;
    let id = &mine["id"];
    saved(&mut owner, json!({"kind": "entry", "title": "leite"})).await?;

    assert_eq!(titles(&listed(&mut bia).await?), ["leite"]);
    for command in [
        json!({"type": "itemHistory", "id": id}),
        json!({"type": "removeItem", "id": id}),
        json!({"type": "moveItem", "id": id, "stage": "done"}),
        json!({"type": "startItem", "id": id}),
        json!({"type": "undoItem", "id": id}),
        json!({"type": "finishItem", "id": id, "done": true}),
        json!({"type": "revealItemField", "id": id, "field": "number"}),
        save(json!({"id": id, "title": "minha"})),
    ] {
        let why = bia.refused(command.clone()).await?;
        assert!(!why.contains("surpresa"), "{why}");
        let mut missing = command;
        for place in ["/id", "/item/id"] {
            if let Some(id) = missing.pointer_mut(place) {
                *id = json!("nothing");
            }
        }
        assert_eq!(bia.refused(missing).await?, why);
    }
    let both = listed(&mut owner).await?;
    assert_eq!(both.len(), 2);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn every_kind_is_kept_as_written_and_a_secret_shows_only_its_end() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let money = json!({"cents": 1990, "currency": "BRL"});
    let kinds = [
        ("task", json!({})),
        ("reminder", json!({})),
        ("entry", json!({"quantity": "2 l"})),
        ("habit", json!({"per_week": 3})),
        ("goal", json!({"target": "correr 5 km", "progress": 2})),
        ("bill", json!({"amount": money, "pay_code": "123"})),
        ("expense", json!({"amount": money, "category": "casa"})),
        ("subscription", json!({"amount": money, "every": "month"})),
        (
            "contact",
            json!({"phones": ["1"], "birthday": "1990-05-02"}),
        ),
        (
            "document",
            json!({"number": "AB-123456789", "expires": "2099-01-31"}),
        ),
        ("parcel", json!({"code": "XY1", "carrier": "correio"})),
        ("upkeep", json!({"of": "car", "km": 40000})),
        (
            "medicine",
            json!({"dose": "1 comp", "times": ["08:00", "20:00"]}),
        ),
        ("appointment", json!({"where": "clínica", "with": "Dr. Sá"})),
        ("health", json!({"symptom": "dor", "value": 3})),
        ("bookmark", json!({"address": "https://example.com"})),
        ("diary", json!({})),
    ];
    for (kind, data) in &kinds {
        let item = json!({"kind": kind, "title": kind, "data": data});
        saved(&mut tab, item)
            .await
            .with_context(|| (*kind).to_owned())?;
    }

    let items = listed(&mut tab).await?;
    assert_eq!(items.len(), kinds.len());
    for (kind, data) in kinds {
        let item = items
            .iter()
            .find(|item| item["kind"] == kind)
            .context("not kept")?;
        if kind == "document" {
            assert_eq!(item["data"]["number"], json!({"ends": "6789"}));
            assert_eq!(item["day"], "2099-01-31");
            let command = json!({"type": "revealItemField", "id": item["id"], "field": "number"});
            assert_eq!(tab.reply_to(command, "revealed").await?, "AB-123456789");
        } else {
            assert_eq!(item["data"], data, "{kind}");
        }
    }
    running.server.shutdown().await;
    Ok(())
}
