//! A live call over the socket: what comes and goes, and who may do what with it.

use super::*;

/// The first byte of a frame of the microphone.
const MICROPHONE: u8 = 1;
/// A tenth of a second of what is heard.
const FRAME: usize = 3_200;
/// How the server ends a connection that sent what no page of ours sends.
const POLICY: u16 = 1008;

struct Calling {
    running: Running,
    tab: Tab,
    conversation: String,
}

/// A server with the imitated voice, on, and a conversation with one bot.
async fn calling() -> Result<Calling> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.voice = Some(env!("CARGO_BIN_EXE_fake-voice").into());
    let running = Running::configured(folders, config).await?;
    let mut tab = running.tab().await?;
    tab.done(json!({"type": "voiceInstall", "english": false}))
        .await?;
    tab.workspace_where(|it| it["calls"] == true).await?;
    let nina = tab.new_agent("Nina").await?;
    let conversation = new_id();
    tab.done(create(&conversation, &nina, "echo oi")).await?;
    Ok(Calling {
        running,
        tab,
        conversation,
    })
}

fn call(conversation: &str) -> Value {
    json!({"type": "callStart", "conversationId": conversation, "language": "pt"})
}

fn hang_up(id: &str) -> Value {
    json!({"type": "callHangUp", "callId": id})
}

/// Frames of loud sound and then of silence: something said.
async fn say_something(tab: &mut Tab) -> Result<()> {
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

fn told(news: &'static str) -> impl Fn(&Value) -> bool {
    move |frame| frame["type"] == "call" && frame["news"] == news
}

#[tokio::test]
async fn a_call_goes_over_the_socket_and_is_shown_after_it_ends() -> Result<()> {
    let Calling {
        running,
        mut tab,
        conversation,
    } = calling().await?;
    let started = tab.reply_to(call(&conversation), "callId").await?;
    let id = started.as_str().context("no call")?;
    say_something(&mut tab).await?;
    tab.until(|frame| frame["news"] == "heard" && frame["done"] == true)
        .await?;
    tab.until(told("sentence")).await?;
    tab.done(hang_up(id)).await?;
    let frames = tab.until(|frame| frame["type"] == "calls").await?;
    let kept = &frames.last().context("no frame")?["calls"];
    assert_eq!(kept[0]["id"], id);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn only_the_tab_of_the_call_is_heard_and_only_its_browser_commands_it() -> Result<()> {
    let Calling {
        running,
        mut tab,
        conversation,
    } = calling().await?;
    let started = tab.reply_to(call(&conversation), "callId").await?;
    let id = started.as_str().context("no call")?.to_owned();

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
    second
        .done(json!({"type": "callBack", "callId": id}))
        .await?;
    let frames = second
        .until(|frame| frame["news"] == "state" && frame["state"] == "listening")
        .await?;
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
        conversation,
    } = calling().await?;
    let started = tab.reply_to(call(&conversation), "callId").await?;
    let id = started.as_str().context("no call")?.to_owned();
    for _ in 0..100 {
        say_something(&mut tab).await?;
    }
    tab.done(hang_up(&id)).await?;

    let too_big = vec![MICROPHONE; 16 * 1024];
    tab.socket.send(Message::Binary(too_big.into())).await?;
    let mut unknown = running.tab().await?;
    unknown
        .socket
        .send(Message::Binary(vec![9, 0, 0].into()))
        .await?;
    for mut closed in [tab, unknown] {
        loop {
            match timeout(PATIENCE, closed.socket.next()).await? {
                Some(Ok(Message::Close(close))) => {
                    assert_eq!(close.map(|close| close.code.into()), Some(POLICY));
                    break;
                }
                Some(Ok(_)) => {}
                other => bail!("not closed: {other:?}"),
            }
        }
    }
    running.server.shutdown().await;
    Ok(())
}
