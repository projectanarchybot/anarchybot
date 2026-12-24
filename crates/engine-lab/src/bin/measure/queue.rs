//! How long saying who goes next takes with a thousand turns in line.

use std::time::{Duration, Instant};

use anarchy_store::{
    AgentId, Conversation, ConversationId, Engine, MessageId, Next, Profile, Store,
};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;

use super::{
    project, report, report_percentiles,
    search::{Dice, message},
    within,
};

const WAITING: u64 = 1_000;
const PEOPLE: u64 = 20;
const TIMES: usize = 100;

pub(crate) async fn run(limit: Option<Duration>) -> Result<()> {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("queue.db");
    let store = Store::open(&path)?;
    let project = project(&store, "line").await?;
    let agent = AgentId::random();
    let profile = Profile::new("Nina", Engine::Claude, "fake");
    store.create_agent(agent.clone(), profile, None, 0).await?;
    let mut dice = Dice(4);
    for number in 0..WAITING {
        let conversation = Conversation {
            id: ConversationId::random(),
            project_id: project.id.clone(),
            title: format!("conversation {number}"),
            agent_ids: vec![agent.clone()],
        };
        let asked = message(&mut dice, number);
        store
            .create_conversation(conversation, asked, vec![agent.clone()])
            .await?;
    }
    let database = Connection::open(&path)?;
    database.busy_timeout(Duration::from_secs(5))?;
    // Asked by several people, so that the places of a class turn among them.
    database.execute("UPDATE turns SET asker = 'p' || (id % ?1)", [PEOPLE])?;

    let now = WAITING as i64;
    let next = async || -> Result<Duration> {
        let started = Instant::now();
        let next = store.next_turn(MessageId::random(), now, 1, None).await?;
        let time = started.elapsed();
        ensure!(matches!(next, Some(Next::Started(_))), "nothing started");
        // Back in line, so that there are always as many.
        database.execute(
            "UPDATE turns SET state = 'queued' WHERE state = 'running'",
            [],
        )?;
        Ok(time)
    };
    // The first time also gives each one its class.
    report("queue: the first of 1000 waiting", next().await?);
    let mut times = Vec::with_capacity(TIMES);
    for _ in 0..TIMES {
        times.push(next().await?);
    }
    times.sort_unstable();
    let p95 = report_percentiles("queue: the next of 1000 waiting", &times, &[50, 95])?;
    store.close();
    within(p95, limit)
}
