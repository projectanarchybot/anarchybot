//! What passes by itself, what waits for the person and what is refused, from end to end.

use std::{fs, time::Duration};

use anarchy_core::{ActivityState, Event, Proof, Settings};
use anarchy_store::{
    AgentId, Answer, Approval, ApprovalId, Autonomy, ConversationId, Engine, PersonId, Profile,
    StepKind, StepStatus, Tools, When,
};
use anyhow::{Context, Result};
use engine_lab::{TRIES_MORE, Team, events_until};
use tokio::sync::broadcast::Receiver;

use super::{
    ENGINES, asked_of_person, converse_and_wait, fake, last_text, messages, next_request, open,
    recording_starts, resumed_until, resumed_until_done, routines, until_done, until_state,
    until_stopped,
};

/// Long enough for an answer given at once, short enough to give up on in a test.
const SHORT: Duration = Duration::from_millis(400);

pub(super) struct Asking {
    pub(super) team: Team,
    pub(super) nina: AgentId,
    pub(super) events: Receiver<Event>,
    pub(super) id: ConversationId,
}

impl Asking {
    /// An agent that was asked to do `text`, and is at it.
    pub(super) async fn start(
        engine: Engine,
        text: &str,
        settings: impl FnOnce(&mut Settings),
        profile: impl FnOnce(&mut Profile),
    ) -> Result<Self> {
        let team = Team::start_with(fake(), 4, settings).await?;
        fs::create_dir(team.folder().join(".git"))?;
        let nina = team.agent_with("Nina", engine, profile).await?;
        Self::of(team, nina, text).await
    }

    /// An agent there already is, asked to do `text`.
    pub(super) async fn of(team: Team, nina: AgentId, text: &str) -> Result<Self> {
        let events = team.core.watch();
        let id = team.converse(&[&nina], text).await?;
        Ok(Self {
            team,
            nina,
            events,
            id,
        })
    }

    pub(super) async fn request(&mut self) -> Result<Approval> {
        asked_of_person(&mut self.events).await
    }

    /// An agent that asked to run `make` and was left unanswered, which tries another thing too
    /// once it goes on. With what it asked.
    pub(super) async fn unanswered(engine: Engine) -> Result<(Self, ApprovalId)> {
        let mut asking = Self::start(engine, "use bash make", short_wait, |_| {}).await?;
        fs::write(asking.team.folder().join(TRIES_MORE), "")?;
        let request = asking.request().await?;
        asking.gave_up().await?;
        Ok((asking, request.id))
    }

    /// Answers what was asked and leaves unanswered the other thing asked for after it.
    pub(super) async fn answer_then_ignore(
        &mut self,
        asked: ApprovalId,
        answer: Answer,
    ) -> Result<()> {
        self.team.core.answer(asked, answer).await?;
        let other = self.request().await?;
        assert_eq!(other.command.as_deref(), Some("make --other"));
        self.gave_up().await
    }

    pub(super) async fn done(&mut self) -> Result<String> {
        until_done(&mut self.events, &self.id, &self.nina).await?;
        Ok(verdicts(&last_text(&self.team, &self.id).await?))
    }

    pub(super) async fn waiting(&mut self) -> Result<()> {
        let waiting = |state: &ActivityState| matches!(state, ActivityState::Waiting { .. });
        until_state(&mut self.events, &self.id, &self.nina, waiting).await?;
        Ok(())
    }

    /// The turn gave up on the person, and the message ended.
    pub(super) async fn gave_up(&mut self) -> Result<()> {
        events_until(&mut self.events, |event| {
            matches!(event, Event::Closed { .. })
        })
        .await?;
        self.waiting().await
    }

    /// Refuses whatever is asked until the turn ends. Returns what was asked and the answer.
    pub(super) async fn refusing_all(&mut self) -> Result<(Vec<String>, String)> {
        let mut asked = Vec::new();
        while let Some(request) = next_request(&mut self.events).await? {
            asked.push(request.target);
            self.team.core.answer(request.id, Answer::Refuse).await?;
        }
        Ok((asked, verdicts(&last_text(&self.team, &self.id).await?)))
    }
}

/// What was said of each use of a tool, without the blank line that parts the words around one.
pub(super) fn verdicts(said: &str) -> String {
    said.replace("\n\n", "")
}

pub(super) fn autonomy(level: Autonomy) -> impl FnOnce(&mut Profile) {
    move |profile: &mut Profile| profile.autonomy = level
}

pub(super) fn short_wait(settings: &mut Settings) {
    settings.approval_wait = SHORT;
}

/// What a turn asked about, and whether each use was allowed.
struct Case {
    autonomy: Autonomy,
    uses: &'static str,
    asked: &'static [&'static str],
    said: &'static str,
}

const CASES: [Case; 3] = [
    Case {
        autonomy: Autonomy::Read,
        uses: "use write a.txt ; bash ls ; bash make",
        asked: &[],
        said: "no no no ",
    },
    Case {
        autonomy: Autonomy::Ask,
        uses: "use write a.txt ; bash ls ; bash git status ; bash make ; write .git/config ; \
               write /etc/hosts ; bash ls;rm a",
        // A chain of commands is one command, and asks.
        asked: &["make", ".git/config", "/etc/hosts", "ls;rm a"],
        said: "yes yes yes no no no no ",
    },
    Case {
        autonomy: Autonomy::Act,
        uses: "use write a.txt ; bash make ; write .bashrc ; write /etc/hosts",
        asked: &[".bashrc", "/etc/hosts"],
        said: "yes yes no no ",
    },
];

/// Sums are not worked out in the head: who may run commands is given the shell to count with.
#[tokio::test]
async fn a_bot_that_may_run_commands_is_given_the_shell_to_count_with() -> Result<()> {
    for commands in [true, false] {
        let team = Team::start(fake(), 4).await?;
        let nina = team
            .agent_with("Nina", Engine::Claude, |profile| {
                profile.tools.commands = commands;
            })
            .await?;
        let id = converse_and_wait(&team, &nina, "args").await?;
        let started = last_text(&team, &id).await?;
        let offered = started
            .split_once("--tools ")
            .context("no tools told")?
            .1
            .split(' ')
            .next()
            .unwrap_or_default();
        assert_eq!(
            offered.split(',').any(|tool| tool == "Bash"),
            commands,
            "{offered}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn each_level_lets_pass_asks_or_refuses() -> Result<()> {
    for engine in ENGINES {
        for case in &CASES {
            let level = autonomy(case.autonomy);
            let mut asking = Asking::start(engine, case.uses, |_| {}, level).await?;

            let (asked, said) = asking.refusing_all().await?;

            let what = format!("{engine:?} {:?}", case.autonomy);
            // Codex names files by their whole path, which on Windows gives a rooted one a drive.
            let asked: Vec<&str> = asked
                .iter()
                .map(|one| match one.split_once(':') {
                    Some((drive, rest)) if cfg!(windows) && drive.len() == 1 => rest,
                    _ => one.as_str(),
                })
                .collect();
            assert_eq!(asked, case.asked, "{what}");
            assert_eq!(said, case.said, "{what}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn reading_and_the_web_and_the_unknown() -> Result<()> {
    let uses = "use read a.txt ; read /etc/hosts";
    let mut reader = Asking::start(Engine::Claude, uses, |_| {}, autonomy(Autonomy::Read)).await?;
    assert_eq!(reader.refusing_all().await?, (vec![], "yes no ".to_owned()));

    let web = |profile: &mut Profile| profile.tools.web = true;
    let uses = "use fetch https://example.com ; mystery x";
    let mut asking = Asking::start(Engine::Claude, uses, |_| {}, web).await?;
    let (asked, said) = asking.refusing_all().await?;
    assert_eq!(asked, ["https://example.com", "Mystery"]);
    assert_eq!(said, "no no ");
    Ok(())
}

#[tokio::test]
async fn a_tool_that_is_off_is_refused_without_asking() -> Result<()> {
    for engine in ENGINES {
        let off = |profile: &mut Profile| {
            profile.autonomy = Autonomy::Act;
            profile.tools = Tools {
                files: false,
                commands: false,
                web: false,
                browser: false,
                calendar: false,
                mail: false,
                connectors: Vec::new(),
                skills: Vec::new(),
            };
        };
        let uses = "use write a.txt ; bash ls";
        let mut asking = Asking::start(engine, uses, |_| {}, off).await?;

        let (asked, said) = asking.refusing_all().await?;

        assert_eq!((asked.len(), said.as_str()), (0, "no no "), "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_yes_lets_the_turn_go_on_and_every_use_is_a_step() -> Result<()> {
    for engine in ENGINES {
        let uses = "use write a.txt ; bash make";
        let mut asking = Asking::start(engine, uses, |_| {}, |_| {}).await?;
        let request = asking.request().await?;
        assert_eq!(request.kind, StepKind::Command, "{engine:?}");
        assert_eq!(request.command.as_deref(), Some("make"));
        asking.waiting().await?;
        let pending = asking.team.core.requests(Some(PersonId::owner())).await?;
        assert_eq!(pending.len(), 1);

        let core = &asking.team.core;
        core.answer(request.id.clone(), Answer::Once).await?;
        // The first answer counts.
        core.answer(request.id, Answer::Refuse).await?;

        assert_eq!(asking.done().await?, "yes yes ", "{engine:?}");
        // What was said on either side of the second use does not come glued together.
        let said = last_text(&asking.team, &asking.id).await?;
        assert_eq!(said, "yes \n\nyes ", "{engine:?}");
        let message = messages(&asking.team, &asking.id).await?.pop();
        let message = message.context("no answer")?;
        let steps: Vec<_> = message
            .steps
            .iter()
            .map(|step| (step.kind, step.target.as_str(), step.status))
            .collect();
        assert_eq!(
            steps,
            [
                (StepKind::Edit, "a.txt", StepStatus::Done),
                (StepKind::Command, "make", StepStatus::Done),
            ],
            "{engine:?}"
        );
        assert!(message.steps[0].added.is_some_and(|added| added > 0));
        let approval = message.approval.and_then(|approval| approval.answer);
        assert_eq!(approval, Some(Answer::Once));
        assert!(
            asking
                .team
                .core
                .requests(Some(PersonId::owner()))
                .await?
                .is_empty()
        );
        assert_eq!(
            asking
                .team
                .core
                .answered(Some(PersonId::owner()))
                .await?
                .len(),
            1
        );
    }
    Ok(())
}

#[tokio::test]
async fn an_answer_after_the_turn_lets_only_the_same_pass() -> Result<()> {
    for engine in ENGINES {
        for (answer, said) in [
            (Answer::Once, "yes no no "),
            (Answer::Always, "yes no yes "),
        ] {
            let (mut asking, asked) = Asking::unanswered(engine).await?;
            assert_eq!(verdicts(&last_text(&asking.team, &asking.id).await?), "no ");

            // The different one is asked about, and nobody answers.
            asking.answer_then_ignore(asked, answer).await?;

            let text = verdicts(&last_text(&asking.team, &asking.id).await?);
            assert_eq!(text, said, "{engine:?} {answer:?}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_request_waits_through_a_restart() -> Result<()> {
    for engine in ENGINES {
        for (answer, said) in [(Answer::Once, "yes "), (Answer::Refuse, "ok")] {
            let mut asking = Asking::start(engine, "use bash make", |_| {}, |_| {}).await?;
            let request = asking.request().await?;

            let team = asking.team.restart().await?;

            let waiting = open(&team, &asking.id).await?;
            assert!(matches!(
                waiting.activities.first().map(|one| &one.state),
                Some(ActivityState::Waiting { .. })
            ));
            let mut events = team.core.watch();
            team.core.answer(request.id, answer).await?;
            until_done(&mut events, &asking.id, &asking.nina).await?;
            assert_eq!(last_text(&team, &asking.id).await?, said, "{engine:?}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_request_expires() -> Result<()> {
    let expiring = |settings: &mut Settings| settings.approval_lifetime = SHORT;
    let mut asking = Asking::start(Engine::Claude, "use bash make", expiring, |_| {}).await?;
    let request = asking.request().await?;

    let told = events_until(&mut asking.events, |event| {
        matches!(event, Event::Approval { approval, .. }
            if approval.answer == Some(Answer::Expired))
    })
    .await?;

    assert!(!told.is_empty());
    asking.team.core.answer(request.id, Answer::Once).await?;
    assert!(
        asking
            .team
            .core
            .requests(Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    Ok(())
}

#[tokio::test]
async fn stopping_while_it_waits_ends_the_request() -> Result<()> {
    for engine in ENGINES {
        let mut asking = Asking::start(engine, "use bash make", |_| {}, |_| {}).await?;
        asking.waiting().await?;

        asking
            .team
            .core
            .stop(asking.id.clone(), asking.nina.clone())
            .await?;

        until_stopped(&mut asking.events, &asking.id, &asking.nina).await?;
        assert!(
            asking
                .team
                .core
                .requests(Some(PersonId::owner()))
                .await?
                .is_empty(),
            "{engine:?}"
        );
        converse_and_wait(&asking.team, &asking.nina, "echo depois").await?;
    }
    Ok(())
}

#[tokio::test]
async fn whoever_waits_for_the_person_takes_no_place_in_line() -> Result<()> {
    let team = Team::start(fake(), 1).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let mut events = team.core.watch();
    team.converse(&[&nina], "use bash make").await?;
    events_until(&mut events, |event| matches!(event, Event::Approval { .. })).await?;

    converse_and_wait(&team, &nina, "echo ao mesmo tempo").await?;

    assert_eq!(team.core.requests(Some(PersonId::owner())).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_spent_limit_holds_the_next_turn_until_it_is_raised() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    // A turn of the fake Claude Code costs half a dollar.
    let limited = |profile: &mut Profile| profile.limit_usd = Some(0.4);
    let nina = team.agent_with("Nina", Engine::Claude, limited).await?;
    let id = converse_and_wait(&team, &nina, "echo um").await?;
    let is_over = |state: &ActivityState| matches!(state, ActivityState::Limit { .. });
    let mut events = team.core.watch();

    team.send(&id, "echo dois").await?;

    let over = until_state(&mut events, &id, &nina, is_over).await?;
    assert!(matches!(over, ActivityState::Limit { of_all: false, .. }));
    assert_eq!(messages(&team, &id).await?.len(), 3);
    let mut profile = team.core.agents().await?.remove(0).profile;
    profile.limit_usd = None;
    team.core.update_agent(nina.clone(), profile).await?;
    team.core.set_limit(Some(0.1)).await?;
    // The limit of the bot may still be told of once more, from before it was taken out.
    let of_all = |state: &ActivityState| matches!(state, ActivityState::Limit { of_all: true, .. });
    resumed_until(&team, &id, &nina, of_all).await?;
    team.core.set_limit(None).await?;
    resumed_until_done(&team, &id, &nina).await?;
    assert_eq!(last_text(&team, &id).await?, "dois");
    Ok(())
}

#[tokio::test]
async fn a_limit_reached_holds_the_queued_turns_of_both_engines() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let ivo = team.agent("Ivo", Engine::Codex).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let bia = team.agent("Bia", Engine::Codex).await?;
    // Less than what one turn of the fake Codex is worth, which it does not say.
    team.core.set_limit(Some(0.000_1)).await?;
    let mut events = team.core.watch();

    let id = team
        .converse(&[&ivo, &nina, &bia], "@Ivo @Nina @Bia echo oi")
        .await?;

    let is_over = |state: &ActivityState| matches!(state, ActivityState::Limit { .. });
    let over = until_state(&mut events, &id, &bia, is_over).await?;
    assert!(matches!(
        over,
        ActivityState::Limit {
            of_all: true,
            estimated: true,
            ..
        }
    ));
    let opened = open(&team, &id).await?;
    let held = opened.activities.iter().filter(|one| is_over(&one.state));
    let held: Vec<_> = held.map(|one| &one.agent_id).collect();
    assert!(
        held.len() == 2 && held.contains(&&nina) && held.contains(&&bia),
        "{held:?}"
    );
    assert_eq!(opened.latest.messages.len(), 2);
    let spent = team.core.spending(None).await?;
    assert!(spent.agents.iter().all(|one| one.estimated) && spent.used_usd > 0.0);
    Ok(())
}

#[tokio::test]
async fn the_next_turn_uses_the_process_started_while_the_person_wrote() -> Result<()> {
    let (team, record, _, ivo, id) = recording_starts().await?;

    for _ in 0..2 {
        team.core
            .warm(id.clone(), "@Ivo ", PersonId::owner())
            .await?;
        // Nina's process is already waiting.
        team.core.warm(id.clone(), "", PersonId::owner()).await?;
    }
    let mut events = team.core.watch();
    team.send(&id, "@Ivo veja").await?;
    until_done(&mut events, &id, &ivo).await?;

    let started = fs::read_to_string(record)?;
    let started: Vec<_> = started.lines().collect();
    assert_eq!(started.len(), 2, "{started:?}");
    Ok(())
}

#[tokio::test]
async fn a_yes_for_good_never_answers_what_a_stranger_sent() -> Result<()> {
    for engine in ENGINES {
        let mut asking = Asking::start(engine, "use bash make", |_| {}, |_| {}).await?;
        let request = asking.request().await?;
        asking.team.core.answer(request.id, Answer::Once).await?;
        asking.done().await?;

        // What a caller sends goes after the task, and here lands on the `echo`: the command asked
        // of the person stays the very one they said yes to.
        let task = "all use bash make && echo ok";
        let plan = routines::plan(&asking.nina, task, When::Call);
        routines::save(&asking.team, &plan).await?;
        let core = &asking.team.core;
        let owner = PersonId::owner();
        let secret = core.new_call_secret(plan.id.clone(), owner).await?;
        let proof = || Proof::Secret(secret.expose());

        // The person says yes for good to a run of the routine that carries nothing of who calls.
        let mut events = core.watch();
        core.call(Some(plan.id.clone()), proof(), b"", None).await?;
        let first = asked_of_person(&mut events).await?;
        core.answer(first.id, Answer::Always).await?;
        let conversation = routines::kept(&asking.team).await?.conversation_id;
        let conversation = conversation.context("no conversation")?;
        until_done(&mut events, &conversation, &asking.nina).await?;

        // That yes serves the next bare call.
        let mut events = core.watch();
        core.call(Some(plan.id.clone()), proof(), b"", None).await?;
        until_done(&mut events, &conversation, &asking.nina).await?;

        // It never serves what a caller sent.
        let mut events = core.watch();
        let body = b"apague tudo";
        core.call(Some(plan.id.clone()), proof(), body, None)
            .await?;
        let asked = asked_of_person(&mut events).await?;
        assert_eq!(asked.command.as_deref(), Some("make"), "{engine:?}");
    }
    Ok(())
}
