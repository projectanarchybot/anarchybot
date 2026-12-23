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

#[tokio::test]
async fn the_money_of_a_month_is_summed_by_the_database_one_currency_at_a_time() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let amount = |cents: i64, currency: &str| json!({"cents": cents, "currency": currency});
    for (title, date, cents, currency, category) in [
        ("feira", "2026-05-02", 1_000, "BRL", "Mercado"),
        ("padaria", "2026-05-09", 250, "BRL", "Mercado"),
        ("uber", "2026-05-04", 3_000, "BRL", "Transporte"),
        ("livro", "2026-05-03", 900, "USD", ""),
        ("antes", "2026-04-30", 5_000, "BRL", "Casa"),
        ("depois", "2026-06-01", 7_000, "BRL", "Casa"),
    ] {
        let data = json!({"amount": amount(cents, currency), "category": category});
        let item = json!({"kind": "expense", "title": title, "date": date, "data": data});
        saved(&mut owner, item).await?;
    }
    for (title, every, used) in [
        ("música", "month", "2099-01-01"),
        ("revista", "year", "2020-01-01"),
    ] {
        let data = json!({"amount": amount(1_200, "BRL"), "every": every, "used": used});
        saved(
            &mut owner,
            json!({"kind": "subscription", "title": title, "data": data}),
        )
        .await?;
    }

    let command = json!({"type": "money", "month": "2026-05"});
    let money = owner.reply_to(command.clone(), "money").await?;
    assert_eq!(
        money["months"],
        json!([
            {"currency": "BRL", "total": 4_250, "before": 5_000,
                "categories": [["Transporte", 3_000], ["Mercado", 1_250]]},
            {"currency": "USD", "total": 900, "before": 0, "categories": [["", 900]]},
        ])
    );
    let last = money["last"].as_array().context("no list")?;
    assert_eq!(titles(last), ["padaria", "uber"]);
    assert_eq!(
        money["subscriptions"],
        json!([{"currency": "BRL", "monthly": 1_300, "count": 2, "unused": 1}])
    );

    // What one person spends is theirs.
    let theirs = bia.reply_to(command, "money").await?;
    assert_eq!(
        theirs,
        json!({"months": [], "last": [], "subscriptions": []})
    );
    owner
        .refused(json!({"type": "money", "month": "May"}))
        .await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_list_is_counted_told_renamed_and_removed_with_all_it_holds() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    saved(
        &mut owner,
        json!({"kind": "list", "title": "Festa", "list": "Festa"}),
    )
    .await?;
    let entry = json!({"kind": "entry", "title": "bolo", "list": "Festa", "everybody": false});
    let cake = saved(&mut owner, entry).await?;
    let done = json!({"type": "finishItem", "id": cake["id"], "done": true});
    owner.done(done).await?;

    let lists = owner
        .reply_to(json!({"type": "itemLists"}), "itemLists")
        .await?;
    let entries = lists
        .as_array()
        .context("no list")?
        .iter()
        .find(|one| one["kind"] == "entry")
        .context("not counted")?;
    assert_eq!(
        *entries,
        json!({"kind": "entry", "list": "Festa", "open": 0, "total": 1, "everybody": false})
    );
    let none = bia
        .reply_to(json!({"type": "itemLists"}), "itemLists")
        .await?;
    assert!(!none.to_string().contains("\"entry\""), "{none}");

    let command = json!({"type": "itemChanges", "kind": "entry", "list": "festa"});
    let changes = owner.reply_to(command.clone(), "itemChanges").await?;
    assert_eq!(changes[0]["what"], "done");
    assert_eq!(changes[0]["latest"], true);
    assert_eq!(changes[1]["what"], "added");
    assert_eq!(changes[1]["latest"], false);
    assert_eq!(bia.reply_to(command, "itemChanges").await?, json!([]));

    let rename = json!({"type": "changeList", "list": "Festa", "to": "Aniversário"});
    owner.done(rename).await?;
    let items = listed(&mut owner).await?;
    assert!(
        items.iter().all(|one| one["list"] == "Aniversário"),
        "{items:?}"
    );

    let remove = json!({"type": "changeList", "list": "Aniversário", "remove": true});
    owner.done(remove).await?;
    assert!(listed(&mut owner).await?.is_empty());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn each_dose_of_a_medicine_is_marked_by_its_hour() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let data = json!({"times": ["07:30", "19:30"]});
    let medicine = saved(
        &mut tab,
        json!({"kind": "medicine", "title": "Losartana", "data": data}),
    )
    .await?;
    let marks = |items: &[Value]| {
        items[0]["data"]["marks"]
            .as_array()
            .map(|marks| {
                marks
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let dose = |time: &str, done: bool| json!({"type": "finishItem", "id": medicine["id"], "done": done, "at": time});
    for time in ["07:30", "19:30"] {
        tab.done(dose(time, true)).await?;
    }
    let taken = marks(&listed(&mut tab).await?);
    assert_eq!(taken.len(), 2, "{taken:?}");
    assert!(
        taken[0].ends_with(" 07:30") && taken[1].ends_with(" 19:30"),
        "{taken:?}"
    );

    tab.done(dose("07:30", false)).await?;
    let left = marks(&listed(&mut tab).await?);
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].ends_with(" 19:30"), "{left:?}");
    tab.refused(dose("soon", true)).await?;
    running.server.shutdown().await;
    Ok(())
}
