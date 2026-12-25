//! What the search for tools changes in the first request of a bot: the tokens of a "hi" and the
//! time to its first word. It runs real turns with the account signed in on this computer.
//!
//! ```text
//! cargo run --release -p engine-lab --bin measure -- tool-search claude sonnet
//! ```

use std::{path::Path, time::Instant};

use anarchy_core::{ActivityState, Event};
use anarchy_store::Engine;
use anyhow::{Context, Result};
use engine_lab::{Team, events_until};
use rusqlite::Connection;

use crate::report;

pub(crate) async fn run(program: &Path, model: &str) -> Result<()> {
    for (name, search) in [
        ("every tool up front", false),
        ("rare tools searched", true),
    ] {
        let team = Team::start_with(program, 1, |settings| settings.search_tools = search).await?;
        let nina = team
            .agent_with("Nina", Engine::Claude, |profile| {
                model.clone_into(&mut profile.model);
            })
            .await?;
        let mut events = team.core.watch();
        let started = Instant::now();
        let id = team.converse(&[&nina], "hi").await?;
        events_until(&mut events, |event| matches!(event, Event::Text { .. })).await?;
        report(&format!("{name}, first word"), started.elapsed());
        // What it cost is written when the answer ends.
        events_until(&mut events, |event| {
            matches!(event, Event::Activities { conversation_id, activities, .. }
                if *conversation_id == id && activities
                    .iter()
                    .any(|one| matches!(one.state, ActivityState::Done { .. })))
        })
        .await?;
        let database = Connection::open(team.database())?;
        let sql = "SELECT input_tokens + cached_input_tokens FROM turns
            WHERE ended_at IS NOT NULL";
        let tokens: i64 = database
            .query_row(sql, [], |row| row.get(0))
            .context("the turn did not end")?;
        println!("{:<44} {tokens:>10}", format!("{name}, tokens read"));
        team.core.shutdown().await;
    }
    Ok(())
}
