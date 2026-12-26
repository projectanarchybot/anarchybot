//! A task done in parts, who takes one nobody was given, and how the bots did.

use std::time::{Duration, Instant};

use anarchy_store::{
    AgentId, ConversationId, Item, ItemFilter, ItemId, PersonId, Priority, Span, Stage, Start,
};
use rusqlite::{Connection, params};

use super::{
    items::{author, item},
    *,
};

const WEEK: Span = Span {
    before: 0,
    from: 100,
    to: 1_000,
};

fn start_of(fixture: &Fixture, id: &ItemId) -> Start {
    Start {
        id: id.clone(),
        project_id: fixture.conversation.project_id.clone(),
        conversation_id: ConversationId::random(),
        title: "Festa".to_owned(),
        message: message("Festa"),
    }
}

impl Fixture {
    /// The fixture with nothing in line.
    async fn quiet() -> Result<Self> {
        let fixture = Self::new().await?;
        let first = fixture.started().await?;
        fixture.finish(&first, done("pronto")).await?;
        Ok(fixture)
    }

    /// A task of the owner on the board.
    async fn card(&self, change: impl FnOnce(Item) -> Item) -> Result<ItemId> {
        let id = ItemId::random();
        let card = change(Item {
            stage: Some(Stage::Todo),
            ..item(&id, Some(&PersonId::owner()), "Festa")
        });
        self.put(id.clone(), Some(card)).await?;
        Ok(id)
    }

    async fn part(&self, task: &ItemId, waits_for: Option<&ItemId>, bot: bool) -> Result<ItemId> {
        let nina = self.nina.clone();
        self.card(|card| Item {
            parent: Some(task.clone()),
            waits_for: waits_for.cloned(),
            agent_id: bot.then_some(nina),
            ..card
        })
        .await
    }

    async fn put(&self, id: ItemId, to: Option<Item>) -> Result<()> {
        let owner = Some(PersonId::owner());
        self.store
            .change_items(owner, vec![id], author(), 500, move |_, _| Ok(to.clone()))
            .await?;
        Ok(())
    }

    async fn card_of(&self, id: &ItemId) -> Result<Item> {
        let owner = Some(PersonId::owner());
        Ok(self.store.item(owner, id.clone()).await?)
    }

    async fn move_to(&self, id: &ItemId, stage: Stage) -> Result<()> {
        let now = self.card_of(id).await?;
        let moved = Item {
            stage: Some(stage),
            ..now
        };
        self.put(id.clone(), Some(moved)).await
    }

    /// Gives a task to its bot, or to a free one, and has the work done.
    async fn deliver(&self, id: &ItemId) -> Result<AgentId> {
        let owner = Some(PersonId::owner());
        let start = start_of(self, id);
        let bot = self.store.start_item(owner, start).await?;
        let turn = self.started().await?;
        self.finish(&turn, done("pronto")).await?;
        bot.context("the task has parts")
    }

    async fn parts(&self) -> Result<Vec<Item>> {
        let filter = ItemFilter {
            parts: true,
            limit: 100,
            ..ItemFilter::default()
        };
        Ok(self.store.items(Some(PersonId::owner()), filter).await?)
    }

    async fn counted(&self, person: PersonId) -> Result<anarchy_store::Deliveries> {
        let money = Some(person.clone());
        Ok(self.store.deliveries(person, None, money, WEEK).await?)
    }
}

#[tokio::test]
async fn the_parts_of_a_task_begin_as_they_may_and_it_ends_with_them() -> Result<()> {
    let fixture = Fixture::quiet().await?;
    let task = fixture
        .card(|card| Item {
            priority: Priority::Urgent,
            ..card
        })
        .await?;
    let first = fixture.part(&task, None, true).await?;
    let second = fixture.part(&task, Some(&first), true).await?;
    assert_eq!(fixture.card_of(&second).await?.priority, Priority::Urgent);
    assert!(fixture.store.ready_parts().await?.is_empty());

    let owner = Some(PersonId::owner());
    let start = start_of(&fixture, &task);
    assert_eq!(fixture.store.start_item(owner, start).await?, None);
    let ready = fixture.store.ready_parts().await?;
    assert_eq!(ready.len(), 1);
    assert_eq!(ready.first().map(|one| &one.item), Some(&first));

    fixture.deliver(&first).await?;
    let now = fixture.card_of(&task).await?;
    assert_eq!(now.stage, Some(Stage::Doing));
    assert_eq!(now.progress.map(|one| (one.done, one.total)), Some((1, 2)));

    fixture.deliver(&second).await?;
    let now = fixture.card_of(&task).await?;
    assert_eq!(now.stage, Some(Stage::Done));
    assert!(fixture.store.ready_parts().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_part_that_cannot_begin_brings_its_task_back_and_removing_it_takes_the_parts()
-> Result<()> {
    let fixture = Fixture::quiet().await?;
    let task = fixture.card(|card| card).await?;
    let part = fixture.part(&task, None, true).await?;
    let owner = Some(PersonId::owner());
    let start = start_of(&fixture, &task);
    fixture.store.start_item(owner.clone(), start).await?;

    fixture.store.leave_part(part.clone(), 600).await?;
    let now = fixture.card_of(&task).await?;
    assert_eq!(now.stage, Some(Stage::Todo));
    assert!(now.reason.is_some());

    let start = start_of(&fixture, &task);
    fixture.store.start_item(owner, start).await?;
    let start = start_of(&fixture, &part);
    let owner = Some(PersonId::owner());
    fixture.store.start_item(owner.clone(), start).await?;
    assert_eq!(fixture.store.bots_on(owner, task.clone()).await?.len(), 1);

    fixture.put(task, None).await?;
    assert!(fixture.parts().await?.is_empty());
    assert!(fixture.store.ready_parts().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn parts_keep_to_their_rules() -> Result<()> {
    let fixture = Fixture::quiet().await?;
    let task = fixture.card(|card| card).await?;
    let first = fixture.part(&task, None, false).await?;
    let second = fixture.part(&task, Some(&first), false).await?;
    // One level only, and no circle.
    assert!(fixture.part(&first, None, false).await.is_err());
    let now = fixture.card_of(&first).await?;
    let circle = Item {
        waits_for: Some(second),
        ..now
    };
    assert!(fixture.put(first, Some(circle)).await.is_err());
    for _ in 2..20 {
        fixture.part(&task, None, false).await?;
    }
    assert!(fixture.part(&task, None, false).await.is_err());
    Ok(())
}

#[tokio::test]
async fn a_task_nobody_was_given_goes_to_the_bot_with_the_least_in_line() -> Result<()> {
    let fixture = Fixture::quiet().await?;
    let nina = fixture.nina.clone();
    fixture
        .card(|card| Item {
            agent_id: Some(nina),
            ..card
        })
        .await?;
    let free = fixture.card(|card| card).await?;
    assert_eq!(fixture.deliver(&free).await?, fixture.ivo);

    fixture
        .store
        .remove_agent(fixture.nina.clone(), PersonId::owner(), 700)
        .await?;
    fixture
        .store
        .remove_agent(fixture.ivo.clone(), PersonId::owner(), 700)
        .await?;
    let left = fixture.card(|card| card).await?;
    let start = start_of(&fixture, &left);
    let owner = Some(PersonId::owner());
    let refused = fixture.store.start_item(owner, start).await;
    assert!(
        matches!(refused, Err(StoreError::Refused(_))),
        "{refused:?}"
    );
    Ok(())
}

#[tokio::test]
async fn only_what_a_bot_delivered_is_counted_and_each_time_it_was_sent_back() -> Result<()> {
    let fixture = Fixture::quiet().await?;
    let empty = fixture.counted(PersonId::owner()).await?;
    assert_eq!(empty.bots.len(), 2);
    assert!(empty.done.is_empty());
    assert!(
        empty
            .bots
            .iter()
            .all(|bot| bot.line == 0 && bot.redone == 0)
    );

    // Done by hand: nobody delivered it.
    let nina = fixture.nina.clone();
    let by_hand = fixture
        .card(|card| Item {
            agent_id: Some(nina),
            ..card
        })
        .await?;
    fixture.move_to(&by_hand, Stage::Done).await?;
    assert!(fixture.counted(PersonId::owner()).await?.done.is_empty());

    let ivo = fixture.ivo.clone();
    let task = fixture
        .card(|card| Item {
            agent_id: Some(ivo),
            ..card
        })
        .await?;
    for _ in 0..2 {
        fixture.deliver(&task).await?;
        fixture.move_to(&task, Stage::Todo).await?;
    }
    fixture.deliver(&task).await?;
    let found = fixture.counted(PersonId::owner()).await?;
    assert_eq!(found.done.len(), 1);
    assert_eq!(found.done.first().and_then(|one| one.day.clone()), None);
    let of_ivo = found.bots.iter().find(|bot| bot.agent_id == fixture.ivo);
    assert_eq!(of_ivo.map(|bot| bot.redone), Some(2));

    // A team it is not in is told none of it.
    let (owner, elsewhere) = (PersonId::owner(), Some(ConversationId::random()));
    let store = &fixture.store;
    let theirs = store.deliveries(owner, elsewhere, None, WEEK).await?;
    assert!(theirs.bots.is_empty() && theirs.done.is_empty());

    // Another person reaches none of it.
    let other = fixture.counted(PersonId::random()).await?;
    assert!(other.done.is_empty());
    assert!(
        other
            .bots
            .iter()
            .all(|bot| bot.redone == 0 && bot.line == 0)
    );

    // A bot removed in the middle of the time is still told.
    fixture
        .store
        .remove_agent(fixture.ivo.clone(), PersonId::owner(), 900)
        .await?;
    let found = fixture.counted(PersonId::owner()).await?;
    assert_eq!(found.done.len(), 1);
    let gone = found.bots.iter().find(|bot| bot.agent_id == fixture.ivo);
    assert_eq!(gone.map(|bot| bot.gone), Some(true));
    Ok(())
}

/// Twenty bots and a year of a delivery a day each, written straight into the file.
fn a_year(fixture: &Fixture, bots: &[AgentId]) -> Result<()> {
    const DAY: i64 = 86_400_000;
    let mut connection = Connection::open(fixture.folder.path().join("test.db"))?;
    let change = connection.transaction()?;
    let project = fixture.conversation.project_id.as_str();
    for day in 0..365 {
        for (number, bot) in bots.iter().enumerate() {
            let conversation = format!("talk-{day}-{number}");
            let at = day * DAY + 1;
            change.execute(
                "INSERT INTO conversations (id, project_id, title, updated_at)
                VALUES (?1, ?2, 'Festa', ?3)",
                params![conversation, project, at],
            )?;
            change.execute(
                "INSERT INTO turns (conversation_id, agent_id, state, started_at, ended_at, cost_usd)
                VALUES (?1, ?2, 'done', ?3, ?3 + 1000, 0.01)",
                params![conversation, bot.as_str(), at],
            )?;
            change.execute(
                "INSERT INTO items (id, kind, owner, list, title, text, data, zone, insist, done_at,
                    version, made_by, conversation_id, created_at, changed_at, stage, agent_id)
                VALUES (?1, 'task', 'owner', '', 'Festa', '', '{}', 'UTC', 0, ?2, 1, 'Nina', ?1,
                    ?2, ?2, 'done', ?3)",
                params![conversation, at, bot.as_str()],
            )?;
        }
    }
    change.commit()?;
    Ok(())
}

#[tokio::test]
async fn a_year_of_twenty_bots_is_counted_at_once() -> Result<()> {
    const DAY: i64 = 86_400_000;
    let fixture = Fixture::quiet().await?;
    let mut bots = vec![fixture.nina.clone(), fixture.ivo.clone()];
    for number in 2..20 {
        let id = AgentId::random();
        let name = profile(&format!("Bot {number}"));
        fixture
            .store
            .create_agent(id.clone(), name, None, number)
            .await?;
        bots.push(id);
    }
    a_year(&fixture, &bots)?;
    let month = Span {
        before: 305 * DAY,
        from: 335 * DAY,
        to: 365 * DAY,
    };
    let owner = PersonId::owner();
    // The first read opens what the next ones find ready.
    fixture
        .store
        .deliveries(owner.clone(), None, Some(owner.clone()), month)
        .await?;
    // The quickest of a few: the other tests run beside this one, and what they take is not of the count.
    let mut took = Duration::MAX;
    for _ in 0..5 {
        let began = Instant::now();
        let found = fixture
            .store
            .deliveries(owner.clone(), None, Some(owner.clone()), month)
            .await?;
        took = took.min(began.elapsed());
        assert_eq!(found.done.len(), 60 * 20);
    }
    assert!(took.as_millis() < 50, "{took:?}");
    Ok(())
}
