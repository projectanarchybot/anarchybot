//! A live call over the socket: what comes and goes, and who may do what with it.

use anarchy_server::{export, restore};
use engine_lab::files_under;
use flate2::read::GzDecoder;
use tar::Archive;

use super::{
    care::{care, started_again},
    moving::download,
    *,
};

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

/// What a recording is called, before the name of the bot.
const RECORDING: &str = "Ligação com";

/// Catches the recording of one person reaching another who reads the same conversation, by what
/// is told, what is opened, the list of files or the address of the file, and one that stays on
/// the server after who made it was put out.
#[tokio::test]
async fn a_recording_is_of_who_made_it_alone() -> Result<()> {
    let (running, mut owner) = voiced().await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (mut bia, me) = running.greeted(&cookie).await?;
    let nina = owner.new_agent("Nina").await?;
    let conversation = new_id();
    // Begun by the owner, so that both read it. One bot, since a group is called only in a meeting.
    owner.done(create(&conversation, &nina, "echo oi")).await?;
    let open = json!({"type": "open", "conversationId": conversation});
    owner.done(open.clone()).await?;
    // Only who has the conversation open is told of its files.
    bia.done(open.clone()).await?;

    let started = bia.reply_to(call(&conversation), "callId").await?;
    let id = started.as_str().context("no call")?.to_owned();
    let file = record_something(&mut bia, &id, true).await?;
    bia.done(hang_up(&id)).await?;

    // Everything the owner was told until now comes before the answers.
    let mut seen = owner.done(open.clone()).await?;
    seen.extend(owner.done(json!({"type": "files"})).await?);
    let seen = json!(seen).to_string();
    assert!(!seen.contains(&file) && !seen.contains(RECORDING), "{seen}");
    let address = format!("/files/{file}");
    let owners = running
        .get(&address, &[("Cookie", &running.cookie)])
        .await?;
    assert_eq!(owners.status, 404);
    let hers = running.get(&address, &[("Cookie", &cookie)]).await?;
    assert_eq!(hers.status, 200);
    let (mut again, _) = running.greeted(&cookie).await?;
    let mut shown = again.done(open).await?;
    shown.retain(|frame| frame["type"] == "conversation");
    assert!(json!(shown).to_string().contains(&file), "{shown:?}");

    owner
        .done(json!({"type": "removePerson", "id": me["id"]}))
        .await?;
    assert!(sounds_in(running.folders.root.path())?.is_empty());
    running.server.shutdown().await;
    Ok(())
}

/// Catches a recording left behind by the way back to a copy or by the move to another machine.
#[tokio::test]
async fn a_recording_comes_back_from_a_copy_and_moves_with_the_server() -> Result<()> {
    let Calling {
        running,
        mut tab,
        conversation,
        id,
    } = calling().await?;
    let address = format!("/files/{}", record_something(&mut tab, &id, false).await?);
    // A second one waits in the bin, and moves as well.
    let binned = record_something(&mut tab, &id, false).await?;
    tab.done(json!({"type": "removeAttachment", "conversationId": conversation, "id": binned}))
        .await?;
    tab.done(hang_up(&id)).await?;

    let password = "uma senha guardada";
    let question = json!({"type": "downloadCopy", "password": password});
    let given = care(&mut tab, question).await?;
    let place = given["address"].as_str().context("no address")?;
    let (status, head, copy) = download(&running, place).await?;
    assert_eq!(status, 200, "{head}");
    let sent = running.changing("POST", "/own-copy", &copy).await?;
    assert_eq!(sent.status, 201);
    care(&mut tab, json!({"type": "openCopy", "password": password})).await?;
    let running = started_again(running, &mut tab, json!({"type": "goBackOpened"})).await?;
    let found = running
        .get(&address, &[("Cookie", &running.cookie)])
        .await?;
    assert_eq!(found.status, 200);

    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let root = folders.root.path();
    let (data, into) = (root.join("data"), root.join("move.tar.gz"));
    export(&data, None, None, &into, |_| {})?;
    // What is restored is the database in the package, with the files beside it.
    let unpacked = root.join("unpacked");
    Archive::new(GzDecoder::new(fs::File::open(&into)?)).unpack(&unpacked)?;
    let database = files_under(&unpacked)?
        .into_iter()
        .find(|path| path.extension().is_some_and(|one| one == "db"))
        .context("no database in the package")?;
    let there = root.join("there");
    restore(&there, None, &database)?;
    let sounds = sounds_in(&there)?;
    assert_eq!(sounds.len(), 2);
    // Of the server alone: a bot that runs as another user opens none.
    #[cfg(unix)]
    for sound in sounds {
        use std::os::unix::fs::PermissionsExt;

        assert_eq!(fs::metadata(&sound)?.permissions().mode() & 0o777, 0o600);
    }
    Ok(())
}

/// The recordings on the disk under `folder`.
fn sounds_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut sounds = files_under(folder)?;
    sounds.retain(|path| path.extension().is_some_and(|one| one == "wav"));
    Ok(sounds)
}

/// Records the call, or stops.
fn record(id: &str, on: bool) -> Value {
    json!({"type": "callRecord", "callId": id, "on": on})
}

/// Records what is said, stops, and gives the id of the file of the recording.
async fn record_something(tab: &mut Tab, id: &str, said: bool) -> Result<String> {
    tab.done(record(id, true)).await?;
    say_something(tab).await?;
    if said {
        tab.until(|frame| frame["news"] == "heard" && frame["done"] == true)
            .await?;
    }
    tab.done(record(id, false)).await?;
    let told = tab
        .until(|frame| {
            frame["type"] == "attachments" && frame["attachments"][0]["recorded"].is_object()
        })
        .await?;
    let files = told.last().context("no frame")?["attachments"].as_array();
    // The latest of them is the one just made.
    let told = files.and_then(|files| files.last()).context("no file")?;
    Ok(told["id"].as_str().context("no file")?.to_owned())
}
