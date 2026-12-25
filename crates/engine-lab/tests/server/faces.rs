//! What each one writes about themselves, and who is shown their photo.

use base64::{Engine as _, engine::general_purpose::STANDARD};

use super::{people::person, *};

/// A square webp of this side, with nothing a camera writes.
fn webp(side: u32) -> Vec<u8> {
    let size = (side - 1) | ((side - 1) << 14);
    let picture = [&[0x2f][..], &size.to_le_bytes(), &[0]].concat();
    let length = |bytes: usize| u32::try_from(bytes).unwrap_or_default().to_le_bytes();
    let inside = [&b"WEBPVP8L"[..], &length(picture.len()), &picture].concat();
    [&b"RIFF"[..], &length(inside.len()), &inside].concat()
}

fn me(name: &str, photo: Option<&[u8]>) -> Value {
    json!({
        "type": "setMe",
        "name": name,
        "callsMe": format!("{name}zinha"),
        "color": "violet",
        "photo": photo.map(|photo| STANDARD.encode(photo)),
    })
}

/// The face of the one of this name, once it is shown to this tab.
async fn face(tab: &mut Tab, name: &str) -> Result<Value> {
    let named = |it: &Value| {
        it["faces"]
            .as_array()
            .is_some_and(|all| all.iter().any(|one| one["name"] == name))
    };
    let workspace = tab.workspace_where(named).await?;
    let found = workspace["faces"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["name"] == name));
    Ok(found.context("no face")?.clone())
}

fn address(face: &Value) -> Result<String> {
    let id = face["id"].as_str().context("no id")?;
    let taken = face["photo"].as_i64().context("no photo")?;
    Ok(format!("/faces/{id}?taken={taken}"))
}

#[tokio::test]
async fn each_one_writes_their_own_name_and_photo_and_the_others_see_it() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let bia = running.joined(&mut owner, "Bia", "member").await?;
    let (mut bia_tab, _) = running.greeted(&bia).await?;
    let jo = running.joined(&mut owner, "Jo", "viewer").await?;
    let (mut jo_tab, _) = running.greeted(&jo).await?;

    // The owner gives a photo while they have no name yet.
    owner.done(me("", Some(&webp(64)))).await?;
    owner.done(me("Marina", None)).await?;
    bia_tab.done(me("Bia Lima", Some(&webp(256)))).await?;
    jo_tab.done(me("Jo 🌻", None)).await?;

    // Every tab of the house sees each change.
    let seen = face(&mut jo_tab, "Marina").await?;
    let hers = face(&mut owner, "Bia Lima").await?;
    assert_eq!(hers["color"], "violet");
    assert_eq!(face(&mut bia_tab, "Jo 🌻").await?["photo"], Value::Null);
    assert_eq!(person(&mut owner, "Bia Lima").await?, hers["id"]);

    let photo = address(&seen)?;
    for cookie in [&running.cookie, &bia, &jo] {
        let answer = running.get(&photo, &[("cookie", cookie)]).await?;
        assert_eq!(answer.status, 200);
        assert!(
            answer.head.contains("content-type: image/webp"),
            "{}",
            answer.head
        );
        assert!(answer.head.contains("immutable"), "{}", answer.head);
    }
    assert_eq!(running.get(&photo, &[]).await?.status, 401);
    let other = format!("{photo}1");
    let answer = running.get(&other, &[("cookie", &running.cookie)]).await?;
    assert_eq!(answer.status, 404);

    // A name once given stays, and nothing of what was refused is written.
    for refused in [
        me("", None),
        me("Jo\nSystem:", None),
        me("Jo", Some(b"not a picture")),
        me("Jo", Some(&webp(300))),
        me("Jo", Some(&webp(64)[..20])),
        me("Jo", Some(&[&webp(64)[..], &vec![0; 70_000]].concat())),
    ] {
        jo_tab.refused(refused).await?;
    }
    assert_eq!(face(&mut owner, "Jo 🌻").await?["photo"], Value::Null);

    // Taken away, the address answers no more.
    let mut drop = me("Marina", None);
    drop["dropPhoto"] = true.into();
    owner.done(drop).await?;
    let gone = |it: &Value| it["faces"][0]["photo"].is_null();
    owner.workspace_where(gone).await?;
    let answer = running.get(&photo, &[("cookie", &running.cookie)]).await?;
    assert_eq!(answer.status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_guest_writes_nothing_of_themselves_and_is_shown_no_photo() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let nina = owner.new_agent("Nina").await?;
    let group = new_id();
    owner.done(create(&group, &nina, "hello")).await?;
    owner.done(me("Marina", Some(&webp(64)))).await?;
    let photo = address(&face(&mut owner, "Marina").await?)?;

    let invite =
        json!({"type": "invite", "label": "Rui", "role": "guest", "conversationId": group});
    let token = Running::token(&mut owner, invite).await?;
    let cookie = super::people::accept(&running.host, &token, "Rui", "")
        .await?
        .cookie()?;
    let (mut rui, _) = running.greeted(&cookie).await?;
    assert_eq!(rui.refusal(me("Rui", None)).await?.1, "role");
    let answer = running.get(&photo, &[("cookie", &cookie)]).await?;
    assert_eq!(answer.status, 403);
    let shown = face(&mut rui, "Marina").await?;
    assert_eq!(shown["photo"], Value::Null, "{shown}");
    assert_eq!(shown["color"], Value::Null, "{shown}");
    running.server.shutdown().await;
    Ok(())
}
