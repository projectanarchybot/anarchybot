//! A live call over the socket: what comes and goes, and who may do what with it.

use super::*;

/// The first byte of a frame of the microphone.
const MICROPHONE: u8 = 1;
/// The first byte of a picture of what the person shows.
const PICTURE: u8 = 3;
/// A tenth of a second of what is heard.
const FRAME: usize = 3_200;
/// How the server ends a connection that sent what no page of ours sends.
const POLICY: u16 = 1008;

struct Calling {
    running: Running,
    tab: Tab,
    conversation: String,
    id: String,
}

/// A server with the imitated voice, on, and a call just answered.
async fn calling() -> Result<Calling> {
    let (running, mut tab) = voiced().await?;
    let nina = tab.new_agent("Nina").await?;
    let conversation = new_id();
    tab.done(create(&conversation, &nina, "echo oi")).await?;
    let started = tab.reply_to(call(&conversation), "callId").await?;
    let id = started.as_str().context("no call")?.to_owned();
    Ok(Calling {
        running,
        tab,
        conversation,
        id,
    })
}

pub(super) fn call(conversation: &str) -> Value {
    json!({"type": "callStart", "conversationId": conversation, "language": "pt"})
}

pub(super) fn hang_up(id: &str) -> Value {
    json!({"type": "callHangUp", "callId": id})
}

/// Frames of loud sound and then of silence: something said.
pub(super) async fn say_something(tab: &mut Tab) -> Result<()> {
    let loud = 2_000_i16.to_le_bytes().repeat(FRAME / 2);
    let quiet = vec![0; FRAME];
    let said = std::iter::repeat_n(&loud, 4).chain(std::iter::repeat_n(&quiet, 7));
    for sound in said {
        let mut frame = vec![MICROPHONE];
        frame.extend(sound);
        tab.socket.send(Message::Binary(frame.into())).await?;
    }
    Ok(())
}

pub(super) fn told(news: &'static str) -> impl Fn(&Value) -> bool {
    move |frame| frame["type"] == "call" && frame["news"] == news
}

#[tokio::test]
async fn a_call_goes_over_the_socket_and_is_shown_after_it_ends() -> Result<()> {
    let Calling {
        running,
        mut tab,
        id,
        ..
    } = calling().await?;
    say_something(&mut tab).await?;
    tab.until(|frame| frame["news"] == "heard" && frame["done"] == true)
        .await?;
    tab.until(told("sentence")).await?;
    tab.done(hang_up(&id)).await?;
    let frames = tab.until(|frame| frame["type"] == "calls").await?;
    let kept = &frames.last().context("no frame")?["calls"];
    assert_eq!(kept[0]["id"], id.as_str());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn only_the_tab_of_the_call_is_heard_and_only_its_browser_commands_it() -> Result<()> {
    let Calling {
        running,
        tab,
        conversation,
        id,
    } = calling().await?;

    let mut second = running.tab().await?;
    second.refused(call(&conversation)).await?;
    say_something(&mut second).await?;

    let other = running.get(&running.enter, &[]).await?.cookie()?;
    let mut stranger = running.connect_as(&other).await?;
    stranger = stranger.begun(json!({"type": "start", "open": []})).await?;
    stranger.refused(hang_up(&id)).await?;
    stranger
        .refused(json!({"type": "callBack", "callId": id}))
        .await?;

    // The line of the first falls, and another tab of the same browser takes the call up.
    drop(tab);
    let mut frames = second
        .done(json!({"type": "callBack", "callId": id}))
        .await?;
    // The line is told beside the reply, so it may already be here.
    let listening = |frame: &Value| frame["news"] == "state" && frame["state"] == "listening";
    if !frames.iter().any(listening) {
        frames.extend(second.until(listening).await?);
    }
    assert!(
        !frames.iter().any(|frame| frame["news"] == "heard"),
        "{frames:?}"
    );
    second.done(hang_up(&id)).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn sound_too_fast_is_dropped_and_a_frame_no_page_sends_ends_the_tab() -> Result<()> {
    let Calling {
        running,
        mut tab,
        id,
        ..
    } = calling().await?;
    for _ in 0..100 {
        say_something(&mut tab).await?;
    }
    // Every tab is told when no call is left, also one that is still being greeted: the next
    // one is opened only once that was said.
    let over = |frame: &Value| frame["type"] == "phone" && frame["phone"] == json!({});
    if !tab.done(hang_up(&id)).await?.iter().any(over) {
        tab.until(over).await?;
    }

    let too_big = vec![MICROPHONE; 16 * 1024];
    tab.socket.send(Message::Binary(too_big.into())).await?;
    let mut unknown = running.tab().await?;
    unknown
        .socket
        .send(Message::Binary(vec![9, 0, 0].into()))
        .await?;
    for closed in [tab, unknown] {
        ended_by_policy(closed).await?;
    }
    running.server.shutdown().await;
    Ok(())
}

async fn ended_by_policy(mut tab: Tab) -> Result<()> {
    loop {
        match timeout(PATIENCE, tab.socket.next()).await? {
            Some(Ok(Message::Close(close))) => {
                assert_eq!(close.map(|close| close.code.into()), Some(POLICY));
                return Ok(());
            }
            Some(Ok(_)) => {}
            other => bail!("not closed: {other:?}"),
        }
    }
}

/// A frame of what is shown: the start of a JPEG and `more` bytes.
fn picture(more: usize) -> Message {
    let mut frame = vec![PICTURE, 0xFF, 0xD8, 0xFF];
    frame.extend(std::iter::repeat_n(7, more));
    Message::Binary(frame.into())
}

#[tokio::test]
async fn a_picture_bigger_than_the_limit_ends_the_tab() -> Result<()> {
    let Calling {
        running,
        mut tab,
        id,
        ..
    } = calling().await?;
    tab.socket.send(picture(1000)).await?;
    say_something(&mut tab).await?;
    tab.until(told("sentence")).await?;
    tab.done(hang_up(&id)).await?;
    tab.socket.send(picture(400 * 1024)).await?;
    ended_by_policy(tab).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn how_a_person_has_the_voice_is_kept_and_only_a_listed_speed_is_taken() -> Result<()> {
    let Calling {
        running, mut tab, ..
    } = calling().await?;
    let own = json!({"type": "voiceOwn"});
    assert_eq!(
        tab.reply_to(own.clone(), "voiceOwn").await?,
        json!({"wait": "normal", "speed": 100, "reads": false})
    );
    let chosen = json!({"wait": "long", "speed": 125, "reads": true});
    tab.done(json!({"type": "setVoiceOwn", "own": chosen}))
        .await?;
    assert_eq!(tab.reply_to(own.clone(), "voiceOwn").await?, chosen);
    let strange = json!({"wait": "long", "speed": 110, "reads": true});
    let refused = tab.done(json!({"type": "setVoiceOwn", "own": strange}));
    assert!(refused.await.is_err());
    assert_eq!(tab.reply_to(own, "voiceOwn").await?, chosen);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_sample_is_only_of_a_voice_of_the_list() -> Result<()> {
    let Calling { running, .. } = calling().await?;
    let cookie = [("Cookie", running.cookie.as_str())];
    let listed = running
        .get("/speak/voice/mary?language=pt", &cookie)
        .await?;
    assert_eq!(listed.status, 200);
    let other = running
        .get("/speak/voice/rafael?language=pt", &cookie)
        .await?;
    assert_eq!(other.status, 400);
    running.server.shutdown().await;
    Ok(())
}
