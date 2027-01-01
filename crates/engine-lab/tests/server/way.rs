//! The program the way each person has it: kept on the server, told to every device of
//! theirs and to no one else.

use super::*;

fn way(set: Value) -> Value {
    json!({"type": "way", "set": set})
}

/// What a device that opens now is told of the person behind this cookie.
async fn told_on_opening(running: &Running, cookie: &str) -> Result<Value> {
    let (mut tab, _) = running.greeted(cookie).await?;
    let arranged = tab.next().await?;
    ensure!(arranged["type"] == "arranged", "then came {arranged}");
    Ok(arranged["order"]["way"].clone())
}

// Catches a change that takes the place of the one made just before it on another device, and
// one person's way shown to another.
#[tokio::test]
async fn two_devices_change_a_way_and_both_changes_are_kept_for_that_person_alone() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let bia = running.joined(&mut owner, "Bia", "viewer").await?;
    let mut phone = running.tab().await?;

    owner.done(way(json!({"sounds": true}))).await?;
    phone.done(way(json!({"opens": "conversas"}))).await?;

    assert_eq!(
        told_on_opening(&running, &running.cookie).await?,
        json!({"opens": "conversas", "sounds": true})
    );
    assert_eq!(told_on_opening(&running, &bia).await?, Value::Null);
    running.server.shutdown().await;
    Ok(())
}
