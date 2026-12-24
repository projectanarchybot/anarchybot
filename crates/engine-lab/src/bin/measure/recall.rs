//! What a bot is given of what is kept, without asking: how much of what a message needs is
//! there, how much that it does not, how long it takes and how many bytes it is.

use std::path::Path;

use anarchy_core::Event;
use anarchy_store::{
    AgentId, Color, ConversationId, Engine, FactSubject, Learned, NewNote, Origin, PageDraft,
    PageId, PersonId, SkillDraft, SkillIcon, SkillId, Store,
};
use anyhow::{Context, Result};
use engine_lab::{Team, events_until};

use super::recall_set::{Case, Set, sets};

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

    fn report(&self, name: &str) {
        let share = |part: usize, of: usize| part as f64 * 100.0 / of.max(1) as f64;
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

/// A server with one of the people in it.
struct Home {
    team: Team,
    nina: AgentId,
    /// A conversation from before anything was kept, and what a bot was told in it.
    bare: String,
}

impl Home {
    async fn start(fake: &Path, set: &Set) -> Result<Self> {
        let team = Team::start(fake, 4).await?;
        let nina = team.agent("Nina", Engine::Claude).await?;
        let (first, bare) = told(&team, &nina).await?;
        keep(&team, &nina, &first, set).await?;
        Ok(Self { team, nina, bare })
    }

    /// What every message is given today: what a new conversation is told when it begins.
    async fn briefed(&self, set: &Set) -> Result<Given> {
        let (_, mut told) = told(&self.team, &self.nina).await?;
        let bytes = told.len().saturating_sub(self.bare.len());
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
        Ok(Given {
            keys: there.into_iter().map(|(_, key)| key).collect(),
            bytes,
        })
    }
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
async fn keep(team: &Team, agent: &AgentId, from: &ConversationId, set: &Set) -> Result<()> {
    const THEN: i64 = 1_700_000_000_000;
    let store = Store::open(&team.database())?;
    let owner = PersonId::owner();
    for (at, (_, text)) in (THEN..).zip(&set.notes) {
        let note = NewNote {
            agent_id: agent.clone(),
            owner: Some(owner.clone()),
            text: text.clone(),
            subject: FactSubject::Other,
            origin: Learned::Told,
        };
        let project = team.project_id.clone();
        store
            .propose_note(project, from.clone(), note, true, at)
            .await?;
    }
    for (at, (_, title, text)) in (THEN..).zip(&set.pages) {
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
            .save_page(team.project_id.clone(), page, origin, at)
            .await?;
    }
    for (at, (_, name, about, text)) in (THEN..).zip(&set.skills) {
        let skill = SkillDraft {
            id: SkillId::random(),
            name: name.clone(),
            about: about.clone(),
            text: text.clone(),
            icon: SkillIcon::Flask,
            color: Color::Green,
            version: 0,
            agent_ids: vec![agent.clone()],
        };
        store.save_skill(skill, None, at).await?;
    }
    store.close();
    Ok(())
}

pub(crate) async fn run(fake: &Path) -> Result<()> {
    let mut today = Halves::default();
    for set in sets()? {
        let home = Home::start(fake, &set).await?;
        let briefed = home.briefed(&set).await?;
        for case in &set.messages {
            today.add(case, &briefed);
        }
        home.team.core.shutdown().await;
    }
    today.report("recall: today, only what a conversation begins with");
    Ok(())
}
