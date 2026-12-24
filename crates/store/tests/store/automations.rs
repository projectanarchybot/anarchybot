//! What waits to be fired never stays for ever, and proposals have an end.

use std::io::Write as _;

use anarchy_store::{
    AskBefore, AutomationId, AutomationPlan, AutomationState, CALLED, FlowStep, Opened, PersonId,
    Taken,
};

use rusqlite::Connection;

use super::*;

impl Fixture {
    fn plan(&self) -> AutomationPlan {
        AutomationPlan {
            id: AutomationId::random(),
            name: "Aviso".to_owned(),
            event: CALLED.to_owned(),
            with: Default::default(),
            only_if: None,
            missing: None,
            gather: None,
            steps: vec![FlowStep {
                agent_id: self.nina.clone(),
                task: "Avise".to_owned(),
                wait: false,
            }],
            ask: AskBefore::Outside,
            on: true,
        }
    }

    async fn automate(&self, plan: &AutomationPlan, proposed: bool) -> Result<(), StoreError> {
        let project = self.conversation.project_id.clone();
        let proposed_in = proposed.then(|| self.conversation.id.clone());
        self.store
            .save_automation(plan.clone(), project, PersonId::owner(), proposed_in, 10)
            .await
    }

    /// Notes one event, and returns its place among those that wait.
    async fn noted(&self, plan: &AutomationPlan) -> Result<i64> {
        self.store
            .note_for(plan.id.clone(), None, None, Default::default(), 11)
            .await?;
        let pending = self.store.pending_events().await?;
        Ok(pending.first().context("nothing was noted")?.seq)
    }
}

#[tokio::test]
async fn an_event_of_one_that_was_turned_off_is_let_go() -> Result<()> {
    let fixture = Fixture::new().await?;
    let mut plan = fixture.plan();
    fixture.automate(&plan, false).await?;
    let seq = fixture.noted(&plan).await?;

    plan.on = false;
    fixture.automate(&plan, false).await?;
    let opened = Opened {
        project_id: fixture.conversation.project_id.clone(),
        person_id: PersonId::owner(),
        plan,
        conversation_id: ConversationId::random(),
        message: message("Aviso"),
        attachments: Vec::new(),
        joined: Vec::new(),
    };
    let taken = fixture.store.fire_automation(seq, opened).await?;

    assert_eq!(taken, Taken::Gone);
    assert_eq!(fixture.store.automation_clock().await?, (false, false));
    Ok(())
}

#[tokio::test]
async fn an_event_that_could_not_be_fired_is_shown_and_not_tried_again() -> Result<()> {
    let fixture = Fixture::new().await?;
    let plan = fixture.plan();
    fixture.automate(&plan, false).await?;
    let seq = fixture.noted(&plan).await?;

    fixture.store.fail_event(seq).await?;

    assert_eq!(fixture.store.pending_events().await?, []);
    let automation = fixture.store.automation(plan.id).await?;
    assert_eq!(automation.runs[0].state, AutomationState::Failed);
    Ok(())
}

#[tokio::test]
async fn too_many_proposals_wait_for_nobody() -> Result<()> {
    let fixture = Fixture::new().await?;
    for _ in 0..20 {
        fixture.automate(&fixture.plan(), true).await?;
    }

    let one_more = fixture.automate(&fixture.plan(), true).await;

    assert!(
        matches!(one_more, Err(StoreError::NoRoom(_))),
        "{one_more:?}"
    );
    fixture.automate(&fixture.plan(), false).await?;
    Ok(())
}

#[tokio::test]
async fn the_very_proposal_that_waits_is_not_put_twice() -> Result<()> {
    let fixture = Fixture::new().await?;
    let propose = |plan| {
        fixture.store.propose_automation(
            plan,
            fixture.conversation.project_id.clone(),
            PersonId::owner(),
            fixture.conversation.id.clone(),
            None,
            10,
        )
    };

    assert!(propose(fixture.plan()).await?);
    assert!(!propose(fixture.plan()).await?);
    let other = AutomationPlan {
        name: "Aviso!".to_owned(),
        ..fixture.plan()
    };
    assert!(propose(other).await?);
    assert_eq!(fixture.store.automations(PersonId::owner()).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_month_of_ten_thousand_events_is_looked_at_at_once() -> Result<()> {
    const MONTH: i64 = 30 * 86_400_000;
    let fixture = Fixture::new().await?;
    let mut plan = fixture.plan();
    plan.event = "telegram".to_owned();
    Connection::open(fixture.folder.path().join("test.db"))?.execute(
        "INSERT INTO event_log (event, owner, at, data)
        WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000)
        SELECT 'telegram', 'owner', i * 250000, json_object('text', 'recado ' || i) FROM n",
        [],
    )?;
    let look = || {
        fixture
            .store
            .past_events(PersonId::owner(), plan.clone(), 0, MONTH)
    };
    // The first read opens what the next ones find ready.
    look().await?;

    let began = std::time::Instant::now();
    let tally = look().await?.close();
    let took = began.elapsed();

    // Past what the harness keeps to itself, so that the time is in the log.
    writeln!(std::io::stderr(), "10000 events looked at in {took:?}")?;
    assert_eq!(
        (tally.total, tally.would, tally.entries.len()),
        (10_000, 10_000, 200)
    );
    assert!(took.as_millis() < 200, "{took:?}");
    Ok(())
}
