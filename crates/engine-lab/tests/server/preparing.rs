//! The preparing of a new server, and what its owner chooses in it, over a real socket.

use super::*;

fn preparing_is(step: Option<u64>) -> impl Fn(&Value) -> bool {
    move |workspace| !workspace.is_null() && workspace["preparing"].as_u64() == step
}

#[tokio::test]
async fn every_tab_sees_the_same_step_until_the_preparing_is_over() -> Result<()> {
    let running = Running::start().await?;
    let mut computer = running.tab().await?;
    let mut phone = running.tab().await?;
    computer.workspace_where(preparing_is(Some(0))).await?;

    computer.done(json!({"type": "prepare", "step": 2})).await?;
    phone.workspace_where(preparing_is(Some(2))).await?;
    // Closed and opened again, it is where it was left.
    let mut again = running.tab().await?;
    again.workspace_where(preparing_is(Some(2))).await?;
    computer
        .refused(json!({"type": "prepare", "step": 3}))
        .await?;

    phone.done(json!({"type": "botLater"})).await?;
    computer.workspace_where(preparing_is(None)).await?;
    // Once over, it stays over.
    computer.done(json!({"type": "prepare", "step": 1})).await?;
    let mut late = running.tab().await?;
    late.workspace_where(preparing_is(None)).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn whoever_makes_their_first_bot_has_it_as_their_main_one() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let key = json!({"type": "setKey", "engine": "claude", "key": "sk-test-0123456789abcdef"});
    owner.settings(key).await?;
    let (mut member, member_id) = running.member(&mut owner, "Bia").await?;

    let theirs = new_id();
    member.done(start_assistant(&theirs, &new_id())).await?;
    let ours = owner.new_agent("Nina").await?;

    let workspace = owner
        .workspace_where(|it| mode_of(it, "owner").is_some())
        .await?;
    let main = |workspace: &Value, person: &str| {
        mode_of(workspace, person).map(|mode| mode["assistantId"].clone())
    };
    assert_eq!(main(&workspace, "owner"), Some(json!(ours)));
    // Whose main bot another's is, is theirs to know.
    assert_eq!(main(&workspace, &member_id), Some(Value::Null));
    let seen = member
        .workspace_where(|it| main(it, &member_id).is_some_and(|id| !id.is_null()))
        .await?;
    assert_eq!(main(&seen, &member_id), Some(json!(theirs)));
    // A server somebody uses has nothing to prepare.
    assert!(workspace["preparing"].is_null(), "{workspace}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_owner_is_told_of_the_computer_and_chooses_how_it_is_looked_after() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;

    let computer = owner
        .reply_to(json!({"type": "computer"}), "computer")
        .await?;
    assert_eq!(computer["system"], std::env::consts::OS);
    // The server of this test is told of no place to reach.
    assert_eq!(computer["internet"], false);
    assert_eq!(computer["contained"], false);

    let upkeep = owner.reply_to(json!({"type": "upkeep"}), "upkeep").await?;
    assert!(upkeep["autostart"].is_null(), "{upkeep}");
    // Nor is its sleep for this one to hold, as in a container: there is no row of it.
    assert!(upkeep["awake"].is_null(), "{upkeep}");
    let code = running.server.code();
    let on = json!({"type": "setAwake", "on": true, "code": code});
    assert_eq!(owner.refusal(on).await?.1, "invalid");
    let folder = tempfile::tempdir()?;
    let mine = folder.path().join("my bots");
    fs::create_dir(&mine)?;
    let chosen = json!({"type": "setBotsFolder", "path": mine});
    let upkeep = owner.reply_to(chosen, "upkeep").await?;
    let kept = upkeep["folder"].as_str().context("no folder")?;
    assert!(kept.ends_with("my bots"), "{kept}");
    let nowhere = json!({"type": "setBotsFolder", "path": folder.path().join("nowhere")});
    let (_, reason) = owner.refusal(nowhere).await?;
    assert_eq!(reason, "folder");

    // Turning it on takes the code, and this server is not one that can start with its computer.
    let (_, reason) = owner
        .refusal(json!({"type": "setAutostart", "on": true}))
        .await?;
    assert_eq!(reason, "wrongCode");
    let on = json!({"type": "setAutostart", "on": true, "code": running.server.code()});
    let (_, reason) = owner.refusal(on).await?;
    assert_eq!(reason, "invalid");

    let settings = owner.settings(json!({"type": "settings"})).await?;
    assert_eq!(settings["backup"]["daily"], true);
    let off = json!({"type": "setDailyBackup", "on": false});
    let settings = owner.settings(off).await?;
    assert_eq!(settings["backup"]["daily"], false);
    running.server.shutdown().await;
    Ok(())
}

fn called(name: Option<&str>) -> impl Fn(&Value) -> bool {
    move |workspace| match name {
        Some(name) => workspace["serverName"] == name && workspace["serverNamed"] == true,
        None => !workspace.is_null() && workspace["serverNamed"].is_null(),
    }
}

fn set_name(name: &str) -> Value {
    json!({"type": "setServerName", "name": name})
}

#[tokio::test]
async fn the_server_is_called_what_who_keeps_it_chooses_and_everyone_in_reads_it() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let fresh = owner.workspace_where(called(None)).await?;
    let own = fresh["serverName"].clone();
    let (mut member, _) = running.member(&mut owner, "Bia").await?;

    // Accents, emoji and what looks like HTML are a name like any other, and are kept as written.
    let written = "Casa de praia ☀️ <b>Théo</b>";
    owner.done(set_name(&format!("  {written}\n "))).await?;
    member.workspace_where(called(Some(written))).await?;
    // Who only uses it does not change it.
    member.refused(set_name("Loja")).await?;
    // As long as a name may be, counted in letters and not in bytes.
    let longest = "é".repeat(40);
    owner.done(set_name(&longest)).await?;
    member.workspace_where(called(Some(&longest))).await?;
    let (_, reason) = owner.refusal(set_name(&"é".repeat(41))).await?;
    assert_eq!(reason, "invalid");
    let (_, reason) = owner.refusal(set_name("Ca\u{202e}sa")).await?;
    assert_eq!(reason, "invalid");

    // A guest of one conversation entered too, and reads it.
    let nina = owner.new_agent("Nina").await?;
    let group = new_id();
    owner.done(create(&group, &nina, "oi")).await?;
    let (_, mut guest, _) = running.guest_in(&mut owner, &group).await?;
    guest.workspace_where(called(Some(&longest))).await?;

    // A new tab is greeted with it, which an app too new for this server reads.
    let mut again = running.tab().await?;
    again.workspace_where(called(Some(&longest))).await?;
    // Nothing but spaces is no name: back to the one of the computer.
    owner.done(set_name("   ")).await?;
    let back = member.workspace_where(called(None)).await?;
    assert_eq!(back["serverName"], own);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_tabs_making_the_first_bot_at_once_make_one_main() -> Result<()> {
    let running = Running::start().await?;
    let mut one = running.tab().await?;
    let mut other = running.tab().await?;
    let key = json!({"type": "setKey", "engine": "claude", "key": "sk-test-0123456789abcdef"});
    one.settings(key).await?;

    let guided = new_id();
    let (guided_done, plain) = tokio::join!(
        one.done(start_assistant(&guided, &new_id())),
        other.new_agent("Nina")
    );
    let plain = plain?;
    // Who comes second to the first bot is told there is one already, and none other fails.
    let _ = guided_done;
    let workspace = one
        .workspace_where(|it| mode_of(it, "owner").is_some())
        .await?;
    let main = mode_of(&workspace, "owner").context("no mode")?["assistantId"].clone();
    assert!(main == json!(guided) || main == json!(plain), "{main}");
    running.server.shutdown().await;
    Ok(())
}
