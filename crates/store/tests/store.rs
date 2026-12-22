//! The rules of the queue and of what is kept, on a real database file.

use anarchy_store::{
    AgentId, AgentTurn, Color, Conversation, ConversationId, Engine, Failure, FailureKind, Line,
    MessageId, NewMessage, Profile, Project, ProjectId, Sent, Shape, StartedTurn, Store,
    StoreError, TurnEnd, TurnResult, TurnState, Usage,
};
use anyhow::{Context, Result};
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
        name: name.to_owned(),
        role: "Revisa".to_owned(),
        instructions: String::new(),
        engine: Engine::Claude,
        model: "haiku".to_owned(),
        folder: None,
        shape: Shape::Leaf,
        color: Color::Green,
    }
}

fn message(text: &str) -> NewMessage {
    NewMessage {
        id: MessageId::random(),
        at: 10,
        text: text.to_owned(),
    }
}

fn end(text: &str, result: TurnResult) -> TurnEnd {
    TurnEnd {
        at: 20,
        text: text.to_owned(),
        result,
        session: None,
        usage: Usage::default(),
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
        store.create_agent(nina.clone(), profile("Nina"), 1).await?;
        store.create_agent(ivo.clone(), profile("Ivo"), 2).await?;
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

    async fn next(&self) -> Result<Option<StartedTurn>> {
        Ok(self.store.next_turn(MessageId::random(), 15).await?)
    }

    async fn started(&self) -> Result<StartedTurn> {
        self.next().await?.context("the queue is empty")
    }

    async fn finish(&self, turn: &StartedTurn, end: TurnEnd) -> Result<()> {
        Ok(self.store.finish_turn(turn.id, Engine::Claude, end).await?)
    }

    async fn turns(&self) -> Result<Vec<AgentTurn>> {
        Ok(self.store.agent_turns(self.conversation.id.clone()).await?)
    }

    async fn states(&self) -> Result<Vec<TurnState>> {
        Ok(self.turns().await?.iter().map(|turn| turn.state).collect())
    }

    async fn texts(&self) -> Result<Vec<String>> {
        let id = self.conversation.id.clone();
        let page = self.store.messages(id, None, 50).await?;
        Ok(page.messages.into_iter().map(|one| one.text).collect())
    }

    /// Closes the database in the middle of whatever was running, and opens it again.
    async fn restart(self) -> Result<Self> {
        self.store.close();
        let store = Store::open(&self.folder.path().join("test.db"))?;
        store.recover(30).await?;
        Ok(Self { store, ..self })
    }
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
    let story = fixture.store.whole_story(third.id).await?;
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

    assert_eq!(stop(&fixture.nina).await?, None);
    assert_eq!(fixture.states().await?, [TurnState::Stopped]);
    assert_eq!(fixture.next().await?, None);

    let again = fixture
        .store
        .take_up_again(id.clone(), fixture.nina.clone())
        .await?;
    assert!(again);
    let turn = fixture.started().await?;
    assert_eq!(turn.news, [line(None, "primeiro")]);
    assert_eq!(stop(&fixture.nina).await?, Some(turn.id));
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
async fn a_restart_keeps_what_was_written_and_asks_the_person() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    fixture
        .store
        .save_draft(turn.answer.id.clone(), "pela metade".to_owned());

    let fixture = fixture.restart().await?;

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
    for number in 2..=5 {
        fixture.send(&number.to_string(), &fixture.nina).await?;
    }
    let id = fixture.conversation.id.clone();

    let latest = fixture.store.messages(id.clone(), None, 2).await?;
    let before = Some(latest.messages[0].id.clone());
    let older = fixture.store.messages(id, before, 5).await?;

    let texts = |page: &anarchy_store::Page| -> Vec<String> {
        page.messages.iter().map(|one| one.text.clone()).collect()
    };
    assert_eq!(texts(&latest), ["4", "5"]);
    assert!(latest.has_older);
    assert_eq!(texts(&older), ["primeiro", "2", "3"]);
    assert!(!older.has_older);
    Ok(())
}

#[tokio::test]
async fn only_the_running_answer_is_open() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let id = fixture.conversation.id.clone();
    let is_open = || async {
        let page = fixture.store.messages(id.clone(), None, 5).await?;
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
    let summaries = fixture.store.conversations(project_id).await?;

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
            .create_agent(AgentId::random(), profile(name), 3)
    };
    assert!(matches!(create("NINA").await, Err(StoreError::Taken)));

    fixture.store.remove_agent(fixture.nina.clone(), 4).await?;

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
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new().await?;
    let path = fixture.folder.path().join("test.db");

    assert!(matches!(Store::open(&path), Err(StoreError::InUse)));
    for name in ["test.db", "test.db-wal"] {
        let mode = std::fs::metadata(fixture.folder.path().join(name))?
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{name} can be read by others");
    }
    Ok(())
}
