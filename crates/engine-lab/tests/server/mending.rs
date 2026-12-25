//! Mending and taking away what was said, with two screens on the same conversation, a restart
//! in the middle and a long conversation.

use std::time::Instant;

use rusqlite::{Connection, params};

use super::{notices::restarted, *};

/// How long mending the last message of a long conversation may take.
const MENDED_WITHIN: Duration = Duration::from_millis(100);
/// A person mends after reading the answer: by then the server has done all that ends it.
const READING: Duration = Duration::from_millis(500);

fn mend(id: &str, message: &str, text: &str) -> Value {
    json!({"type": "mend", "conversationId": id, "messageId": message, "message": written(text)})
}

fn says(view: &View, asked: &str, answer: &str) -> bool {
    view.is_whole(2) && view.messages[0].1 == asked && view.messages[1].1 == answer
}

/// A conversation with the bot of a server that just started, after its first exchange.
async fn begun(asked: &str) -> Result<(Team, String, View)> {
    let mut team = Team::start().await?;
    let (id, view) = team.answered(asked).await?;
    Ok((team, id, view))
}

/// Follows a conversation until the mended words are all there, refusing any frame that still
/// carries `gone`.
async fn read_without(tab: &mut Tab, id: &str, view: &mut View, gone: &str) -> Result<()> {
    while !says(view, "echo margarida", "margarida") {
        let frame = tab.next().await?;
        ensure!(!frame.to_string().contains(gone), "{frame}");
        view.take(id, &frame);
    }
    Ok(())
}

/// Follows a conversation until `echo word` is its last message and was answered in full. The
/// answer may repeat more than the word, as a session is told what it missed.
async fn answered(tab: &mut Tab, id: &str, view: &mut View, word: &str) -> Result<()> {
    let asked = format!("echo {word}");
    let done = |view: &View| {
        matches!(
            view.messages.as_slice(),
            [.., (_, said, false), (_, told, false)] if *said == asked && told.contains(word)
        )
    };
    tab.read_until(id, view, done).await
}

#[tokio::test]
async fn every_screen_gets_the_mended_words_and_none_the_ones_that_left() -> Result<()> {
    let (team, id, mut view) = begun("echo girassol").await?;
    let Team {
        running,
        tab: mut here,
        ..
    } = team;
    let mut there = running.tab().await?;
    let mut other = View::default();
    let open = json!({"type": "open", "conversationId": id});
    there.converse(&id, &mut other, open, 2).await?;
    // A screen that was away comes back with what it had seen before the change.
    let away = here.start_again(&[&id]);

    let of = view.messages[0].0.clone();
    view.take_all(&id, &here.done(mend(&id, &of, "echo margarida")).await?);
    here.whole(&id, &mut view, 2).await?;
    there
        .read_until(&id, &mut other, |view| {
            says(view, "echo margarida", "margarida")
        })
        .await?;
    let mut back = running.tab_with(away).await?;
    let mut again = View::default();
    read_without(&mut back, &id, &mut again, "girassol").await?;

    // Nor is it in what is told of the conversation from now on.
    let mut new = running.tab().await?;
    let mut fresh = View::default();
    new.ask(json!({"type": "open", "conversationId": id}))
        .await?;
    read_without(&mut new, &id, &mut fresh, "girassol").await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn versions_and_what_was_taken_away_outlast_a_restart() -> Result<()> {
    let (mut team, id, mut view) = begun("echo oi").await?;
    team.tab
        .converse(&id, &mut view, send(&id, "echo girassol"), 4)
        .await?;
    let of = view.messages[2].0.clone();
    view.take_all(&id, &team.tab.done(mend(&id, &of, "echo margarida")).await?);
    // The session that starts anew is told of what stands, which the imitated engine repeats.
    team.tab
        .read_until(&id, &mut view, |view| {
            view.is_whole(4) && view.messages[3].1.contains("echo margarida")
        })
        .await?;
    ensure!(!view.messages[3].1.contains("girassol"), "{view:?}");

    let Team {
        running, mut tab, ..
    } = restarted(team, |_| Ok(())).await?;
    let mut view = View::default();
    let open = json!({"type": "open", "conversationId": id});
    tab.converse(&id, &mut view, open, 4).await?;
    assert_eq!(view.messages[2].1, "echo margarida");
    let shown = view.messages[2].0.clone();
    let show = json!({"type": "showVersion", "conversationId": id, "messageId": shown,
        "version": 1});
    view.take_all(&id, &tab.done(show).await?);
    tab.read_until(&id, &mut view, |view| {
        view.is_whole(4) && view.messages[2].1 == "echo girassol"
    })
    .await?;

    let erased = view.messages[2].0.clone();
    let erase = json!({"type": "erase", "conversationId": id, "messageId": erased});
    view.take_all(&id, &tab.done(erase).await?);
    tab.whole(&id, &mut view, 2).await?;
    let database = Connection::open(running.folders.root.path().join("data/anarchy.db"))?;
    let kept: i64 = database.query_row(
        "SELECT count(*) FROM messages
            WHERE instr(text, 'girassol') OR instr(text, 'margarida')",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(kept, 0);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn mending_the_last_of_five_thousand_messages_is_quick() -> Result<()> {
    let (team, id, _) = begun("echo oi").await?;
    let nina = team.nina.clone();
    // Half of them the person's and half answers, as a long conversation is.
    let Team {
        running, mut tab, ..
    } = restarted(team, |data| {
        let filled = Connection::open(data.join("anarchy.db"))?.execute(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 4996)
            INSERT INTO messages (id, conversation_id, agent_id, at, text)
            SELECT printf('00000000-0000-4000-8000-%012d', i), ?1,
                CASE WHEN i % 2 = 0 THEN ?2 END, i, 'recado ' || i FROM n",
            params![id, nina],
        )?;
        ensure!(filled == 4996, "only {filled} were written");
        Ok(())
    })
    .await?;
    let mut view = View::default();
    view.take_all(&id, &tab.done(send(&id, "echo girassol")).await?);
    let open = json!({"type": "open", "conversationId": id});
    view.take_all(&id, &tab.done(open).await?);
    answered(&mut tab, &id, &mut view, "girassol").await?;

    // Several, so that one busy moment of the machine does not stand for how long it takes.
    let mut took = Vec::new();
    for word in ["margarida", "tulipa", "violeta"] {
        let of = view.messages[view.messages.len() - 2].0.clone();
        tokio::time::sleep(READING).await;
        let started = Instant::now();
        let frames = tab.done(mend(&id, &of, &format!("echo {word}"))).await?;
        took.push(started.elapsed());
        view.take_all(&id, &frames);
        answered(&mut tab, &id, &mut view, word).await?;
    }
    took.sort();

    println!("mending the last of 5,000 messages took {took:?}");
    ensure!(took[1] < MENDED_WITHIN, "mending took {took:?}");
    running.server.shutdown().await;
    Ok(())
}
