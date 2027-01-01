//! Passwords and keys in what a bot says: covered for everybody, seen again only by whom they may
//! be seen by.

use anarchy_core::{PutPassword, Secret};
use anarchy_store::{PersonId, SECRET_MARK, SitePasswordId};
use anyhow::{Context, ensure};
use rusqlite::Connection;

use super::*;

const KEPT: &str = "q7!Rm-Zp2#vK";
/// One of every list of passwords.
const GUESSED: &str = "futebol10";
/// Made as a key of GitHub is, and put together here so that no push takes it for one.
fn key() -> String {
    ["ghp_", "0123456789abcdefghijABCDEFGHIJ012345"].concat()
}

/// The owner keeps a password of a site for the bot.
async fn keep(team: &Team, nina: &AgentId, value: &str) -> Result<()> {
    let password = PutPassword {
        id: SitePasswordId::random(),
        site: format!("https://{}.example", value.len()),
        user: "ana".to_owned(),
        password: Some(Secret::new(value.to_owned())),
        agent_ids: vec![nina.clone()],
        code_key: None,
        by_mail: None,
        ask_each: None,
    };
    let put = team.core.put_site_password(PersonId::owner(), password);
    Ok(put.await?)
}

/// What this person reads of what the bot says when asked, and what they are given back of it.
async fn read_by(
    team: &Team,
    nina: &AgentId,
    person: &PersonId,
    said: &str,
) -> Result<(String, Vec<String>)> {
    let (mut events, id) = begun_by(team, nina, person, said).await?;
    until_done(&mut events, &id, nina).await?;
    let answer = messages(team, &id).await?.pop().context("no answer")?;
    let found = team.core.uncover(person.clone(), id, answer.id).await?;
    Ok((answer.text, found))
}

/// Catches what is covered, or given back, telling one person that another keeps a password they
/// tried from a list.
#[tokio::test]
async fn a_list_of_passwords_tells_nothing_of_what_another_keeps() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let lia = joined(&team, "Lia").await?;
    let mut list: Vec<String> = (0..50).map(|number| format!("palpite{number}")).collect();
    list.insert(20, GUESSED.to_owned());
    let said = format!("echo {} e a senha é {GUESSED}", list.join(", "));

    let before = read_by(&team, &nina, &lia, &said).await?;
    keep(&team, &nina, GUESSED).await?;
    let after = read_by(&team, &nina, &lia, &said).await?;

    ensure!(before == after, "{before:?} then {after:?}");
    // What is said to be a password is covered all the same, kept or not.
    ensure!(!after.0.contains("é futebol10"), "{}", after.0);
    ensure!(after.1 == [GUESSED], "{:?}", after.1);
    Ok(())
}

/// Catches one value that no longer opens leaving every other one in sight.
#[tokio::test]
async fn one_that_does_not_open_leaves_the_others_covered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    keep(&team, &nina, "x9$Lw-Tq4@bN-h6").await?;
    Connection::open(team.database())?.execute("UPDATE site_passwords SET value = x'00'", [])?;
    keep(&team, &nina, KEPT).await?;

    let said = format!("echo entra com {KEPT} agora");
    let (text, found) = read_by(&team, &nina, &PersonId::owner(), &said).await?;
    ensure!(!text.contains(KEPT), "{text}");
    ensure!(found == [KEPT], "{found:?}");
    Ok(())
}

/// Catches a password shown in what a bot says, and one of a person shown to another.
#[tokio::test]
async fn what_another_keeps_is_never_uncovered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    keep(&team, &nina, KEPT).await?;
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
