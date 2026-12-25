//! How long a search takes with a hundred thousand messages and with five thousand pages of
//! memory, and filling the index of a database that had none.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use anarchy_store::{
    Conversation, ConversationId, Filters, MessageId, NewMessage, Origin, PageDraft, PageId,
    PersonId, Project, ProjectId, Store, StoreError, Within,
};
use anyhow::{Context, Result, ensure};
use futures_util::future::try_join_all;
use rusqlite::Connection;

use super::{project, report, report_percentiles, within};

const MESSAGES: u64 = 100_000;
const CONVERSATIONS: u64 = 200;
/// Words of the made-up messages. The first ones are by far the most used, as in any language.
const WORDS: u64 = 4000;
const PER_MESSAGE: u64 = 40;
/// Sent at once, so that the writer saves them together.
const AT_ONCE: u64 = 1000;
const TIMES: usize = 40;
const PAGES: u64 = 5000;
const PER_PAGE: u64 = 200;

/// Numbers that look random and are the same in every run.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn under(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % limit
    }

    /// A word, the low numbers far more often than the high ones.
    fn word(&mut self) -> String {
        let among = 1 + self.under(WORDS);
        spelled(self.under(among))
    }

    pub(super) fn words(&mut self, many: u64) -> String {
        (0..many).map(|_| self.word()).collect::<Vec<_>>().join(" ")
    }
}

/// A different word for each number: `ba`, `ce`, `dibo`...
fn spelled(mut number: u64) -> String {
    const CONSONANTS: &[u8] = b"bcdfglmnprstv";
    const VOWELS: &[u8] = b"aeiou";
    let mut word = String::new();
    loop {
        let syllable = number % (CONSONANTS.len() * VOWELS.len()) as u64;
        word.push(char::from(CONSONANTS[syllable as usize / VOWELS.len()]));
        word.push(char::from(VOWELS[syllable as usize % VOWELS.len()]));
        number /= (CONSONANTS.len() * VOWELS.len()) as u64;
        if number == 0 {
            return word;
        }
    }
}

pub(crate) async fn run(limit: Option<Duration>) -> Result<()> {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("anarchy.db");
    let store = Store::open(&path)?;
    // One project holds nearly everything, and the other little, which a search has to skip to.
    let large = project(&store, "large").await?;
    let small = project(&store, "small").await?;
    let started = Instant::now();
    let conversations = write(&store, &large, &small, MESSAGES).await?;
    report(
        "search: 100000 messages written and indexed",
        started.elapsed(),
    );
    store.close();

    forget_index(&path)?;
    let started = Instant::now();
    let store = Store::open(&path)?;
    report(
        "search: open a database without an index",
        started.elapsed(),
    );
    let started = Instant::now();
    let mut longest = Duration::ZERO;
    loop {
        let piece = Instant::now();
        let more = store.index_more().await?;
        longest = longest.max(piece.elapsed());
        if !more {
            break;
        }
    }
    report("search: fill the index, all of it", started.elapsed());
    report("search: fill the index, longest piece", longest);

    let mut slowest = Duration::ZERO;
    for (name, text, project_id) in [
        ("the most used word", spelled(0), None),
        ("a rare word", spelled(WORDS - 7), None),
        (
            "two used words",
            format!("{} {}", spelled(1), spelled(2)),
            None,
        ),
        ("one letter", "b".to_owned(), None),
        ("a used word, small project", spelled(0), Some(small.id)),
        (
            "a used word, large project",
            spelled(0),
            Some(large.id.clone()),
        ),
    ] {
        let search = || store.search(&text, project_id.clone(), Some(PersonId::owner()));
        slowest = slowest.max(timed(&format!("search: {name}"), search).await?);
    }
    mistyped(&store).await?;
    let first = conversations.first().context("no conversation")?;
    slowest = slowest.max(narrowed(&store, first).await?);
    slowest = slowest.max(memory(&store, &large).await?);
    numbers(folder.path())?;
    store.close();
    // Forgiving a mistyped letter reads the index's own words, so it takes nothing of this.
    let size = std::fs::metadata(&path)?.len() / (1024 * 1024);
    println!("search: database on disk {size:>25} MiB");
    within(slowest, limit)
}

/// Searches narrowed by each filter, and returns the slowest 95th percentile.
async fn narrowed(store: &Store, favoured: &ConversationId) -> Result<Duration> {
    let page = store.messages(favoured.clone(), None, None, 50).await?;
    for one in &page.messages {
        let (id, message) = (favoured.clone(), one.id.clone());
        store
            .favourite(id, message, PersonId::owner(), true, 1)
            .await?;
    }
    let me = Filters {
        who: Some("me".to_owned()),
        ..Filters::default()
    };
    let recent = Filters {
        since: Some(i64::try_from(MESSAGES / 2)?),
        ..Filters::default()
    };
    let favourites = Filters {
        favourites: true,
        ..Filters::default()
    };
    // The worst there is: nothing passes, so every match is looked at.
    let nobody = Filters {
        who: Some("nobody".to_owned()),
        ..Filters::default()
    };
    let mut slowest = Duration::ZERO;
    for (name, text, filters) in [
        ("a used word, said by me", spelled(0), me),
        ("a used word, the newer half", spelled(0), recent),
        (
            "a used word, among favourites",
            spelled(0),
            favourites.clone(),
        ),
        ("the favourites alone", String::new(), favourites),
        ("a used word nobody said", spelled(0), nobody.clone()),
        ("nobody alone", String::new(), nobody),
    ] {
        let within = Within {
            sight: Some(PersonId::owner()),
            filters,
            ..Within::default()
        };
        // What counts is the time, whatever is found.
        let search = async || {
            let found = store.search_within(&text, within.clone()).await?;
            Ok(vec![found.len()])
        };
        slowest = slowest.max(timed(&format!("search: {name}"), search).await?);
    }
    Ok(slowest)
}

/// A word nothing has, one letter off a rare one, which is looked for among the words there are.
/// Reported apart: it is only paid when the words as typed find little.
async fn mistyped(store: &Store) -> Result<()> {
    let text = format!("{}x", spelled(WORDS - 7));
    let search = || store.search(&text, None, Some(PersonId::owner()));
    timed("search: a mistyped word", search).await?;
    Ok(())
}

/// What `anarchy-bot use` takes at its worst, with the program running: every message of the last
/// days, so that all of them are read.
fn numbers(data: &Path) -> Result<()> {
    const LIMIT: Duration = Duration::from_millis(50);
    Connection::open(data.join("anarchy.db"))?
        .execute("UPDATE messages SET at = unixepoch() * 1000 - seq", [])?;
    let mut times = Vec::with_capacity(TIMES);
    for _ in 0..TIMES {
        let started = Instant::now();
        let told = anarchy_server::use_numbers(data)?;
        times.push(started.elapsed());
        ensure!(told.contains("lastHour"), "nothing told: {told}");
    }
    times.sort_unstable();
    within(
        report_percentiles("use: the numbers of 100000 messages", &times, &[50, 95])?,
        Some(LIMIT),
    )
}

/// Searches many times, always finding something, and returns the 95th percentile.
async fn timed<T, F>(what: &str, search: impl Fn() -> F) -> Result<Duration>
where
    F: Future<Output = Result<Vec<T>, StoreError>>,
{
    let mut times = Vec::with_capacity(TIMES);
    for _ in 0..TIMES {
        let started = Instant::now();
        let found = search().await?;
        times.push(started.elapsed());
        ensure!(!found.is_empty(), "{what}: nothing found");
    }
    times.sort_unstable();
    report_percentiles(what, &times, &[50, 95])
}

/// Searches the pages of a project, and returns the slowest 95th percentile.
async fn memory(store: &Store, project: &Project) -> Result<Duration> {
    let mut dice = Dice(2);
    let saving = (0..PAGES).map(|number| {
        let draft = PageDraft {
            id: PageId::random(),
            folder: String::new(),
            title: format!("{} {number}", dice.word()),
            text: dice.words(PER_PAGE),
            version: 0,
        };
        store.save_page(project.id.clone(), draft, Origin::default(), number as i64)
    });
    try_join_all(saving).await?;
    let mut slowest = Duration::ZERO;
    for (name, text) in [
        ("the most used word", spelled(0)),
        // Rare, but there is less text here than in the messages: rarer would be absent.
        ("a rare word", spelled(WORDS - 100)),
        ("one letter", "b".to_owned()),
    ] {
        let search = || store.search_pages(project.id.clone(), &text, Some(PersonId::owner()));
        slowest = slowest.max(timed(&format!("memory: {name}"), search).await?);
    }
    Ok(slowest)
}

/// A made-up message, sent at `at`.
pub(super) fn message(dice: &mut Dice, at: u64) -> NewMessage {
    NewMessage {
        id: MessageId::random(),
        at: at as i64,
        text: dice.words(PER_MESSAGE),
        answered: None,
        by: None,
        quotes: Vec::new(),
        uses: Vec::new(),
    }
}

/// Fills a database with `messages`, and returns the conversations they are in.
pub(super) async fn write(
    store: &Store,
    large: &Project,
    small: &Project,
    messages: u64,
) -> Result<Vec<ConversationId>> {
    let mut dice = Dice(1);
    let mut conversations = Vec::new();
    for number in 0..CONVERSATIONS {
        let project: &ProjectId = if number % 50 == 0 {
            &small.id
        } else {
            &large.id
        };
        let conversation = Conversation {
            id: ConversationId::random(),
            project_id: project.clone(),
            title: format!("conversation {number}"),
            agent_ids: Vec::new(),
        };
        conversations.push(conversation.id.clone());
        store
            .create_conversation(conversation, message(&mut dice, number), Vec::new())
            .await?;
    }
    let mut at = CONVERSATIONS;
    while at < messages {
        let until = messages.min(at + AT_ONCE);
        let sending = (at..until).map(|at| {
            let id = conversations[(at % CONVERSATIONS) as usize].clone();
            store.send(id, message(&mut dice, at), Vec::new())
        });
        try_join_all(sending).await?;
        at = until;
    }
    Ok(conversations)
}

/// Leaves the database as one of a program from before the index, with everything still to be put
/// in it.
fn forget_index(path: &Path) -> Result<()> {
    Connection::open(path)?.execute_batch(
        "INSERT INTO message_words (message_words) VALUES ('delete-all');
        UPDATE search_fill SET done = 0, last = (SELECT max(seq) FROM messages);",
    )?;
    Ok(())
}
