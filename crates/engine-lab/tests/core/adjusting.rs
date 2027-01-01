//! Changing the program by talking to the main bot.

use anarchy_core::{Look, Request, Secret, Settings};
use anarchy_store::{
    Adjustment, Answer, Arrangeable, Arrangement, BrowserId, Engine, ItemFilter, Manner, Move,
    RoutinePlan, SecretId, StepKind, When,
};
use anyhow::Context;
use engine_lab::FakeMcp;
use serde_json::{Value, json};

use super::{
    assistant::started,
    connectors::connect,
    conversations::attach,
    items::tool,
    models::using,
    routines::{kept, plan, save},
    *,
};

/// The main bot of the owner, and the conversation where it greeted.
pub(super) struct Assistant {
    pub(super) team: Team,
    pub(super) lia: AgentId,
    pub(super) id: ConversationId,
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

pub(super) async fn assistant() -> Result<Assistant> {
    greeted(unmet().await?).await
}

/// [`assistant`] on a server with other settings.
pub(super) async fn assistant_with(adjust: impl FnOnce(&mut Settings)) -> Result<Assistant> {
    let mut at = unmet().await?;
    at.team = at.team.restart_with(adjust).await?;
    greeted(at).await
}

async fn greeted(at: Assistant) -> Result<Assistant> {
    // The first turn reads the greeting too. After it, a message is read by itself, which is
    // what the imitated engine takes a command from.
    at.say("oi").await?;
    Ok(at)
}

pub(super) fn change(what: &str, to: &str) -> String {
    tool("settings_change", &json!({"what": what, "to": to}))
}

pub(super) fn change_of(what: &str, to: &str, which: &str) -> String {
    let input = json!({"what": what, "to": to, "which": which});
    tool("settings_change", &input)
}

/// Has a routine say it, with no person there, and gives what is told from then on.
pub(super) async fn run_as_routine(at: &Assistant, text: &str) -> Result<Receiver<Event>> {
    let routine = plan(&at.lia, text, When::Call);
    save(&at.team, &routine).await?;
    let events = at.team.core.watch();
    at.team
        .core
        .run_routine(routine.id, PersonId::owner())
        .await?;
    Ok(events)
}

impl Assistant {
    pub(super) async fn say(&self, text: &str) -> Result<String> {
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

    pub(super) async fn rows(&self) -> Result<Vec<Adjustment>> {
        let messages = messages(&self.team, &self.id).await?;
        Ok(messages
            .into_iter()
            .flat_map(|one| one.adjustments)
            .collect())
    }

    pub(super) async fn last_row(&self) -> Result<Adjustment> {
        self.rows().await?.pop().context("no row")
    }

    async fn advanced(&self) -> Result<bool> {
        Ok(self.team.core.modes().await?.iter().any(|one| one.advanced))
    }

    async fn manner(&self) -> Result<Manner> {
        Ok(self.team.core.persona(PersonId::owner()).await?.manner)
    }
}

/// Saves a routine of hers that runs at eight on these days.
async fn at_eight(at: &Assistant, days: Vec<u8>) -> Result<RoutinePlan> {
    let daily = When::Clock {
        days,
        at: "08:00".to_owned(),
        month_day: None,
        month: None,
        also: Vec::new(),
    };
    let routine = plan(&at.lia, "echo aviso", daily);
    save(&at.team, &routine).await?;
    Ok(routine)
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
    let routine = at_eight(&at, vec![1, 2, 3]).await?;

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
    let mut events = run_as_routine(&at, &change("mode", "complete")).await?;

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

/// The main bot with a second bot that runs on Codex.
async fn with_rui() -> Result<(Assistant, AgentId)> {
    let at = assistant().await?;
    let rui = at.team.agent("Rui", Engine::Codex).await?;
    Ok((at, rui))
}

impl Assistant {
    /// Sends what was typed on the screen, which is where a sure form is understood.
    async fn typed(&self, text: &str) -> Result<()> {
        let core = &self.team.core;
        Ok(core.send_typed(self.id.clone(), request(text)).await?)
    }

    async fn entries(&self) -> Result<Vec<String>> {
        let filter = ItemFilter {
            kind: Some("entry".to_owned()),
            limit: 50,
            ..ItemFilter::default()
        };
        let owner = Some(PersonId::owner());
        let items = self.team.core.items(owner, filter, 0).await?;
        Ok(items
            .into_iter()
            .filter(|one| one.done_at.is_none())
            .map(|one| one.title)
            .collect())
    }

    async fn model_of(&self, bot: &AgentId) -> Result<Engine> {
        let agents = self.team.core.agents().await?;
        let found = agents.into_iter().find(|one| one.id == *bot);
        Ok(found.context("no bot")?.profile.engine)
    }

    async fn spending(&self) -> Result<Option<f64>> {
        // Of the whole installation, not the part of one person.
        Ok(self.team.core.spending(None).await?.limit_usd)
    }
}

#[tokio::test]
async fn a_model_and_how_hard_it_thinks_are_asked_by_talking() -> Result<()> {
    let at = assistant().await?;
    let nina = at.team.agent("Nina", Engine::Claude).await?;
    let says = json!({
        "models": [{"value": "sonnet", "displayName": "Sonnet 5.6", "supportsEffort": true,
            "supportedEffortLevels": ["low", "medium", "high"]}],
        "applied": {"sonnet": {"effort": "medium"}},
    });
    using(&at.team, Engine::Claude, "One", &says).await?;
    // Another account has no session of the conversation: this turn reads it whole.
    at.say("oi").await?;
    let asked = several(&[
        json!({"what": "bot_model", "to": "Sonnet 5.6", "which": "Nina"}),
        json!({"what": "bot_effort", "to": "max", "which": "Nina"}),
    ]);

    at.say_and_answer(&asked, Answer::Once).await?;

    // The model takes no level above high, and the bot is told to say so.
    let said = last_text(&at.team, &at.id).await?;
    assert!(
        said.contains("does not take the level max: it is high"),
        "{said}"
    );
    let agents = at.team.core.agents().await?;
    let found = agents.into_iter().find(|one| one.id == nina);
    let profile = found.context("no bot")?.profile;
    assert_eq!(profile.model, "sonnet");
    assert_eq!(profile.effort.as_deref(), Some("high"));
    Ok(())
}

fn several(changes: &[Value]) -> String {
    let (first, rest) = changes
        .split_first()
        .map_or((json!({}), &[][..]), |(one, rest)| (one.clone(), rest));
    let mut input = first;
    input["also"] = json!(rest);
    input["title"] = json!("Modo férias");
    tool("settings_change", &input)
}

#[tokio::test]
async fn a_sure_form_is_done_without_a_bot_and_undone_by_one_touch() -> Result<()> {
    let at = assistant().await?;

    at.typed("põe leite na lista").await?;

    assert_eq!(
        last_text(&at.team, &at.id).await?,
        "Anotado: leite está na lista Compras."
    );
    assert_eq!(at.entries().await?, ["leite"]);
    let row = at.last_row().await?;
    assert_eq!(
        (row.setting.as_str(), row.name.as_deref()),
        ("listed", Some("leite"))
    );

    at.typed("risca o leite").await?;
    assert_eq!(at.entries().await?, Vec::<String>::new());
    let ticked = at.last_row().await?;
    let owner = PersonId::owner();
    let core = &at.team.core;
    assert_eq!(core.undo_adjustment(owner.clone(), ticked.id).await?, None);
    assert_eq!(at.entries().await?, ["leite"]);

    // It was changed since, so the adding is not taken back over that.
    assert!(core.undo_adjustment(owner, row.id).await?.is_some());
    assert_eq!(at.entries().await?, ["leite"]);
    Ok(())
}

#[tokio::test]
async fn what_looks_like_a_form_goes_to_the_bot_and_so_does_everything_with_it_off() -> Result<()> {
    let at = assistant().await?;
    let mut events = at.team.core.watch();

    at.typed("põe leite na lista se não tiver").await?;

    until_done(&mut events, &at.id, &at.lia).await?;
    assert_eq!(at.entries().await?, Vec::<String>::new());

    at.say(&change("shortcuts", "off")).await?;
    at.typed("põe leite na lista").await?;
    until_done(&mut events, &at.id, &at.lia).await?;
    assert_eq!(at.entries().await?, Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn what_is_switched_off_moves_its_bots_and_comes_back_with_them() -> Result<()> {
    let (at, rui) = with_rui().await?;

    let asked = at
        .say_and_answer(&change_of("service", "off", "Codex"), Answer::Once)
        .await?;

    let card = asked.change.context("nothing shown")?;
    let moved: Vec<_> = card
        .also
        .iter()
        .map(|line| (line.name.as_deref(), line.after.as_str()))
        .collect();
    assert_eq!(moved, [(Some("Rui"), "Claude")]);
    assert_eq!(at.model_of(&rui).await?, Engine::Claude);

    let row = at.last_row().await?;
    at.team
        .core
        .undo_adjustment(PersonId::owner(), row.id)
        .await?;
    assert_eq!(at.model_of(&rui).await?, Engine::Codex);
    Ok(())
}

#[tokio::test]
async fn with_no_place_to_go_a_bot_stays_and_says_what_is_off() -> Result<()> {
    let (at, rui) = with_rui().await?;
    for name in ["Codex", "Claude"] {
        at.say_and_answer(&change_of("service", "off", name), Answer::Once)
            .await?;
    }
    let mut events = at.team.core.watch();

    let asked = Request {
        text: "@Rui oi".to_owned(),
        ..request("")
    };
    at.team.core.send(at.id.clone(), asked).await?;

    let failed = |state: &ActivityState| matches!(state, ActivityState::Failed(failure) if failure.kind == FailureKind::Off);
    until_state(&mut events, &at.id, &rui, failed).await?;
    Ok(())
}

#[tokio::test]
async fn spending_less_is_done_at_once_and_more_waits_for_a_yes() -> Result<()> {
    let at = assistant().await?;

    at.say(&change("limit_month", "100")).await?;
    assert_eq!(at.spending().await?, Some(100.0));

    let asked = at.asks(&change("limit_month", "200")).await?;
    assert_eq!(asked.change.context("nothing shown")?.after, "200");
    assert_eq!(at.spending().await?, Some(100.0));

    at.say(&change("limit_month", "50")).await?;
    assert_eq!(at.spending().await?, Some(50.0));
    Ok(())
}

#[tokio::test]
async fn several_at_once_take_one_yes_and_are_not_undone_over_a_later_change() -> Result<()> {
    let at = assistant().await?;
    let both = several(&[
        json!({"what": "mode", "to": "complete"}),
        json!({"what": "manner", "to": "formal"}),
    ]);

    let asked = at.say_and_answer(&both, Answer::Once).await?;

    let card = asked.change.context("nothing shown")?;
    assert_eq!(
        (card.name.as_deref(), card.also.len()),
        (Some("Modo férias"), 2)
    );
    assert!(at.advanced().await?);
    assert_eq!(at.manner().await?, Manner::Formal);
    let row = at.last_row().await?;
    assert_eq!(row.after.as_deref(), Some("2"));

    let owner = PersonId::owner();
    let core = &at.team.core;
    let mut persona = core.persona(owner.clone()).await?;
    persona.manner = Manner::Direct;
    core.set_persona(owner.clone(), persona.clone()).await?;
    let since = core.undo_adjustment(owner.clone(), row.id.clone()).await?;
    assert_eq!(since.as_deref(), Some("direct"));
    assert!(at.advanced().await?);

    persona.manner = Manner::Formal;
    core.set_persona(owner.clone(), persona).await?;
    assert_eq!(core.undo_adjustment(owner, row.id).await?, None);
    assert!(!at.advanced().await?);
    assert_ne!(at.manner().await?, Manner::Formal);
    Ok(())
}

#[tokio::test]
async fn holidays_skip_the_routines_and_hold_the_notices_until_the_day() -> Result<()> {
    let at = assistant().await?;
    at_eight(&at, vec![1, 2, 3, 4, 5, 6, 7]).await?;
    let before = kept(&at.team).await?.next.context("no run")?;
    let holidays = several(&[
        json!({"what": "routine_skip", "to": "until:2999-01-05", "which": "all"}),
        json!({"what": "silence", "to": "until:2999-01-05"}),
    ]);

    let asked = at.say_and_answer(&holidays, Answer::Once).await?;

    assert_eq!(asked.change.context("nothing shown")?.also.len(), 2);
    assert!(kept(&at.team).await?.next.context("no run")? > before);
    let owner = PersonId::owner();
    let core = &at.team.core;
    assert!(
        core.person_time(owner.clone())
            .await?
            .silent_until
            .is_some()
    );

    let row = at.last_row().await?;
    assert_eq!(core.undo_adjustment(owner.clone(), row.id).await?, None);
    assert_eq!(core.person_time(owner).await?.silent_until, None);
    assert_eq!(kept(&at.team).await?.next, Some(before));
    Ok(())
}

#[tokio::test]
async fn a_bot_is_made_renamed_and_loses_a_tool_but_is_given_none() -> Result<()> {
    let at = assistant().await?;
    let asked = at
        .say_and_answer(&change_of("new_bot", "Tobias", "Contas"), Answer::Once)
        .await?;
    let shown = asked.change.context("nothing shown")?.also;
    assert_eq!(
        shown.first().map(|line| line.after.as_str()),
        Some("Contas")
    );
    let agents = at.team.core.agents().await?;
    let made = agents
        .into_iter()
        .find(|one| !one.removed && one.profile.name == "Tobias")
        .context("not made")?;
    assert!(!made.profile.tools.commands);
    assert_eq!(made.profile.autonomy, Autonomy::Ask);

    at.say(&change_of("bot_name", "Rui", "Tobias")).await?;
    let said = at.say(&change_of("bot_tools", "web:on", "Rui")).await?;
    assert!(said.contains("Nothing was changed"), "{said}");
    assert_eq!(at.last_row().await?.setting, "bot_tools");
    Ok(())
}
