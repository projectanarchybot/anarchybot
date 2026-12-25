//! What a bot is given of what is kept, without asking: how much of what a message needs is
//! there, how much that it does not, how long it takes and how many bytes it is. It fails when
//! what is looked up with a message gets worse than the floors here, or slower.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

use anarchy_core::{
    Event,
    recall::{Known, Look, fitting_skill, memories, told_with},
};
use anarchy_store::{
    AgentId, Color, ConversationId, Engine, NoteId, Origin, PageDraft, PageId, PersonId, ProjectId,
    Searcher, SkillDraft, SkillIcon, SkillId, Store,
};
use anyhow::{Context, Result, ensure};
use engine_lab::{Team, events_until, keep_note, percentile, unix_nanos};
use jiff::civil::{Date, date};
use rusqlite::{Connection, params};

use super::{
    recall_set::{Case, Set, sets},
    report_percentiles,
    search::Dice,
};

/// The day it is in the measure, a Wednesday.
const TODAY: Date = date(2026, 12, 23);
/// Notes kept while the looking is timed, and how long it may take: 3.3 ms on a usual machine of
/// the tests, where some take 1.6 times that for everything.
const TIMED_NOTES: i64 = 10_000;
const SLOWEST: Duration = Duration::from_millis(7);
const TIMES: usize = 3;
/// What the first half has to reach, in each of the two people: this share of the right ones among
/// the first three, fewer of them for the messages said in other words, no more than this many
/// wrong ones a message and this share of those with nothing to bring that brought something.
const RIGHT: f64 = 50.0;
const RIGHT_BY_MEANING: f64 = 25.0;
const WRONG: f64 = 1.0;
const NOISY: f64 = 50.0;

/// What the bot is given for one message: the keys, in the order it reads them.
struct Given {
    keys: Vec<String>,
    bytes: usize,
}

/// What came of the messages of one half.
#[derive(Default)]
struct Score {
    wanted: usize,
    among_three: usize,
    among_five: usize,
    anywhere: usize,
    wrong: usize,
    messages: usize,
    nothing: usize,
    /// Messages that should bring nothing and brought something.
    noisy: usize,
    bytes: usize,
    most_bytes: usize,
}

impl Score {
    fn add(&mut self, case: &Case, given: &Given) {
        let found = |among: usize| {
            let first = &given.keys[..given.keys.len().min(among)];
            case.expected
                .iter()
                .filter(|key| first.contains(key))
                .count()
        };
        self.messages += 1;
        self.wanted += case.expected.len();
        self.among_three += found(3);
        self.among_five += found(5);
        self.anywhere += found(usize::MAX);
        let wrong = given
            .keys
            .iter()
            .filter(|key| !case.expected.contains(key))
            .count();
        self.wrong += wrong;
        if case.expected.is_empty() {
            self.nothing += 1;
            self.noisy += usize::from(wrong > 0);
        }
        self.bytes += given.bytes;
        self.most_bytes = self.most_bytes.max(given.bytes);
    }

    fn holds_to_the_floors(&self, floor: f64) -> Result<()> {
        let right = share(self.among_three, self.wanted);
        ensure!(right >= floor, "only {right:.0}% of the right ones among 3");
        let wrong = self.wrong as f64 / self.messages.max(1) as f64;
        ensure!(wrong <= WRONG, "{wrong:.2} wrong ones a message");
        let noisy = share(self.noisy, self.nothing);
        ensure!(
            noisy <= NOISY,
            "{noisy:.0}% of those with nothing brought something"
        );
        Ok(())
    }

    fn report(&self, name: &str) {
        println!(
            "{name}: right among 3 {:.0}%, among 5 {:.0}%, anywhere {:.0}% of {}; wrong {:.2} a \
             message; {} of {} with nothing to bring brought something; bytes {} on average, {} at \
             most",
            share(self.among_three, self.wanted),
            share(self.among_five, self.wanted),
            share(self.anywhere, self.wanted),
            self.wanted,
            self.wrong as f64 / self.messages.max(1) as f64,
            self.noisy,
            self.nothing,
            self.bytes / self.messages.max(1),
            self.most_bytes,
        );
    }
}

fn share(part: usize, of: usize) -> f64 {
    part as f64 * 100.0 / of.max(1) as f64
}

/// The half that may be adjusted against, and the one kept apart.
#[derive(Default)]
struct Halves {
    seen: Score,
    apart: Score,
}

impl Halves {
    fn add(&mut self, case: &Case, given: &Given) {
        let half = if case.apart {
            &mut self.apart
        } else {
            &mut self.seen
        };
        half.add(case, given);
    }

    fn report(&self, name: &str) {
        self.seen.report(&format!("{name}, first half"));
        self.apart.report(&format!("{name}, half kept apart"));
    }
}

/// The messages there were first, those added to weigh looking by meaning, and all of them.
#[derive(Default)]
struct Tally {
    first: Halves,
    by_meaning: Halves,
    all: Halves,
}

impl Tally {
    fn add(&mut self, case: &Case, given: &Given) {
        let of = if case.by_meaning {
            &mut self.by_meaning
        } else {
            &mut self.first
        };
        of.add(case, given);
        self.all.add(case, given);
    }

    fn report(&self, name: &str) {
        self.first.report(&format!("{name}, the first messages"));
        self.by_meaning
            .report(&format!("{name}, those in other words"));
        self.all.report(&format!("{name}, all"));
    }
}

/// What every message is given today: what a new conversation is told when it begins, and that
/// whole. `bare` is what one was told before anything was kept.
async fn briefed(team: &Team, nina: &AgentId, set: &Set, bare: &str) -> Result<(Given, String)> {
    let (_, mut told) = told(team, nina).await?;
    let bytes = told.len().saturating_sub(bare.len());
    told.push('\n');
    let notes = set.notes.iter().map(|(key, text)| (key, text.clone()));
    let pages = set.pages.iter().map(|(key, title, _)| (key, title.clone()));
    let skills = set.skills.iter();
    let skills = skills.map(|(key, name, about, _)| (key, format!("{name}: {about}")));
    let mut there: Vec<_> = notes
        .chain(pages)
        .chain(skills)
        .filter_map(|(key, line)| Some((told.find(&format!("- {line}\n"))?, key.clone())))
        .collect();
    there.sort_unstable();
    let given = Given {
        keys: there.into_iter().map(|(_, key)| key).collect(),
        bytes,
    };
    Ok((given, told))
}

/// Where a message of a person is looked up: their database and their one bot.
struct Asked<'a> {
    store: &'a Store,
    project_id: ProjectId,
    nina: &'a AgentId,
    /// The key of each thing kept, by what it is told as.
    keys: HashMap<&'a str, &'a str>,
}

impl Asked<'_> {
    /// What goes with a message of a bot that was `told` this much: its skill, then what was
    /// remembered for it.
    async fn looked(&self, case: &Case, told: &str) -> Result<Given> {
        let given = HashSet::new();
        let known = Known {
            given: &given,
            told,
        };
        let searcher = Searcher {
            project_id: self.project_id.clone(),
            agent_id: self.nina.clone(),
            sight: Some(PersonId::owner()),
            today: TODAY.to_string(),
        };
        let look = Look {
            said: &case.text,
            before: case.before.as_deref(),
            today: TODAY,
        };
        let memories = memories(self.store, searcher, look, known).await?;
        let skill = fitting_skill(self.store, self.nina.clone(), &case.text, TODAY, known).await?;
        let names = skill.iter().map(|one| one.name.as_str());
        let names = names.chain(memories.iter().map(|one| one.name.as_str()));
        // What is kept only to make the database large is all the same to the measure.
        let keys = names
            .map(|name| self.keys.get(name).copied().unwrap_or("filler").to_owned())
            .collect();
        Ok(Given {
            keys,
            bytes: told_with(&memories, skill.as_ref()).len(),
        })
    }

    /// How long looking takes with much more kept: the words of the set among many others.
    async fn timed(&self, database: &Path, set: &Set) -> Result<()> {
        fill(database, self.nina, set)?;
        let mut took = Vec::new();
        for _ in 0..TIMES {
            for case in &set.messages {
                let started = Instant::now();
                self.looked(case, "").await?;
                took.push(started.elapsed());
            }
        }
        took.sort_unstable();
        let name = format!("recall: looking, {TIMED_NOTES} more notes");
        report_percentiles(&name, &took, &[50, 99])?;
        let slow = percentile(&took, 99).context("no samples")?;
        ensure!(slow <= SLOWEST, "p99 of {slow:?} is above {SLOWEST:?}");
        Ok(())
    }
}

/// Writes notes past the room a bot has, to time the looking with: two words the person uses and
/// four they do not, so that some words of a message are in very many.
fn fill(database: &Path, agent: &AgentId, set: &Set) -> Result<()> {
    let theirs: Vec<&str> = set
        .notes
        .iter()
        .flat_map(|(_, text)| text.split_whitespace())
        .collect();
    let mut dice = Dice(7);
    let mut connection = Connection::open(database)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    let transaction = connection.transaction()?;
    let sql = "INSERT INTO memory_notes (id, agent_id, text, at, owner, confirmed, used_at)
        VALUES (?1, ?2, ?3, ?4, 'owner', 1, ?4)";
    {
        let mut insert = transaction.prepare(sql)?;
        for at in 0..TIMED_NOTES {
            let mut used = || theirs[usize::try_from(dice.under(theirs.len() as u64)).unwrap_or(0)];
            let text = format!("{} {} {}", used(), used(), dice.words(4));
            insert.execute(params![NoteId::random(), agent, text, at])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// The key of each thing kept, by what it is told as.
fn keys(set: &Set) -> HashMap<&str, &str> {
    let notes = set.notes.iter().map(|(key, text)| (text, key));
    let pages = set.pages.iter().map(|(key, title, _)| (title, key));
    let skills = set.skills.iter().map(|(key, name, ..)| (name, key));
    let all = notes.chain(pages).chain(skills);
    all.map(|(name, key)| (name.as_str(), key.as_str()))
        .collect()
}

/// A new conversation, and what its bot was told it is.
async fn told(team: &Team, agent: &AgentId) -> Result<(ConversationId, String)> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], "told").await?;
    events_until(
        &mut events,
        |event| matches!(event, Event::Closed { conversation_id, .. } if *conversation_id == id),
    )
    .await?;
    let answer = team.core.open(id.clone(), 10).await?.latest.messages.pop();
    Ok((id, answer.context("no answer")?.text))
}

/// Keeps what the person of a set keeps, the later lines being the newer ones.
async fn keep(
    store: &Store,
    project_id: &ProjectId,
    agent: &AgentId,
    from: &ConversationId,
    set: &Set,
) -> Result<()> {
    // Kept lately: what nobody used for long is put away when a server starts.
    let then = i64::try_from(unix_nanos() / 1_000_000)? - 100_000;
    let owner = PersonId::owner();
    for (at, (_, text)) in (then..).zip(&set.notes) {
        keep_note(store, project_id, agent, from, &owner, text, at).await?;
    }
    for (at, (_, title, text)) in (then..).zip(&set.pages) {
        let page = PageDraft {
            id: PageId::random(),
            folder: String::new(),
            title: title.clone(),
            text: text.clone(),
            version: 0,
        };
        let origin = Origin {
            person: Some(owner.clone()),
            ..Origin::default()
        };
        store
            .save_page(project_id.clone(), page, origin, at)
            .await?;
    }
    for (at, (_, name, about, text)) in (then..).zip(&set.skills) {
        let skill = SkillDraft {
            id: SkillId::random(),
            name: name.clone(),
            about: about.clone(),
            text: text.clone(),
            icon: SkillIcon::Flask,
            color: Color::Green,
            version: 0,
            agent_ids: vec![agent.clone()],
            files: None,
        };
        store.save_skill(skill, None, at).await?;
    }
    Ok(())
}

pub(crate) async fn run(fake: &Path) -> Result<()> {
    let mut today = Tally::default();
    let mut with_message = Tally::default();
    let mut in_all = Tally::default();
    for (number, set) in sets()?.into_iter().enumerate() {
        let team = Team::start(fake, 4).await?;
        let nina = team.agent("Nina", Engine::Claude).await?;
        let (first, bare) = told(&team, &nina).await?;
        let (project_id, database) = (team.project_id.clone(), team.database());
        let team = team
            .seeded(async |store| keep(store, &project_id, &nina, &first, &set).await)
            .await?;
        let (briefed, told) = briefed(&team, &nina, &set, &bare).await?;
        let team = team
            .seeded(async |store| {
                let asked = Asked {
                    store,
                    project_id: project_id.clone(),
                    nina: &nina,
                    keys: keys(&set),
                };
                let mut own = Tally::default();
                // Of the experiment with models alone, taken out with it.
                let mut dump = std::env::var_os("RECALL_DUMP")
                    .map(|path| {
                        std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(path)
                    })
                    .transpose()?;
                for (at, case) in set.messages.iter().enumerate() {
                    today.add(case, &briefed);
                    // With nothing held, so that the looking itself is what is judged.
                    let found = asked.looked(case, "").await?;
                    let missed = case.expected.iter().any(|key| !found.keys.contains(key));
                    let wrong = found.keys.iter().any(|key| !case.expected.contains(key));
                    if !case.apart && (missed || wrong) {
                        println!(
                            "recall: \"{}\" brought {:?}, wanted {:?}",
                            case.text, found.keys, case.expected
                        );
                    }
                    own.add(case, &found);
                    with_message.add(case, &found);
                    let mut all = asked.looked(case, &told).await?;
                    if let Some(dump) = &mut dump {
                        let line = serde_json::json!({
                            "set": number, "at": at, "apart": case.apart, "text": case.text,
                            "before": case.before, "expected": case.expected,
                            "briefed": briefed.keys, "with": found.keys, "told": all.keys,
                        });
                        std::io::Write::write_all(dump, format!("{line}\n").as_bytes())?;
                    }
                    let new: Vec<String> = briefed
                        .keys
                        .iter()
                        .filter(|key| !all.keys.contains(key))
                        .cloned()
                        .collect();
                    all.keys.extend(new);
                    in_all.add(case, &all);
                }
                own.first.seen.holds_to_the_floors(RIGHT)?;
                own.by_meaning.seen.holds_to_the_floors(RIGHT_BY_MEANING)?;
                // Only the first of the two: it is the larger.
                if number == 0 {
                    asked.timed(&database, &set).await?;
                }
                Ok(())
            })
            .await?;
        team.core.shutdown().await;
    }
    today.report("recall: today, only what a conversation begins with");
    with_message.report("recall: with the message (bytes of what goes with it)");
    in_all.report("recall: in all, the beginning too (bytes added to each message)");
    Ok(())
}
