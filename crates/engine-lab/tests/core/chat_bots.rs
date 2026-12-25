//! The bot of the house in Slack and in Discord, by the same road as Telegram: against pretended
//! services, that naming a bot gets its answer where it was asked, that each message counts once,
//! and that only who may says yes.

use std::{
    collections::BTreeMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_core::{Provider, Registering, Secret};
use anarchy_store::{AgentId, ConnectorError, Engine, Language, NoticeWay, PersonId};
use anyhow::{Context, Result, bail};
use engine_lab::{FakeAway, Team};
use serde_json::{Value, json};
use tokio::time::sleep;

use super::{fake, linking::changer};

/// Where the ids of Discord start counting, in milliseconds.
const DISCORD_EPOCH: u64 = 1_420_070_400_000;
const PATIENCE: Duration = Duration::from_secs(20);

struct House {
    team: Team,
    away: FakeAway,
}

async fn house() -> Result<House> {
    let away = FakeAway::start().await?;
    let (slack, discord) = (away.slack_api(), away.discord_api());
    let team = Team::start_with(fake(), 4, |settings| {
        settings.slack_api = slack;
        settings.discord_api = discord;
    })
    .await?;
    team.agent("Nina", Engine::Claude).await?;
    Ok(House { team, away })
}

impl House {
    async fn register(&self, provider: Provider, values: &[(&str, &str)]) -> Result<()> {
        let values: BTreeMap<_, _> = values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), Secret::new((*value).to_owned())))
            .collect();
        let new = Registering {
            provider,
            values,
            house: true,
            agents: Vec::<AgentId>::new(),
            language: Language::En,
        };
        let owner = PersonId::owner();
        Ok(self.team.core.register(changer(&owner), new).await?)
    }

    /// How the bot of a way stands for the owner: the code to type, and what is wrong.
    async fn standing(&self, way: NoticeWay) -> Result<(Option<String>, Option<ConnectorError>)> {
        let browser = self
            .team
            .core
            .add_browser([9; 32], "test".to_owned())
            .await?;
        let notices = self.team.core.notices(&browser, &PersonId::owner()).await?;
        let bot = match way {
            NoticeWay::Slack => notices.slack,
            _ => notices.discord,
        };
        let bot = bot.context("no bot")?;
        Ok((bot.code, bot.error))
    }

    async fn code(&self, way: NoticeWay) -> Result<String> {
        self.standing(way).await?.0.context("no code")
    }

    /// The message the `nth` call of a method sent.
    async fn sent(&self, method: &str, nth: usize) -> Result<Value> {
        self.away.called(method, nth).await
    }

    /// Waits for a message of Slack that says this.
    async fn told(&self, text: &str) -> Result<Value> {
        for nth in 1.. {
            let message = self.sent("chat.postMessage", nth).await?;
            if says(&message, text) {
                return Ok(message);
            }
        }
        bail!("there are no more messages")
    }

    /// Both bots of Slack connected, and the chat of the owner tied.
    async fn slack() -> Result<Self> {
        let house = house().await?;
        let (bot, app) = FakeAway::slack_tokens();
        house
            .register(Provider::SlackChat, &[("botToken", bot), ("appToken", app)])
            .await?;
        let code = house.code(NoticeWay::Slack).await?;
        house.away.on_slack("events_api", &direct("Ev0", &code)?);
        house.sent("chat.postMessage", 1).await?;
        Ok(house)
    }

    /// The bot of Discord connected, and the chat of the owner tied.
    async fn discord() -> Result<Self> {
        let house = house().await?;
        let token = FakeAway::discord_token();
        house
            .register(Provider::Discord, &[("botToken", token)])
            .await?;
        let code = house.code(NoticeWay::Discord).await?;
        house
            .away
            .on_discord("MESSAGE_CREATE", &to_discord(1, None, "1", &code)?);
        house.sent("discord.messages", 1).await?;
        Ok(house)
    }

    /// How many conversations there are.
    async fn conversations(&self) -> Result<usize> {
        let found = self
            .team
            .core
            .conversations(self.team.project_id.clone(), None);
        Ok(found.await?.len())
    }
}

fn seconds_ago(seconds: u64) -> Result<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    Ok(now.as_secs() - seconds)
}

/// The time of a message of Slack, which also names it.
fn stamp(seconds: u64, number: u32) -> Result<String> {
    Ok(format!("{}.{number:06}", seconds_ago(seconds)?))
}

/// What a person wrote to the bot in its own chat.
fn direct(event: &str, text: &str) -> Result<Value> {
    Ok(json!({"event_id": event, "event": {
        "type": "message", "channel_type": "im", "user": "U1", "channel": "D1",
        "ts": stamp(0, 1)?, "text": text,
    }}))
}

/// A mention of the bot in a channel, in a thread when `thread` names one.
fn mention(event: &str, user: &str, ts: &str, thread: Option<&str>, text: &str) -> Value {
    let mut said = json!({"type": "app_mention", "user": user, "channel": "C1", "ts": ts,
        "text": format!("<@U0> {text}")});
    if let Some(thread) = thread {
        said["thread_ts"] = thread.into();
    }
    json!({"event_id": event, "event": said})
}

/// A button pressed under a message of a thread.
fn pressed(trigger: &str, user: &str, thread: &str, data: &Value) -> Value {
    json!({"type": "block_actions", "trigger_id": trigger, "user": {"id": user},
        "channel": {"id": "C1"}, "message": {"ts": "1.000009", "thread_ts": thread},
        "actions": [{"value": data}]})
}

/// What comes back from the first button under a message of Slack.
fn first_button(message: &Value) -> Result<Value> {
    let blocks = message["blocks"].as_array().context("no buttons")?;
    let keys = blocks.last().context("no buttons")?;
    Ok(keys["elements"][0]["value"].clone())
}

/// A message of Discord, made `number` thousandths after now: in a server when `guild` names
/// one, where it mentions the bot.
fn to_discord(number: u64, guild: Option<&str>, user: &str, text: &str) -> Result<Value> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    let made = u64::try_from(now.as_millis())? - DISCORD_EPOCH;
    let mut message = json!({
        "id": ((made << 22) + number).to_string(), "type": 0,
        "channel_id": if guild.is_some() { "40" } else { "30" },
        "author": {"id": user}, "content": text, "mentions": [],
    });
    if let Some(guild) = guild {
        message["guild_id"] = guild.into();
        message["content"] = format!("<@500> {text}").into();
        message["mentions"] = json!([{"id": "500"}]);
    }
    Ok(message)
}

fn says(message: &Value, text: &str) -> bool {
    message.to_string().contains(text)
}

#[tokio::test]
async fn a_bot_named_in_slack_answers_in_the_thread_and_each_message_counts_once() -> Result<()> {
    let house = House::slack().await?;
    house.team.agent("Ivo", Engine::Claude).await?;
    let first = stamp(30, 2)?;
    let asked = mention("Ev1", "U1", &first, None, "Ivo, oi");

    house.away.on_slack("events_api", &asked);
    let answer = house.sent("chat.postMessage", 2).await?;
    assert_eq!(answer["channel"], "C1");
    assert_eq!(answer["thread_ts"], first.as_str());
    assert!(says(&answer, "Ivo: ok"), "{answer}");

    // Said again by the service, it is not done again; and a stranger is nobody.
    house.away.on_slack("events_api", &asked);
    let stranger = mention("Ev2", "U9", &stamp(20, 3)?, Some(&first), "oi");
    house.away.on_slack("events_api", &stranger);
    // One older than a day is not done; one that arrives after a newer one is.
    let old = mention("Ev3", "U1", &stamp(3 * 86_400, 4)?, Some(&first), "velho");
    house.away.on_slack("events_api", &old);
    let late = mention("Ev4", "U1", &stamp(600, 5)?, Some(&first), "atrasado");
    house.away.on_slack("events_api", &late);

    let second = house.sent("chat.postMessage", 3).await?;
    assert_eq!(second["thread_ts"], first.as_str());
    assert!(says(&second, "ok"), "{second}");
    assert_eq!(house.conversations().await?, 1);
    assert_eq!(house.away.calls("chat.postMessage").len(), 3);
    // Every envelope is taken as it arrives, whatever is done with it.
    house.sent("slack.ack", 6).await?;
    Ok(())
}

#[tokio::test]
async fn only_who_may_says_yes_to_what_is_asked_in_a_thread() -> Result<()> {
    let house = House::slack().await?;
    let thread = stamp(10, 2)?;
    let asked = mention("Ev1", "U1", &thread, None, "use bash make");
    house.away.on_slack("events_api", &asked);
    let request = house.sent("chat.postMessage", 2).await?;
    assert_eq!(request["thread_ts"], thread.as_str());
    let yes = first_button(&request)?;

    let of_a_stranger = pressed("T1", "U9", &thread, &yes);
    house.away.on_slack("interactive", &of_a_stranger);
    // Asked for in the chat of the owner, to know the press before it was looked at.
    house.away.on_slack("events_api", &direct("Ev2", "/lista")?);
    house.told("nothing left").await?;
    assert_eq!(house.away.calls("chat.update"), Vec::<Value>::new());

    let of_the_owner = pressed("T2", "U1", &thread, &yes);
    house.away.on_slack("interactive", &of_the_owner);
    house.sent("chat.update", 1).await?;
    Ok(())
}

#[tokio::test]
async fn a_limit_of_slack_is_waited_for_and_a_token_taken_back_is_said() -> Result<()> {
    let house = House::slack().await?;
    let limited = json!({"ok": false, "error": "ratelimited"});
    house.away.refuse("chat.postMessage", 429, limited)?;
    let asked = mention("Ev1", "U1", &stamp(10, 2)?, None, "oi");

    house.away.on_slack("events_api", &asked);
    let refused = house.sent("chat.postMessage", 2).await?;
    assert_eq!(house.sent("chat.postMessage", 3).await?, refused);

    // The line is opened again, and the token of the app is no longer taken.
    let gone = json!({"ok": false, "error": "invalid_auth"});
    for _ in 0..4 {
        house
            .away
            .refuse("apps.connections.open", 200, gone.clone())?;
    }
    house.away.slack_reopens();
    let told = async {
        loop {
            let (_, error) = house.standing(NoticeWay::Slack).await?;
            if error == Some(ConnectorError::Refused) {
                return anyhow::Ok(());
            }
            sleep(Duration::from_millis(20)).await;
        }
    };
    let Ok(told) = tokio::time::timeout(PATIENCE, told).await else {
        bail!("nothing was said of the token");
    };
    told
}

#[tokio::test]
async fn a_bot_of_discord_answers_in_a_thread_and_only_who_may_presses() -> Result<()> {
    let house = House::discord().await?;
    let asked = to_discord(2, Some("9"), "1", "use bash make")?;

    house.away.on_discord("MESSAGE_CREATE", &asked);
    house.away.on_discord("MESSAGE_CREATE", &asked);
    house.sent("discord.threads", 1).await?;
    let request = house.sent("discord.messages", 2).await?;
    let thread = request["path"].as_str().context("no path")?.to_owned();
    let thread = thread.split('/').nth(1).context("no channel")?;
    let yes = request["body"]["components"][0]["components"][0]["custom_id"].clone();
    let made = json!({"id": "77"});

    let press = |number: &str, user: &str| {
        json!({"type": 3, "id": number, "token": "tk", "guild_id": "9",
            "channel_id": thread, "message": made, "member": {"user": {"id": user}},
            "data": {"custom_id": yes}})
    };
    house
        .away
        .on_discord("INTERACTION_CREATE", &press("81", "2"));
    // A message of a stranger is nobody's too.
    let stranger = to_discord(3, Some("9"), "2", "oi")?;
    house.away.on_discord("MESSAGE_CREATE", &stranger);
    house
        .away
        .on_discord("INTERACTION_CREATE", &press("82", "1"));
    house.sent("discord.callback", 1).await?;
    let callbacks = house.away.calls("discord.callback");
    assert!(
        callbacks.iter().all(|call| says(call, "interactions/82/")),
        "{callbacks:?}"
    );
    assert_eq!(house.conversations().await?, 1);
    assert_eq!(house.away.calls("discord.threads").len(), 1);
    Ok(())
}
