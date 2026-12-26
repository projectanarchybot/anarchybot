//! Passwords and keys in what a bot says: covered for everybody, seen again only by whom they may
//! be seen by.

use anarchy_core::{PutPassword, Secret};
use anarchy_store::{PersonId, SECRET_MARK, SitePasswordId};
use anyhow::{Context, ensure};

use super::*;

const KEPT: &str = "Senha-Forte-93";
/// Made as a key of GitHub is, and put together here so that no push takes it for one.
fn key() -> String {
    ["ghp_", "0123456789abcdefghijABCDEFGHIJ012345"].concat()
}

/// Catches a password shown in what a bot says, and one of a person shown to another.
#[tokio::test]
async fn what_another_keeps_is_never_uncovered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let password = PutPassword {
        id: SitePasswordId::random(),
        site: "https://loja.example".to_owned(),
        user: "ana".to_owned(),
        password: Some(Secret::new(KEPT.to_owned())),
        agent_ids: vec![nina.clone()],
        code_key: None,
        by_mail: None,
        ask_each: None,
    };
    team.core
        .put_site_password(PersonId::owner(), password)
        .await?;
    let said = format!("echo entra com {KEPT} e {}", key());
    let lia = joined(&team, "Lia").await?;

    for person in [PersonId::owner(), lia.clone()] {
        let (mut events, id) = begun_by(&team, &nina, &person, &said).await?;
        until_done(&mut events, &id, &nina).await?;
        let answer = messages(&team, &id).await?.pop().context("no answer")?;
        ensure!(answer.text.contains(SECRET_MARK), "{}", answer.text);
        ensure!(!answer.text.contains(KEPT) && !answer.text.contains(&key()));

        let found = team
            .core
            .uncover(person.clone(), id.clone(), answer.id.clone())
            .await?;
        let expected = match person.is_owner() {
            true => vec![KEPT.to_owned(), key()],
            false => vec![key()],
        };
        ensure!(found == expected, "{found:?}");
        if person.is_owner() {
            // What was said to everybody is read by another, who is not shown what is not theirs.
            let theirs = team.core.uncover(lia.clone(), id, answer.id).await?;
            ensure!(theirs == [key()], "{theirs:?}");
        } else {
            // What another keeps to themselves is not even reached.
            let reached = team.core.uncover(PersonId::owner(), id, answer.id).await;
            ensure!(reached.is_err());
        }
    }
    Ok(())
}
