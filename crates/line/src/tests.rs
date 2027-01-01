//! Two lines joined in memory, and what one side says that no side should.

use std::{io, net::SocketAddr, time::Duration};

use anyhow::{Context, Result, ensure};
use bytes::{Bytes, BytesMut};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex},
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};

use super::*;

const PATIENCE: Duration = Duration::from_secs(10);
const MEGABYTE: usize = 1024 * 1024;

fn limits() -> Limits {
    Limits {
        streams: 4,
        window: 2 * INITIAL_WINDOW,
        ping_every: None,
        silence: PATIENCE,
    }
}

struct Side {
    line: Line,
    events: mpsc::Receiver<Event>,
    driving: JoinHandle<io::Result<()>>,
}

impl Side {
    fn over(io: DuplexStream, limits: Limits) -> Self {
        let (line, events, driving) = run(io, limits);
        Self {
            line,
            events,
            driving: tokio::spawn(driving),
        }
    }

    async fn next(&mut self) -> Result<Event> {
        timeout(PATIENCE, self.events.recv())
            .await?
            .context("the line is gone")
    }

    async fn opened(&mut self) -> Result<(Stream, SocketAddr)> {
        match self.next().await? {
            Event::Opened(stream, visitor) => Ok((stream, visitor)),
            Event::Said(said) => anyhow::bail!("said {said:?}"),
        }
    }

    async fn ended(self) -> Result<io::Result<()>> {
        Ok(timeout(PATIENCE, self.driving).await??)
    }
}

fn pair(limits: Limits) -> (Side, Side) {
    let (home, bridge) = duplex(64 * 1024);
    (Side::over(home, limits), Side::over(bridge, limits))
}

fn visitor() -> SocketAddr {
    SocketAddr::from(([203, 0, 113, 5], 1234))
}

/// Bytes that tell their own place, so that a piece lost or moved shows.
fn told(length: usize) -> Vec<u8> {
    (0..length)
        .map(|at| at.to_le_bytes()[0] ^ at.to_le_bytes()[2])
        .collect()
}

/// Writes all of `sent` and ends, while reading all that comes.
async fn exchange(stream: Stream, sent: Vec<u8>) -> Result<Vec<u8>> {
    let (mut from, mut to) = tokio::io::split(stream);
    let writing = async {
        to.write_all(&sent).await?;
        to.shutdown().await
    };
    let mut came = Vec::new();
    let reading = from.read_to_end(&mut came);
    let (written, read) = timeout(PATIENCE, async { tokio::join!(writing, reading) }).await?;
    written?;
    read?;
    Ok(came)
}

#[tokio::test]
async fn bytes_go_both_ways_far_past_the_window_and_end_in_order() -> Result<()> {
    let (mut home, bridge) = pair(limits());
    let visiting = bridge.line.open(visitor()).context("no room")?;
    let (served, from) = home.opened().await?;
    assert_eq!(from, visitor());

    let (there, back) = (told(3 * MEGABYTE), told(MEGABYTE + 7));
    let (came_home, came_back) = tokio::join!(
        exchange(served, back.clone()),
        exchange(visiting, there.clone())
    );
    ensure!(came_home? == there, "not what was sent");
    ensure!(came_back? == back, "not what was answered");

    // Both ended and dropped: the line holds nothing of it.
    assert_eq!((bridge.line.streams(), home.line.streams()), (0, 0));
    bridge.line.close();
    assert!(matches!(home.next().await?, Event::Said(Message::Bye {})));
    home.ended().await??;
    bridge.ended().await??;
    Ok(())
}

#[tokio::test]
async fn a_word_is_not_held_back_by_a_large_file_of_another_connection() -> Result<()> {
    let (mut home, bridge) = pair(limits());
    let mut file = bridge.line.open(visitor()).context("no room")?;
    let (mut served_file, _) = home.opened().await?;
    let mut chat = bridge.line.open(visitor()).context("no room")?;
    let (mut served_chat, _) = home.opened().await?;

    let sending = tokio::spawn(async move { served_file.write_all(&told(8 * MEGABYTE)).await });
    let answering = tokio::spawn(async move {
        let mut word = [0; 4];
        served_chat.read_exact(&mut word).await?;
        served_chat.write_all(&word).await
    });
    let mut read = vec![0; MEGABYTE];
    file.read_exact(&mut read).await?;
    // The file is not read on, and still the word comes and goes.
    chat.write_all(b"ping").await?;
    let mut word = [0; 4];
    timeout(PATIENCE, chat.read_exact(&mut word)).await??;
    assert_eq!(&word, b"ping");
    answering.await??;

    // Dropped with bytes on the way: the other side is told, and stops writing.
    drop(file);
    assert!(timeout(PATIENCE, sending).await??.is_err());
    Ok(())
}

/// Nothing runs between the two, so all of it waits to be written at once.
#[tokio::test]
async fn the_first_bytes_of_a_connection_never_go_before_its_opening() -> Result<()> {
    let (mut home, bridge) = pair(limits());
    let mut gone = bridge.line.open(visitor()).context("no room")?;
    gone.write_all(b"half").await?;
    drop(gone);
    let mut next = bridge.line.open(visitor()).context("no room")?;
    next.write_all(b"word").await?;

    let (mut dropped, _) = home.opened().await?;
    let mut came = [0; 4];
    timeout(PATIENCE, dropped.read_exact(&mut came)).await??;
    assert_eq!(&came, b"half");
    let (mut served, _) = home.opened().await?;
    timeout(PATIENCE, served.read_exact(&mut came)).await??;
    assert_eq!(&came, b"word");
    Ok(())
}

#[tokio::test]
async fn a_line_takes_only_so_many_connections_and_breaks_them_when_it_ends() -> Result<()> {
    let (mut home, bridge) = pair(Limits {
        streams: 1,
        ..limits()
    });
    let mut first = bridge.line.open(visitor()).context("no room")?;
    let (_served, _) = home.opened().await?;
    assert!(bridge.line.open(visitor()).is_none());
    assert_eq!(home.line.streams(), 1);

    home.line.cut();

    assert!(home.ended().await?.is_err());
    let mut byte = [0];
    assert!(timeout(PATIENCE, first.read(&mut byte)).await?.is_err());
    assert!(
        timeout(PATIENCE, first.write_all(&told(MEGABYTE)))
            .await?
            .is_err()
    );
    assert!(bridge.ended().await?.is_err());
    Ok(())
}

#[tokio::test]
async fn a_quiet_line_beats_and_one_that_says_nothing_is_let_go() -> Result<()> {
    let (home, bridge) = duplex(4096);
    let brisk = Limits {
        ping_every: Some(Duration::from_millis(20)),
        silence: Duration::from_millis(400),
        ..limits()
    };
    let beating = Side::over(home, brisk);
    let answering = Side::over(bridge, limits());
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!beating.driving.is_finished());
    assert!(!answering.driving.is_finished());

    let (quiet, _held) = duplex(4096);
    let alone = Side::over(quiet, brisk);
    let ended = alone.ended().await?;
    assert_eq!(
        ended.map_err(|error| error.kind()),
        Err(io::ErrorKind::TimedOut)
    );
    Ok(())
}

/// Frames written by hand to a side that runs, and what it says of them.
async fn told_to(frames: &[Frame]) -> Result<io::Result<()>> {
    let (ours, theirs) = duplex(MEGABYTE);
    let side = Side::over(theirs, limits());
    let (mut from, mut to) = tokio::io::split(ours);
    let draining = tokio::spawn(async move {
        let mut taken = BytesMut::new();
        while from.read_buf(&mut taken).await? > 0 {
            taken.clear();
        }
        io::Result::Ok(())
    });
    let mut written = BytesMut::new();
    for frame in frames {
        frame.encode(&mut written);
    }
    to.write_all(&written).await?;
    to.shutdown().await?;
    let ended = side.ended().await;
    draining.abort();
    ended
}

#[tokio::test]
async fn what_no_side_should_say_ends_the_line() -> Result<()> {
    let open = Frame::new(Kind::Open, 1, &b"203.0.113.5:1"[..]);
    let data = |stream| Frame::new(Kind::Data, stream, vec![0; MAX_PAYLOAD]);
    let too_much = std::iter::once(open.clone())
        .chain((0..9).map(|_| data(1)))
        .collect::<Vec<_>>();
    let grant = Frame::new(Kind::Window, 1, u32::MAX.to_be_bytes().to_vec());
    for frames in [
        vec![open.clone(), open.clone()],
        vec![Frame::new(Kind::Open, 1, &b"nowhere"[..])],
        too_much,
        vec![open.clone(), grant],
        vec![open.clone(), Frame::new(Kind::Window, 1, Bytes::new())],
        vec![Frame::new(Kind::Message, 0, &b"{\"type\":\"other\"}"[..])],
    ] {
        let ended = told_to(&frames).await?;
        let kind = ended.map_err(|error| error.kind());
        assert_eq!(
            kind,
            Err(io::ErrorKind::InvalidData),
            "{:?}",
            frames.first()
        );
    }
    // What is of a connection that is not there is let go by.
    let ended = told_to(&[data(9), Frame::new(Kind::Reset, 9, Bytes::new())]).await?;
    assert_eq!(
        ended.map_err(|error| error.kind()),
        Err(io::ErrorKind::UnexpectedEof)
    );
    Ok(())
}

/// Two sides with one connection open, over which the home then says goodbye: the sides, and the
/// connection as the bridge and as the home hold it.
async fn goodbye_over_one() -> Result<(Side, Side, Stream, Stream)> {
    let (mut home, bridge) = pair(limits());
    let visiting = bridge.line.open(visitor()).context("no room")?;
    let (served, _) = home.opened().await?;
    home.line.close();
    Ok((home, bridge, visiting, served))
}

/// A connection opened while the goodbye of the other side is on its way is refused, never left
/// waiting.
async fn refused(mut late: Stream) -> Result<()> {
    let mut byte = [0];
    let read = timeout(PATIENCE, late.read(&mut byte)).await?;
    assert_eq!(
        read.map_err(|error| error.kind()),
        Err(io::ErrorKind::ConnectionReset)
    );
    Ok(())
}

#[tokio::test]
async fn a_goodbye_waits_for_what_is_open_and_refuses_what_crosses_it() -> Result<()> {
    let (home, bridge, visiting, served) = goodbye_over_one().await?;
    // The bridge has not read it yet.
    let late = bridge.line.open(visitor()).context("no room")?;

    // Bytes and grants of what was open go on after it, far past the window.
    let (came_home, came_back) = tokio::join!(
        exchange(served, told(MEGABYTE)),
        exchange(visiting, told(9))
    );
    ensure!(came_home? == told(9), "lost on the way out");
    ensure!(came_back? == told(MEGABYTE), "lost on the way back");
    refused(late).await?;
    home.ended().await??;
    bridge.ended().await??;
    Ok(())
}

#[tokio::test]
async fn a_goodbye_that_crosses_an_opening_ends_well_for_both() -> Result<()> {
    let (home, bridge) = pair(limits());
    home.line.close();
    let late = bridge.line.open(visitor()).context("no room")?;

    refused(late).await?;
    home.ended().await??;
    bridge.ended().await??;
    Ok(())
}

#[tokio::test]
async fn goodbyes_of_both_sides_that_cross_end_well() -> Result<()> {
    let (home, bridge, visiting, served) = goodbye_over_one().await?;
    bridge.line.close();

    let (came_home, came_back) = tokio::join!(
        exchange(served, told(MEGABYTE)),
        exchange(visiting, told(2 * MEGABYTE))
    );
    ensure!(came_home? == told(2 * MEGABYTE), "lost on the way out");
    ensure!(came_back? == told(MEGABYTE), "lost on the way back");
    home.ended().await??;
    bridge.ended().await??;
    Ok(())
}

/// A side that does not wait to be answered, as one from before: it says goodbye and closes.
#[tokio::test]
async fn a_side_that_closes_right_after_its_goodbye_is_not_an_error() -> Result<()> {
    let goodbye = Frame::new(Kind::Message, 0, &br#"{"type":"bye"}"#[..]);
    told_to(&[goodbye]).await??;
    Ok(())
}

/// Another program reads these: each is written exactly as `docs/line.md` has it.
#[test]
fn each_message_is_written_as_the_protocol_says() -> Result<()> {
    let text = String::from;
    let welcome = |port, account| Message::Welcome {
        name: text("q4x7.example.org"),
        label: text("Home"),
        port,
        ticket_key: text("k"),
        time: 1,
        account,
        homes: None,
        from: None,
        servers: false,
    };
    let reach = Message::Reach {
        house: Some([192, 168, 0, 10].into()),
        house_port: Some(4318),
        internet: None,
        lends: false,
        program: None,
    };
    let lending = Message::Reach {
        house: None,
        house_port: None,
        internet: None,
        lends: true,
        program: None,
    };
    let listed = Message::Welcome {
        name: text("q4x7.example.org"),
        label: text("Home"),
        port: 443,
        ticket_key: text("k"),
        time: 1,
        account: None,
        homes: Some(text("l.s")),
        from: Some([203, 0, 113, 7].into()),
        servers: false,
    };
    for (message, written) in [
        (
            Message::Join(Join::Grant {
                grant: text("g"),
                secret: text("s"),
            }),
            r#"{"type":"join","grant":"g","secret":"s"}"#,
        ),
        (
            Message::Join(Join::Code {
                code: text("KD74MQ"),
            }),
            r#"{"type":"join","code":"KD74MQ"}"#,
        ),
        (
            reach,
            r#"{"type":"reach","house":"192.168.0.10","housePort":4318}"#,
        ),
        (lending, r#"{"type":"reach","lends":true}"#),
        (
            listed,
            r#"{"type":"welcome","name":"q4x7.example.org","label":"Home","port":443,"ticketKey":"k","time":1,"homes":"l.s","from":"203.0.113.7"}"#,
        ),
        (
            Message::Certify {
                value: text("v"),
                proof: text("p"),
            },
            r#"{"type":"certify","value":"v","proof":"p"}"#,
        ),
        (
            Message::Certifying { value: text("v") },
            r#"{"type":"certifying","value":"v"}"#,
        ),
        (Message::Certified {}, r#"{"type":"certified"}"#),
        (Message::Leave {}, r#"{"type":"leave"}"#),
        (
            welcome(4443, Some(text("m…@exemplo.com"))),
            r#"{"type":"welcome","name":"q4x7.example.org","label":"Home","port":4443,"ticketKey":"k","time":1,"account":"m…@exemplo.com"}"#,
        ),
        // Only to a service that said it answers them, so that an older one never gets one.
        (Message::Servers {}, r#"{"type":"servers"}"#),
        (
            Message::ServersAre {
                list: vec![Peer {
                    name: text("b2.example.org"),
                    label: text("Loja"),
                    port: 443,
                    online: false,
                    seen_at: 5,
                    program: Some(text("1.4.0")),
                }],
            },
            r#"{"type":"serversAre","list":[{"name":"b2.example.org","label":"Loja","port":443,"online":false,"seenAt":5,"program":"1.4.0"}]}"#,
        ),
        (
            Message::Introduce {
                to: text("b2.example.org"),
            },
            r#"{"type":"introduce","to":"b2.example.org"}"#,
        ),
        (
            Message::Introduced {
                to: text("b2.example.org"),
                pass: None,
            },
            r#"{"type":"introduced","to":"b2.example.org"}"#,
        ),
        (Message::Invite {}, r#"{"type":"invite"}"#),
        (
            Message::Invited {
                word: text("w"),
                seconds: 600,
            },
            r#"{"type":"invited","word":"w","seconds":600}"#,
        ),
        (
            Message::Join(Join::Invite { invite: text("w") }),
            r#"{"type":"join","invite":"w"}"#,
        ),
    ] {
        assert_eq!(serde_json::to_string(&message)?, written);
        assert_eq!(serde_json::from_str::<Message>(written)?, message);
    }
    // A bridge that says no port is at the first one.
    let short =
        r#"{"type":"welcome","name":"q4x7.example.org","label":"Home","ticketKey":"k","time":1}"#;
    assert_eq!(serde_json::from_str::<Message>(short)?, welcome(443, None));
    Ok(())
}

#[test]
fn what_joins_an_account_never_shows_in_a_log() {
    let grant = Message::Join(Join::Grant {
        grant: "the-grant".to_owned(),
        secret: "the-secret".to_owned(),
    });
    let code = Message::Join(Join::Code {
        code: "KD74MQ".to_owned(),
    });

    let shown = format!("{grant:?} {code:?}");

    assert_eq!(shown, "Join(Grant) Join(Code)");
}

#[test]
fn only_the_digest_of_a_challenge_goes_in_a_record() {
    let digest = "a-_Z".repeat(10) + "abc";
    assert!(is_challenge_value(&digest));
    for other in ["", "abc", &"a".repeat(42), &"a".repeat(44), &"=".repeat(43)] {
        assert!(!is_challenge_value(other), "{other}");
    }
}
