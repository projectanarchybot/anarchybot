//! A note from one person of the house to another: nothing goes without a yes, and it arrives in a
//! conversation that only the other sees.

use anarchy_store::{Answer, Sight};
use serde_json::json;

use super::{items::tool, *};

async fn titles(team: &Team, sight: Sight) -> Result<Vec<String>> {
    let found = team.core.conversations(team.project_id.clone(), sight);
    let titles = found.await?.into_iter().map(|one| one.conversation.title);
    Ok(titles.collect())
}

#[tokio::test]
async fn a_note_is_left_only_after_a_yes_and_only_the_other_sees_it() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 1).await?;
        let bia = joined(&team, "Bia").await?;
        let note = tool(
            "note_to_person",
            &json!({"to": "bia", "text": "O jantar é às oito."}),
        );
        let written = "Recado de Marina: O jantar é às oito.";
        team.core.rename_person(PersonId::owner(), "Marina").await?;

        for (answer, left) in [(Answer::Refuse, 0), (Answer::Once, 1)] {
            let mut events = team.core.watch();
            let id = team.converse(&[&nina], &note).await?;
            let request = asked_of_person(&mut events).await?;
            let shown = request.command.clone().unwrap_or_default();
            assert!(shown.contains("Recado para Bia:"), "{engine:?} {shown}");
            team.core.answer(request.id, answer).await?;
            until_done(&mut events, &id, &nina).await?;

            let hers = titles(&team, Some(bia.clone())).await?;
            let arrived = hers.iter().filter(|title| *title == "Recado de Marina");
            assert_eq!(arrived.count(), left, "{engine:?} {hers:?}");
        }

        // It is hers alone, and the one who sent it does not see it.
        let owners = titles(&team, Some(PersonId::owner())).await?;
        assert!(!owners.iter().any(|title| title == "Recado de Marina"));
        let found = team
            .core
            .conversations(team.project_id.clone(), Some(bia.clone()))
            .await?;
        let theirs = found
            .iter()
            .find(|one| one.conversation.title == "Recado de Marina");
        let id = theirs.context("not left")?.conversation.id.clone();
        assert_eq!(last_text(&team, &id).await?, written);
    }
    Ok(())
}
