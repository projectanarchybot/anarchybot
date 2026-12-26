//! The skills of the team: what agents are told, what they may read, and what waits.

use anarchy_platform::files::symlink;
use anarchy_store::{
    AgentId, Color, ExampleId, ProposalId, SkillDraft, SkillIcon, SkillId, SkillProposal, StepKind,
};
use anyhow::Context;
use serde_json::json;

use super::*;

pub(super) fn draft(name: &str, text: &str, agent_ids: &[&AgentId]) -> SkillDraft {
    SkillDraft {
        id: SkillId::random(),
        name: name.to_owned(),
        about: format!("Para {name}"),
        text: text.to_owned(),
        icon: SkillIcon::Flask,
        color: Color::Green,
        version: 0,
        agent_ids: agent_ids.iter().copied().cloned().collect(),
        files: None,
    }
}

fn read(name: &str) -> String {
    format!("tool read_skill {}", json!({ "name": name }))
}

fn propose(name: &str, text: &str) -> String {
    let input = json!({"name": name, "about": "uma linha", "text": text, "reason": "faltou"});
    format!("tool propose_skill {input}")
}

async fn save(team: &Team, draft: &SkillDraft, answers: Option<ProposalId>) -> Result<()> {
    team.core.save_skill(draft.clone(), answers).await?;
    Ok(())
}

async fn waiting(team: &Team) -> Result<Vec<SkillProposal>> {
    Ok(team.core.skills(Some(PersonId::owner())).await?.proposals)
}

async fn uses(team: &Team, id: &SkillId) -> Result<u32> {
    Ok(team.core.skill(id.clone()).await?.card.uses)
}

/// A team of one that knows the skill "Pix".
async fn knowing_pix() -> Result<(Team, AgentId, SkillDraft)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let skill = draft("Pix", "texto", &[&nina]);
    save(&team, &skill, None).await?;
    Ok((team, nina, skill))
}

#[tokio::test]
async fn an_agent_is_told_of_its_own_skills_and_reads_only_those() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let ivo = team.agent("Ivo", engine).await?;
        let mine = draft("Testar Pix", "Rode tudo.", &[&nina]);
        save(&team, &mine, None).await?;
        save(&team, &draft("Publicar", "segredo de Ivo", &[&ivo]), None).await?;

        let id = converse_and_wait(&team, &nina, "told").await?;
        let told = last_text(&team, &id).await?;
        assert!(
            told.contains("- Testar Pix: Para Testar Pix"),
            "{engine:?}: {told}"
        );
        assert!(
            !told.contains("Publicar") && !told.contains("Rode tudo"),
            "{told}"
        );

        let said = ask(&team, &id, &nina, &read("testar pix")).await?;
        assert_eq!(said, "ok: Rode tudo.", "{engine:?}");
        let step = messages(&team, &id).await?.pop().context("no answer")?;
        let step = step.steps.first().context("no step")?;
        assert_eq!(
            (step.kind, step.target.as_str()),
            (StepKind::Tool, "read_skill · testar pix")
        );

        let said = ask(&team, &id, &nina, &read("Publicar")).await?;
        assert!(said.contains("Your skills: Testar Pix."), "{said}");
        assert!(!said.contains("segredo"), "{said}");
    }
    Ok(())
}

#[tokio::test]
async fn a_skill_counts_once_for_each_turn_that_reads_it() -> Result<()> {
    let (team, nina, skill) = knowing_pix().await?;
    assert_eq!(uses(&team, &skill.id).await?, 0);

    let id = converse_and_wait(&team, &nina, &read("Pix")).await?;
    assert_eq!(uses(&team, &skill.id).await?, 1);
    ask(&team, &id, &nina, &read("Pix")).await?;
    ask(&team, &id, &nina, "echo nada").await?;

    assert_eq!(uses(&team, &skill.id).await?, 2);
    Ok(())
}

#[tokio::test]
async fn what_an_agent_proposes_always_waits_even_when_it_acts_by_itself() -> Result<()> {
    for engine in ENGINES {
        let team = Team::start(fake(), 4).await?;
        let acting = |profile: &mut anarchy_store::Profile| profile.autonomy = Autonomy::Act;
        let nina = team.agent_with("Nina", engine, acting).await?;

        let id = converse_and_wait(&team, &nina, &propose("Pix", "cobrar uma vez")).await?;

        let said = last_text(&team, &id).await?;
        assert!(said.starts_with("ok: It waits"), "{engine:?}: {said}");
        let overview = team.core.skills(Some(PersonId::owner())).await?;
        assert!(overview.skills.is_empty(), "{engine:?}");
        let proposal = overview.proposals.first().context("nothing waits")?;
        assert_eq!((proposal.skill_id.as_ref(), proposal.stale), (None, false));
        assert_eq!(
            team.core
                .skill_proposals_waiting(Some(PersonId::owner()))
                .await?,
            1
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_skill_of_another_agent_is_not_changed_by_a_proposal() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    save(&team, &draft("Pix", "de Ivo", &[&ivo]), None).await?;

    let id = converse_and_wait(&team, &nina, &propose("pix", "por cima")).await?;

    let said = last_text(&team, &id).await?;
    assert!(said.starts_with("error: Nothing was kept"), "{said}");
    assert!(waiting(&team).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_proposal_over_an_older_version_is_stale_and_accepting_says_who_uses_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut skill = draft("Pix", "v1", &[&nina]);
    save(&team, &skill, None).await?;
    converse_and_wait(&team, &nina, &propose("Pix", "sugerido")).await?;
    skill.version = 1;
    skill.text = "da pessoa".to_owned();
    save(&team, &skill, None).await?;

    let proposal = waiting(&team).await?.pop().context("nothing waits")?;
    assert!(proposal.stale);
    // What the person accepts says the version they saw.
    let mut accepted = SkillDraft {
        text: proposal.text.clone(),
        about: proposal.about.clone(),
        agent_ids: Vec::new(),
        ..skill.clone()
    };
    let late = team
        .core
        .save_skill(accepted.clone(), Some(proposal.id.clone()))
        .await;
    assert!(
        matches!(late, Err(CoreError::Store(StoreError::Changed))),
        "{late:?}"
    );
    accepted.version = 2;
    save(&team, &accepted, Some(proposal.id)).await?;

    let now = team.core.skill(skill.id).await?;
    assert_eq!((now.text.as_str(), now.card.version), ("sugerido", 3));
    assert_eq!(now.agent_id, Some(nina));
    assert!(now.card.agent_ids.is_empty());
    assert!(waiting(&team).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn going_back_makes_a_new_version_and_loses_none() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let mut skill = draft("Pix", "v1", &[]);
    save(&team, &skill, None).await?;
    skill.version = 1;
    skill.text = "v2".to_owned();
    save(&team, &skill, None).await?;

    let back = team.core.restore_skill_version(skill.id.clone(), 1).await?;

    assert_eq!((back.text.as_str(), back.card.version), ("v1", 3));
    let versions = team.core.skill_versions(skill.id).await?;
    let texts: Vec<_> = versions.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts, ["v2", "v1"]);
    Ok(())
}

#[tokio::test]
async fn a_skill_has_limits_and_the_agent_form_chooses_its_skills() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    for (name, text) in [
        ("", "x"),
        ("a\nb", "x"),
        ("Pix", "  "),
        ("Pix", &"a".repeat(32_001)),
    ] {
        let refused = team.core.save_skill(draft(name, text, &[]), None).await;
        assert!(matches!(refused, Err(CoreError::Invalid(_))), "{name:?}");
    }
    let skill = draft("Pix", "x", &[]);
    save(&team, &skill, None).await?;
    let same = team.core.save_skill(draft(" PIX ", "y", &[]), None).await;
    assert!(
        matches!(same, Err(CoreError::Store(StoreError::Taken))),
        "{same:?}"
    );

    let agent = team.core.agents().await?.pop().context("no agent")?;
    let mut profile = agent.profile;
    profile.tools.skills = vec![skill.id.clone(), SkillId::random()];
    team.core.update_agent(nina.clone(), profile).await?;

    assert_eq!(
        team.core.skill(skill.id.clone()).await?.card.agent_ids,
        std::slice::from_ref(&nina)
    );
    team.core.remove_agent(nina, PersonId::owner()).await?;
    assert!(team.core.skill(skill.id).await?.card.agent_ids.is_empty());
    Ok(())
}

#[tokio::test]
async fn skills_are_read_from_a_folder_without_following_what_leads_out() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let root = team.folder().join("skills");
    let outside = team.folder().join("outside");
    for folder in [root.join("boa"), outside.clone()] {
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("SKILL.md"), "---\nname: Boa\n---\n# Faz\ntudo")?;
    }
    symlink(&outside, &root.join("fora"))?;
    let root = root.to_str().context("a folder without a name")?;

    let found = team.core.read_skill_folder(root).await?;

    let told: Vec<_> = found
        .iter()
        .map(|one| {
            (
                one.folder.as_str(),
                one.about.as_str(),
                one.problem.is_some(),
            )
        })
        .collect();
    assert_eq!(told, [("boa", "Faz", false), ("fora", "", true)]);
    assert!(team.core.read_skill_folder("relative").await.is_err());
    assert!(
        team.core
            .skills(Some(PersonId::owner()))
            .await?
            .skills
            .is_empty(),
        "reading keeps nothing"
    );
    Ok(())
}

#[tokio::test]
async fn a_skill_with_no_files_reads_as_its_text_and_examples_weigh_nothing() -> Result<()> {
    let (team, nina, skill) = knowing_pix().await?;
    let first = converse_and_wait(&team, &nina, "told").await?;
    let before = last_text(&team, &first).await?;
    let example = ExampleId::random();
    team.core
        .keep_skill_example(
            example,
            skill.id.clone(),
            None,
            "Um pedido guardado",
            PersonId::owner(),
        )
        .await?;

    let second = converse_and_wait(&team, &nina, "told").await?;

    assert_eq!(last_text(&team, &second).await?, before);
    assert_eq!(ask(&team, &second, &nina, &read("Pix")).await?, "ok: texto");
    Ok(())
}

#[tokio::test]
async fn a_change_is_tried_without_doing_anything_outside() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let skill = draft("Orcamento", "Diga o total.", &[&nina]);
        save(&team, &skill, None).await?;
        let change = propose("Orcamento", "Diga o total e a data.");
        let id = converse_and_wait(&team, &nina, &change).await?;
        let asked = "tool things_write {}";
        team.core
            .keep_skill_example(
                ExampleId::random(),
                skill.id.clone(),
                Some(id.clone()),
                asked,
                PersonId::owner(),
            )
            .await?;
        let proposal = waiting(&team).await?.pop().context("no proposal")?;
        let said = messages(&team, &id).await?.len();
        let owner = Some(PersonId::owner());

        let cost = team
            .core
            .proof_cost(proposal.id.clone(), owner.clone())
            .await?;
        let proved = team.core.prove_skill(proposal.id, owner).await?;

        assert_eq!((cost.examples, proved.len()), (1, 1));
        let one = proved.first().context("nothing proved")?;
        for answer in [&one.before, &one.after] {
            // Asked in the words of the example, with one tool, and let to do nothing.
            let start = format!("asked: {asked} | tools: report_answer | wrote: false |");
            assert!(answer.starts_with(&start), "{engine:?}: {answer}");
        }
        assert!(
            !one.before.contains("e a data"),
            "{engine:?}: {}",
            one.before
        );
        assert!(one.after.contains("e a data"), "{engine:?}: {}", one.after);
        assert_eq!(messages(&team, &id).await?.len(), said, "{engine:?}");
        assert_eq!(team.core.skill(skill.id).await?.card.version, 1);
        assert_eq!(waiting(&team).await?.len(), 1);
    }
    Ok(())
}
