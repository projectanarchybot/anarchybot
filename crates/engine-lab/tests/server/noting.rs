//! Notes of a meeting of people over the real server: the pieces of sound go by HTTP, each is
//! heard and erased, and what comes of it is the record of a meeting of whoever took them.

use anarchy_voice::wav_file;

use super::*;

/// A second of what is heard.
fn piece() -> Vec<u8> {
    wav_file(16_000, &[0; 32_000])
}

impl Running {
    async fn noted(&self, cookie: &str, id: &str, number: u32, sound: &[u8]) -> Result<u16> {
        let origin = format!("http://{}", self.host);
        let headers = [("Origin", origin.as_str()), ("Cookie", cookie)];
        let path = format!("/noting/{id}/{number}");
        Ok(self.request("POST", &path, &headers, sound).await?.status)
    }

    /// The sound that stays on the disk.
    fn sounds_left(&self) -> usize {
        let folder = self.folders.root.path().join("data/noting");
        fs::read_dir(folder).into_iter().flatten().count()
    }
}

fn start(conversation: &str) -> Value {
    json!({"type": "notingStart", "conversationId": conversation, "title": "Reunião anotada"})
}

fn finish(id: &str) -> Value {
    json!({"type": "notingFinish", "id": id, "today": "2026-12-23"})
}

/// A conversation of this tab's person, and notes begun in it.
async fn noting_in(tab: &mut Tab, agent: &str) -> Result<(String, String)> {
    let conversation = new_id();
    tab.done(create(&conversation, agent, "echo oi")).await?;
    let id = tab.reply_to(start(&conversation), "notingId").await?;
    Ok((conversation, id.as_str().context("no id")?.to_owned()))
}

#[tokio::test]
async fn two_people_take_notes_at_once_and_each_gets_their_record() -> Result<()> {
    let (running, mut owner) = voiced().await?;
    let nina = owner.new_agent("Nina").await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (mut bia, _) = running.greeted(&cookie).await?;
    let (mine, id) = noting_in(&mut owner, &nina).await?;
    let (_, of_bia) = noting_in(&mut bia, &nina).await?;
    let owner_cookie = running.cookie.clone();

    for number in [0, 1] {
        assert_eq!(
            running.noted(&owner_cookie, &id, number, &piece()).await?,
            204
        );
        assert_eq!(
            running.noted(&cookie, &of_bia, number, &piece()).await?,
            204
        );
    }
    // One sent again, as after a fallen network, is taken and not heard again.
    assert_eq!(running.noted(&owner_cookie, &id, 1, &piece()).await?, 204);
    // Nobody adds to the notes of another, nor sums them up.
    assert_eq!(running.noted(&cookie, &id, 2, &piece()).await?, 404);
    assert!(bia.reply_to(finish(&id), "noted").await.is_err());
    assert_eq!(
        running.noted(&owner_cookie, &id, 2, b"not a sound").await?,
        422
    );
    assert_eq!(running.sounds_left(), 0);

    let mut frames = owner.done(finish(&id)).await?;
    assert_eq!(frames.last().context("no reply")?["noted"], true);
    // The news of the record may come before the reply or after it.
    if !frames.iter().any(|frame| frame["type"] == "meetings") {
        frames.extend(owner.until(|frame| frame["type"] == "meetings").await?);
    }
    let meetings = frames.iter().find(|frame| frame["type"] == "meetings");
    let told = &meetings.context("not told")?["meetings"][0];
    assert_eq!(told["noted"], true);
    assert_eq!(told["conversationId"], mine.as_str());
    assert_eq!(told["summary"], "Combinaram o passeio de sábado.");
    assert_eq!(told["points"][0]["kind"], "decided");
    assert_eq!(told["points"][1]["due"], "2026-12-26");
    // As long as what was heard: two seconds, the repeated piece counted once.
    let lasted = told["endedAt"].as_i64().zip(told["startedAt"].as_i64());
    assert_eq!(lasted.map(|(end, start)| end - start), Some(2000));
    // A task becomes a thing of the board only at a touch.
    let meeting = told["id"].as_str().context("no id")?;
    owner
        .done(json!({"type": "meetingConfirm", "id": meeting}))
        .await?;
    // Finished once.
    assert!(owner.reply_to(finish(&id), "noted").await.is_err());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn silence_leaves_nothing_and_a_conversation_that_keeps_nothing_takes_none() -> Result<()> {
    let (running, mut owner) = voiced().await?;
    let nina = owner.new_agent("Nina").await?;
    let (_, id) = noting_in(&mut owner, &nina).await?;
    assert_eq!(owner.reply_to(finish(&id), "noted").await?, false);

    let conversation = new_id();
    let mut unkept = create(&conversation, &nina, "echo oi");
    unkept["keepsNothing"] = json!(true);
    owner.done(unkept).await?;
    assert!(
        owner
            .reply_to(start(&conversation), "notingId")
            .await
            .is_err()
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn sound_left_by_a_server_that_fell_is_erased_when_it_starts() -> Result<()> {
    let folders = Folders::new()?;
    let left = folders.root.path().join("data/noting");
    fs::create_dir_all(&left)?;
    fs::write(left.join("left.wav"), piece())?;
    let config = folders.config(PING_EVERY);
    let running = Running::configured(folders, config).await?;
    assert_eq!(running.sounds_left(), 0);
    running.server.shutdown().await;
    Ok(())
}

/// What the apps send to spare the way. A server that keeps it as it came has players that sound
/// noise, and one that cannot read it loses what was said.
#[tokio::test]
async fn a_recording_sent_as_opus_is_heard_and_kept_as_the_wav_it_holds() -> Result<()> {
    let (running, mut tab) = voiced().await?;
    let nina = tab.new_agent("Nina").await?;
    let (conversation, id) = noting_in(&mut tab, &nina).await?;
    let opus = include_bytes!("../../../voice/testdata/tone.ogg");
    let cookie = running.cookie.clone();
    let origin = format!("http://{}", running.host);
    let headers = [("Origin", origin.as_str()), ("Cookie", cookie.as_str())];

    assert_eq!(running.noted(&cookie, &id, 0, opus).await?, 204);
    let path = format!("/hear?conversation={conversation}&name=gravacao.wav");
    let answer = running.request("POST", &path, &headers, opus).await?;
    assert_eq!(answer.status, 200);
    let heard: Value = serde_json::from_str(&answer.body)?;
    // A second of sound at 32 KB, not the few KB that came.
    assert!(heard["attachment"]["bytes"].as_u64().context("no size")? > 30_000);
    let kept = heard["attachment"]["id"].as_str().context("no id")?;
    let file = running.get(&format!("/files/{kept}"), &headers).await?;
    assert!(file.body.starts_with("RIFF"));

    // One cut in the middle is refused, not kept in part as if it were whole.
    let cut = opus.get(..200).context("a piece")?;
    let refused = running.request("POST", &path, &headers, cut).await?;
    assert_eq!(refused.status, 422);
    assert_eq!(running.noted(&cookie, &id, 1, cut).await?, 422);
    running.server.shutdown().await;
    Ok(())
}
