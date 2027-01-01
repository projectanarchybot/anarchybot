//! What people send to the bot by Telegram and WhatsApp, and what they get back.

use std::time::{SystemTime, UNIX_EPOCH};

use anarchy_voice::wav_file;
use engine_lab::FakeAway;
use rusqlite::Connection;

use super::{
    notices::{
        PERSON, STRANGER, away, away_and_tied, away_with, connected, pressed, restarted, tied_as,
        typed,
    },
    people::person,
    routines::signature,
    terminal::published,
    *,
};

/// The chat of another person of the house.
const BIA: i64 = 30;
/// A number people write from, and the secret that signs what the service sends.
const PHONE: &str = "5511900000001";
const SECRET: &str = "app-secret";

/// Something else than text sent to the bot: `voice`, `document` and the like.
fn sent(who: i64, kind: &str, what: Value) -> Value {
    let mut message = typed(who, "");
    message["text"] = Value::Null;
    message[kind] = what;
    message
}

/// The text of each message sent to one chat of Telegram.
fn said(fake: &FakeAway, who: i64) -> Vec<String> {
    let calls = fake.calls("sendMessage");
    let theirs = calls.iter().filter(|call| call["chat_id"] == who);
    let text = |call: &Value| call["text"].as_str().unwrap_or_default().to_owned();
    theirs.map(text).collect()
}

/// Says something to the bot and waits for its `nth` message, whose text is returned.
async fn told(fake: &FakeAway, message: Value, nth: usize) -> Result<String> {
    fake.hear("message", message).await?;
    let sent = fake.called("sendMessage", nth).await?;
    Ok(sent["text"].as_str().context("no text")?.to_owned())
}

/// What comes back from each button under a message of Telegram.
fn keys(sent: &Value) -> Vec<Value> {
    let rows = sent["reply_markup"]["inline_keyboard"].as_array();
    let buttons = rows.into_iter().flatten().filter_map(Value::as_array);
    buttons
        .flatten()
        .map(|button| button["callback_data"].clone())
        .collect()
}

/// Waits for a message to one chat that is as expected, and returns it with its number.
async fn first_in(
    fake: &FakeAway,
    who: i64,
    matches: impl Fn(&Value) -> bool,
) -> Result<(usize, Value)> {
    for nth in 1.. {
        let sent = fake.called("sendMessage", nth).await?;
        if sent["chat_id"] == who && matches(&sent) {
            return Ok((nth, sent));
        }
    }
    bail!("there are no more messages")
}

fn with_buttons(sent: &Value) -> bool {
    sent["reply_markup"].is_object()
}

fn count(workspace: &Value) -> usize {
    workspace["conversations"].as_array().map_or(0, Vec::len)
}

/// Waits for an answer to be the latest of its conversation, and counts the conversations.
async fn conversations(tab: &mut Tab, latest: &str) -> Result<usize> {
    let has = |it: &Value| it["conversations"].to_string().contains(latest);
    Ok(count(&tab.workspace_where(has).await?))
}

#[tokio::test]
async fn who_writes_while_the_bots_are_paused_is_told_once_and_answered_after() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let paused = json!({"type": "setBotsPaused", "paused": true});
    team.tab.done(paused).await?;
    team.tab
        .workspace_where(|it| it["botsPaused"] == true)
        .await?;

    let notice =
        "Os bots estão em pausa. Sua mensagem fica guardada e é respondida quando forem retomados.";
    assert_eq!(told(&fake, typed(PERSON, "echo um"), 2).await?, notice);
    fake.hear("message", typed(PERSON, "echo dois")).await?;
    conversations(&mut team.tab, "echo dois").await?;
    let resumed = json!({"type": "setBotsPaused", "paused": false});
    team.tab.done(resumed).await?;

    let next = fake.called("sendMessage", 3).await?;
    let answer = next["text"].as_str().context("no text")?;
    ensure!(answer.starts_with("Nina: "), "{answer}");
    let notices = said(&fake, PERSON).into_iter().filter(|one| one == notice);
    assert_eq!(notices.count(), 1);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_file_is_taken_under_a_name_of_ours_and_what_is_made_comes_back() -> Result<()> {
    let (fake, team) = away_and_tied().await?;
    fake.keep_file("doc1", b"conta da luz");
    let document = json!({"file_id": "doc1", "file_name": "../../etc/conta.txt", "file_size": 12});
    let mut message = sent(PERSON, "document", document);
    message["caption"] = "files".into();
    assert_eq!(told(&fake, message, 2).await?, "Nina: [conta da luz].");

    // One too large is not even fetched.
    let heavy = json!({"file_id": "doc2", "file_size": 1_u64 << 40});
    let refusal = told(&fake, sent(PERSON, "document", heavy), 3).await?;
    assert_eq!(refusal, "Este arquivo é grande demais.");
    assert_eq!(fake.calls("getFile").len(), 1);

    let made = team.running.folders.root.path().join("project/nota.txt");
    fs::write(made, "o que foi feito")?;
    told(&fake, typed(PERSON, "use write nota.txt"), 4).await?;
    let file = fake.called("sendDocument", 1).await?;
    let file = file.as_str().context("not a form")?;
    ensure!(
        file.contains("filename=\"nota.txt\"") && file.contains("o que foi feito"),
        "{file}"
    );
    // One the service does not take is said to be on the screen.
    fake.refuse("sendDocument", 400, json!({"ok": false}))?;
    told(&fake, typed(PERSON, "use write nota.txt"), 5).await?;
    let lost = fake.called("sendMessage", 6).await?;
    assert_eq!(
        lost["text"],
        "Não foi possível enviar por aqui o arquivo nota.txt"
    );
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_recording_is_heard_and_answered_by_voice_too() -> Result<()> {
    let voice_program = env!("CARGO_BIN_EXE_fake-voice");
    let (fake, mut team) = away_with(|config| config.voice = Some(voice_program.into())).await?;
    let code = connected(&mut team.tab).await?;
    fake.hear("message", typed(PERSON, &code)).await?;
    fake.keep_file("v1", &wav_file(16_000, &[0; 3_200]));
    fake.keep_file("v2", b"OggS\0\x02");
    let recording = |id: &str| sent(PERSON, "voice", json!({"file_id": id}));
    let unheard = "Ainda não é possível ouvir este áudio por aqui. Escreva a mensagem.";

    // With the voice off nothing is heard, and nothing goes to a bot.
    assert_eq!(told(&fake, recording("v1"), 2).await?, unheard);
    team.tab
        .done(json!({"type": "voiceInstall", "english": false}))
        .await?;
    team.tab.workspace_where(|it| it["calls"] == true).await?;

    assert_eq!(told(&fake, recording("v1"), 3).await?, "Nina: ok");
    let spoken = fake.called("sendDocument", 1).await?;
    ensure!(spoken.to_string().contains("audio/wav"), "{spoken}");
    // The voice messages of the services, Opus in an Ogg file, are heard the same way.
    fake.keep_file("v3", include_bytes!("../../../voice/testdata/tone.ogg"));
    assert_eq!(told(&fake, recording("v3"), 4).await?, "Nina: ok");
    // A recording nothing here reads.
    assert_eq!(told(&fake, recording("v2"), 5).await?, unheard);
    assert_eq!(count(&team.running.tab().await?.workspace), 1);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_conversation_goes_on_until_a_new_one_and_a_bot_answers_by_name() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    team.tab.new_agent("Ivo").await?;

    assert_eq!(told(&fake, typed(PERSON, "echo um"), 2).await?, "Nina: um");
    told(&fake, typed(PERSON, "echo dois"), 3).await?;
    assert_eq!(conversations(&mut team.tab, "Nina: dois").await?, 1);

    let anew = told(&fake, typed(PERSON, "/nova"), 4).await?;
    assert_eq!(anew, "A próxima mensagem começa uma conversa nova.");
    told(&fake, typed(PERSON, "echo tres"), 5).await?;
    assert_eq!(conversations(&mut team.tab, "Nina: tres").await?, 2);

    // A reply goes to the conversation of what it replies to.
    let mut reply = typed(PERSON, "echo volta");
    reply["reply_to_message"] = json!({"message_id": 2});
    told(&fake, reply, 6).await?;
    assert_eq!(conversations(&mut team.tab, "Nina: volta").await?, 2);

    let called = told(&fake, typed(PERSON, "Ivo echo quatro"), 7).await?;
    ensure!(called.starts_with("Ivo: "), "{called}");

    // Passed on from another, it is read and not obeyed, and no command either.
    let mut forwarded = typed(PERSON, "/nova");
    forwarded["forward_date"] = 1.into();
    let read = told(&fake, forwarded, 8).await?;
    ensure!(
        read != "A próxima mensagem começa uma conversa nova.",
        "{read}"
    );

    // A long answer goes in as many messages as it takes.
    let first = told(&fake, typed(PERSON, "flood 1000"), 9).await?;
    let rest = fake.called("sendMessage", 10).await?;
    let rest = rest["text"].as_str().context("no text")?;
    ensure!(first.len() <= 4096 && first.len() + rest.len() > 4096);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn lists_are_buttons_that_mark_what_is_done() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    for title in ["leite", "pão"] {
        let item = json!({"kind": "entry", "title": title, "list": "Mercado"});
        team.tab
            .done(json!({"type": "saveItem", "item": item}))
            .await?;
    }
    fake.hear("message", typed(PERSON, "/lista mercado"))
        .await?;
    let list = fake.called("sendMessage", 2).await?;
    assert_eq!(list["text"], "O que falta. Toque para marcar.");
    let both = keys(&list);
    assert_eq!(both.len(), 2);

    let message = json!(2);
    fake.hear("callback_query", pressed(PERSON, &message, &both[0]))
        .await?;
    let left = fake.called("editMessageText", 1).await?;
    assert_eq!(keys(&left), both[1..]);
    fake.hear("callback_query", pressed(PERSON, &message, &both[1]))
        .await?;
    let none = fake.called("editMessageText", 2).await?;
    assert_eq!(none["text"], "Tudo marcado.");
    let empty = told(&fake, typed(PERSON, "/lista"), 3).await?;
    assert_eq!(empty, "Não há nada a fazer nas listas.");
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_service_that_refuses_or_is_flooded_does_not_stop_the_bot() -> Result<()> {
    let (fake, team) = away_and_tied().await?;
    // Asked to wait, it is sent once more.
    let wait = json!({"ok": false, "parameters": {"retry_after": 1}});
    fake.refuse("sendMessage", 429, wait)?;
    fake.hear("message", typed(PERSON, "echo um")).await?;
    let again = fake.called("sendMessage", 3).await?;
    assert_eq!(again["text"], "Nina: um");
    // Refused for good, it is not.
    fake.refuse("sendMessage", 403, json!({"ok": false}))?;
    told(&fake, typed(PERSON, "echo dois"), 4).await?;
    // The answer did not go: a short notice that there is one is tried instead.
    let notice = fake.called("sendMessage", 5).await?;
    assert_eq!(notice["text"], "Nina: Respondeu");
    assert_eq!(
        told(&fake, typed(PERSON, "echo tres"), 6).await?,
        "Nina: tres"
    );

    // Past what a person writes in a minute, the rest is not heard.
    for _ in 0..25 {
        fake.hear("message", typed(PERSON, "/lista")).await?;
    }
    let listed = fake
        .calls("sendMessage")
        .iter()
        .filter(|call| call["text"] == "Não há nada a fazer nas listas.")
        .count();
    assert_eq!(listed, 17);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn each_person_has_their_own_chat_until_they_leave() -> Result<()> {
    let (fake, mut team) = away_and_tied().await?;
    let cookie = team.running.joined(&mut team.tab, "Bia", "member").await?;
    let (mut bia, _) = team.running.greeted(&cookie).await?;
    tied_as(&mut bia, &fake, BIA).await?;

    // Both at once: each gets their own answer, and only that.
    let (mine, theirs) = tokio::join!(
        fake.hear("message", typed(PERSON, "echo meu")),
        fake.hear("message", typed(BIA, "echo dela")),
    );
    mine.and(theirs)?;
    // What another than the owner writes is told to the bot with their name, so the imitated
    // tool repeats it whole.
    let hers = |sent: &Value| sent.to_string().contains("echo dela");
    first_in(&fake, PERSON, |sent| sent["text"] == "Nina: meu").await?;
    first_in(&fake, BIA, hers).await?;
    // Whose house it is hears that there was an answer, never what another asked.
    let mentions = |who, word: &str| said(&fake, who).iter().any(|text| text.contains(word));
    ensure!(!mentions(PERSON, "dela") && !mentions(BIA, "meu"));
    fake.hear("message", typed(STRANGER, "echo intruso"))
        .await?;
    assert_eq!(said(&fake, STRANGER), Vec::<String>::new());

    // Put out of the house with a list in hand, nothing of theirs counts.
    let item = json!({"kind": "entry", "title": "leite"});
    team.tab
        .done(json!({"type": "saveItem", "item": item}))
        .await?;
    fake.hear("message", typed(BIA, "/lista")).await?;
    let (nth, list) = first_in(&fake, BIA, with_buttons).await?;
    let id = person(&mut team.tab, "Bia").await?;
    let remove = json!({"type": "removePerson", "id": id});
    team.tab.done(remove).await?;
    let so_far = said(&fake, BIA).len();
    fake.hear("callback_query", pressed(BIA, &json!(nth), &keys(&list)[0]))
        .await?;
    fake.hear("message", typed(BIA, "/lista")).await?;
    assert_eq!(fake.calls("answerCallbackQuery"), Vec::<Value>::new());
    assert_eq!(fake.calls("editMessageText"), Vec::<Value>::new());
    assert_eq!(said(&fake, BIA).len(), so_far);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_request_is_answered_after_the_server_started_again() -> Result<()> {
    let (fake, team) = away_and_tied().await?;
    fake.hear("message", typed(PERSON, "use bash make")).await?;
    let (nth, asked) = first_in(&fake, PERSON, with_buttons).await?;

    let team = restarted(team, |_| Ok(())).await?;
    fake.hear(
        "callback_query",
        pressed(PERSON, &json!(nth), &keys(&asked)[0]),
    )
    .await?;
    let changed = fake.called("editMessageText", 1).await?;
    let verdict = changed["text"].as_str().context("no text")?;
    ensure!(verdict.starts_with("Autorizado"), "{verdict}");
    team.running.server.shutdown().await;
    Ok(())
}

fn connect_whatsapp() -> Value {
    let (key, phone_id) = FakeAway::number_keys();
    json!({
        "type": "connectWhatsapp", "token": key, "secret": SECRET,
        "phoneId": phone_id, "language": "pt",
    })
}

/// A message from a number, written now.
fn message(kind: &str, content: Value) -> Result<Value> {
    let at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut message = json!({
        "from": PHONE, "id": format!("wamid.{}", new_id()),
        "timestamp": at.to_string(), "type": kind,
    });
    message[kind] = content;
    Ok(message)
}

fn text(body: &str) -> Result<Value> {
    message("text", json!({"body": body}))
}

/// What the service posts to tell of one message.
fn notification(message: Value) -> String {
    let (_, phone_id) = FakeAway::number_keys();
    let value = json!({"metadata": {"phone_number_id": phone_id}, "messages": [message]});
    json!({"object": "whatsapp_business_account", "entry": [{"changes": [{"value": value}]}]})
        .to_string()
}

impl Running {
    /// The status of the answer to what the service posts, signed with `secret`.
    async fn notified(&self, body: &str, secret: &str) -> Result<u16> {
        let signature = signature(secret, body)?;
        let headers = [("X-Hub-Signature-256", signature.as_str())];
        let answer = self.request("POST", "/whatsapp", &headers, body).await?;
        Ok(answer.status)
    }

    /// The same, signed by the service, which is taken.
    async fn hears(&self, message: Value) -> Result<()> {
        let status = self.notified(&notification(message), SECRET).await?;
        ensure!(status == 200, "not taken: {status}");
        Ok(())
    }
}

/// A server with a number connected and the chat of the owner tied to it.
async fn whatsapp_tied() -> Result<(FakeAway, Team)> {
    let (fake, mut team) = away().await?;
    let settings = team.tab.settings(connect_whatsapp()).await?;
    let code = settings["notices"]["number"]["code"]
        .as_str()
        .context("no code")?;
    team.running.hears(text(code)?).await?;
    fake.called("messages", 1).await?;
    Ok((fake, team))
}

/// A server reached from outside, once what was asked of the number is done with.
async fn whatsapp_set_up(
    before: impl FnOnce(&FakeAway) -> Result<()>,
) -> Result<(FakeAway, Team, Value)> {
    let (fake, mut team) = away_with(published()?).await?;
    before(&fake)?;
    team.tab.settings(connect_whatsapp()).await?;
    let setup = settled(&mut team.tab).await?;
    Ok((fake, team, setup))
}

/// How the setting up of the number stands once it is no longer going on.
async fn settled(tab: &mut Tab) -> Result<Value> {
    for _ in 0..400 {
        let settings = tab.settings(json!({"type": "settings"})).await?;
        let setup = settings["notices"]["number"]["setup"].clone();
        if setup["state"] != "configuring" {
            return Ok(setup);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    bail!("it is still being set up")
}

const TEMPLATES: [&str; 2] = ["bot_request", "bot_notice"];

#[tokio::test]
async fn a_number_is_set_up_at_the_service_by_the_server_itself() -> Result<()> {
    let (fake, mut team, setup) = whatsapp_set_up(|_| Ok(())).await?;
    assert_eq!(setup, json!({"state": "ready"}));
    let app = fake.called("subscriptions", 1).await?;
    assert_eq!(app["callback_url"], "https://anarchy.example/whatsapp");
    assert_eq!(app["fields"], "messages");
    let account = fake.called("subscribed_apps", 2).await?;
    assert_eq!(account["override_callback_uri"], app["callback_url"]);
    assert_eq!(account["verify_token"], app["verify_token"]);
    assert_eq!(fake.templates(), TEMPLATES);
    let made = fake.called("message_templates", 1).await?;
    assert_eq!(made["category"], "UTILITY");
    assert_eq!(made["language"], "pt_BR");
    assert_eq!(made["components"][0]["example"]["body_text"][0][0], "Ana");

    // Asked again, nothing is made twice, and the app keeps the address it already has.
    team.tab.settings(json!({"type": "retryWhatsapp"})).await?;
    assert_eq!(settled(&mut team.tab).await?, json!({"state": "ready"}));
    assert_eq!(fake.calls("message_templates").len(), 2);
    assert_eq!(fake.calls("subscriptions").len(), 1);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn ready_messages_the_account_has_are_used_and_a_review_is_waited_for() -> Result<()> {
    let (fake, team, setup) = whatsapp_set_up(|fake| {
        for name in TEMPLATES {
            fake.keep_template(name, "pt_BR");
        }
        Ok(())
    })
    .await?;
    assert_eq!(setup, json!({"state": "ready"}));
    assert_eq!(fake.calls("message_templates"), Vec::<Value>::new());
    team.running.server.shutdown().await;

    let (fake, mut team) = away_with(published()?).await?;
    fake.review("PENDING");
    team.tab.settings(connect_whatsapp()).await?;
    fake.called("message_templates", 2).await?;
    let settings = team.tab.settings(json!({"type": "settings"})).await?;
    let state = &settings["notices"]["number"]["setup"]["state"];
    assert_eq!(state, "configuring");
    fake.review("APPROVED");
    assert_eq!(settled(&mut team.tab).await?, json!({"state": "ready"}));
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_the_service_refuses_is_said_and_asked_again() -> Result<()> {
    // A key that may only send.
    let (fake, mut team, setup) = whatsapp_set_up(|fake| {
        let scopes = ["whatsapp_business_messaging"];
        let only = json!({"data": {"app_id": "777", "scopes": scopes}});
        fake.refuse("debug_token", 200, only)
    })
    .await?;
    let missing = json!({
        "state": "failed", "problem": "permission",
        "permission": "whatsapp_business_management",
    });
    assert_eq!(setup, missing);
    assert_eq!(fake.calls("subscriptions"), Vec::<Value>::new());

    // Refused while making the messages, and then taken.
    fake.refuse("message_templates", 400, json!({"error": {"code": 100}}))?;
    team.tab.settings(json!({"type": "retryWhatsapp"})).await?;
    assert_eq!(
        settled(&mut team.tab).await?,
        json!({"state": "failed", "problem": "failed"})
    );
    team.tab.settings(json!({"type": "retryWhatsapp"})).await?;
    assert_eq!(settled(&mut team.tab).await?, json!({"state": "ready"}));
    assert_eq!(fake.templates(), TEMPLATES);

    // One the review turned down.
    fake.review("REJECTED");
    team.tab.settings(json!({"type": "retryWhatsapp"})).await?;
    assert_eq!(
        settled(&mut team.tab).await?,
        json!({"state": "failed", "problem": "rejected"})
    );
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_server_nobody_reaches_from_outside_says_so() -> Result<()> {
    let (fake, mut team) = away().await?;
    team.tab.settings(connect_whatsapp()).await?;
    let setup = settled(&mut team.tab).await?;
    assert_eq!(setup, json!({"state": "failed", "problem": "noAddress"}));
    assert_eq!(fake.calls("subscriptions"), Vec::<Value>::new());
    team.running.server.shutdown().await;
    Ok(())
}

/// What comes back from each choice under a message of WhatsApp.
fn choices(sent: &Value) -> Vec<Value> {
    let action = &sent["interactive"]["action"];
    let buttons = action["buttons"].as_array().into_iter().flatten();
    let rows = action["sections"][0]["rows"]
        .as_array()
        .into_iter()
        .flatten();
    let button = buttons.map(|one| one["reply"]["id"].clone());
    button.chain(rows.map(|one| one["id"].clone())).collect()
}

/// The `nth` message sent to the number, and its text.
async fn answer(fake: &FakeAway, nth: usize) -> Result<(Value, String)> {
    let sent = fake.called("messages", nth).await?;
    assert_eq!(sent["to"], PHONE);
    let text = sent["text"]["body"].as_str().unwrap_or_default().to_owned();
    Ok((sent, text))
}

#[tokio::test]
async fn only_what_the_service_signed_reaches_a_number() -> Result<()> {
    let (fake, mut team) = away_with(published()?).await?;
    let mut wrong = connect_whatsapp();
    wrong["token"] = "bad-key".into();
    let refused = team.tab.refused(wrong).await?;
    ensure!(!refused.contains("bad-key"), "{refused}");

    let settings = team.tab.settings(connect_whatsapp()).await?;
    let number = &settings["notices"]["number"];
    assert_eq!(number["number"], "+55 11 90000-0000");
    let shown = settings.to_string();
    ensure!(
        !shown.contains("good-key") && !shown.contains(SECRET),
        "a key came back"
    );
    let code = number["code"].as_str().context("no code")?;
    // The word the service gives back is the one the server told it by itself.
    let told = fake.called("subscribed_apps", 2).await?;
    let check = told["verify_token"].as_str().context("no word")?;

    let asked = |word: &str| {
        format!("/whatsapp?hub.mode=subscribe&hub.verify_token={word}&hub.challenge=1234")
    };
    let right = team.running.get(&asked(check), &[]).await?;
    assert_eq!((right.status, right.body.as_str()), (200, "1234"));
    let guessed = team.running.get(&asked("guess"), &[]).await?;
    assert_eq!(guessed.status, 401);

    let body = notification(text(code)?);
    assert_eq!(team.running.notified(&body, "another").await?, 401);
    let unsigned = team
        .running
        .request("POST", "/whatsapp", &[], &body)
        .await?;
    assert_eq!(unsigned.status, 401);
    // Signed, but for another number of the same account.
    let (_, phone_id) = FakeAway::number_keys();
    let elsewhere = body.replace(phone_id, "999");
    assert_eq!(team.running.notified(&elsewhere, SECRET).await?, 200);
    assert_eq!(fake.calls("messages"), Vec::<Value>::new());

    assert_eq!(team.running.notified(&body, SECRET).await?, 200);
    let (_, tied) = answer(&fake, 1).await?;
    assert_eq!(tied, "Conectado. Os avisos chegam aqui.");

    let settings = team
        .tab
        .settings(json!({"type": "disconnectWhatsapp"}))
        .await?;
    assert!(settings["notices"]["number"].is_null());
    assert_eq!(team.running.notified(&body, SECRET).await?, 401);
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_number_is_talked_with_as_a_bot_of_telegram_is() -> Result<()> {
    let (fake, team) = whatsapp_tied().await?;
    // Sent again, it is done once; written long ago, not at all.
    let body = notification(text("echo ola")?);
    for _ in 0..2 {
        assert_eq!(team.running.notified(&body, SECRET).await?, 200);
    }
    assert_eq!(answer(&fake, 2).await?.1, "Nina: ola");
    let mut old = text("echo velho")?;
    old["timestamp"] = "1000000000".into();
    team.running.hears(old).await?;

    team.running.hears(text("use bash make")?).await?;
    let (asked, _) = answer(&fake, 3).await?;
    let allow = choices(&asked).first().context("no buttons")?.clone();
    let mut press = message(
        "interactive",
        json!({"type": "button_reply", "button_reply": {"id": allow, "title": "x"}}),
    )?;
    press["context"] = json!({"id": "wamid.3"});
    team.running.hears(press.clone()).await?;
    let (_, verdict) = answer(&fake, 4).await?;
    ensure!(verdict.starts_with("Autorizado"), "{verdict}");
    answer(&fake, 5).await?;
    press["id"] = "wamid.pressed-again".into();
    team.running.hears(press).await?;
    assert_eq!(answer(&fake, 6).await?.1, "Este pedido já foi respondido");

    // What it is doing is told on the message, never by more messages.
    team.running.hears(text("nap 300")?).await?;
    let typing = fake.called("read", 1).await?;
    assert_eq!(typing["typing_indicator"]["type"], "text");
    assert_eq!(answer(&fake, 7).await?.1, "Nina: rested");
    let all = fake.calls("messages");
    ensure!(!all.iter().any(|one| one.to_string().contains("velho")));
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn files_of_a_number_come_only_from_the_hosts_of_the_service() -> Result<()> {
    let (fake, team) = whatsapp_tied().await?;
    fake.keep_file("m1", b"recibo");
    let document = json!({"id": "m1", "filename": "..\\..\\recibo.txt", "caption": "files"});
    team.running.hears(message("document", document)?).await?;
    assert_eq!(answer(&fake, 2).await?.1, "Nina: [recibo].");

    let elsewhere = json!({"id": "m2", "filename": "x.txt"});
    team.running.hears(message("document", elsewhere)?).await?;
    assert_eq!(
        answer(&fake, 3).await?.1,
        "Não foi possível receber este arquivo."
    );
    assert_eq!(fake.calls("download"), [json!("m1")]);

    let made = team.running.folders.root.path().join("project/nota.txt");
    fs::write(made, "o que foi feito")?;
    team.running.hears(text("use write nota.txt")?).await?;
    let (file, _) = answer(&fake, 5).await?;
    assert_eq!(file["document"]["filename"], "nota.txt");
    let uploaded = fake.called("media", 1).await?;
    ensure!(
        uploaded.to_string().contains("o que foi feito"),
        "{uploaded}"
    );
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn long_after_the_person_wrote_only_a_ready_message_goes() -> Result<()> {
    let (fake, team) = whatsapp_tied().await?;
    let mut team = restarted(team, |data| {
        let database = Connection::open(data.join("anarchy.db"))?;
        database.execute("UPDATE chats SET heard_at = 0", [])?;
        Ok(())
    })
    .await?;
    team.tab
        .done(create(&new_id(), &team.nina, "use bash make"))
        .await?;
    let (ready, _) = answer(&fake, 2).await?;
    assert_eq!(ready["template"]["name"], "bot_request");
    assert_eq!(ready["template"]["language"]["code"], "pt_BR");
    let filled = &ready["template"]["components"][0]["parameters"];
    assert_eq!(filled[0]["text"], "Nina");

    // Asking to see opens the chat again, and is not a message to a bot.
    team.running.hears(text("ver")?).await?;
    let (asked, _) = answer(&fake, 3).await?;
    assert!(!choices(&asked).is_empty(), "{asked}");
    assert_eq!(count(&team.running.tab().await?.workspace), 1);
    team.running.server.shutdown().await;
    Ok(())
}
