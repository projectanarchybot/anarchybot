//! Changing the program by talking to the main bot.

use anarchy_core::{Look, Request, Secret};
use anarchy_store::{
    Adjustment, Answer, Arrangeable, Arrangement, BrowserId, Engine, Manner, Move, SecretId,
    StepKind, When,
};
use anyhow::Context;
use engine_lab::FakeMcp;
use serde_json::{Value, json};

use super::{
    assistant::started,
    connectors::connect,
    conversations::attach,
    items::tool,
    routines::{kept, plan, save},
    *,
};

/// The main bot of the owner, and the conversation where it greeted.
struct Assistant {
    team: Team,
    lia: AgentId,
    id: ConversationId,
}

/// The same before anything was said to it, to set up what its tools depend on.
async fn unmet() -> Result<Assistant> {
    let (team, new) = started().await?;
    Ok(Assistant {
        team,
        lia: new.bot.agent_id,
        id: new.conversation_id,
    })
}

async fn assistant() -> Result<Assistant> {
    let at = unmet().await?;
    // The first turn reads the greeting too. After it, a message is read by itself, which is
    // what the imitated engine takes a command from.
    at.say("oi").await?;
    Ok(at)
}

fn change(what: &str, to: &str) -> String {
    tool("settings_change", &json!({"what": what, "to": to}))
}

fn change_of(what: &str, to: &str, which: &str) -> String {
    let input = json!({"what": what, "to": to, "which": which});
    tool("settings_change", &input)
}

impl Assistant {
    async fn say(&self, text: &str) -> Result<String> {
        send_and_wait(&self.team, &self.id, &self.lia, text).await?;
        last_text(&self.team, &self.id).await
    }

    /// Says something, answers the request it makes and waits for the end.
    async fn say_and_answer(&self, text: &str, answer: Answer) -> Result<Approval> {
        let mut events = self.team.core.watch();
        self.team.send(&self.id, text).await?;
        let asked = asked_of_person(&mut events).await?;
        self.team.core.answer(asked.id.clone(), answer).await?;
        until_done(&mut events, &self.id, &self.lia).await?;
        Ok(asked)
    }

    /// Says something that has to ask, and refuses it.
    async fn asks(&self, text: &str) -> Result<Approval> {
        let mut events = self.team.core.watch();
        self.team.send(&self.id, text).await?;
        let mut asked = asked_of_person(&mut events).await?;
        // What reads from outside may wait for a yes of its own, before the change does.
        while asked.kind != StepKind::Adjust {
            self.team.core.answer(asked.id, Answer::Once).await?;
            asked = asked_of_person(&mut events).await?;
        }
        self.team
            .core
            .answer(asked.id.clone(), Answer::Refuse)
            .await?;
        until_done(&mut events, &self.id, &self.lia).await?;
        Ok(asked)
    }

    async fn rows(&self) -> Result<Vec<Adjustment>> {
        let messages = messages(&self.team, &self.id).await?;
        Ok(messages
            .into_iter()
            .flat_map(|one| one.adjustments)
            .collect())
    }

    async fn last_row(&self) -> Result<Adjustment> {
        self.rows().await?.pop().context("no row")
    }

    async fn advanced(&self) -> Result<bool> {
        Ok(self.team.core.modes().await?.iter().any(|one| one.advanced))
    }

    async fn manner(&self) -> Result<Manner> {
        Ok(self.team.core.persona(PersonId::owner()).await?.manner)
    }
}

#[tokio::test]
async fn what_is_the_persons_is_done_at_once_and_undone_by_one_touch() -> Result<()> {
    let at = assistant().await?;

    let said = at.say(&change("mode", "complete")).await?;

    assert!(said.starts_with("ok: Done"), "{said}");
    assert!(at.advanced().await?);
    let row = at.last_row().await?;
    assert_eq!(
        (
            row.setting.as_str(),
            row.before.as_deref(),
            row.after.as_deref()
        ),
        ("mode", Some("simple"), Some("complete"))
    );
    let owner = PersonId::owner();
    let core = &at.team.core;
    assert_eq!(
        core.undo_adjustment(owner.clone(), row.id.clone()).await?,
        None
    );
    assert!(!at.advanced().await?);
    assert!(at.last_row().await?.undone);
    assert_eq!(core.undo_adjustment(owner, row.id).await?, None);
    Ok(())
}

#[tokio::test]
async fn what_somebody_changed_since_is_not_written_over() -> Result<()> {
    let at = assistant().await?;
    at.say(&change("manner", "formal")).await?;
    let row = at.last_row().await?;
    let owner = PersonId::owner();
    let mut persona = at.team.core.persona(owner.clone()).await?;
    persona.manner = Manner::Direct;
    at.team.core.set_persona(owner.clone(), persona).await?;

    let now_is = at.team.core.undo_adjustment(owner, row.id).await?;

    assert_eq!(now_is.as_deref(), Some("direct"));
    assert_eq!(at.manner().await?, Manner::Direct);
    assert!(!at.last_row().await?.undone);
    Ok(())
}

#[tokio::test]
async fn pausing_is_at_once_turning_on_is_shown_and_what_is_removed_comes_back() -> Result<()> {
    let at = assistant().await?;
    let daily = When::Clock {
        days: vec![1, 2, 3],
        at: "08:00".to_owned(),
        month_day: None,
        month: None,
    };
    let routine = plan(&at.lia, "echo aviso", daily);
    save(&at.team, &routine).await?;

    at.say(&change_of("routine", "off", "8h")).await?;
    assert!(!kept(&at.team).await?.plan.on);

    let asked = at
        .say_and_answer(&change_of("routine", "on", "Avisos"), Answer::Once)
        .await?;
    let shown = asked.change.context("nothing shown")?;
    assert_eq!(
        (
            shown.name.as_deref(),
            shown.before.as_str(),
            shown.after.as_str()
        ),
        (Some("Avisos"), "off", "on")
    );
    assert!(kept(&at.team).await?.plan.on);

    at.asks(&change_of("routine_time", "9h", "Avisos")).await?;
    at.say_and_answer(&change_of("routine", "removed", "Avisos"), Answer::Once)
        .await?;
    let project = at.team.project_id.clone();
    assert!(
        at.team
            .core
            .routines(project, Some(PersonId::owner()))
            .await?
            .is_empty()
    );

    let row = at.last_row().await?;
    at.team
        .core
        .undo_adjustment(PersonId::owner(), row.id)
        .await?;
    let back = kept(&at.team).await?.plan;
    assert_eq!(back.id, routine.id);
    assert_eq!(back.when, routine.when);
    Ok(())
}

#[tokio::test]
async fn what_is_only_the_persons_to_do_opens_the_place_and_changes_nothing() -> Result<()> {
    let at = assistant().await?;

    let said = at.say(&change("mail_account", "outra senha")).await?;

    assert!(said.contains("Nothing was changed"), "{said}");
    let row = at.last_row().await?;
    assert_eq!(
        (row.setting.as_str(), row.before, row.after),
        ("mail_account", None, None)
    );

    let examples = json!({"words": "o que posso mudar", "examples": true});
    at.say(&tool("settings_find", &examples)).await?;
    assert_eq!(at.last_row().await?.setting, "examples");
    Ok(())
}

#[tokio::test]
async fn nothing_changes_at_once_after_the_turn_read_something_from_outside() -> Result<()> {
    let at = assistant().await?;
    for first in [
        "tool mail_find {}",
        // One shared with others is found the same way.
        "tool calendar_find {}",
        r#"tool search_memory {"query":"aniversário"}"#,
        "use read notes.txt",
        "use fetch https://example.com/",
    ] {
        let text = format!("all {first} && {}", change("mode", "complete"));
        let asked = at.asks(&text).await.with_context(|| first.to_owned())?;
        assert_eq!(asked.change.context("nothing shown")?.after, "complete");
    }
    assert!(!at.advanced().await?);
    assert!(at.rows().await?.is_empty());

    // The next message of the person starts clean.
    at.say(&change("mode", "complete")).await?;
    assert!(at.advanced().await?);
    Ok(())
}

/// What an agent has besides what every agent has, each way of which reads from outside.
#[derive(Debug, Clone, Copy)]
enum Given {
    Teammate,
    Connector,
    Secret,
    File,
}

#[tokio::test]
async fn nothing_changes_at_once_after_what_was_given_to_the_bot_was_read() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let request = json!({
        "method": "POST",
        "url": mcp.address("echo"),
        "headers": {"authorization": "Bearer {{secret:Token}}"},
    });
    for given in [
        Given::Teammate,
        Given::Connector,
        Given::Secret,
        Given::File,
    ] {
        let at = unmet().await?;
        let core = &at.team.core;
        let first = match given {
            Given::Teammate => {
                at.team.agent("Ivo", Engine::Claude).await?;
                let task = json!({"name": "Ivo", "task": "echo oi"});
                Some(tool("ask_teammate", &task))
            }
            Given::Connector => {
                let crm = connect(&at.team, &mcp, "json", "Crm").await?;
                let agents = core.agents().await?;
                let lia = agents.into_iter().find(|one| one.id == at.lia);
                let mut profile = lia.context("no bot")?.profile;
                profile.tools.connectors = vec![crm];
                core.update_agent(at.lia.clone(), profile).await?;
                Some(r#"tool crm_say {"text":"oi"}"#.to_owned())
            }
            Given::Secret => {
                let value = Some(Secret::new("v4lue".to_owned()));
                let granted = vec![at.lia.clone()];
                core.put_secret(SecretId::random(), "Token", value, granted)
                    .await?;
                Some(format!("tool web_request_with_secret {request}"))
            }
            Given::File => None,
        };
        at.say("oi").await?;
        let change = change("mode", "complete");
        let text = match first {
            Some(first) => format!("all {first} && {change}"),
            None => {
                attach(&at.team, &at.id).await?;
                change
            }
        };

        let asked = at.asks(&text).await.with_context(|| format!("{given:?}"))?;

        assert_eq!(asked.change.context("nothing shown")?.after, "complete");
        assert!(!at.advanced().await?, "{given:?}");
    }
    Ok(())
}

#[tokio::test]
async fn nothing_changes_at_once_when_no_message_of_a_person_asked() -> Result<()> {
    let at = assistant().await?;
    let routine = plan(&at.lia, &change("mode", "complete"), When::Call);
    save(&at.team, &routine).await?;
    let mut events = at.team.core.watch();

    at.team
        .core
        .run_routine(routine.id, PersonId::owner())
        .await?;

    let asked = asked_of_person(&mut events).await?;
    assert_eq!(asked.kind, StepKind::Adjust);
    assert!(!at.advanced().await?);
    Ok(())
}

#[tokio::test]
async fn a_bot_that_only_reads_changes_nothing() -> Result<()> {
    let at = assistant().await?;
    let agents = at.team.core.agents().await?;
    let mut profile = agents
        .into_iter()
        .find(|one| one.id == at.lia)
        .context("no bot")?
        .profile;
    profile.autonomy = Autonomy::Read;
    at.team.core.update_agent(at.lia.clone(), profile).await?;
    let routine = plan(&at.lia, "echo aviso", When::Call);
    save(&at.team, &routine).await?;

    let said = at.say(&change_of("routine", "removed", "Avisos")).await?;

    assert!(said.starts_with("error:"), "{said}");
    kept(&at.team).await?;
    Ok(())
}

#[tokio::test]
async fn who_asked_changes_only_what_their_role_reaches() -> Result<()> {
    let at = assistant().await?;
    let bia = joined(&at.team, "Bia").await?;
    // The owner first: after another person spoke, what the owner says is read with all that was
    // said meanwhile, where the imitated engine takes no command from.
    at.say(&change("manner", "formal")).await?;
    let row = at.last_row().await?;
    let mut events = at.team.core.watch();

    let asked = Request {
        by: Some(bia.clone()),
        ..request(&change("manner", "direct"))
    };
    at.team.core.send(at.id.clone(), asked).await?;
    until_done(&mut events, &at.id, &at.lia).await?;

    let said = last_text(&at.team, &at.id).await?;
    assert!(said.contains("role"), "{said}");
    assert_eq!(at.manner().await?, Manner::Formal);

    // Nor undoes what is of someone else.
    assert!(at.team.core.undo_adjustment(bia, row.id).await.is_err());
    Ok(())
}

pub(super) fn look(theme: &str) -> Look {
    Look {
        theme: theme.to_owned(),
        language: "pt".to_owned(),
        letters: "normal".to_owned(),
        menu: vec![
            "conversas".to_owned(),
            "quadro".to_owned(),
            "agenda".to_owned(),
        ],
    }
}

#[tokio::test]
async fn what_is_of_the_device_changes_only_where_it_was_asked() -> Result<()> {
    let at = assistant().await?;
    let core = &at.team.core;
    let (here, there) = (BrowserId::random(), BrowserId::random());
    core.device(PersonId::owner(), here.clone(), 1, look("light"));
    core.device(PersonId::owner(), there, 2, look("system"));

    core.spoke_from(at.id.clone(), Some(here.clone()));
    let mut events = core.watch();
    at.team.send(&at.id, &change("theme", "dark")).await?;
    let told = events_until(&mut events, |event| {
        matches!(event, Event::Appearance { .. })
    })
    .await?;

    let worn = Event::Appearance {
        browser: here.clone(),
        setting: "theme",
        value: "dark".to_owned(),
    };
    assert_eq!(told.last(), Some(&worn));
    until_done(&mut events, &at.id, &at.lia).await?;
    assert_eq!(at.last_row().await?.before.as_deref(), Some("light"));

    // Said from the chat, or with the app closed, there is no device to change.
    core.spoke_from(at.id.clone(), None);
    let said = at.say(&change("theme", "light")).await?;
    assert!(said.contains("app open"), "{said}");
    core.spoke_from(at.id.clone(), Some(here.clone()));
    core.device_left(&here, 1);
    let said = at.say(&change("letters", "large")).await?;
    assert!(said.contains("app open"), "{said}");
    Ok(())
}

#[tokio::test]
async fn what_is_asked_about_is_found_with_how_it_is() -> Result<()> {
    let at = assistant().await?;

    let input: Value = json!({"words": "silêncio avisos"});
    let said = at.say(&tool("settings_find", &input)).await?;

    assert!(said.contains("quiet") && said.contains("now off"), "{said}");
    assert!(said.contains("push.answers: on"), "{said}");
    Ok(())
}

#[tokio::test]
async fn quiet_hours_are_set_and_given_back() -> Result<()> {
    let at = assistant().await?;
    let owner = PersonId::owner();

    at.say(&change("quiet", "22h-7h")).await?;

    let quiet = at
        .team
        .core
        .quiet(owner.clone())
        .await?
        .context("not set")?;
    assert_eq!((quiet.from.as_str(), quiet.to.as_str()), ("22:00", "07:00"));
    assert_eq!(quiet.days.len(), 7);
    let row = at.last_row().await?;
    assert_eq!(row.after.as_deref(), Some("22:00-07:00"));
    at.team.core.undo_adjustment(owner.clone(), row.id).await?;
    assert_eq!(at.team.core.quiet(owner).await?, None);
    Ok(())
}

/// The assistant, and Nina, Tobias and Ivo, made in this order.
async fn with_bots() -> Result<(Assistant, [AgentId; 3])> {
    let at = assistant().await?;
    let mut bots = Vec::new();
    for name in ["Nina", "Tobias", "Ivo"] {
        bots.push(at.team.agent(name, Engine::Claude).await?);
        // Two made in the same millisecond would stand in the order of their ids.
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    }
    let bots = bots.try_into().map_err(|_| anyhow::anyhow!("not three"))?;
    Ok((at, bots))
}

impl Assistant {
    async fn arranged(&self, person: PersonId) -> Result<Arrangement> {
        let mut told = Arrangement::default();
        let keep = |order: &Arrangement| told.clone_from(order);
        self.team.core.arrangement(person, keep).await?;
        Ok(told)
    }

    /// The bots the owner put in order, the pinned marked.
    async fn bots(&self, of: &[AgentId; 3]) -> Result<Vec<String>> {
        let names = ["Nina", "Tobias", "Ivo"];
        let order = self.arranged(PersonId::owner()).await?.bots;
        Ok(order
            .into_iter()
            .filter_map(|one| {
                let at = of.iter().position(|id| id.as_str() == one.id)?;
                let mark = if one.pinned { "*" } else { "" };
                Some(format!("{}{mark}", names[at]))
            })
            .collect())
    }
}

#[tokio::test]
async fn a_bot_is_pinned_by_asking_and_goes_back_when_undone() -> Result<()> {
    let (at, bots) = with_bots().await?;

    let said = at.say(&change_of("pin", "on", "tobias")).await?;

    assert!(said.starts_with("ok: Done"), "{said}");
    assert_eq!(at.bots(&bots).await?, ["Tobias*", "Nina", "Ivo"]);
    let row = at.last_row().await?;
    assert_eq!(
        (
            row.name.as_deref(),
            row.before.as_deref(),
            row.after.as_deref()
        ),
        (Some("Tobias"), Some("off:3"), Some("on:2"))
    );
    let again = at.say(&change_of("pin", "on", "Tobias")).await?;
    assert!(again.contains("already"), "{again}");

    let owner = PersonId::owner();
    assert_eq!(at.team.core.undo_adjustment(owner, row.id).await?, None);
    assert_eq!(at.bots(&bots).await?, ["Nina", "Tobias", "Ivo"]);
    Ok(())
}

#[tokio::test]
async fn the_main_bot_is_never_moved_and_a_name_nobody_has_is_refused() -> Result<()> {
    let (at, _) = with_bots().await?;
    let main = at.team.core.agents().await?;
    let main = main.iter().find(|one| one.id == at.lia).context("no bot")?;

    for name in [main.profile.name.as_str(), "Ninguém"] {
        let said = at.say(&change_of("pin", "on", name)).await?;
        assert!(said.starts_with("error:"), "{said}");
    }
    assert!(at.arranged(PersonId::owner()).await?.bots.is_empty());
    Ok(())
}

#[tokio::test]
async fn an_app_moves_in_the_menu_the_screen_shows_and_a_bot_moves_from_anywhere() -> Result<()> {
    let (at, bots) = with_bots().await?;
    let core = &at.team.core;
    let here = BrowserId::random();
    core.device(PersonId::owner(), here.clone(), 1, look("light"));

    // Said from the chat, with no menu kept, there is none to move in.
    let said = at
        .say(&change_of("place", "before Quadro", "Agenda"))
        .await?;
    assert!(said.starts_with("error:"), "{said}");
    let said = at.say(&change_of("place", "before Nina", "Ivo")).await?;
    assert!(said.starts_with("ok: Done"), "{said}");
    assert_eq!(at.bots(&bots).await?, ["Ivo", "Nina", "Tobias"]);

    core.spoke_from(at.id.clone(), Some(here));
    let mut events = core.watch();
    let ask = change_of("place", "before Quadro", "Agenda");
    at.team.send(&at.id, &ask).await?;
    until_done(&mut events, &at.id, &at.lia).await?;

    let owner = PersonId::owner();
    let apps = at.arranged(owner.clone()).await?.apps;
    assert_eq!(apps, ["conversas", "agenda", "quadro"]);
    let row = at.last_row().await?;
    assert_eq!(row.name.as_deref(), Some("app:agenda"));
    core.undo_adjustment(owner.clone(), row.id).await?;
    let apps = at.arranged(owner).await?.apps;
    assert_eq!(apps, ["conversas", "quadro", "agenda"]);
    Ok(())
}

#[tokio::test]
async fn each_person_has_an_order_of_their_own() -> Result<()> {
    let (at, [nina, _, _]) = with_bots().await?;
    let bia = joined(&at.team, "Bia").await?;
    let pin = |id: &str| Move {
        kind: Arrangeable::Bot,
        id: id.to_owned(),
        pinned: true,
        before: None,
    };

    at.team
        .core
        .arrange(bia.clone(), pin(nina.as_str()))
        .await?;
    // What is not there refuses nothing and is kept nowhere.
    at.team.core.arrange(bia.clone(), pin("nada")).await?;

    let theirs = at.arranged(bia).await?.bots;
    assert!(theirs[0].pinned && theirs[0].id == nina.as_str());
    assert!(theirs.iter().all(|one| one.id != "nada"));
    assert!(at.arranged(PersonId::owner()).await?.bots.is_empty());
    Ok(())
}
