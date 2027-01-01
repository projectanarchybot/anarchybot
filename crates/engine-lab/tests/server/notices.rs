//! What reaches the person who is away: Web Push and a Telegram bot, with ours in their place,
//! and what whoever is not that person may try.

use std::time::{SystemTime, UNIX_EPOCH};

use engine_lab::{FakeAway, PUSH_KEYS};
use rusqlite::Connection;

use super::{routines::put, *};

/// Who ties the chat.
pub(super) const PERSON: i64 = 10;
/// Who joined and ties a chat of their own.
const BIA: i64 = 30;
/// What the reminder of an answer of Nina not looked at says, without any of its words.
const UNREAD: &str = "Nina: Ainda por ler";
pub(super) const STRANGER: i64 = 20;
/// What is said for the two answers that waited.
const TWO_HELD: &str = "anarchy: 2 avisos aguardaram o fim do silêncio";
/// Time enough for what would be done to have been done.
pub(super) const SETTLED: Duration = Duration::from_millis(500);

pub(super) fn subscribe(endpoint: &str) -> Value {
    json!({
        "type": "subscribe", "endpoint": endpoint,
        "p256dh": PUSH_KEYS.0, "auth": PUSH_KEYS.1, "language": "pt",
    })
}

fn connect_telegram(token: &str) -> Value {
    json!({"type": "connectTelegram", "token": token, "language": "pt"})
}

/// Something typed to the bot in the chat with one person.
pub(super) fn typed(who: i64, text: &str) -> Value {
    json!({"chat": {"id": who, "type": "private"}, "from": {"id": who}, "text": text})
}

/// A button pressed by one person under a message.
pub(super) fn pressed(who: i64, message_id: &Value, data: &Value) -> Value {
    json!({
        "id": new_id(), "from": {"id": who}, "data": data,
        "message": {"message_id": message_id, "chat": {"id": who, "type": "private"}},
    })
}

/// Silences what one bot tells for so long, but never what it asks.
fn mute(bot: &str, lasting: Value) -> Value {
    json!({"type": "mute", "kind": "bot", "id": bot, "lasting": lasting})
}

/// The topic of each push one way was given, once there are so many: what it takes the place of.
async fn topics(fake: &FakeAway, way: &str, times: usize) -> Result<Vec<String>> {
    let pushed = fake.pushes(way, times).await?;
    pushed
        .iter()
        .map(|one| {
            let topic = one
                .headers
                .get("topic")
                .and_then(|topic| topic.to_str().ok());
            Ok(topic.context("no topic")?.to_owned())
        })
        .collect()
}

/// A team whose server asks our services instead of the real ones.
pub(super) async fn away() -> Result<(FakeAway, Team)> {
    away_with(|_| {}).await
}

/// The same, with the settings of the server changed.
pub(super) async fn away_with(change: impl FnOnce(&mut Config)) -> Result<(FakeAway, Team)> {
    let fake = FakeAway::start().await?;
    let mut folders = Folders::new()?;
    folders.away = Some(fake.origin().to_owned());
    let mut config = folders.config(PING_EVERY);
    change(&mut config);
    let running = Running::configured(folders, config).await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    Ok((fake, Team { running, tab, nina }))
}

/// Connects the bot and returns the code that ties it.
pub(super) async fn connected(tab: &mut Tab) -> Result<String> {
    let settings = tab.settings(connect_telegram(FakeAway::token())).await?;
    let bot = &settings["notices"]["bot"];
    assert_eq!(bot["name"], "team_bot");
    assert_eq!(bot["tied"], false);
    ensure!(
        !settings.to_string().contains("good-token"),
        "the token came back"
    );
    Ok(bot["code"].as_str().context("no code")?.to_owned())
}

/// The same, with the chat already tied.
pub(super) async fn away_and_tied() -> Result<(FakeAway, Team)> {
    let (fake, mut team) = away().await?;
    let code = connected(&mut team.tab).await?;
    fake.hear("message", typed(PERSON, &code)).await?;
    Ok((fake, team))
}

/// The server shut down and started again over the same things, with `between` done on its data
/// while it is off.
pub(super) async fn restarted(
    team: Team,
    between: impl FnOnce(&Path) -> Result<()>,
) -> Result<Team> {
    let Team { running, tab, nina } = team;
    drop(tab);
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    between(&folders.root.path().join("data"))?;
    let running = Running::over(folders, PING_EVERY).await?;
    let tab = running.tab().await?;
    Ok(Team { running, tab, nina })
}

/// Who is at a tab ties their own chat of Telegram, as `who` there.
pub(super) async fn tied_as(tab: &mut Tab, fake: &FakeAway, who: i64) -> Result<()> {
    let settings = tab.settings(json!({"type": "newTelegramCode"})).await?;
    let code = settings["notices"]["bot"]["code"]
        .as_str()
        .context("no code")?;
    fake.hear("message", typed(who, code)).await
}

/// Waits for the settings to show the notices that way.
pub(super) async fn until(tab: &mut Tab, seen: impl Fn(&Value) -> bool) -> Result<()> {
    timeout(PATIENCE, async {
        while !seen(&tab.settings(json!({"type": "settings"})).await?["notices"]) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Ok(())
    })
    .await?
}

async fn tied(tab: &mut Tab) -> Result<bool> {
    let settings = tab.settings(json!({"type": "settings"})).await?;
    Ok(settings["notices"]["bot"]["tied"] == true)
}

#[tokio::test]
async fn only_who_types_the_code_ties_the_chat() -> Result<()> {
    let (fake, mut team) = away().await?;
    let refused = team.tab.refused(connect_telegram("1:wrong-token")).await?;
    ensure!(!refused.contains("wrong-token"), "{refused}");
    let code = connected(&mut team.tab).await?;

    // The button that opens a bot, and the right code in a group.
    fake.hear("message", typed(STRANGER, "/start")).await?;
    let mut group = typed(STRANGER, &code);
    group["chat"]["type"] = "group".into();
    fake.hear("message", group).await?;
    assert!(!tied(&mut team.tab).await?);
    // Too many wrong tries end the code.
    for _ in 0..5 {
        fake.hear("message", typed(STRANGER, "AAAAAAAA")).await?;
    }
    fake.hear("message", typed(STRANGER, &code)).await?;
    assert!(!tied(&mut team.tab).await?);
    assert_eq!(fake.calls("sendMessage"), Vec::<Value>::new());

    let settings = team
        .tab
        .settings(json!({"type": "newTelegramCode"}))
        .await?;
    let code = settings["notices"]["bot"]["code"]
        .as_str()
        .context("no code")?;
    let start = format!("/start {}", code.to_lowercase());
    fake.hear("message", typed(PERSON, &start)).await?;
    assert!(tied(&mut team.tab).await?);
    // Used once.
    fake.hear("message", typed(STRANGER, code)).await?;
    let said = fake.calls("sendMessage");
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0]["chat_id"], PERSON);

    let settings = team
        .tab
        .settings(json!({"type": "disconnectTelegram"}))
        .await?;
    assert!(settings["notices"]["bot"].is_null());
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_request_and_a_message_go_through_telegram() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let id = new_id();

    team.tab
        .done(create(&id, &team.nina, "use bash make"))
        .await?;
    let asked = fake.called("sendMessage", 2).await?;
    let text = asked["text"].as_str().context("no text")?;
    assert!(text.contains("Nina") && text.contains("make"), "{text}");
    assert!(asked["parse_mode"].is_null());
    let allow = &asked["reply_markup"]["inline_keyboard"][0][0]["callback_data"];
    let number = json!(2);

    // Someone else's press does nothing, not even an answer.
    fake.hear("callback_query", pressed(STRANGER, &number, allow))
        .await?;
    assert_eq!(fake.calls("answerCallbackQuery"), Vec::<Value>::new());
    fake.hear("callback_query", pressed(PERSON, &number, allow))
        .await?;
    let changed = fake.called("editMessageText", 1).await?;
    assert_eq!(changed["message_id"], 2);
    assert!(changed["reply_markup"].is_null());
    let verdict = changed["text"].as_str().context("no text")?;
    assert!(verdict.starts_with("Autorizado"), "{verdict}");
    // Pressed again, it only says that it was answered.
    fake.hear("callback_query", pressed(PERSON, &number, allow))
        .await?;
    let again = fake.called("answerCallbackQuery", 2).await?;
    assert_eq!(again["text"], "Este pedido já foi respondido");
    // Nothing of what was said goes unless the person turns it on.
    let ended = fake.called("sendMessage", 3).await?;
    assert_eq!(ended["text"], "Nina: Respondeu");

    fake.hear("message", typed(STRANGER, "echo intruso"))
        .await?;
    fake.hear("message", typed(PERSON, "echo ola")).await?;
    let answered = fake.called("sendMessage", 4).await?;
    assert_eq!(answered["text"], "Nina: ola");
    assert_eq!(answered["chat_id"], PERSON);

    // Answered on the screen, its buttons go.
    team.tab.done(send(&id, "use bash test")).await?;
    let asked = fake.called("sendMessage", 5).await?;
    ensure!(asked["reply_markup"].is_object(), "{asked}");
    let workspace = team
        .tab
        .workspace_where(|it| it["requests"][0]["approval"]["command"] == "test")
        .await?;
    let approval_id = &workspace["requests"][0]["approval"]["id"];
    let answer = json!({"type": "answer", "approvalId": approval_id, "answer": "refuse"});
    team.tab.done(answer).await?;
    let changed = fake.called("editMessageText", 2).await?;
    let verdict = changed["text"].as_str().context("no text")?;
    assert!(verdict.starts_with("Recusado"), "{verdict}");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_muted_bot_tells_nothing_but_what_it_asks() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let nina = team.nina.clone();
    team.tab.done(mute(&nina, json!("hour"))).await?;
    team.answered("echo calado").await?;
    tokio::time::sleep(SETTLED).await;

    team.tab.done(mute(&nina, Value::Null)).await?;
    team.answered("echo de volta").await?;
    // Notices go one at a time, in order: the first after the tying is of the second answer.
    let told = fake.called("sendMessage", 2).await?;
    assert_eq!(told["text"], "Nina: Respondeu");

    team.tab.done(mute(&nina, json!("always"))).await?;
    team.tab
        .done(create(&new_id(), &team.nina, "use bash make"))
        .await?;
    let asked = fake.called("sendMessage", 3).await?;
    ensure!(asked["reply_markup"].is_object(), "{asked}");
    team.running.server.shutdown().await;
    Ok(())
}

/// Channels told of nothing must still tell everything of a bot kept as an exception, each of
/// them, and the quiet hours must still hold it.
#[tokio::test]
async fn a_bot_asked_for_in_full_is_told_where_the_channels_tell_nothing() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    team.tab.done(subscribe(&fake.endpoint("ok"))).await?;
    let nothing = json!({
        "requests": false, "answers": false, "routines": false,
        "limit": false, "reminders": false,
    });
    for way in ["push", "telegram"] {
        let off = json!({"type": "setNotices", "way": way, "kinds": nothing});
        team.tab.done(off).await?;
    }
    team.answered("echo calado").await?;
    tokio::time::sleep(SETTLED).await;
    assert_eq!(fake.calls("sendMessage").len(), 1);
    assert!(fake.pushed("ok").is_empty());

    let in_full = json!({
        "type": "setNoticeChoice", "agentId": team.nina, "about": "all", "exception": true,
    });
    team.tab.done(in_full).await?;
    team.answered("echo contado").await?;
    let told = fake.called("sendMessage", 2).await?;
    assert_eq!(told["text"], "Nina: Respondeu");
    fake.first_push("ok").await?;

    keep_quiet(&mut team).await?;
    team.answered("echo segurado").await?;
    tokio::time::sleep(SETTLED).await;
    assert_eq!(fake.calls("sendMessage").len(), 2);
    assert_eq!(fake.pushed("ok").len(), 1);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn nothing_is_sent_about_what_a_tab_shows() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let watched = new_id();
    team.tab
        .done(json!({"type": "watching", "conversationId": watched}))
        .await?;

    let mut view = View::default();
    let command = create(&watched, &team.nina, "echo visto");
    team.tab.converse(&watched, &mut view, command, 2).await?;
    team.tab
        .done(create(&new_id(), &team.nina, "use bash make"))
        .await?;

    // Notices go one at a time, in order: the first after the tying is of the other one.
    let first = fake.called("sendMessage", 2).await?;
    ensure!(first["reply_markup"].is_object(), "{first}");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_browser_is_told_through_its_push_service() -> Result<()> {
    let (fake, mut team) = away().await?;
    for elsewhere in ["https://example.com/x", "http://127.0.0.1:1/push/ok"] {
        team.tab.refused(subscribe(elsewhere)).await?;
    }
    let settings = team.tab.settings(subscribe(&fake.endpoint("ok"))).await?;
    assert_eq!(settings["notices"]["subscribed"], true);
    assert!(settings["notices"]["pushKey"].is_string());

    team.answered("echo segredo").await?;
    let pushed = fake.first_push("ok").await?;
    let header = |name: &str| pushed.headers.get(name).and_then(|one| one.to_str().ok());
    assert_eq!(header("content-encoding"), Some("aes128gcm"));
    assert!(header("authorization").is_some_and(|one| one.starts_with("vapid t=")));
    assert_eq!(header("topic").map(str::len), Some(32));
    assert!(header("ttl").is_some());
    ensure!(
        !String::from_utf8_lossy(&pushed.body).contains("segredo"),
        "it went in the clear"
    );

    // A redirect is not followed.
    team.tab
        .settings(subscribe(&fake.endpoint("moved")))
        .await?;
    team.answered("echo mudou").await?;
    fake.first_push("moved").await?;
    // One that is gone is forgotten.
    team.tab.settings(subscribe(&fake.endpoint("gone"))).await?;
    team.answered("echo sumiu").await?;
    fake.first_push("gone").await?;
    until(&mut team.tab, |notices| notices["subscribed"] == false).await?;
    assert!(fake.pushed("trap").is_empty());
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_subscription_ends_with_its_session() -> Result<()> {
    let (fake, mut team) = away().await?;
    let cookie = team.running.another_browser().await?;
    let start = json!({"type": "start", "open": []});
    let mut other = team.running.connect_as(&cookie).await?.begun(start).await?;
    other.settings(subscribe(&fake.endpoint("theirs"))).await?;
    let settings = team.tab.settings(subscribe(&fake.endpoint("ok"))).await?;
    let theirs = settings["sessions"]
        .as_array()
        .and_then(|sessions| sessions.iter().find(|one| one["current"] != true))
        .context("no other session")?;

    let end = json!({"type": "endSession", "id": theirs["id"]});
    team.tab.settings(end).await?;
    team.answered("echo depois").await?;

    fake.first_push("ok").await?;
    assert!(fake.pushed("theirs").is_empty());
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_lost_vault_key_leaves_the_settings_and_the_notices_working() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let settings = team.tab.settings(subscribe(&fake.endpoint("ok"))).await?;
    let before = settings["notices"]["pushKey"].clone();
    let mut team = restarted(team, |data| Ok(fs::remove_file(data.join("vault.key"))?)).await?;
    let settings = team.tab.settings(json!({"type": "settings"})).await?;

    assert!(settings["notices"]["pushKey"].is_string());
    assert_ne!(settings["notices"]["pushKey"], before);
    // The token cannot be read either, and the screen says that it has to be typed again.
    until(&mut team.tab, |notices| {
        notices["bot"]["error"] == "refused"
    })
    .await?;
    team.tab
        .settings(subscribe(&fake.endpoint("again")))
        .await?;
    team.answered("echo voltei").await?;
    fake.first_push("again").await?;
    assert!(fake.pushed("ok").is_empty());
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_limit_of_the_month_is_told_near_its_end() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    // Each answer of the fake tool costs half a dollar.
    let limit = json!({"type": "setLimit", "limitUsd": 0.6});
    team.tab.settings(limit).await?;

    team.answered("echo caro").await?;

    let told = fake.called("sendMessage", 3).await?;
    let text = told["text"].as_str().context("no text")?;
    assert!(
        text.starts_with("anarchy: ") && text.contains("80%"),
        "{text}"
    );
    team.running.server.shutdown().await;
    Ok(())
}

/// Quiet hours that hold now and cross midnight, whatever the hour of the run: in a zone where
/// it is just past it.
pub(super) fn quiet_across_midnight(days: &[u8]) -> Result<Value> {
    let hour = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() / 3600 % 24;
    // The names of these zones have the sign the other way round.
    let zone = match hour {
        0..=12 => format!("Etc/GMT+{hour}"),
        _ => format!("Etc/GMT-{}", 24 - hour),
    };
    Ok(json!({"from": "23:00", "to": "02:00", "zone": zone, "days": days}))
}

/// Quiet hours on every day, holding now.
async fn keep_quiet(team: &mut Team) -> Result<()> {
    let quiet = quiet_across_midnight(&[1, 2, 3, 4, 5, 6, 7])?;
    team.tab
        .done(json!({"type": "quiet", "set": quiet}))
        .await?;
    Ok(())
}

/// A team in quiet hours, with two answers ended meanwhile.
async fn two_held() -> Result<(FakeAway, Team)> {
    let (fake, mut team) = away_and_tied().await?;
    keep_quiet(&mut team).await?;
    team.answered("echo um").await?;
    team.answered("echo dois").await?;
    Ok((fake, team))
}

#[tokio::test]
async fn quiet_hours_hold_every_notice_and_tell_them_once_at_their_end() -> Result<()> {
    let (fake, mut team) = two_held().await?;
    // A request waiting for a yes is never held.
    team.tab
        .done(create(&new_id(), &team.nina, "use bash make"))
        .await?;
    let asked = fake.called("sendMessage", 2).await?;
    ensure!(asked["reply_markup"].is_object(), "{asked}");

    let none = quiet_across_midnight(&[])?;
    team.tab.done(json!({"type": "quiet", "set": none})).await?;

    let held = fake.called("sendMessage", 3).await?;
    assert_eq!(held["text"], TWO_HELD);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_the_quiet_hours_held_waits_across_a_restart_and_is_told_once() -> Result<()> {
    let (fake, team) = two_held().await?;
    // The notice is counted right after the answer ends.
    tokio::time::sleep(SETTLED).await;

    team.running.server.shutdown().await;
    let running = Running::over(team.running.folders, PING_EVERY).await?;
    let mut tab = running.tab().await?;
    tokio::time::sleep(SETTLED).await;
    // Only the message of the tying: they still wait.
    assert_eq!(fake.calls("sendMessage").len(), 1);

    let none = quiet_across_midnight(&[])?;
    tab.done(json!({"type": "quiet", "set": none})).await?;
    let held = fake.called("sendMessage", 2).await?;
    assert_eq!(held["text"], TWO_HELD);
    // What was told is written after it is sent.
    tokio::time::sleep(SETTLED).await;

    running.server.shutdown().await;
    let running = Running::over(running.folders, PING_EVERY).await?;
    tokio::time::sleep(SETTLED).await;
    assert_eq!(fake.calls("sendMessage").len(), 2);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_change_asked_on_telegram_works_the_same() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let key = "sk-test-0123456789abcdef";
    team.tab
        .done(json!({"type": "setKey", "engine": "claude", "key": key}))
        .await?;
    // What is told of a conversation is where the chat writes to. Nina, the first bot, is the
    // main one.
    let id = new_id();
    team.tab.done(create(&id, &team.nina, "echo oi")).await?;
    fake.called("sendMessage", 2).await?;

    let change = json!({"what": "mode", "to": "complete"});
    let message = format!("tool settings_change {change}");
    fake.hear("message", typed(PERSON, &message)).await?;
    let answer = fake.called("sendMessage", 3).await?;
    let text = answer["text"].as_str().context("no text")?;
    let sent = fake.calls("sendMessage");
    assert!(text.contains("ok: Done"), "{sent:?}");

    // The chat is no device: there is no theme to change.
    let change = json!({"what": "theme", "to": "dark"});
    let message = format!("tool settings_change {change}");
    fake.hear("message", typed(PERSON, &message)).await?;
    let answer = fake.called("sendMessage", 4).await?;
    let text = answer["text"].as_str().context("no text")?;
    assert!(text.contains("app open"), "{text}");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn five_requests_of_a_person_are_one_notice_and_no_other_person_is_in_it() -> Result<()> {
    let (fake, mut team) = away().await?;
    // Two who joined, whose conversations are theirs alone: those of the owner are of the house.
    let (mut bia, _) = team.running.member(&mut team.tab, "Bia").await?;
    let (mut theo, _) = team.running.member(&mut team.tab, "Theo").await?;
    let (running, nina) = (team.running, team.nina);
    theo.done(subscribe(&fake.endpoint("ok"))).await?;
    bia.done(subscribe(&fake.endpoint("bia"))).await?;
    // Only what is asked is told: what the answers bring about stays out of the count.
    theo.done(mute(&nina, json!("always"))).await?;

    for number in 1..=5 {
        // Each its own: the same thing asked in two conversations is asked once.
        let command = create(&new_id(), &nina, &format!("use bash make {number}"));
        theo.done(command).await?;
        topics(&fake, "ok", number).await?;
        if number == 2 {
            bia.done(create(&new_id(), &nina, "use bash make")).await?;
            topics(&fake, "bia", 1).await?;
        }
    }
    let workspace = theo
        .workspace_where(|it| it["requests"].as_array().is_some_and(|all| all.len() == 5))
        .await?;
    let requests = workspace["requests"].as_array().context("no requests")?;
    for (answered, request) in requests.iter().enumerate() {
        let id = &request["approval"]["id"];
        let answer = json!({"type": "answer", "approvalId": id, "answer": "refuse"});
        theo.done(answer).await?;
        topics(&fake, "ok", 6 + answered).await?;
    }

    // The first goes alone, then one notice takes its own place until a single request is left,
    // which goes as itself and then goes away. A request of Bia's counted in it would have kept
    // the notice of several up.
    let told = topics(&fake, "ok", 10).await?;
    let several = &told[1];
    assert_ne!(&told[0], several, "{told:?}");
    assert!(told[1..8].iter().all(|one| one == several), "{told:?}");
    assert_ne!(&told[8], several, "{told:?}");
    assert_eq!(told[9], told[8], "{told:?}");
    assert_eq!(fake.pushed("bia").len(), 1);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_chat_holds_what_waits_in_one_message_and_an_answer_there_lowers_the_notice() -> Result<()>
{
    let (fake, mut team) = away_and_tied().await?;
    team.tab.done(subscribe(&fake.endpoint("ok"))).await?;
    team.tab.done(mute(&team.nina, json!("always"))).await?;
    let ask = |command: &str| create(&new_id(), &team.nina, command);

    team.tab.done(ask("use bash make")).await?;
    fake.called("sendMessage", 2).await?;
    team.tab.done(ask("use bash test")).await?;
    // The second changes the message of the first: no other sound, and each with its buttons.
    let both = fake.called("editMessageText", 1).await?;
    let text = both["text"].as_str().context("no text")?;
    assert!(
        text.starts_with("1. ") && text.contains("\n\n2. ") && text.contains("test"),
        "{text}"
    );
    let rows = &both["reply_markup"]["inline_keyboard"];
    for (row, number) in [(0, "1. "), (1, "2. ")] {
        let label = rows[row][0]["text"].as_str().context("no button")?;
        assert!(label.starts_with(number), "{rows}");
    }
    assert_eq!(fake.calls("sendMessage").len(), 2);

    let number = json!(2);
    fake.hear(
        "callback_query",
        pressed(PERSON, &number, &rows[0][0]["callback_data"]),
    )
    .await?;
    let one_left = fake.called("editMessageText", 2).await?;
    ensure!(one_left["reply_markup"].is_object(), "{one_left}");
    let text = one_left["text"].as_str().context("no text")?;
    assert!(text.contains("Autorizado"), "{text}");
    fake.hear(
        "callback_query",
        pressed(PERSON, &number, &rows[1][0]["callback_data"]),
    )
    .await?;
    let none_left = fake.called("editMessageText", 3).await?;
    assert!(none_left["reply_markup"].is_null(), "{none_left}");

    // The notice of the browser: the one request, the two, the one left, and gone.
    let told = topics(&fake, "ok", 4).await?;
    assert_ne!(told[0], told[1], "{told:?}");
    assert_ne!(told[2], told[1], "{told:?}");
    assert_eq!(told[3], told[2], "{told:?}");
    assert_eq!(fake.calls("sendMessage").len(), 2);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_notice_waits_for_whoever_is_at_the_computer_and_goes_if_not_seen() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let at_it = json!({"type": "watching", "here": true});
    team.tab.done(at_it).await?;
    let (seen, _) = team.answered("echo um").await?;
    team.answered("echo dois").await?;
    tokio::time::sleep(SETTLED).await;
    // Only what tying the chat was answered with: both are held.
    assert_eq!(fake.calls("sendMessage").len(), 1);

    let looks = json!({"type": "watching", "conversationId": seen, "here": true});
    team.tab.done(looks).await?;
    // Longer than a notice is held.
    tokio::time::sleep(Duration::from_secs(31)).await;
    assert_eq!(fake.calls("sendMessage").len(), 2);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_test_notice_says_where_it_arrived_and_why_it_did_not() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let ask = json!({"type": "testNotices", "language": "pt"});
    let off = team.tab.reply_to(ask.clone(), "trials").await?;
    assert_eq!(
        off,
        json!([{"way": "push", "here": true, "why": "off"}, {"way": "telegram"}])
    );

    team.tab.done(subscribe(&fake.endpoint("ok"))).await?;
    let on = team.tab.reply_to(ask, "trials").await?;
    assert_eq!(
        on,
        json!([{"way": "push", "here": true}, {"way": "telegram"}])
    );
    fake.first_push("ok").await?;
    let told = fake.called("sendMessage", 3).await?;
    assert_eq!(told["text"], "anarchy: Este é um aviso de teste.");
    team.running.server.shutdown().await;
    Ok(())
}

/// A routine of Nina made and run to its end.
async fn routine_ran(team: &mut Team) -> Result<()> {
    let routine = new_id();
    team.tab.done(put(&routine, &team.nina, true)).await?;
    team.tab
        .done(json!({"type": "runRoutine", "id": routine}))
        .await?;
    team.tab.ran(1).await?;
    Ok(())
}

#[tokio::test]
async fn what_a_routine_told_says_why_and_can_be_told_no_more() -> Result<()> {
    let (_, mut team) = away().await?;
    routine_ran(&mut team).await?;
    let run = team.tab.routines().await?[0]["runs"][0].clone();
    let conversation = run["conversationId"].as_str().context("no conversation")?;
    let mut view = View::default();
    let opened = json!({"type": "open", "conversationId": conversation});
    let frames = team.tab.done(opened).await?;
    view.take_all(conversation, &frames);
    let answer = &view.messages.last().context("no answer")?.0;

    let mut asked =
        json!({"type": "whyNotice", "conversationId": conversation, "messageId": answer});
    asked["language"] = json!("pt");
    let quieted = |quiet: bool| {
        json!({"type": "quietNotice", "conversationId": conversation, "messageId": answer,
            "quiet": quiet})
    };
    let why = team.tab.reply_to(asked.clone(), "whyNotice").await?;
    let line = "Avisei porque você pediu na rotina “Avisos”.";
    assert_eq!(
        why,
        json!({"line": line, "subject": "Avisos", "off": false})
    );
    for quiet in [true, false] {
        team.tab.done(quieted(quiet)).await?;
        let why = team.tab.reply_to(asked.clone(), "whyNotice").await?;
        assert_eq!(why["off"], quiet);
    }

    // An answer nobody set to come on its own has nothing written of why.
    let (asked, view) = team.answered("echo ola").await?;
    let answer = &view.messages.last().context("no answer")?.0;
    let why = json!({"type": "whyNotice", "conversationId": asked, "messageId": answer, "language": "pt"});
    team.tab.refused(why).await?;
    team.running.server.shutdown().await;
    Ok(())
}

/// Time enough for an answer to end and for what follows it to be kept and sent.
const DONE_WITH: Duration = Duration::from_secs(2);

/// Every reminder of what was not read that went, with the chat it went to.
fn reminders(fake: &FakeAway) -> Vec<(i64, String)> {
    let calls = fake.calls("sendMessage").into_iter();
    calls
        .filter_map(|call| {
            let text = call["text"].as_str()?;
            text.contains("Ainda por ler").then(|| {
                (
                    call["chat_id"].as_i64().unwrap_or_default(),
                    text.to_owned(),
                )
            })
        })
        .collect()
}

/// The half hour of every reminder kept goes by while the server is off. Returns the team and
/// for whom each was.
async fn half_an_hour_later(team: Team) -> Result<(Team, Vec<String>)> {
    let mut kept = Vec::new();
    let team = restarted(team, |data| {
        let database = Connection::open(data.join("anarchy.db"))?;
        let now = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis())?;
        let mut query = database.prepare("SELECT person, due FROM unread_notices")?;
        let rows = query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (person, due) = row?;
            let left = due - now;
            ensure!(
                (29 * 60_000..=30 * 60_000).contains(&left),
                "due in {left} ms"
            );
            kept.push(person);
        }
        database.execute("UPDATE unread_notices SET due = 1", [])?;
        Ok(())
    })
    .await?;
    tokio::time::sleep(DONE_WITH).await;
    Ok((team, kept))
}

fn remind(on: bool) -> Value {
    json!({"type": "setRemindUnread", "on": on})
}

#[tokio::test]
async fn what_was_not_read_is_reminded_once_and_only_to_who_asked() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let (mut bia, bia_id) = team.running.member(&mut team.tab, "Bia").await?;
    tied_as(&mut bia, &fake, BIA).await?;
    // Off from the start: nothing is kept of this one.
    team.answered("echo antes").await?;
    tokio::time::sleep(DONE_WITH).await;

    team.tab.done(remind(true)).await?;
    team.tab
        .done(json!({"type": "setNoticeText", "on": false}))
        .await?;
    bia.done(create(&new_id(), &team.nina, "echo dela")).await?;
    // Asked and answered in the chat itself: it was read where it arrived.
    fake.hear("message", typed(PERSON, "echo daqui")).await?;
    tokio::time::sleep(DONE_WITH).await;
    assert_eq!(reminders(&fake), Vec::<(i64, String)>::new());

    drop(bia);
    let (team, kept) = half_an_hour_later(team).await?;
    assert_eq!(kept, [bia_id]);
    assert_eq!(reminders(&fake), [(BIA, UNREAD.to_owned())]);

    let team = none_is_left(team).await?;
    assert_eq!(reminders(&fake).len(), 1);
    team.running.server.shutdown().await;
    Ok(())
}

/// Another restart, after the reminders went: none is left with a time to come.
async fn none_is_left(team: Team) -> Result<Team> {
    let team = restarted(team, |data| {
        let database = Connection::open(data.join("anarchy.db"))?;
        let sql = "SELECT count(*) FROM unread_notices WHERE due IS NOT NULL";
        let left: i64 = database.query_row(sql, [], |row| row.get(0))?;
        ensure!(left == 0, "{left} still to go");
        Ok(())
    })
    .await?;
    tokio::time::sleep(DONE_WITH).await;
    Ok(team)
}

/// Keeps a reminder of an answer of Nina to the owner, then has `silenced` done before its time.
async fn nothing_is_reminded_once(
    silenced: impl FnOnce(&str) -> Value,
    routine: bool,
) -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    team.tab.done(remind(true)).await?;
    if routine {
        routine_ran(&mut team).await?;
    } else {
        team.answered("echo um").await?;
    }
    tokio::time::sleep(DONE_WITH).await;
    team.tab.done(silenced(&team.nina)).await?;

    let (team, kept) = half_an_hour_later(team).await?;
    assert_eq!(kept.len(), 1);
    assert_eq!(reminders(&fake), Vec::<(i64, String)>::new());
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_muted_bot_is_not_reminded_of() -> Result<()> {
    nothing_is_reminded_once(|nina| mute(nina, json!("always")), false).await
}

#[tokio::test]
async fn muted_routines_are_not_reminded_of() -> Result<()> {
    let routines = |nina: &str| {
        let mut muted = mute(nina, json!("always"));
        muted["routines"] = json!(true);
        muted
    };
    nothing_is_reminded_once(routines, true).await
}

#[tokio::test]
async fn who_wants_only_what_waits_for_them_is_not_reminded_of_an_answer() -> Result<()> {
    let only = |nina: &str| json!({"type": "setNoticeChoice", "agentId": nina, "about": "waiting"});
    nothing_is_reminded_once(only, false).await
}

#[tokio::test]
async fn quiet_hours_hold_the_reminder() -> Result<()> {
    let quiet = quiet_across_midnight(&[1, 2, 3, 4, 5, 6, 7])?;
    let silence = |_: &str| json!({"type": "quiet", "set": quiet});
    nothing_is_reminded_once(silence, false).await
}

#[tokio::test]
async fn what_waited_for_whoever_was_at_the_computer_goes_at_once_after_a_restart() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let at_it = json!({"type": "watching", "here": true});
    team.tab.done(at_it.clone()).await?;
    let (seen, _) = team.answered("echo um").await?;
    team.answered("echo dois").await?;
    tokio::time::sleep(DONE_WITH).await;
    // Looked at before the server stops: it is not told after.
    let looks = json!({"type": "watching", "conversationId": seen, "here": true});
    team.tab.done(looks).await?;
    tokio::time::sleep(SETTLED).await;
    assert_eq!(fake.calls("sendMessage").len(), 1);

    let team = restarted(team, |_| Ok(())).await?;
    // Sooner than it would have been held for.
    let told = timeout(Duration::from_secs(10), fake.called("sendMessage", 2)).await??;
    assert!(
        told["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("Nina: "))
    );
    let team = restarted(team, |_| Ok(())).await?;
    tokio::time::sleep(DONE_WITH).await;
    assert_eq!(fake.calls("sendMessage").len(), 2);
    team.running.server.shutdown().await;
    Ok(())
}
