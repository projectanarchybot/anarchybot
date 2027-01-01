//! The rules of the queue and of what is kept, on a real database file.

#[path = "store/arranged.rs"]
mod arranged;
#[path = "store/automations.rs"]
mod automations;
#[path = "store/bin.rs"]
mod bin;
#[path = "store/browser_profiles.rs"]
mod browser_profiles;
#[path = "store/certificates.rs"]
mod certificates;
#[path = "store/contacts.rs"]
mod contacts;
#[path = "store/conversation_more.rs"]
mod conversation_more;
#[path = "store/conversation_notes.rs"]
mod conversation_notes;
#[path = "store/firm.rs"]
mod firm;
#[path = "store/first_days.rs"]
mod first_days;
#[path = "store/going_back.rs"]
mod going_back;
#[path = "store/groups.rs"]
mod groups;
#[path = "store/history.rs"]
mod history;
#[path = "store/items.rs"]
mod items;
#[path = "store/joining.rs"]
mod joining;
#[path = "store/known.rs"]
mod known;
#[path = "store/left_waiting.rs"]
mod left_waiting;
#[path = "store/live_pages.rs"]
mod live_pages;
#[path = "store/long.rs"]
mod long;
#[path = "store/memory.rs"]
mod memory;
#[path = "store/offers.rs"]
mod offers;
#[path = "store/parts.rs"]
mod parts;
#[path = "store/pay_alone.rs"]
mod pay_alone;
#[path = "store/person_data.rs"]
mod person_data;
#[path = "store/sources.rs"]
mod sources;
#[path = "store/standing.rs"]
mod standing;
#[path = "store/team.rs"]
mod team;
#[path = "store/teamwork.rs"]
mod teamwork;
#[path = "store/transcript.rs"]
mod transcript;
#[path = "store/trust.rs"]
mod trust;
#[path = "store/usual.rs"]
mod usual;
#[path = "store/waiting.rs"]
mod waiting;

use anarchy_store::{
    AgentId, AgentTurn, Answer, Approval, ApprovalId, Ask, Asked, Attachment, AttachmentId,
    AttachmentKind, Color, Conversation, ConversationId, Engine, Exact, Failure, FailureKind, Line,
    MessageId, NewMessage, Next, Page, PersonId, Profile, Project, ProjectId, Sent, Shape,
    StartedTurn, Step, StepKind, StepStatus, Store, StoreError, Times, TurnEnd, TurnId, TurnResult,
    TurnState, Usage, Weight, backups, restore,
};
use anyhow::{Context, Result, bail, ensure};
use tempfile::TempDir;

struct Fixture {
    store: Store,
    folder: TempDir,
    conversation: Conversation,
    nina: AgentId,
    ivo: AgentId,
}

fn profile(name: &str) -> Profile {
    Profile {
        role: "Revisa".to_owned(),
        shape: Shape::Leaf,
        color: Color::Green,
        ..Profile::new(name, Engine::Claude, "haiku")
    }
}

fn message(text: &str) -> NewMessage {
    NewMessage {
        id: MessageId::random(),
        at: 10,
        text: text.to_owned(),
        answered: None,
        by: None,
        quotes: Vec::new(),
        uses: Vec::new(),
    }
}

const SIX_HOURS: i64 = 6 * 60 * 60 * 1000;

fn end(text: &str, result: TurnResult) -> TurnEnd {
    TurnEnd {
        context: 0,
        window: 0,
        at: 20,
        text: text.to_owned(),
        result,
        session: None,
        briefing: None,
        summarize_at: None,
        usage: Usage::default(),
        retried: false,
        down: None,
        spent: Times::default(),
    }
}

fn done(text: &str) -> TurnEnd {
    TurnEnd {
        session: Some("session".to_owned()),
        ..end(text, TurnResult::Done)
    }
}

fn line(author: Option<&str>, text: &str) -> Line {
    Line {
        author: author.map(str::to_owned),
        by_person: author.is_none(),
        text: text.to_owned(),
    }
}

impl Fixture {
    /// Two agents, and a conversation where the first one was asked for something.
    async fn new() -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let store = Store::open(&folder.path().join("test.db"))?;
        let project = Project {
            id: ProjectId::random(),
            name: "agenda".to_owned(),
            path: "/projetos/agenda".to_owned(),
        };
        let (nina, ivo) = (AgentId::random(), AgentId::random());
        store.add_project(project.clone(), 1).await?;
        store
            .create_agent(nina.clone(), profile("Nina"), None, 1)
            .await?;
        store
            .create_agent(ivo.clone(), profile("Ivo"), None, 2)
            .await?;
        let conversation = Conversation {
            id: ConversationId::random(),
            project_id: project.id,
            title: "Pix".to_owned(),
            agent_ids: vec![nina.clone()],
        };
        store
            .create_conversation(
                conversation.clone(),
                message("primeiro"),
                vec![nina.clone()],
            )
            .await?;
        Ok(Self {
            store,
            folder,
            conversation,
            nina,
            ivo,
        })
    }

    async fn send(&self, text: &str, answering: &AgentId) -> Result<Sent> {
        let id = self.conversation.id.clone();
        let answering = vec![answering.clone()];
        Ok(self.store.send(id, message(text), answering).await?)
    }

    /// Sends messages "2" to "5", and reads the latest page of two.
    async fn two_latest_after_five(&self) -> Result<Page> {
        for number in 2..=5 {
            self.send(&number.to_string(), &self.nina).await?;
        }
        let id = self.conversation.id.clone();
        Ok(self.store.messages(id, None, None, 2).await?)
    }

    /// The page before the first message of another, reaching back to `through`.
    async fn before(&self, page: &Page, through: Option<MessageId>, limit: u32) -> Result<Page> {
        let id = self.conversation.id.clone();
        let before = page.messages.first().map(|one| one.id.clone());
        Ok(self.store.messages(id, before, through, limit).await?)
    }

    /// The first turn, with what it has written so far saved.
    async fn writing(&self, draft: &str) -> Result<StartedTurn> {
        let turn = self.started().await?;
        self.store
            .save_draft(turn.answer.id.clone(), draft.to_owned());
        Ok(turn)
    }

    async fn next(&self) -> Result<Option<StartedTurn>> {
        match self
            .store
            .next_turn(MessageId::random(), 15, u32::MAX, None)
            .await?
        {
            Some(Next::Started(turn)) => Ok(Some(*turn)),
            Some(Next::OverLimit(_)) => bail!("over the limit"),
            Some(Next::Barred(_)) => bail!("kept from the bot"),
            Some(Next::OverPersonLimit { .. }) => bail!("over the limit of the person"),
            None => Ok(None),
        }
    }

    async fn started(&self) -> Result<StartedTurn> {
        self.next().await?.context("the queue is empty")
    }

    async fn finish(&self, turn: &StartedTurn, end: TurnEnd) -> Result<()> {
        self.store.finish_turn(turn.id, Engine::Claude, end).await?;
        Ok(())
    }

    async fn turns(&self) -> Result<Vec<AgentTurn>> {
        Ok(self
            .store
            .agent_turns(self.conversation.id.clone(), 25)
            .await?)
    }

    async fn states(&self) -> Result<Vec<TurnState>> {
        Ok(self.turns().await?.iter().map(|turn| turn.state).collect())
    }

    async fn texts(&self) -> Result<Vec<String>> {
        let id = self.conversation.id.clone();
        let page = self.store.messages(id, None, None, 50).await?;
        Ok(page.messages.into_iter().map(|one| one.text).collect())
    }

    /// Closes the database in the middle of whatever was running, and opens it again.
    async fn restart(self) -> Result<Self> {
        self.restart_at(30).await
    }

    /// [`Fixture::restart`] with the server back at a time.
    async fn restart_at(self, at: i64) -> Result<Self> {
        self.store.close();
        let store = Store::open(&self.folder.path().join("test.db"))?;
        store.recover(at).await?;
        Ok(Self { store, ..self })
    }
}

#[tokio::test]
async fn what_quiet_hours_held_is_due_once_at_their_end_even_after_a_restart() -> Result<()> {
    const END: i64 = 1_000;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("test.db");
    let store = Store::open(&path)?;
    for _ in 0..2 {
        store.hold_notice(PersonId::owner(), "push", END).await?;
    }
    store.close();

    let store = Store::open(&path)?;
    assert_eq!(store.next_held().await?, Some(END));
    assert!(store.held_due(END - 1).await?.is_empty());
    let mut due = store.held_due(END).await?;
    let held = due.pop().context("nothing held")?;
    assert_eq!((held.way.as_str(), held.count), ("push", 2));
    store.told_held(held).await?;
    store.close();

    let store = Store::open(&path)?;
    assert!(store.held_due(END).await?.is_empty());
    assert_eq!(store.next_held().await?, None);
    Ok(())
}

#[tokio::test]
async fn a_turn_carries_what_the_agent_needs() -> Result<()> {
    let fixture = Fixture::new().await?;

    let turn = fixture.started().await?;

    assert_eq!(turn.agent.profile.name, "Nina");
    assert_eq!(turn.folder, "/projetos/agenda");
    assert_eq!(turn.session, None);
    assert_eq!(turn.news, [line(None, "primeiro")]);
    Ok(())
}

#[tokio::test]
async fn one_agent_at_a_time_answers_in_a_conversation() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.send("e você?", &fixture.ivo).await?;

    let first = fixture.started().await?;
    assert_eq!(fixture.next().await?, None);
    assert_eq!(
        fixture.states().await?,
        [TurnState::Running, TurnState::Queued]
    );

    fixture.finish(&first, done("pronto")).await?;
    assert_eq!(fixture.started().await?.agent.id, fixture.ivo);
    Ok(())
}

#[tokio::test]
async fn conversations_do_not_wait_for_each_other() -> Result<()> {
    let fixture = Fixture::new().await?;
    let other = Conversation {
        id: ConversationId::random(),
        ..fixture.conversation.clone()
    };
    let answering = vec![fixture.nina.clone()];
    fixture
        .store
        .create_conversation(other.clone(), message("outra"), answering)
        .await?;

    fixture.started().await?;

    assert_eq!(fixture.started().await?.conversation_id, other.id);
    Ok(())
}

#[tokio::test]
async fn an_agent_only_receives_what_is_new() -> Result<()> {
    let fixture = Fixture::new().await?;
    let first = fixture.started().await?;
    fixture.send("e você, Ivo?", &fixture.ivo).await?;
    fixture.finish(&first, done("resposta da Nina")).await?;
    let second = fixture.started().await?;
    fixture.finish(&second, done("resposta do Ivo")).await?;
    fixture.send("obrigado", &fixture.nina).await?;

    let third = fixture.started().await?;

    assert_eq!(
        second.news,
        [
            line(None, "primeiro"),
            // Where the screen shows it: an answer keeps the place it had when it began.
            line(Some("Nina"), "resposta da Nina"),
            line(None, "e você, Ivo?"),
        ]
    );
    assert_eq!(third.session.as_deref(), Some("session"));
    assert_eq!(
        third.news,
        [
            line(None, "e você, Ivo?"),
            line(Some("Ivo"), "resposta do Ivo"),
            line(None, "obrigado"),
        ]
    );
    // Without its session, it needs its own answers too.
    let (story, _) = fixture.store.whole_story(third.id).await?;
    assert_eq!(story.len(), 5);
    assert_eq!(story[0], line(None, "primeiro"));
    Ok(())
}

#[tokio::test]
async fn messages_that_wait_share_one_answer() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.send("e mais isto", &fixture.nina).await?;

    let turn = fixture.started().await?;
    fixture.finish(&turn, done("pronto")).await?;

    assert_eq!(turn.news.len(), 2);
    assert_eq!(fixture.next().await?, None);
    Ok(())
}

#[tokio::test]
async fn a_repeated_message_changes_nothing() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let message = message("de novo");
    let answering = vec![fixture.ivo.clone()];

    let first = fixture
        .store
        .send(id.clone(), message.clone(), answering.clone())
        .await?;
    let second = fixture.store.send(id, message, answering).await?;

    let joined = vec![fixture.ivo.clone()];
    assert_eq!(first, Sent::New { joined });
    assert_eq!(second, Sent::Repeated);
    assert_eq!(fixture.texts().await?, ["primeiro", "de novo"]);
    Ok(())
}

#[tokio::test]
async fn an_answer_without_text_leaves_no_message() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let failure = Failure {
        kind: FailureKind::SignedOut,
        message: "sign in".to_owned(),
        resets_at: None,
    };

    fixture
        .finish(&turn, end("", TurnResult::Failed(failure.clone())))
        .await?;

    assert_eq!(fixture.texts().await?, ["primeiro"]);
    assert_eq!(fixture.turns().await?[0].failure, Some(failure));
    Ok(())
}

#[tokio::test]
async fn stopping_takes_the_agent_out_of_the_queue() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let stop = |agent: &AgentId| fixture.store.stop(id.clone(), agent.clone(), 16);

    assert_eq!(stop(&fixture.nina).await?.0, None);
    assert_eq!(fixture.states().await?, [TurnState::Stopped]);
    assert_eq!(fixture.next().await?, None);

    let again = fixture
        .store
        .take_up_again(id.clone(), fixture.nina.clone())
        .await?;
    assert!(again);
    let turn = fixture.started().await?;
    assert_eq!(turn.news, [line(None, "primeiro")]);
    assert_eq!(stop(&fixture.nina).await?.0, Some(turn.id));
    Ok(())
}

#[tokio::test]
async fn only_an_unfinished_turn_can_be_taken_up_again() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    fixture.finish(&turn, done("pronto")).await?;
    let id = fixture.conversation.id.clone();

    let again = fixture
        .store
        .take_up_again(id, fixture.nina.clone())
        .await?;

    assert!(!again);
    Ok(())
}

#[tokio::test]
async fn a_restart_repeats_a_turn_that_had_said_nothing_but_only_once() -> Result<()> {
    let fixture = Fixture::new().await?;
    let first = fixture.started().await?;

    let fixture = fixture.restart().await?;
    let second = fixture.started().await?;
    assert_eq!(second.id, first.id);
    assert_eq!(second.news, first.news);

    let fixture = fixture.restart().await?;
    assert_eq!(fixture.next().await?, None);
    assert_eq!(fixture.states().await?, [TurnState::Failed]);
    assert_eq!(fixture.texts().await?, ["primeiro"]);
    Ok(())
}

#[tokio::test]
async fn a_restart_long_after_keeps_what_was_written_and_asks_the_person() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.writing("pela metade").await?;

    let fixture = fixture.restart_at(SIX_HOURS + 20).await?;

    assert_eq!(fixture.next().await?, None);
    assert_eq!(fixture.texts().await?, ["primeiro", "pela metade"]);
    let failure = fixture.turns().await?.remove(0).failure;
    assert_eq!(
        failure.map(|failure| failure.kind),
        Some(FailureKind::ServerStopped)
    );
    Ok(())
}

#[tokio::test]
async fn pages_go_back_in_order() -> Result<()> {
    let fixture = Fixture::new().await?;
    let latest = fixture.two_latest_after_five().await?;
    let older = fixture.before(&latest, None, 5).await?;

    let texts =
        |page: &Page| -> Vec<String> { page.messages.iter().map(|one| one.text.clone()).collect() };
    assert_eq!(texts(&latest), ["4", "5"]);
    assert!(latest.has_older);
    assert_eq!(texts(&older), ["primeiro", "2", "3"]);
    assert!(!older.has_older);
    Ok(())
}

#[tokio::test]
async fn the_answer_being_written_stays_in_the_latest_page() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let latest = fixture.two_latest_after_five().await?;
    let id = fixture.conversation.id.clone();

    let ids: Vec<_> = latest.messages.iter().map(|one| &one.id).collect();
    assert_eq!(ids.len(), 5);
    assert!(ids[0] == &turn.answer.id && latest.messages[0].open);
    assert!(latest.has_older);
    let older = fixture.before(&latest, None, 2).await?;
    assert_eq!(older.messages.len(), 1);
    assert_eq!(older.messages[0].text, "primeiro");
    assert!(!older.has_older);

    fixture.finish(&turn, done("pronto")).await?;
    let closed = fixture.store.messages(id, None, None, 2).await?;
    assert_eq!(closed.messages.len(), 2);
    Ok(())
}

#[tokio::test]
async fn only_the_running_answer_is_open() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let id = fixture.conversation.id.clone();
    let is_open = || async {
        let page = fixture.store.messages(id.clone(), None, None, 5).await?;
        anyhow::Ok(page.messages.last().context("no messages")?.open)
    };

    assert!(is_open().await?);
    fixture.finish(&turn, done("pronto")).await?;
    assert!(!is_open().await?);
    Ok(())
}

#[tokio::test]
async fn summaries_show_the_latest_message_and_order_by_use() -> Result<()> {
    let fixture = Fixture::new().await?;
    let other = Conversation {
        id: ConversationId::random(),
        title: "Outra".to_owned(),
        ..fixture.conversation.clone()
    };
    let mut newer = message("mais nova");
    newer.at = 12;
    fixture
        .store
        .create_conversation(other, newer, Vec::new())
        .await?;
    let turn = fixture.started().await?;
    fixture.finish(&turn, done("pronto")).await?;

    let project_id = fixture.conversation.project_id.clone();
    let summaries = fixture
        .store
        .conversations(project_id, Some(PersonId::owner()))
        .await?;

    assert_eq!(summaries[0].conversation, fixture.conversation);
    let latest = Some((Some(fixture.nina.clone()), "pronto".to_owned()));
    assert_eq!(summaries[0].latest, latest);
    assert_eq!(summaries[1].latest, Some((None, "mais nova".to_owned())));
    Ok(())
}

#[tokio::test]
async fn names_are_unique_until_the_agent_is_removed() -> Result<()> {
    let fixture = Fixture::new().await?;
    let create = |name: &str| {
        fixture
            .store
            .create_agent(AgentId::random(), profile(name), None, 3)
    };
    assert!(matches!(create("NINA").await, Err(StoreError::Taken)));

    fixture
        .store
        .remove_agent(fixture.nina.clone(), PersonId::owner(), 4)
        .await?;

    create("Nina").await?;
    assert_eq!(fixture.next().await?, None, "its turn left the queue");
    let removed: Vec<_> = fixture
        .store
        .agents()
        .await?
        .iter()
        .map(|agent| agent.removed)
        .collect();
    assert_eq!(removed, [true, false, false]);
    Ok(())
}

#[tokio::test]
async fn an_edited_agent_keeps_its_place() -> Result<()> {
    let fixture = Fixture::new().await?;
    let edited = Profile {
        folder: Some("/outra".to_owned()),
        engine: Engine::Codex,
        ..profile("Nina Rosa")
    };

    fixture
        .store
        .update_agent(fixture.nina.clone(), edited.clone())
        .await?;

    let turn = fixture.started().await?;
    assert_eq!(turn.agent.profile, edited);
    assert_eq!(turn.folder, "/outra");
    let missing = fixture
        .store
        .update_agent(AgentId::random(), profile("X"))
        .await;
    assert!(matches!(missing, Err(StoreError::NotFound(_))));
    Ok(())
}

#[tokio::test]
async fn a_change_that_fails_leaves_nothing_behind() -> Result<()> {
    let fixture = Fixture::new().await?;

    let failed = fixture.send("perdida", &AgentId::random()).await;
    fixture.send("guardada", &fixture.nina).await?;

    assert!(failed.is_err());
    assert_eq!(fixture.texts().await?, ["primeiro", "guardada"]);
    Ok(())
}

#[tokio::test]
async fn only_one_server_and_only_its_owner_can_open_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let path = fixture.folder.path().join("test.db");

    assert!(matches!(Store::open(&path), Err(StoreError::InUse)));
    // Elsewhere a file is as private as the folder it is in.
    #[cfg(unix)]
    for name in ["test.db", "test.db-wal"] {
        use std::os::unix::fs::PermissionsExt;

        let mode = std::fs::metadata(fixture.folder.path().join(name))?
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{name} can be read by others");
    }
    Ok(())
}

fn exact(input: &str) -> Exact {
    Exact {
        folder: "/projetos/agenda".to_owned(),
        tool: "Bash".to_owned(),
        input: input.to_owned(),
    }
}

impl Fixture {
    /// A turn that asked to run something, and ended without the answer.
    async fn asked(&self, expires_at: i64) -> Result<ApprovalId> {
        let turn = self.started().await?;
        let asked = self.asking(&turn, "make", expires_at).await?;
        self.finish(&turn, end("", TurnResult::Waiting)).await?;
        Ok(asked.context("asked")?.approval.id)
    }

    /// `turn` asks to run `command`, at 16.
    async fn asking(
        &self,
        turn: &StartedTurn,
        command: &str,
        expires_at: i64,
    ) -> Result<Option<Asked>> {
        self.asking_weighed(turn, command, expires_at, Weight::default())
            .await
    }

    async fn asking_weighed(
        &self,
        turn: &StartedTurn,
        command: &str,
        expires_at: i64,
        weight: Weight,
    ) -> Result<Option<Asked>> {
        let approval = Approval {
            change: None,
            id: ApprovalId::random(),
            kind: StepKind::Command,
            target: command.to_owned(),
            command: Some(command.to_owned()),
            reason: None,
            expires_at,
            answer: None,
            by: None,
            explained: Vec::new(),
            each_time: false,
            cost: None,
            proof: false,
            weight,
            why: None,
            worked: None,
            origin: None,
            coded: false,
        };
        Ok(self
            .store
            .ask(Ask {
                picture: None,
                delegable: false,
                message_id: turn.answer.id.clone(),
                conversation_id: turn.conversation_id.clone(),
                agent_id: turn.agent.id.clone(),
                turn: turn.id,
                exact: exact(command),
                approval,
                at: 16,
            })
            .await?)
    }

    async fn allowed(&self, input: &str) -> Result<bool> {
        let id = self.conversation.id.clone();
        Ok(self
            .store
            .allowed(id, self.nina.clone(), exact(input), false, true, None)
            .await?
            .is_some())
    }
}

#[tokio::test]
async fn a_yes_after_a_restart_lets_only_that_pass_and_once() -> Result<()> {
    let fixture = Fixture::new().await?;
    let request = fixture.asked(1000).await?;
    let fixture = fixture.restart().await?;
    assert_eq!(fixture.states().await?, [TurnState::Waiting]);
    assert_eq!(fixture.store.waiting_requests().await?.len(), 1);

    let settled = fixture
        .store
        .answer(request.clone(), Answer::Once, None, false, 40)
        .await?;
    let again = fixture
        .store
        .answer(request, Answer::Refuse, None, false, 41)
        .await?;

    assert!(settled.counted && !again.counted);
    assert_eq!(again.asked.approval.answer, Some(Answer::Once));
    let turn = fixture.started().await?;
    assert_eq!(turn.answered.len(), 1);
    assert_eq!(turn.answered[0].answer, Answer::Once);
    assert!(!fixture.allowed("make install").await?);
    assert!(fixture.allowed("make").await?);
    assert!(!fixture.allowed("make").await?);
    Ok(())
}

// Catches, at the end of the loop: a yes for good, given to a request of the person's own,
// serving one that came from outside and did the very same.
#[tokio::test]
async fn always_is_remembered_and_an_unused_yes_is_not() -> Result<()> {
    for (answer, later) in [(Answer::Always, true), (Answer::Once, false)] {
        let fixture = Fixture::new().await?;
        let request = fixture.asked(1000).await?;
        fixture
            .store
            .answer(request, answer, None, false, 17)
            .await?;
        let turn = fixture.started().await?;
        fixture.finish(&turn, done("pronto")).await?;

        let id = fixture.conversation.id.clone();
        let nina = fixture.nina.clone();
        let from_outside = fixture
            .store
            .allowed(id, nina, exact("make"), false, false, None)
            .await?;
        assert_eq!(from_outside, None, "{answer:?}");
        assert_eq!(fixture.allowed("make").await?, later, "{answer:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_request_nobody_answered_expires() -> Result<()> {
    let fixture = Fixture::new().await?;
    let request = fixture.asked(20).await?;
    assert_eq!(fixture.store.next_expiry().await?, Some(20));

    let expired = fixture.store.expire(20).await?;
    let late = fixture
        .store
        .answer(request, Answer::Once, None, false, 21)
        .await?;

    assert_eq!(expired.len(), 1);
    assert!(!late.counted);
    assert_eq!(late.asked.approval.answer, Some(Answer::Expired));
    assert_eq!(fixture.states().await?, [TurnState::Stopped]);
    assert_eq!(fixture.next().await?, None);
    assert!(!fixture.allowed("make").await?);
    Ok(())
}

#[tokio::test]
async fn a_pinned_message_that_is_erased_leaves_the_list() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let turn = fixture.writing("meio").await?;
    let answer = turn.answer.id.clone();
    let owner = PersonId::owner();
    let pinned = fixture
        .store
        .pin(id.clone(), answer.clone(), owner, true, 15)
        .await?;
    assert_eq!(pinned, [answer]);

    // Answered anew, each by itself, the one answer is taken away.
    let parted = vec![(turn.id, false)];
    fixture
        .store
        .part_ways(parted, Usage::default(), 20)
        .await?;

    assert_eq!(fixture.store.pins(id).await?, []);
    Ok(())
}

#[tokio::test]
async fn a_message_that_only_did_things_is_kept() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let step = Step {
        id: "one".to_owned(),
        kind: StepKind::Edit,
        target: "a.txt".to_owned(),
        status: StepStatus::Running,
        took_ms: None,
        added: None,
        removed: None,
        page: false,
    };
    fixture
        .store
        .save_step(turn.answer.id.clone(), step)
        .await?;

    fixture.finish(&turn, done("")).await?;

    let id = fixture.conversation.id.clone();
    let page = fixture.store.messages(id, None, None, 5).await?;
    let steps = &page.messages.last().context("no messages")?.steps;
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].status, StepStatus::Failed);
    Ok(())
}

#[tokio::test]
async fn a_spent_limit_keeps_a_turn_from_starting_until_raised() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let spent = TurnEnd {
        usage: Usage {
            cost_usd: Some(2.0),
            ..Usage::default()
        },
        ..done("pronto")
    };
    fixture.finish(&turn, spent).await?;
    fixture.store.set_limit(Some(1.5)).await?;
    fixture.send("outra", &fixture.nina).await?;

    let held = fixture
        .store
        .next_turn(MessageId::random(), 25, u32::MAX, None)
        .await?;

    assert!(matches!(held, Some(Next::OverLimit(_))));
    let over = fixture.turns().await?.remove(0).over.context("no limit")?;
    assert!(over.of_all);
    assert_eq!(fixture.store.spending(25, None).await?.used_usd, 2.0);
    // Another month starts from nothing.
    let next_month = 40 * 24 * 60 * 60 * 1000;
    assert_eq!(
        fixture.store.spending(next_month, None).await?.used_usd,
        0.0
    );

    fixture.store.set_limit(Some(5.0)).await?;
    let id = fixture.conversation.id.clone();
    assert!(
        fixture
            .store
            .take_up_again(id, fixture.nina.clone())
            .await?
    );
    assert_eq!(fixture.started().await?.agent.id, fixture.nina);
    Ok(())
}

#[tokio::test]
async fn a_deleted_conversation_takes_its_contents_and_leaves_what_was_spent() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    fixture
        .finish(&fixture.started().await?, done("pronto"))
        .await?;
    fixture.send("mais", &fixture.nina).await?;
    let turn = fixture.started().await?;
    fixture.send("e você?", &fixture.ivo).await?;

    let removed = fixture
        .store
        .remove_conversation(id.clone(), None, 30)
        .await?;
    let removed = removed.context("nothing removed")?;

    assert_eq!(removed.running, [turn.id]);
    assert_eq!(removed.sessions, ["session"]);
    assert_eq!(fixture.next().await?, None);
    assert!(fixture.texts().await?.is_empty());
    let project = fixture.conversation.project_id.clone();
    assert!(
        fixture
            .store
            .conversations(project, Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    assert_eq!(
        fixture.store.project_uses(Some(PersonId::owner())).await?[0].conversations,
        0
    );
    assert!(matches!(
        fixture.store.conversation(id.clone()).await,
        Err(StoreError::Removed)
    ));
    // What arrives late changes nothing, and nothing is brought back.
    assert!(matches!(
        fixture.send("tarde", &fixture.nina).await,
        Err(error) if matches!(error.downcast_ref(), Some(StoreError::Removed))
    ));
    let again = fixture
        .store
        .create_conversation(
            fixture.conversation.clone(),
            message("de novo"),
            vec![fixture.nina.clone()],
        )
        .await?;
    assert!(!again);
    assert_eq!(fixture.store.remove_conversation(id, None, 31).await?, None);

    let spent = TurnEnd {
        usage: Usage {
            cost_usd: Some(0.5),
            ..Usage::default()
        },
        ..done("tarde demais")
    };
    assert!(
        fixture
            .store
            .finish_turn(turn.id, Engine::Claude, spent)
            .await?
    );
    assert_eq!(fixture.store.spending(30, None).await?.used_usd, 0.5);
    assert!(fixture.texts().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn renaming_keeps_the_place_in_the_list() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = fixture.conversation.id.clone();
    let project = fixture.conversation.project_id.clone();
    let used_at = fixture
        .store
        .conversations(project.clone(), Some(PersonId::owner()))
        .await?[0]
        .updated_at;

    fixture
        .store
        .rename_conversation(id.clone(), "Cobrança".to_owned())
        .await?;

    let summary = fixture
        .store
        .conversations(project, Some(PersonId::owner()))
        .await?
        .remove(0);
    assert_eq!(summary.conversation.title, "Cobrança");
    assert_eq!(summary.updated_at, used_at);
    let unknown = ConversationId::random();
    let missing = fixture
        .store
        .rename_conversation(unknown, "x".to_owned())
        .await;
    assert!(matches!(missing, Err(StoreError::NotFound(_))));
    Ok(())
}

#[tokio::test]
async fn a_backup_shares_the_files_that_did_not_change() -> Result<()> {
    let fixture = Fixture::new().await?;
    let files = fixture.folder.path().join("files");
    let kept = fixture.folder.path().join("backups");
    let id = fixture.conversation.id.clone();
    let attachment = Attachment {
        id: AttachmentId::random(),
        name: "nota.txt".to_owned(),
        bytes: 4,
        kind: AttachmentKind::Text,
        extension: "txt".to_owned(),
        heard: None,
        said_in: None,
        message_id: None,
        pages: None,
        made: None,
        recorded: None,
    };
    let file = files.join(id.to_string()).join(attachment.file_name());
    std::fs::create_dir_all(files.join(id.to_string()))?;
    std::fs::write(&file, "nota")?;
    fixture
        .store
        .add_attachment(id.clone(), attachment.clone(), PersonId::owner(), 1)
        .await?;

    for at in [1000, 2000] {
        fixture
            .store
            .back_up(kept.clone(), files.clone(), at)
            .await?;
    }

    let copies = backups(&kept)?;
    assert_eq!(copies.len(), 2);
    let inside: Vec<_> = copies
        .iter()
        .map(|copy| {
            copy.path
                .with_extension("files")
                .join(id.to_string())
                .join(attachment.file_name())
        })
        .collect();
    assert!(same_file(&inside[0], &inside[1])?);
    // Its own copy, which nothing done to the file in use changes.
    assert!(!same_file(&inside[0], &file)?);
    let database = std::fs::metadata(&copies[0].path)?.len();
    assert_eq!(copies[0].bytes, database + 4);

    std::fs::remove_dir_all(&files)?;
    let Fixture { store, folder, .. } = fixture;
    store.close();
    let database = folder.path().join("test.db");
    let aside = restore(&database, &files, &copies[1].path, 3)?.context("nothing aside")?;
    assert_eq!(std::fs::read_to_string(&file)?, "nota");
    assert!(aside.exists());
    // What was there stays with its files, to be brought back the same way.
    std::fs::write(&file, "nova")?;
    restore(&database, &files, &copies[1].path, 4)?;
    let kept = folder.path().join("test.db.before-restore-4.files");
    let kept = kept.join(id.to_string()).join(attachment.file_name());
    assert_eq!(std::fs::read_to_string(kept)?, "nova");
    Ok(())
}

/// Whether two names are of one file.
#[cfg(unix)]
fn same_file(one: &std::path::Path, other: &std::path::Path) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    Ok(std::fs::metadata(one)?.ino() == std::fs::metadata(other)?.ino())
}

#[cfg(windows)]
use same_file::is_same_file as same_file;
