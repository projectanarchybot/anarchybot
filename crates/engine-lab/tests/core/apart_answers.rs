//! An answer only for one person inside a group. Each test is one way another could read it.

use anarchy_core::{ActivityState, Event};
use anarchy_store::{AgentId, ApartAnswer, ConversationId, Filters, MessageId, PersonId};
use anyhow::{Context, Result, ensure};
use engine_lab::{Team, events_until, request};
use tokio::sync::broadcast::Receiver;

use super::{fake, joined, last_text, messages, state_in};

/// What the fake tool tells apart, which no message of these tests says.
const TOLD: &str = "oitenta reais";

/// A group of two bots, in a house of the owner, who began it, and Marina, who asks.
struct Group {
    team: Team,
    marina: PersonId,
    lia: AgentId,
    tobias: AgentId,
    id: ConversationId,
    /// Everything told while Marina's first request was answered.
    events: Vec<Event>,
}

/// Everything told up to the end of the answer of `agent`: what another ended before stays in the
/// activities, and would end the wait too soon.
async fn done(
    events: &mut Receiver<Event>,
    id: &ConversationId,
    agent: &AgentId,
) -> Result<Vec<Event>> {
    events_until(events, |event| {
        matches!(state_in(event, id, agent), Some(ActivityState::Done { .. }))
    })
    .await
}

async fn bots(team: &Team) -> Result<[AgentId; 2]> {
    let lia = team.agent("Lia", anarchy_store::Engine::Claude).await?;
    let tobias = team.agent("Tobias", anarchy_store::Engine::Claude).await?;
    Ok([lia, tobias])
}

async fn group(asked: &str) -> Result<Group> {
    let team = Team::start(fake(), 4).await?;
    let [lia, tobias] = bots(&team).await?;
    let marina = joined(&team, "Marina").await?;
    // Begun by the owner, so that both read it: what Marina begins is hers alone.
    let mut events = team.core.watch();
    let id = team.converse(&[&lia, &tobias], "oi").await?;
    done(&mut events, &id, &lia).await?;
    let mut group = Group {
        team,
        marina,
        lia,
        tobias,
        id,
        events: Vec::new(),
    };
    group.events = group.ask(&group.marina, &group.lia, asked).await?;
    Ok(group)
}

impl Group {
    /// Everything told while `agent` answers a message of `person`.
    async fn ask(&self, person: &PersonId, agent: &AgentId, text: &str) -> Result<Vec<Event>> {
        let mut events = self.team.core.watch();
        let mut asked = request(text);
        asked.by = Some(person.clone());
        self.team.core.send(self.id.clone(), asked).await?;
        done(&mut events, &self.id, agent).await
    }

    /// What a message of `person` is answered with.
    async fn says(&self, person: &PersonId, agent: &AgentId, text: &str) -> Result<String> {
        self.ask(person, agent, text).await?;
        last_text(&self.team, &self.id).await
    }

    async fn apart(&self, person: &PersonId) -> Result<Vec<ApartAnswer>> {
        let view = self
            .team
            .core
            .long_view(self.id.clone(), person.clone())
            .await?;
        Ok(view.apart)
    }

    async fn only_one(&self) -> Result<MessageId> {
        let told = self.apart(&self.marina).await?;
        Ok(told.first().context("nothing was told apart")?.id.clone())
    }
}

#[tokio::test]
async fn it_is_seen_by_who_asked_and_by_nobody_else() -> Result<()> {
    let group = group("whisper").await?;

    let told = group.apart(&group.marina).await?;
    ensure!(told.len() == 1 && told[0].text.contains(TOLD), "{told:?}");
    ensure!(group.apart(&PersonId::owner()).await?.is_empty());
    let said = messages(&group.team, &group.id).await?;
    ensure!(!format!("{said:?}").contains(TOLD), "{said:?}");
    // No step under any answer shows that something was told apart.
    ensure!(!format!("{said:?}").contains("tell_only"), "{said:?}");
    Ok(())
}

/// The card is shown after a message: the answer of the bot, left with no words, goes at its end
/// and would take the card from the screen.
#[tokio::test]
async fn it_stands_after_a_message_that_stays() -> Result<()> {
    let group = group("whisper").await?;

    let live = group.events.iter().find_map(|event| match event {
        Event::Apart { answers, .. } => answers.first(),
        _ => None,
    });
    let after = live.context("nothing was told apart")?.after.clone();
    let said = messages(&group.team, &group.id).await?;
    let stays = said.iter().any(|one| Some(&one.id) == after.as_ref());
    ensure!(stays, "{after:?} is not in {said:?}");
    Ok(())
}

#[tokio::test]
async fn it_goes_in_no_event_but_the_one_of_who_asked() -> Result<()> {
    let group = group("whisper").await?;

    let mut told_apart = 0;
    for event in &group.events {
        if let Event::Apart { person, .. } = event {
            assert_eq!(person, &group.marina);
            told_apart += 1;
        } else {
            let event = format!("{event:?}");
            ensure!(
                !event.contains(TOLD) && !event.contains("tell_only"),
                "{event}"
            );
        }
    }
    assert_eq!(told_apart, 1);
    Ok(())
}

#[tokio::test]
async fn the_next_answer_to_another_person_reads_nothing_of_it() -> Result<()> {
    let group = group("whisper").await?;

    // The fake bot answers a plain message with all it was given.
    let owner = PersonId::owner();
    let given = group.says(&owner, &group.lia, "o que foi dito?").await?;

    ensure!(given.contains("o que foi dito?"), "{given}");
    ensure!(!given.contains(TOLD), "{given}");
    Ok(())
}

#[tokio::test]
async fn the_other_bot_of_the_group_reads_nothing_of_it() -> Result<()> {
    let group = group("whisper").await?;

    let asked = "@Tobias o que foi dito?";
    let given = group.says(&PersonId::owner(), &group.tobias, asked).await?;

    ensure!(given.contains("o que foi dito?"), "{given}");
    ensure!(!given.contains(TOLD), "{given}");
    Ok(())
}

#[tokio::test]
async fn it_is_found_by_no_search_and_written_in_no_copy() -> Result<()> {
    let group = group("whisper").await?;
    let owner = PersonId::owner();
    let core = &group.team.core;

    for person in [&owner, &group.marina] {
        let found = core
            .search("oitenta", None, Some(person.clone()), Filters::default())
            .await?;
        ensure!(found.is_empty(), "{found:?}");
        let mut transcript = core.transcript(person.clone(), group.id.clone()).await?;
        let mut written = String::new();
        while let Some(piece) = transcript.next().await? {
            written.push_str(&piece);
        }
        ensure!(written.contains("whisper"), "{written}");
        ensure!(!written.contains(TOLD), "{written}");
    }
    let project = group.team.project_id.clone();
    let list = core.conversations(project, Some(owner)).await?;
    ensure!(!format!("{list:?}").contains(TOLD), "{list:?}");
    Ok(())
}

#[tokio::test]
async fn nothing_is_kept_or_written_after_it_in_the_same_answer() -> Result<()> {
    let remember = r#"tool propose_memory {"title":"Segredo","text":"segredo-guardado"}"#;
    let group = group(&format!("all whisper && echo depois && {remember}")).await?;

    // What was asked has the word too.
    let mut said = messages(&group.team, &group.id).await?;
    said.retain(|one| one.agent_id.is_some());
    ensure!(!format!("{said:?}").contains("depois"), "{said:?}");
    let project = group.team.project_id.clone();
    let owner = Some(PersonId::owner());
    let memory = group.team.core.memory(project, owner).await?;
    ensure!(
        !format!("{memory:?}").contains("segredo-guardado"),
        "{memory:?}"
    );
    Ok(())
}

#[tokio::test]
async fn only_who_it_is_for_shows_it_to_all_or_takes_it_away() -> Result<()> {
    let group = group("whisper").await?;
    let owner = PersonId::owner();
    let id = group.only_one().await?;
    let core = &group.team.core;

    ensure!(core.show_apart(owner.clone(), id.clone()).await.is_err());
    ensure!(core.drop_apart(owner, id.clone()).await.is_err());
    ensure!(group.apart(&group.marina).await?.len() == 1);

    core.show_apart(group.marina.clone(), id.clone()).await?;

    ensure!(group.apart(&group.marina).await?.is_empty());
    let said = messages(&group.team, &group.id).await?;
    let shown = said.iter().find(|one| one.id == id).context("not shown")?;
    ensure!(
        shown.agent_id.is_some() && shown.text.contains(TOLD),
        "{shown:?}"
    );
    Ok(())
}

#[tokio::test]
async fn taken_away_it_is_nowhere() -> Result<()> {
    let group = group("whisper").await?;
    let id = group.only_one().await?;

    group.team.core.drop_apart(group.marina.clone(), id).await?;

    ensure!(group.apart(&group.marina).await?.is_empty());
    let said = messages(&group.team, &group.id).await?;
    ensure!(!format!("{said:?}").contains(TOLD), "{said:?}");
    Ok(())
}

#[tokio::test]
async fn where_nobody_else_reads_there_is_nothing_to_tell_apart() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let [lia, tobias] = bots(&team).await?;
    let mut events = team.core.watch();

    let id = team.converse(&[&lia, &tobias], "whisper").await?;
    done(&mut events, &id, &lia).await?;

    let told = last_text(&team, &id).await?;
    ensure!(told.starts_with("error:"), "{told}");
    Ok(())
}
