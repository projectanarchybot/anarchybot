//! Someone from outside, let into one group: they see nothing else, and while they are there
//! the bots of that group reach nothing of anybody's.

use anarchy_store::{AgentId, ConversationId, May, Named, PersonId, Role};
use anyhow::{Context, Result};
use engine_lab::Team;

use super::{ask, converse_and_wait, team_of_two};

/// A guest of this conversation.
pub(super) async fn invited(team: &Team, conversation: &ConversationId) -> Result<PersonId> {
    let (invitation, browser) = ([3; 32], [4; 32]);
    team.core
        .invite_guest("Bia", conversation.clone(), invitation)
        .await?;
    let entered = team
        .core
        .accept_invitation(invitation, "Bia", browser, "browser".to_owned())
        .await?;
    assert!(entered);
    let who = team.core.browser(browser).await?.context("no browser")?;
    assert_eq!(who.role, Role::Guest);
    Ok(who.person)
}

/// Each thing by its id, as the guest would name it.
async fn seen(team: &Team, person: &PersonId, things: Vec<Named>) -> Result<Vec<May>> {
    Ok(team.core.may(person, things).await?)
}

async fn talk(team: &Team, agent: &AgentId) -> Result<ConversationId> {
    converse_and_wait(team, agent, "Bom dia").await
}

#[tokio::test]
async fn a_guest_sees_their_group_and_nothing_else_by_any_id() -> Result<()> {
    let (team, nina, ivo) = team_of_two(2).await?;
    let group = talk(&team, &nina).await?;
    let other = talk(&team, &ivo).await?;
    let guest = invited(&team, &group).await?;

    let things = vec![
        Named::Conversation(group.clone()),
        Named::Conversation(other),
        Named::Agent(nina),
        Named::Agent(ivo),
    ];
    assert_eq!(
        seen(&team, &guest, things).await?,
        [May::Use, May::Nothing, May::Nothing, May::Nothing]
    );
    // Taken out, they have nothing left.
    team.core.remove_person(guest.clone()).await?;
    assert!(team.core.browser([4; 32]).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn where_a_guest_reads_a_bot_reaches_nothing_and_after_they_leave_it_does() -> Result<()> {
    let (team, nina, _) = team_of_two(2).await?;
    let group = talk(&team, &nina).await?;
    let guest = invited(&team, &group).await?;

    // Nothing is offered to it, and what it tries by name is refused without asking anybody.
    let offered = ask(&team, &group, &nina, "tools").await?;
    assert_eq!(offered.trim(), "tools:", "{offered}");
    let written = ask(&team, &group, &nina, "use write x.txt").await?;
    assert!(written.starts_with("no"), "{written}");

    team.core.remove_person(guest).await?;
    let offered = ask(&team, &group, &nina, "tools").await?;
    assert!(offered.contains("search_memory"), "{offered}");
    Ok(())
}
