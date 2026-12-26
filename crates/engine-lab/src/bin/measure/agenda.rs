//! How long the calendar of two hundred routines takes, over the most days asked at once.

use std::time::{Duration, Instant};

use anarchy_core::Span;
use anarchy_store::{Engine, PersonId, Place, RoutineId, RoutinePlan, Rules, When};
use anyhow::{Result, ensure};
use engine_lab::Team;
use jiff::ZonedDateTime;

use super::{fake_cli, report_percentiles};

const ROUTINES: u32 = 200;
const DAYS: u32 = 62;
const ASKED: usize = 50;
const LIMIT: Duration = Duration::from_millis(50);

pub(crate) async fn calendar() -> Result<()> {
    let team = Team::start(&fake_cli()?, 1).await?;
    let bot = team.agent("nina", Engine::Claude).await?;
    for number in 0..ROUTINES {
        // Twice a day, each at its own minute.
        let minute = number % 60;
        let plan = RoutinePlan {
            id: RoutineId::random(),
            name: format!("Rotina {number}"),
            agent_id: bot.clone(),
            flow_id: None,
            task: "echo oi".to_owned(),
            on: true,
            when: When::Clock {
                days: (1..=7).collect(),
                at: format!("07:{minute:02}"),
                month_day: None,
                month: None,
                also: vec![format!("19:{minute:02}")],
            },
            zone: "America/Sao_Paulo".to_owned(),
            place: Place::Same,
            rules: Rules::default(),
        };
        let project = team.project_id.clone();
        team.core
            .save_routine(project, plan, PersonId::owner())
            .await?;
    }
    let now = ZonedDateTime::now();
    let today = now.date().to_string();
    let mut times = Vec::with_capacity(ASKED);
    for _ in 0..ASKED {
        let span = Span {
            first: today.clone(),
            days: DAYS,
            chosen: today.clone(),
            zone: "America/Sao_Paulo".to_owned(),
        };
        let project = team.project_id.clone();
        let at = now.timestamp().as_millisecond();
        let started = Instant::now();
        let agenda = team
            .core
            .routine_calendar(project, PersonId::owner(), span, at)
            .await?;
        times.push(started.elapsed());
        ensure!(agenda.days.len() == DAYS as usize, "some days are missing");
    }
    team.core.shutdown().await;
    times.sort_unstable();
    let what = "calendar, 200 routines over 62 days";
    let slow = report_percentiles(what, &times, &[50, 95])?;
    ensure!(slow <= LIMIT, "p95 of {slow:?} is above {LIMIT:?}");
    Ok(())
}
