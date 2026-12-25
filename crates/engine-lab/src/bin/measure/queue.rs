//! How long saying who goes next takes with a thousand turns in line.

use std::time::{Duration, Instant};

use anarchy_store::{
    AgentId, Conversation, ConversationId, Engine, MessageId, Next, Profile, Store,
};
use anyhow::{Result, ensure};

use super::{
    project, report, report_percentiles,
    search::{Dice, message},
    within,
};

const WAITING: u64 = 1_000;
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
    let now = WAITING as i64;
    let next = async || -> Result<Duration> {
        let started = Instant::now();
        let next = store.next_in_line(now, 1).await?;
        let time = started.elapsed();
        ensure!(next.is_some(), "nobody is next");
        Ok(time)
    };
    // The first time also gives each one its class.
    report("queue: the first of 1000 waiting", next().await?);
    let mut times = Vec::with_capacity(TIMES);
    for _ in 0..TIMES {
        times.push(next().await?);
    }
    // For the record: starting it reads much more than the line.
    let started = Instant::now();
    let taken = store.next_turn(MessageId::random(), now, 1, None).await?;
    report("queue: taken and started", started.elapsed());
    ensure!(matches!(taken, Some(Next::Started(_))), "got {taken:?}");
    times.sort_unstable();
    let p95 = report_percentiles("queue: the next of 1000 waiting", &times, &[50, 95])?;
    store.close();
    within(p95, limit)
}
