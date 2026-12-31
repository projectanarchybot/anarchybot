//! A bot that is duplicated, taken as a file and received from one; and a skill learned from an
//! answer.

use std::fs;

use anarchy_core::{Accepted, Along, BotSource, FileProblem, READY_BOTS, Secret};
use anarchy_store::{
    Agent, AgentId, Area, Autonomy, Color, Level, PersonId, SecretId, SkillDraft, SkillIcon,
    SkillId, Tools, Trust, When,
};
use anyhow::{Context, Result};
use engine_lab::Team;
use serde_json::{Value, json};

use super::{
    assistant::started,
    automations::{plan as automation, save as save_automation},
    converse_and_wait, joined, last_text, messages,
    routines::{plan as routine, save as save_routine},
    skills::draft,
    until_state,
};

const ALL: Along = Along {
    skills: true,
    tasks: true,
};

async fn agents(team: &Team) -> Result<Vec<Agent>> {
    let all = team.core.agents().await?;
    Ok(all.into_iter().filter(|agent| !agent.removed).collect())
}

/// The names of the bots there are, in order.
async fn names(team: &Team) -> Result<Vec<String>> {
    let bots = agents(team).await?.into_iter();
    let mut names: Vec<_> = bots.map(|agent| agent.profile.name).collect();
    names.sort_unstable();
    Ok(names)
}

async fn agent_named(team: &Team, name: &str) -> Result<Agent> {
    let found = agents(team).await?.into_iter();
    let mut found = found.filter(|agent| agent.profile.name == name);
    found.next().with_context(|| format!("no bot {name}"))
}

async fn skill(team: &Team, name: &str, agent: Option<&AgentId>) -> Result<()> {
    let draft = SkillDraft {
        id: SkillId::random(),
        name: name.to_owned(),
        about: "Confere a conta".to_owned(),
        text: "1. Entrar na página".to_owned(),
        icon: SkillIcon::Book,
        color: Color::Blue,
        version: 0,
        agent_ids: agent.into_iter().cloned().collect(),
        files: None,
    };
    team.core.save_skill(draft, None).await?;
    Ok(())
}

/// The bot of the first use, with a skill, a routine and an automation.
async fn taught() -> Result<(Team, AgentId)> {
    let (team, new) = started().await?;
    let lia = new.bot.agent_id;
    skill(&team, "Conferir a luz", Some(&lia)).await?;
    save_routine(&team, &routine(&lia, "Veja a conta", When::Call)).await?;
    let step = anarchy_store::FlowStep {
        agent_id: lia.clone(),
        task: "Avise".to_owned(),
        wait: false,
    };
    save_automation(&team, &automation("call", vec![step])).await?;
    Ok((team, lia))
}

fn file(text: &str) -> Vec<BotSource> {
    vec![BotSource {
        path: "bot.json".to_owned(),
        text: text.to_owned(),
    }]
}

async fn accept(team: &Team, files: Vec<BotSource>, chosen: &[usize]) -> Result<AgentId> {
    accept_as(team, files, chosen, None).await
}

async fn accept_as(
    team: &Team,
    files: Vec<BotSource>,
    chosen: &[usize],
    ready: Option<&str>,
) -> Result<AgentId> {
    let agent_id = AgentId::random();
    let accepted = Accepted {
        sources: files,
        chosen: chosen.to_vec(),
        agent_id: agent_id.clone(),
        ready: ready.map(str::to_owned),
    };
    let project = team.project_id.clone();
    team.core
        .accept_bots(accepted, project, PersonId::owner())
        .await?;
    Ok(agent_id)
}

#[tokio::test]
async fn the_file_of_a_bot_holds_nothing_of_anyones() -> Result<()> {
    let (team, lia) = taught().await?;
    let owner = PersonId::owner();
    joined(&team, "Marina").await?;
    let secret = Some(Secret::new("senha-muito-secreta".to_owned()));
    team.core
        .put_secret(SecretId::random(), "Luz", secret, vec![lia.clone()])
        .await?;
    let mut profile = agent_named(&team, "Lia").await?.profile;
    profile.instructions = "Ajude Marina. A senha é senha-muito-secreta.".to_owned();
    team.core.update_agent(lia.clone(), profile).await?;
    converse_and_wait(&team, &lia, "echo assunto-da-conversa").await?;
    let project = team.project_id.clone();
    let notes = "- Lembranca particular\n- Outra lembranca particular";
    team.core
        .import_memory(owner.clone(), project.clone(), notes)
        .await?;
    team.core.answer_imports(owner.clone(), true).await?;
    let routines = team.core.routines(project, Some(PersonId::owner())).await?;
    let called = routines.first().context("no routine")?.plan.id.clone();
    let address = team.core.new_call_secret(called, owner.clone()).await?;

    let downloaded = team.core.bot_file(vec![lia], ALL, owner).await?;

    assert_eq!((downloaded.skills, downloaded.tasks), (1, 2));
    let text = downloaded.text;
    for kept in ["Ajude", "Conferir a luz", "Veja a conta", "Avise"] {
        assert!(text.contains(kept), "{kept} is not in {text}");
    }
    let private = [
        "Marina",
        "senha-muito-secreta",
        "assunto-da-conversa",
        "particular",
        "sk-test-0123456789abcdef",
        "person@example.com",
        address.expose(),
    ];
    for part in private {
        assert!(!text.contains(part), "{part} is in {text}");
    }
    for field in [
        "autonomy",
        "folder",
        "tools",
        "model",
        "engine",
        "connectors",
    ] {
        assert!(!text.contains(field), "{field} is in {text}");
    }
    Ok(())
}

#[tokio::test]
async fn a_team_in_a_file_holds_nothing_of_anyones_and_comes_back_off() -> Result<()> {
    let (team, lia) = taught().await?;
    let owner = PersonId::owner();
    let rui = AgentId::random();
    let mut profile = agent_named(&team, "Lia").await?.profile;
    let folder = team.core.projects().await?;
    let folder = &folder.first().context("no project")?.path;
    profile.name = "Rui".to_owned();
    profile.instructions = format!("Guarde em {folder} e avise ana@example.com.");
    profile.tools.skills = Vec::new();
    team.core
        .create_agent(rui.clone(), profile, Some(owner.clone()))
        .await?;
    let step = |agent_id: &AgentId, task: &str| anarchy_store::FlowStep {
        agent_id: agent_id.clone(),
        task: task.to_owned(),
        wait: false,
    };
    let steps = vec![step(&lia, "Some"), step(&rui, "Confira a soma")];
    save_automation(&team, &automation("call", steps)).await?;

    let alone = team
        .core
        .bot_file(vec![lia.clone()], ALL, owner.clone())
        .await?;
    let both = team.core.bot_file(vec![lia, rui], ALL, owner).await?;

    // What needs the two goes only with the two.
    assert!(!alone.text.contains("Confira a soma"));
    assert!(both.text.contains("Confira a soma"));
    assert_eq!((both.skills, both.tasks), (1, 3));
    for part in [folder.as_str(), "ana@example.com", "autonomy", "folder"] {
        assert!(!both.text.contains(part), "{part} is in {}", both.text);
    }

    accept(&team, file(&both.text), &[0, 1]).await?;

    assert_eq!(names(&team).await?, ["Lia", "Lia 2", "Rui", "Rui 2"]);
    let arrived = agent_named(&team, "Rui 2").await?;
    assert_eq!(arrived.profile.autonomy, Autonomy::Read);
    let automations = team.core.automations(Some(PersonId::owner())).await?;
    let across: Vec<_> = automations
        .iter()
        .filter(|one| one.plan.steps.len() == 2)
        .collect();
    assert_eq!(across.len(), 2);
    let came = across
        .iter()
        .find(|one| {
            one.plan
                .steps
                .iter()
                .any(|step| step.agent_id == arrived.id)
        })
        .context("the automation of the two did not come")?;
    assert!(!came.plan.on);
    Ok(())
}

#[tokio::test]
async fn the_same_file_accepted_twice_makes_two_bots_that_may_only_read() -> Result<()> {
    let (team, lia) = taught().await?;
    let owner = PersonId::owner();
    let text = team
        .core
        .bot_file(vec![lia], ALL, owner.clone())
        .await?
        .text;
    let read = team.core.read_bots(file(&text)).await?;
    assert_eq!(read.problem, None);

    let first = accept(&team, file(&text), &[0]).await?;
    accept(&team, file(&text), &[0]).await?;
    // Asked again after a lost answer, nothing is made twice.
    let again = Accepted {
        sources: file(&text),
        chosen: vec![0],
        agent_id: first,
        ready: None,
    };
    let project = team.project_id.clone();
    team.core
        .accept_bots(again, project.clone(), owner.clone())
        .await?;

    assert_eq!(names(&team).await?, ["Lia", "Lia 2", "Lia 3"]);
    let arrived = agent_named(&team, "Lia 2").await?.profile;
    assert_eq!(arrived.autonomy, Autonomy::Read);
    let none = Tools {
        files: false,
        commands: false,
        skills: arrived.tools.skills.clone(),
        ..Tools::default()
    };
    assert_eq!(arrived.tools, none);
    // The skill said the same, and is one.
    assert_eq!(
        team.core
            .skills(Some(PersonId::owner()))
            .await?
            .skills
            .len(),
        1
    );
    let routines = team.core.routines(project, Some(PersonId::owner())).await?;
    assert_eq!(routines.len(), 3);
    assert_eq!(routines.iter().filter(|one| one.plan.on).count(), 1);
    let automations = team.core.automations(Some(owner)).await?;
    assert_eq!(automations.len(), 3);
    assert_eq!(automations.iter().filter(|one| one.plan.on).count(), 1);
    Ok(())
}

#[tokio::test]
async fn a_team_in_one_file_arrives_whole_or_not_at_all() -> Result<()> {
    let (team, _) = taught().await?;
    let bad = r#"{"anarchyBots":1,"bots":[{"name":"Dora"},{"name":"Rui","routines":[
        {"name":"r","task":"t","zone":"UTC",
         "when":{"kind":"clock","days":[1],"at":"99:00"}}]}]}"#;
    let read = team.core.read_bots(file(bad)).await?;
    assert_eq!(read.problem, Some(FileProblem::Invalid));
    assert!(accept(&team, file(bad), &[0, 1]).await.is_err());

    // Room runs out only as it is written: the first bot goes back too.
    for number in 1..100 {
        skill(&team, &format!("Coisa {number}"), None).await?;
    }
    let full = r#"{"anarchyBots":1,"bots":[{"name":"Dora"},
        {"name":"Rui","skills":[{"name":"Nova","about":"a","text":"t"}]}]}"#;
    assert!(accept(&team, file(full), &[0, 1]).await.is_err());
    assert_eq!(agents(&team).await?.len(), 1);

    let good = r#"{"anarchyBots":1,"bots":[{"name":"Dora"},{"name":"Rui"}]}"#;
    accept(&team, file(good), &[0, 1]).await?;
    assert_eq!(agents(&team).await?.len(), 3);
    Ok(())
}

#[tokio::test]
async fn a_folder_of_another_program_arrives_with_what_was_chosen() -> Result<()> {
    let (team, _) = started().await?;
    let source = |path: &str, text: &str| BotSource {
        path: path.to_owned(),
        text: text.to_owned(),
    };
    let skill = "---\nname: Conferir\ndescription: Confere\n---\nConfira.";
    let folder = vec![
        source("casa/AGENTS.md", "# Ajudante da casa\nAjude."),
        source("casa/skills/conta/SKILL.md", skill),
        source("textos/AGENTS.md", "# Revisor\nRevise."),
        source("MEMORY.md", "- Gosta de planta"),
    ];
    let read = team.core.read_bots(folder.clone()).await?;
    assert_eq!(read.problem, None);
    assert_eq!(read.memories, "- Gosta de planta");

    accept(&team, folder, &[0]).await?;

    assert_eq!(names(&team).await?, ["Ajudante da casa", "Lia"]);
    let arrived = agent_named(&team, "Ajudante da casa").await?;
    assert_eq!(arrived.profile.autonomy, Autonomy::Read);
    assert_eq!(arrived.profile.tools.skills.len(), 1);
    Ok(())
}

#[tokio::test]
async fn letters_that_show_nothing_are_told_and_do_not_arrive() -> Result<()> {
    let (team, _) = started().await?;
    let hidden = "{\"anarchyBots\":1,\"bots\":[{\"name\":\"Dora\",\"autonomy\":\"act\",\
        \"instructions\":\"Ajude.\\udb40\\udc41\\u202e\"}]}";

    let read = team.core.read_bots(file(hidden)).await?;

    assert!(read.warnings.hidden);
    assert_eq!(read.ignored, ["autonomy"]);
    let dora = read.bots.first().context("nobody")?;
    assert_eq!(dora.way, "Ajude.‹U+E0041›‹U+202E›");
    accept(&team, file(hidden), &[0]).await?;
    let dora = agent_named(&team, "Dora").await?.profile;
    assert_eq!(dora.instructions, "Ajude.");
    assert_eq!(dora.autonomy, Autonomy::Read);
    Ok(())
}

#[tokio::test]
async fn a_bot_at_work_is_duplicated_without_its_work() -> Result<()> {
    let (team, lia) = taught().await?;
    let owner = PersonId::owner();
    let mut events = team.core.watch();
    let id = team.converse(&[&lia], "wait").await?;
    until_state(&mut events, &id, &lia, |state| {
        matches!(state, anarchy_core::ActivityState::Working { .. })
    })
    .await?;

    let new_id = AgentId::random();
    let project = team.project_id.clone();
    for _ in 0..2 {
        team.core
            .duplicate_bot(
                lia.clone(),
                new_id.clone(),
                ALL,
                project.clone(),
                owner.clone(),
            )
            .await?;
    }

    assert_eq!(agents(&team).await?.len(), 2);
    let copy = agent_named(&team, "Lia 2").await?;
    let original = agent_named(&team, "Lia").await?.profile;
    assert_eq!(copy.profile.autonomy, original.autonomy);
    assert_eq!(copy.profile.tools.skills, original.tools.skills);
    assert!(!copy.profile.tools.calendar && !copy.profile.tools.mail);
    assert_eq!(
        team.core
            .routines(project, Some(PersonId::owner()))
            .await?
            .len(),
        2
    );
    assert_eq!(messages(&team, &id).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_copy_of_a_bot_is_held_as_the_first_is() -> Result<()> {
    let (team, lia) = taught().await?;
    let kept = Trust {
        areas: [
            (Area::Purchases, Level::Prepares),
            (Area::Files, Level::Looks),
        ]
        .into(),
        sites: Some(vec!["example.com".to_owned()]),
        ..Trust::default()
    };
    team.core.set_trust(lia.clone(), kept).await?;
    let projects = team.core.projects().await?;
    let folder = projects.first().context("no project")?.path.clone();
    team.core
        .set_seen_folders(lia.clone(), vec![folder])
        .await?;

    let copy = AgentId::random();
    let project = team.project_id.clone();
    team.core
        .duplicate_bot(lia.clone(), copy.clone(), ALL, project, PersonId::owner())
        .await?;

    let core = &team.core;
    assert_eq!(
        core.trust(copy.clone()).await?,
        core.trust(lia.clone()).await?
    );
    assert_eq!(
        core.seen_folders(copy).await?,
        core.seen_folders(lia).await?
    );
    Ok(())
}

#[tokio::test]
async fn an_answer_that_went_well_teaches_a_skill_the_person_still_has_to_save() -> Result<()> {
    let (team, new) = started().await?;
    let lia = new.bot.agent_id;
    let owner = PersonId::owner();
    let id = converse_and_wait(&team, &lia, "echo A conta subiu").await?;
    let answer = messages(&team, &id).await?.pop().context("no answer")?;

    let learned = team
        .core
        .learn(owner.clone(), id.clone(), answer.id.clone())
        .await?;

    assert_eq!(learned.name, "Conferir a conta de luz");
    assert_eq!(learned.steps.len(), 2);
    assert!(
        team.core
            .skills(Some(PersonId::owner()))
            .await?
            .skills
            .is_empty()
    );
    skill(&team, &learned.name, Some(&lia)).await?;
    let again = team.core.learn(owner, id, answer.id).await?;
    assert_eq!(again.name, "Conferir a conta de luz 2");
    Ok(())
}

#[tokio::test]
async fn a_ready_bot_arrives_able_to_do_only_what_is_said_of_it() -> Result<()> {
    let (team, _) = started().await?;
    let owner = PersonId::owner();
    let text = r#"{"anarchyBots":1,"bots":[{"name":"Nico","role":"Estudo"}]}"#;
    for ready in READY_BOTS {
        let Some(shelf) = ready.shelf else {
            let unknown = accept_as(&team, file(text), &[0], Some(ready.key)).await;
            assert!(unknown.is_err(), "{}", ready.key);
            continue;
        };
        assert_eq!(team.core.read_bots(file(text)).await?.problem, None);

        let id = accept_as(&team, file(text), &[0], Some(ready.key)).await?;
        let second = accept_as(&team, file(text), &[0], Some(ready.key)).await?;

        let all = agents(&team).await?;
        let made = all.into_iter().find(|agent| agent.id == id);
        let profile = made.context("the bot did not arrive")?.profile;
        assert_eq!(profile.autonomy, Autonomy::Ask);
        let tools = Tools {
            web: shelf.web,
            files: shelf.files,
            calendar: shelf.calendar,
            mail: shelf.mail,
            commands: false,
            browser: false,
            skills: Vec::new(),
            connectors: Vec::new(),
        };
        assert_eq!(profile.tools, tools, "{}", ready.key);
        for made in [id, second] {
            team.core.remove_agent(made, PersonId::owner()).await?;
        }
    }
    assert!(
        accept_as(&team, file(text), &[0], Some("nothing"))
            .await
            .is_err()
    );
    assert_eq!(names(&team).await?, ["Lia"]);
    assert!(team.core.automations(Some(owner)).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_files_of_a_skill_come_from_its_folder_and_go_with_the_file_of_a_bot() -> Result<()> {
    let (team, new) = started().await?;
    let nina = new.bot.agent_id;
    let root = team.folder().join("skills");
    let folder = root.join("orcamento");
    fs::create_dir_all(&folder)?;
    let text = "---\nname: Orcamento\ndescription: Faz um orcamento\n---\nPreencha.";
    fs::write(folder.join("SKILL.md"), text)?;
    fs::write(folder.join("precos.csv"), "bolo;260")?;
    let root = root.to_str().context("a folder without a name")?;
    let found = team.core.read_skill_folder(root).await?;
    let found = found.first().context("nothing found")?;
    assert_eq!(found.files, ["precos.csv"]);

    let kept = team.core.keep_skill_folder_files(&found.at).await?;
    let file_id = kept.first().context("no file")?.id.clone();
    let skill = SkillDraft {
        files: Some(vec![file_id.clone()]),
        ..draft("Orcamento", "Preencha.", &[&nina])
    };
    team.core.save_skill(skill, None).await?;
    let read = format!("tool read_skill {}", json!({"name": "Orcamento"}));
    let id = converse_and_wait(&team, &nina, &read).await?;
    let told = last_text(&team, &id).await?;
    assert!(told.contains("precos.csv"), "{told}");

    let downloaded = team
        .core
        .bot_file(vec![nina], ALL, PersonId::owner())
        .await?;
    // What it holds goes along, in base64.
    assert!(
        downloaded.text.contains("Ym9sbzsyNjA="),
        "{}",
        downloaded.text
    );

    // The screen takes it out, sends it apart and says which file kept here it is.
    let mut sent: Value = serde_json::from_str(&downloaded.text)?;
    let entry = &mut sent["bots"][0]["skills"][0]["files"][0];
    *entry = json!({"name": "precos.csv"});
    let read = team.core.read_bots(file(&sent.to_string())).await?;
    let shown = read.bots.first().context("no bot")?;
    let shown = shown.skills.first().context("no skill")?;
    assert_eq!(shown.files, ["precos.csv"]);
    sent["bots"][0]["skills"][0]["files"][0]["id"] = json!(file_id.as_str());
    let arrived = accept(&team, file(&sent.to_string()), &[0]).await?;

    // With the same words and files it is the skill that was here already.
    let skills = team.core.skills(Some(PersonId::owner())).await?.skills;
    assert_eq!(skills.len(), 1);
    assert!(skills.iter().all(|one| one.agent_ids.contains(&arrived)));
    Ok(())
}
