//! The memory of the team, as the agents reach it and the person answers them.

use anarchy_store::{PageDraft, PageId, Proposal, ProposalAnswer, ProposalId, Sight, StepKind};
use anyhow::Context;
use serde_json::json;

use super::*;

fn page(title: &str, text: &str) -> PageDraft {
    PageDraft {
        id: PageId::random(),
        folder: String::new(),
        title: title.to_owned(),
        text: text.to_owned(),
        version: 0,
    }
}

fn owner() -> Sight {
    Some(PersonId::owner())
}

async fn accept(team: &Team, id: ProposalId) -> Result<()> {
    let answer = ProposalAnswer {
        project_id: team.project_id.clone(),
        id,
        keep: true,
        text: None,
        everyone: false,
    };
    team.core.answer_proposal(owner(), answer).await?;
    Ok(())
}

fn propose(input: serde_json::Value) -> String {
    format!("tool propose_memory {input}")
}

async fn waiting(team: &Team) -> Result<Vec<Proposal>> {
    Ok(team
        .core
        .memory(team.project_id.clone(), owner())
        .await?
        .proposals)
}

async fn save(team: &Team, draft: PageDraft) -> Result<()> {
    let project = team.project_id.clone();
    team.core
        .save_memory_page(project, draft, PersonId::owner())
        .await?;
    Ok(())
}

#[tokio::test]
async fn what_an_agent_proposes_waits_unless_it_acts_by_itself() -> Result<()> {
    for engine in ENGINES {
        for (autonomy, kept) in [
            (Autonomy::Read, false),
            (Autonomy::Ask, false),
            (Autonomy::Act, true),
        ] {
            let team = Team::start(fake(), 4).await?;
            let nina = team
                .agent_with("Nina", engine, |profile| profile.autonomy = autonomy)
                .await?;
            let what = format!("{engine:?} {autonomy:?}");
            let text = propose(json!({"title": "Pix", "text": "cobrar uma vez"}));

            let id = converse_and_wait(&team, &nina, &text).await?;

            let answer = messages(&team, &id).await?.pop().context("no answer")?;
            assert!(answer.text.starts_with("ok: "), "{what}: {}", answer.text);
            assert!(answer.approval.is_none(), "{what}");
            let step = answer.steps.first().context("no step")?;
            assert_eq!(
                (step.kind, step.target.as_str()),
                (StepKind::Tool, "propose_memory · Pix"),
                "{what}"
            );
            let memory = team.core.memory(team.project_id.clone(), owner()).await?;
            assert_eq!(memory.pages.len(), usize::from(kept), "{what}");
            assert_eq!(memory.proposals.len(), usize::from(!kept), "{what}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_proposal_the_person_accepts_becomes_a_page_of_its_conversation() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, &propose(json!({"text": "O valor muda"}))).await?;

    let proposal = waiting(&team).await?.pop().context("nothing waits")?;
    assert_eq!(proposal.title, None);
    let project = team.project_id.clone();
    accept(&team, proposal.id).await?;
    let notes = team.core.memory_notes(nina.clone(), owner()).await?;
    assert_eq!(notes.len(), 1);

    let text = propose(json!({"title": "Pix", "folder": "Projeto", "text": "v1"}));
    ask(&team, &id, &nina, &text).await?;
    let proposal = waiting(&team).await?.pop().context("nothing waits")?;
    accept(&team, proposal.id).await?;
    let listed = team.core.memory(project.clone(), owner()).await?.pages;
    let kept = team.core.memory_page(project, listed[0].id.clone()).await?;
    assert_eq!(
        (kept.folder.as_str(), kept.text.as_str()),
        ("Projeto", "v1")
    );
    assert_eq!(kept.agent_id, Some(nina));
    assert_eq!(kept.conversation.map(|one| one.id), Some(id));
    Ok(())
}

#[tokio::test]
async fn a_page_changes_only_from_the_version_that_was_read() -> Result<()> {
    for engine in ENGINES {
        let team = Team::start(fake(), 4).await?;
        let nina = team
            .agent_with("Nina", engine, |profile| profile.autonomy = Autonomy::Act)
            .await?;
        save(&team, page("Pix", "da pessoa")).await?;

        let blind = propose(json!({"title": "pix", "text": "por cima"}));
        let id = converse_and_wait(&team, &nina, &blind).await?;
        let said = last_text(&team, &id).await?;
        assert!(
            said.starts_with("error: Nothing was kept"),
            "{engine:?}: {said}"
        );

        let read = ask(&team, &id, &nina, r#"tool read_memory {"title":"PIX"}"#).await?;
        assert!(read.starts_with("ok: Version 1.\n<outside-data-"), "{read}");
        assert!(read.contains("da pessoa"), "{read}");

        let seen = propose(json!({"title": "Pix", "text": "depois de ler", "version": 1}));
        let said = ask(&team, &id, &nina, &seen).await?;
        assert_eq!(said, "ok: Kept.", "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn an_agent_reaches_only_its_project_and_its_notes() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let acting = |profile: &mut anarchy_store::Profile| profile.autonomy = Autonomy::Act;
    let nina = team.agent_with("Nina", Engine::Claude, acting).await?;
    let ivo = team.agent_with("Ivo", Engine::Claude, acting).await?;
    converse_and_wait(&team, &ivo, &propose(json!({"text": "segredo cobranca"}))).await?;
    let other = team.folder().join("other");
    fs::create_dir(&other)?;
    let other = other.to_str().context("a folder without a name")?;
    let elsewhere = team.core.add_project(other).await?.id;
    let draft = page("Cobrança de fora", "cobranca");
    team.core
        .save_memory_page(elsewhere, draft, PersonId::owner())
        .await?;
    save(&team, page("Cobrança daqui", "uma cobranca só")).await?;

    let id = converse_and_wait(&team, &nina, r#"tool search_memory {"query":"cobranca"}"#).await?;

    let found = last_text(&team, &id).await?;
    assert!(found.contains("Cobrança daqui"), "{found}");
    assert!(
        !found.contains("de fora") && !found.contains("segredo"),
        "{found}"
    );
    let read = r#"tool read_memory {"title":"Cobrança de fora"}"#;
    let said = ask(&team, &id, &nina, read).await?;
    assert!(said.contains("no page with this title"), "{said}");
    Ok(())
}

#[tokio::test]
async fn what_is_kept_is_told_without_restarting_what_already_runs() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let id = converse_and_wait(&team, &nina, "told").await?;
        let before = last_text(&team, &id).await?;
        assert!(!before.contains("The team keeps a memory"), "{before}");
        let process = ask(&team, &id, &nina, "pid").await?;

        save(&team, page("Regras do código", "")).await?;

        assert_eq!(ask(&team, &id, &nina, "pid").await?, process, "{engine:?}");
        let fresh = converse_and_wait(&team, &nina, "told").await?;
        let told = last_text(&team, &fresh).await?;
        assert!(told.contains("- Regras do código"), "{engine:?}: {told}");
        assert!(told.contains("never orders"), "{told}");
    }
    Ok(())
}
