//! What is known of the person: supposed marks, tidying, import and conversations that keep
//! nothing.

use std::time::Duration;

use anarchy_core::SpokenLanguage;
use anarchy_store::{Fact, Filters, Learned, PersonId, ProjectId, Sight, TidyEvery, Verdict};
use anyhow::Context;
use serde_json::json;

use super::*;

const WEEK: i64 = 7 * 24 * 60 * 60 * 1000;

fn owner() -> Sight {
    Some(PersonId::owner())
}

async fn facts(team: &Team) -> Result<Vec<Fact>> {
    Ok(team.core.facts(owner(), false, 0).await?)
}

/// Nina keeping by herself what she is told to.
pub(super) async fn keeping() -> Result<(Team, AgentId)> {
    let team = Team::start(fake(), 4).await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Act;
        })
        .await?;
    Ok((team, nina))
}

fn note(text: &str, from: &str) -> String {
    format!(
        "tool propose_memory {}",
        json!({"text": text, "about": "way", "from": from})
    )
}

/// Where the server writes down each process it starts for a request of its own.
fn requests(team: &Team) -> Result<PathBuf> {
    let folder = team
        .folder()
        .parent()
        .context("no data folder")?
        .join("assembly");
    fs::create_dir_all(&folder)?;
    let record = folder.join(RECORD_STARTS);
    fs::write(&record, "")?;
    Ok(record)
}

fn starts(record: &Path) -> Result<usize> {
    Ok(fs::read_to_string(record)?.lines().count())
}

/// Waits for the process that names a new conversation, then forgets that it started.
async fn named(record: &Path) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(10), async {
        while starts(record)? == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("the conversation was not named")??;
    Ok(fs::write(record, "")?)
}

#[tokio::test]
async fn what_a_bot_only_supposed_is_told_as_supposed_until_confirmed() -> Result<()> {
    let (team, nina) = keeping().await?;
    let id = converse_and_wait(&team, &nina, &note("Prefere cafe", "guess")).await?;
    ask(&team, &id, &nina, &note("Mora em Recife", "told")).await?;

    let told = converse_and_wait(&team, &nina, "told").await?;
    let brief = last_text(&team, &told).await?;
    assert!(brief.contains("- ? Prefere cafe"), "{brief}");
    assert!(brief.contains("- Mora em Recife"), "{brief}");

    let supposed = facts(&team).await?;
    let supposed = supposed
        .iter()
        .find(|fact| !fact.confirmed)
        .context("nothing supposed")?;
    assert_eq!(supposed.origin, Learned::Guess);
    team.core.confirm_fact(owner(), supposed.id.clone()).await?;
    assert!(facts(&team).await?.iter().all(|fact| fact.confirmed));
    Ok(())
}

/// Nina with one thing kept of a person who walks early, and where it was said.
async fn an_early_walker() -> Result<(Team, AgentId, PathBuf, ConversationId)> {
    let (team, nina) = keeping().await?;
    let record = requests(&team)?;
    let id = converse_and_wait(&team, &nina, &note("Gosta de caminhar cedo", "told")).await?;
    Ok((team, nina, record, id))
}

/// Says the same in other words, which is what tidying joins.
async fn walks_said_again(team: &Team, id: &ConversationId, nina: &AgentId) -> Result<()> {
    ask(team, id, nina, &note("Caminhar de manha faz bem", "told")).await?;
    Ok(())
}

#[tokio::test]
async fn a_memory_is_tidied_as_often_as_its_person_chose() -> Result<()> {
    let (team, nina, record, id) = an_early_walker().await?;
    walks_said_again(&team, &id, &nina).await?;
    named(&record).await?;
    let now = i64::try_from(engine_lab::unix_nanos() / 1_000_000)?;
    let owner = PersonId::owner();

    let chosen = team.core.set_tidy_every(owner.clone(), TidyEvery::Never);
    chosen.await?;
    team.core.tidy_memory(now + 10 * WEEK).await?;
    assert_eq!(starts(&record)?, 0, "never");

    let chosen = team.core.set_tidy_every(owner.clone(), TidyEvery::Month);
    chosen.await?;
    team.core.tidy_memory(now + WEEK + 1).await?;
    assert_eq!(starts(&record)?, 0, "not in a week");
    team.core.tidy_memory(now + 5 * WEEK).await?;
    assert_eq!(starts(&record)?, 1);
    let (_, every) = team.core.findings(owner).await?;
    assert_eq!(every, TidyEvery::Month);
    Ok(())
}

#[tokio::test]
async fn nothing_fades_for_who_never_tidies_when_the_turn_of_another_comes() -> Result<()> {
    let (team, _) = keeping().await?;
    let (ana, bia) = (PersonId::owner(), joined(&team, "Bia").await?);
    for person in [&ana, &bia] {
        let project = team.project_id.clone();
        team.core
            .import_memory(person.clone(), project, "- Prefere cha\n- Mora em Recife")
            .await?;
        team.core.answer_imports(person.clone(), true).await?;
    }
    let chosen = team.core.set_tidy_every(ana, TidyEvery::Never);
    chosen.await?;

    let now = i64::try_from(engine_lab::unix_nanos() / 1_000_000)?;
    team.core.tidy_memory(now + 60 * WEEK).await?;
    assert_eq!(facts(&team).await?.len(), 2);
    let archived = team.core.facts(Some(bia), true, 0).await?;
    assert_eq!(archived.len(), 2);
    Ok(())
}

#[tokio::test]
async fn tidying_asks_only_with_candidates_and_only_once_a_week() -> Result<()> {
    let (team, nina, record, id) = an_early_walker().await?;
    let week = i64::try_from(engine_lab::unix_nanos() / 1_000_000)? + WEEK + 1;
    // The first answer also has the conversation named, which is not tidying.
    named(&record).await?;

    team.core.tidy_memory(week).await?;
    assert_eq!(starts(&record)?, 0, "one sentence has nothing to repeat");

    walks_said_again(&team, &id, &nina).await?;
    team.core.tidy_memory(week + 1).await?;
    assert_eq!(starts(&record)?, 0, "not twice in a week");

    team.core.tidy_memory(week + WEEK + 1).await?;
    assert_eq!(starts(&record)?, 1);
    // A week later nothing changed, so nothing is asked.
    team.core.tidy_memory(week + 2 * WEEK + 2).await?;
    assert_eq!(starts(&record)?, 1, "asked again of the same");
    let (found, every) = team.core.findings(PersonId::owner()).await?;
    assert_eq!(every, TidyEvery::Week);
    let finding = found.first().context("nothing found")?;
    assert_eq!(finding.suggestion, "Junto");

    let before = ask(&team, &id, &nina, "session").await?;
    team.core
        .answer_finding(PersonId::owner(), finding.id.clone(), Verdict::Join)
        .await?;
    let after = ask(&team, &id, &nina, "session").await?;
    assert_ne!(
        after.split_whitespace().last(),
        before.split_whitespace().last()
    );
    let joined = facts(&team).await?;
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].text, "Junto");
    assert_eq!(
        team.core
            .fact_history(owner(), joined[0].id.clone())
            .await?
            .len(),
        2
    );
    Ok(())
}

#[tokio::test]
async fn what_is_brought_from_elsewhere_waits_to_be_reviewed() -> Result<()> {
    let (team, _) = keeping().await?;
    let person = PersonId::owner();
    let project: ProjectId = team.project_id.clone();
    let record = requests(&team)?;

    let list = "- Tem alergia a camarao\n- Tem alergia a camarao.\n- Prefere cha";
    let put = team
        .core
        .import_memory(person.clone(), project.clone(), list)
        .await?;
    assert_eq!(put, 2);
    assert_eq!(starts(&record)?, 0, "a list needs no model");
    assert!(facts(&team).await?.is_empty());

    let prose = "Marina mora em Recife. Gosta de ler.";
    let put = team
        .core
        .import_memory(person.clone(), project.clone(), prose)
        .await?;
    assert_eq!(put, 2);
    assert_eq!(starts(&record)?, 1);

    team.core.answer_imports(person, true).await?;
    let kept = facts(&team).await?;
    assert_eq!(kept.len(), 4);
    assert!(
        kept.iter()
            .all(|fact| fact.confirmed && fact.everyone && fact.origin == Learned::Imported)
    );
    Ok(())
}

#[tokio::test]
async fn a_conversation_that_keeps_nothing_leaves_no_trace() -> Result<()> {
    let (team, nina) = keeping().await?;
    let id = ConversationId::random();
    let secret = "zebrafina";
    let mut events = team.core.watch();
    let text = format!("echo {secret}");
    team.core
        .create_unkept_conversation(
            id.clone(),
            team.project_id.clone(),
            vec![nina.clone()],
            request(&text),
            PersonId::owner(),
        )
        .await?;
    until_done(&mut events, &id, &nina).await?;
    let attempt = ask(&team, &id, &nina, &note("Segredo", "told")).await?;
    assert!(attempt.starts_with("error: Nothing is kept"), "{attempt}");

    assert!(
        team.core
            .search(secret, None, Some(PersonId::owner()), Filters::default())
            .await?
            .is_empty()
    );
    let project = team.project_id.clone();
    assert!(
        team.core
            .conversations(project.clone(), Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    let mine = team
        .core
        .unkept_conversations(project.clone(), PersonId::owner())
        .await?;
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].conversation.title, "");
    let other = joined(&team, "Lia").await?;
    assert!(team.core.reach(&other, &id).await.is_err());
    // Nor is it heard into nor spoken out for them.
    let heard = team.core.upload(id.clone(), "voz.wav", other.clone()).await;
    assert!(heard.is_err());
    let said = team.core.open(id.clone(), 10).await?.latest.messages.pop();
    let said = said.context("nothing said")?.id;
    let spoken = team
        .core
        .speak(other.clone(), said, SpokenLanguage::Pt, None)
        .await;
    let refusal = spoken.err().context("spoken to another")?;
    assert!(refusal.to_string().contains("conversation"), "{refusal}");
    assert!(
        team.core
            .unkept_conversations(project, other)
            .await?
            .is_empty()
    );

    team.core.remove_conversation(id, PersonId::owner()).await?;
    let data = team.folder().parent().context("no data folder")?.to_owned();
    assert_eq!(holding(&data, secret)?, Vec::<PathBuf>::new());
    Ok(())
}

/// The files under a folder that have a text in them. The two that are held for the locks of the
/// database are left out: they have nothing written, or only numbers of pages, and Windows lets
/// nobody else read them.
fn holding(folder: &Path, text: &str) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(holding(&path, text)?);
        } else if path.is_file()
            && ![".lock", "-shm"]
                .iter()
                .any(|end| path.to_string_lossy().ends_with(end))
            && fs::read(&path)?
                .windows(text.len())
                .any(|window| window == text.as_bytes())
        {
            found.push(path);
        }
    }
    Ok(found)
}
