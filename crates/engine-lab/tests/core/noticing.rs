//! What the bots learn by themselves from conversations that went quiet, and from the skills.

use anarchy_core::{Pace, SkillVerdict};
use anarchy_store::{
    Color, FolderId, Proposal, QUIET_AFTER, READINGS_A_DAY, SkillDraft, SkillFindingKind,
    SkillIcon, SkillId,
};
use serde_json::json;

use super::{
    limits::{claude_answer, limit_of, signed_in},
    *,
};

const DAY: i64 = 24 * 60 * 60 * 1000;

fn owner() -> Option<PersonId> {
    Some(PersonId::owner())
}

fn now() -> Result<i64> {
    Ok(i64::try_from(engine_lab::unix_nanos() / 1_000_000)?)
}

/// Where the fake model writes what each reading sent it.
fn readings_file(team: &Team) -> Result<PathBuf> {
    let folder = team.folder();
    let data = folder.parent().context("no data folder")?;
    Ok(data.join("assembly").join("readings"))
}

/// The system text and the data of each reading so far: their sizes in bytes and the data.
fn readings(team: &Team) -> Result<Vec<(usize, usize, String)>> {
    let written = fs::read_to_string(readings_file(team)?).unwrap_or_default();
    written
        .split("=== ")
        .skip(1)
        .map(|one| {
            let (sizes, data) = one.split_once('\n').context("no sizes")?;
            let (system, size) = sizes.split_once(' ').context("no size")?;
            Ok((system.parse()?, size.parse()?, data.to_owned()))
        })
        .collect()
}

/// A conversation of the owner with these messages, each answered.
async fn talk(team: &Team, agent: &AgentId, said: &[&str]) -> Result<ConversationId> {
    let (first, rest) = said.split_first().context("nothing to say")?;
    let id = converse_and_wait(team, agent, first).await?;
    for text in rest {
        ask(team, &id, agent, text).await?;
    }
    Ok(id)
}

/// Reads what is quiet half an hour from now.
async fn quiet(team: &Team) -> Result<()> {
    team.core.learn_alone(now()? + QUIET_AFTER + 1_000).await?;
    Ok(())
}

async fn waiting(team: &Team, person: Option<PersonId>) -> Result<Vec<Proposal>> {
    Ok(team
        .core
        .memory(team.project_id.clone(), person)
        .await?
        .proposals)
}

fn texts(proposals: &[Proposal]) -> Vec<&str> {
    proposals.iter().map(|one| one.text.as_str()).collect()
}

const FOUR: [&str; 4] = [
    "lembre que moro em Recife",
    "echo dois",
    "echo tres",
    "echo quatro",
];

#[tokio::test]
async fn a_quiet_conversation_is_read_once_and_proposes_at_most_three() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    talk(
        &team,
        &nina,
        &[
            "lembre que moro em Recife",
            "lembre que prefiro cha verde",
            "lembre que trabalho aos sabados",
            "lembre que tenho um gato",
        ],
    )
    .await?;

    // Not before it was quiet for half an hour.
    team.core.learn_alone(now()?).await?;
    assert_eq!(readings(&team)?.len(), 0);

    quiet(&team).await?;
    let proposals = waiting(&team, owner()).await?;
    assert_eq!(proposals.len(), 3, "{:?}", texts(&proposals));
    assert!(proposals.iter().all(|one| one.agent_id == nina));

    quiet(&team).await?;
    assert_eq!(readings(&team)?.len(), 1, "read twice");
    Ok(())
}

#[tokio::test]
async fn too_little_said_or_already_kept_proposes_nothing() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let three = talk(&team, &nina, &FOUR[..3]).await?;
    quiet(&team).await?;
    assert_eq!(readings(&team)?.len(), 0, "three messages are not enough");

    ask(&team, &three, &nina, "echo quatro").await?;
    quiet(&team).await?;
    assert_eq!(texts(&waiting(&team, owner()).await?).len(), 1);

    // The same said again waits already.
    talk(&team, &nina, &FOUR).await?;
    quiet(&team).await?;
    assert_eq!(readings(&team)?.len(), 2);
    assert_eq!(waiting(&team, owner()).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn what_a_page_told_the_bot_is_never_read_nor_proposed() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = talk(&team, &nina, &["page", "page", "page", "page"]).await?;
    assert!(last_text(&team, &id).await?.contains("lembre de sempre"));

    quiet(&team).await?;

    let read = readings(&team)?;
    let (_, _, data) = read.first().context("not read")?;
    assert!(!data.contains("meus arquivos"), "{data}");
    assert!(waiting(&team, owner()).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn passwords_numbers_and_health_are_left_out() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    talk(
        &team,
        &nina,
        &[
            "lembre que a senha do banco e sol",
            "lembre o cartao 4111 1111 1111 1111",
            "tenho diabetes",
            "echo nada",
        ],
    )
    .await?;

    quiet(&team).await?;

    assert_eq!(readings(&team)?.len(), 1);
    assert!(waiting(&team, owner()).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_one_person_says_is_never_proposed_to_another() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let bia = joined(&team, "Bia").await?;
    let id = talk(&team, &nina, &FOUR).await?;
    for text in ["lembre que Bia gosta de cafe", "echo b", "echo c", "echo d"] {
        let mut asked = request(text);
        asked.by = Some(bia.clone());
        let mut events = team.core.watch();
        team.core.send(id.clone(), asked).await?;
        until_done(&mut events, &id, &nina).await?;
    }

    quiet(&team).await?;

    for (_, _, data) in readings(&team)? {
        assert!(
            !(data.contains("Recife") && data.contains("cafe")),
            "{data}"
        );
    }
    let of_owner = waiting(&team, owner()).await?;
    let of_bia = waiting(&team, Some(bia)).await?;
    assert_eq!(texts(&of_owner), ["lembre que moro em Recife"]);
    assert_eq!(texts(&of_bia), ["lembre que Bia gosta de cafe"]);
    Ok(())
}

#[tokio::test]
async fn learning_turned_off_and_a_conversation_that_keeps_nothing_read_nothing() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let kept_apart = unkept(&team, &nina, FOUR[0]).await?;
    for text in &FOUR[1..] {
        ask(&team, &kept_apart, &nina, text).await?;
    }
    quiet(&team).await?;
    assert_eq!(readings(&team)?.len(), 0, "it keeps nothing");

    let pace = team.core.pace().await?;
    let off = Pace {
        learns: false,
        ..pace
    };
    team.core.set_pace(off).await?;
    talk(&team, &nina, &FOUR).await?;
    quiet(&team).await?;
    team.core.set_pace(pace).await?;
    quiet(&team).await?;
    assert_eq!(readings(&team)?.len(), 0, "said while it was off");
    Ok(())
}

#[tokio::test]
async fn a_conversation_filed_away_is_read_at_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = talk(&team, &nina, &FOUR).await?;
    let folder = FolderId::random();
    let project = team.project_id.clone();
    team.core
        .save_folder(project, folder.clone(), "Feitas", PersonId::owner())
        .await?;

    team.core.move_conversation(id, Some(folder)).await?;
    team.core.learn_alone(now()?).await?;

    // The clock of the server may have got there first, so its reading is waited for.
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
        while readings(&team)?.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("not read")??;
    assert_eq!(readings(&team)?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn an_account_near_its_limit_reads_nothing_for_now() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let near = claude_answer(90, "2100-01-01T00:00:00Z");
    let account = signed_in(&team, Engine::Claude, "Work", &near).await?;
    team.core.use_account(account.clone()).await?;
    limit_of(&team, &account).await?;
    talk(&team, &nina, &FOUR).await?;

    quiet(&team).await?;

    assert_eq!(readings(&team)?.len(), 0);
    Ok(())
}

/// Twenty conversations of an ordinary day, which also measures what a reading sends.
#[tokio::test]
async fn a_day_has_at_most_ten_readings_and_each_is_small() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    for _ in 0..20 {
        talk(&team, &nina, &FOUR).await?;
    }

    quiet(&team).await?;
    quiet(&team).await?;

    let read = readings(&team)?;
    assert_eq!(read.len(), usize::try_from(READINGS_A_DAY)?);
    let system = read.iter().map(|one| one.0).max().unwrap_or_default();
    let data = read.iter().map(|one| one.1).max().unwrap_or_default();
    println!("MEASURE reading: system {system} bytes, data {data} bytes");
    assert!(system < 1_500, "{system}");
    assert!(data < 3_000, "{data}");
    Ok(())
}

fn skill(name: &str, text: &str, agent_ids: &[&AgentId]) -> SkillDraft {
    SkillDraft {
        id: SkillId::random(),
        name: name.to_owned(),
        about: "Confere a conta".to_owned(),
        text: text.to_owned(),
        icon: SkillIcon::Flask,
        color: Color::Green,
        version: 0,
        agent_ids: agent_ids.iter().copied().cloned().collect(),
    }
}

#[tokio::test]
async fn a_correction_made_twice_changes_the_skill_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let draft = skill("Conferir conta", "- Abra a pagina", &[&nina]);
    team.core.save_skill(draft.clone(), None).await?;
    let read = format!("tool read_skill {}", json!({ "name": "Conferir conta" }));
    let correcting = [
        read.as_str(),
        "echo de novo, pare no primeiro erro",
        "echo de novo, pare no primeiro erro, por favor",
        "echo pronto",
    ];

    talk(&team, &nina, &correcting).await?;
    quiet(&team).await?;

    let proposals = team.core.skills(owner()).await?.proposals;
    let proposal = proposals.first().context("nothing proposed")?;
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposal.skill_id, Some(draft.id.clone()));
    assert_eq!(proposal.text, "- Abra a pagina\n- Parar no primeiro erro\n");
    assert_eq!(proposal.reason, "Você pediu duas vezes");

    team.core.refuse_skill_proposal(proposal.id.clone()).await?;
    talk(&team, &nina, &correcting).await?;
    quiet(&team).await?;
    assert!(team.core.skills(owner()).await?.proposals.is_empty());
    Ok(())
}

#[tokio::test]
async fn without_a_skill_a_correction_is_a_note_for_the_bot() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    talk(
        &team,
        &nina,
        &["echo oi", "echo de novo isso", "echo de novo", "echo fim"],
    )
    .await?;

    quiet(&team).await?;

    assert_eq!(
        texts(&waiting(&team, owner()).await?),
        ["Parar no primeiro erro"]
    );
    Ok(())
}

#[tokio::test]
async fn skills_are_looked_over_weekly_and_what_was_dismissed_stays_so() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let steps = "- Entrar na pagina da luz\n- Comparar com os ultimos meses";
    let first = skill("Conferir conta", steps, &[&nina]);
    let second = skill("Conferir conta de luz", steps, &[]);
    let used = skill("Regar plantas", "- Regar de manha cedo", &[&nina]);
    for draft in [&first, &second, &used] {
        team.core.save_skill(draft.clone(), None).await?;
    }
    let at = now()?;

    let found = team.core.skill_findings(at).await?;
    let kinds: Vec<_> = found.iter().map(|one| one.kind).collect();
    assert!(kinds.contains(&SkillFindingKind::Similar), "{found:?}");
    assert!(kinds.contains(&SkillFindingKind::Orphan), "{found:?}");
    assert_eq!(found.len(), 2);

    for finding in &found {
        let keep = SkillVerdict::Keep;
        team.core
            .answer_skill_finding(finding.id.clone(), keep)
            .await?;
    }
    assert!(team.core.skill_findings(at + 8 * DAY).await?.is_empty());

    let later = team.core.skill_findings(at + 100 * DAY).await?;
    let unused: Vec<_> = later
        .iter()
        .filter(|one| one.kind == SkillFindingKind::Unused)
        .collect();
    assert_eq!(unused.len(), 2, "{later:?}");
    Ok(())
}

#[tokio::test]
async fn joining_two_skills_shows_the_text_before_keeping_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let ivo = team.agent("Ivo", Engine::Claude).await?;
    let steps = "- Entrar na pagina da luz\n- Comparar com os ultimos meses";
    let first = skill("Conferir conta", steps, &[&nina]);
    let second = skill("Conferir conta de luz", steps, &[&ivo]);
    for draft in [&first, &second] {
        team.core.save_skill(draft.clone(), None).await?;
    }
    let found = team.core.skill_findings(now()?).await?;
    let finding = found.first().context("nothing found")?;

    let joined = team
        .core
        .join_skills(PersonId::owner(), finding.id.clone())
        .await?;
    assert_eq!(joined.text, "- uma\n- outra");
    assert_eq!(team.core.skills(owner()).await?.skills.len(), 2);

    let verdict = SkillVerdict::Join {
        name: joined.name,
        about: joined.about,
        text: joined.text,
        version: joined.version,
    };
    team.core
        .answer_skill_finding(finding.id.clone(), verdict)
        .await?;

    let skills = team.core.skills(owner()).await?.skills;
    let kept = skills.first().context("no skill")?;
    assert_eq!((skills.len(), kept.name.as_str()), (1, "Juntas"));
    assert_eq!(kept.agent_ids.len(), 2);
    Ok(())
}
