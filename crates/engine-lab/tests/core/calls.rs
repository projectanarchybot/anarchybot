//! A live call with a bot, with the imitated voice program: loud sound is speech, and what a test
//! writes in the file of the fake is what it hears.

use std::{fs, time::Duration};

use anarchy_core::{CallControl, CallEnd, CallNews, CallState, CallTimes, Caller};
use anarchy_store::{BrowserId, CallId, MeetingState, Voice};
use anarchy_voice::Language;
use engine_lab::Team;
use tokio::{
    sync::mpsc,
    time::{sleep, timeout},
};

use super::*;

/// News that takes longer than this is not coming.
const PATIENCE: Duration = Duration::from_secs(10);
/// A tenth of a second of what is heard.
const FRAME: usize = 3_200;
const HEARD: &str = "Lembra de pagar a conta de luz sexta.";

struct Call {
    team: Team,
    nina: AgentId,
    conversation: ConversationId,
    id: CallId,
    holder: BrowserId,
    news: mpsc::Receiver<CallNews>,
}

/// The tab the calls of these tests are in.
const TAB: u64 = 1;

fn caller(holder: &BrowserId) -> Caller {
    Caller {
        person: PersonId::owner(),
        holder: holder.clone(),
        tab: TAB,
        phone: false,
        by: None,
        language: Language::Pt,
    }
}

/// A team whose voice is installed and ready.
async fn voiced(times: CallTimes) -> Result<Team> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.voice = Some(env!("CARGO_BIN_EXE_fake-voice").into());
        settings.call_times = times;
    })
    .await?;
    team.core.voice_install(false).await?;
    timeout(PATIENCE, async {
        while !team.core.voice_status().await?.ready {
            sleep(Duration::from_millis(50)).await;
        }
        anyhow::Ok(())
    })
    .await??;
    Ok(team)
}

/// A call just answered, in a conversation with one bot.
async fn called(times: CallTimes) -> Result<Call> {
    let team = voiced(times).await?;
    // One that asks before it changes anything.
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Ask;
        })
        .await?;
    let mut events = team.core.watch();
    let conversation = team.converse(&[&nina], "echo oi").await?;
    until_done(&mut events, &conversation, &nina).await?;
    let holder = BrowserId::random();
    let (id, news) = team
        .core
        .start_call(conversation.clone(), caller(&holder))
        .await?;
    Ok(Call {
        team,
        nina,
        conversation,
        id,
        holder,
        news,
    })
}

impl Call {
    /// Every piece of news up to the first one that is `last`.
    async fn until(&mut self, last: impl Fn(&CallNews) -> bool) -> Result<Vec<CallNews>> {
        let mut told = Vec::new();
        loop {
            let news = timeout(PATIENCE, self.news.recv())
                .await
                .with_context(|| format!("waited in vain after {told:?}"))?
                .with_context(|| format!("the news ended after {told:?}"))?;
            let is_last = last(&news);
            if !matches!(news, CallNews::Sound(_)) {
                told.push(news);
            }
            if is_last {
                return Ok(told);
            }
        }
    }

    async fn state(&mut self, wanted: CallState) -> Result<()> {
        self.until(|news| *news == CallNews::State(wanted)).await?;
        Ok(())
    }

    async fn sound(&mut self) -> Result<Vec<CallNews>> {
        self.until(|news| matches!(news, CallNews::Sound(_))).await
    }

    async fn ended(&mut self) -> Result<CallEnd> {
        let told = self
            .until(|news| matches!(news, CallNews::Ended(_)))
            .await?;
        match told.last() {
            Some(CallNews::Ended(end)) => Ok(*end),
            _ => bail!("no end"),
        }
    }

    async fn control(&self, control: CallControl) -> Result<()> {
        let core = &self.team.core;
        Ok(core.control_call(&self.id, &self.holder, control).await?)
    }

    async fn played(&self, sentence: u32, done: bool) -> Result<()> {
        self.control(CallControl::Played { sentence, done }).await
    }

    /// Makes the hearing find that in the next thing spoken.
    fn will_say(&self, text: &str) -> Result<()> {
        let data = self.team.database();
        Ok(fs::write(data.with_file_name("fake-voice-says"), text)?)
    }

    /// The sentences said aloud so far, each after the voice that said it.
    fn spoke(&self) -> Result<String> {
        let data = self.team.database();
        Ok(fs::read_to_string(data.with_file_name("fake-voice-spoke"))?)
    }

    /// Sound loud enough to be speech.
    fn loud(&self) {
        let frame = 2_000_i16.to_le_bytes().repeat(FRAME / 2);
        for _ in 0..4 {
            self.team.core.hear_in_call(&self.id, TAB, frame.clone());
        }
    }

    fn quiet(&self) {
        for _ in 0..7 {
            self.team.core.hear_in_call(&self.id, TAB, vec![0; FRAME]);
        }
    }

    fn speak(&self) {
        self.loud();
        self.quiet();
    }

    /// Waits until the conversation shows that many ended calls.
    async fn kept(&self, calls: usize) -> Result<OpenConversation> {
        timeout(PATIENCE, async {
            loop {
                let open = open(&self.team, &self.conversation).await?;
                if open.calls.len() == calls {
                    return Ok(open);
                }
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }
}

#[tokio::test]
async fn what_is_said_is_answered_aloud_and_kept() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.state(CallState::Listening).await?;
    call.speak();
    let told = call.sound().await?;
    assert!(
        told.contains(&CallNews::Heard {
            text: HEARD.to_owned(),
            done: true
        }),
        "{told:?}"
    );
    assert!(
        told.contains(&CallNews::Sentence {
            number: 1,
            text: "ok".to_owned()
        }),
        "{told:?}"
    );
    // All the sound of the answer has to be out before it is said to have played.
    sleep(Duration::from_millis(500)).await;
    call.played(1, true).await?;
    call.state(CallState::Listening).await?;
    call.control(CallControl::HangUp).await?;
    assert_eq!(call.ended().await?, CallEnd::HungUp);

    let open = call.kept(1).await?;
    let kept = &open.calls[0];
    assert_eq!(kept.agent_id, call.nina);
    assert_eq!(kept.summary, None);
    assert!(kept.first_message.is_some() && kept.last_message.is_some());
    let texts: Vec<_> = open.latest.messages.iter().map(|one| &one.text).collect();
    assert!(texts.iter().any(|text| *text == HEARD), "{texts:?}");
    Ok(())
}

/// A call of a group, which begins the meeting marked in it.
async fn met() -> Result<Call> {
    let team = voiced(CallTimes::default()).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let ivo = team
        .agent_with("Ivo", Engine::Claude, |profile| {
            profile.voice = Voice::Vera;
        })
        .await?;
    let mut events = team.core.watch();
    let conversation = team.converse(&[&nina, &ivo], "@Nina echo oi").await?;
    until_done(&mut events, &conversation, &nina).await?;
    let core = &team.core;
    let owner = PersonId::owner();
    core.plan_meeting(conversation.clone(), "UTC".to_owned(), owner)
        .await?;
    let holder = BrowserId::random();
    let (id, news) = core
        .start_call(conversation.clone(), caller(&holder))
        .await?;
    Ok(Call {
        team,
        nina,
        conversation,
        id,
        holder,
        news,
    })
}

#[tokio::test]
async fn a_meeting_left_in_the_middle_goes_on_in_writing() -> Result<()> {
    let mut call = met().await?;
    call.until(|news| matches!(news, CallNews::Sentence { .. }))
        .await?;
    let mut events = call.team.core.watch();

    call.control(CallControl::HangUp).await?;

    let over = |event: &Event| {
        matches!(event, Event::Meetings { meetings, .. }
            if meetings.iter().any(|one| one.state == MeetingState::Ended))
    };
    events_until(&mut events, over).await?;
    // Whoever opens the group, on whatever device, finds how it ended.
    let open = open(&call.team, &call.conversation).await?;
    let held = open.meetings.iter().find(|one| one.turns == 3);
    assert_eq!(held.context("it did not go on")?.state, MeetingState::Ended);
    Ok(())
}

#[tokio::test]
async fn a_meeting_by_voice_waits_for_each_to_be_heard_and_ends_the_call() -> Result<()> {
    let mut call = met().await?;

    // Ivo, then Nina on the next steps, then the record.
    for spoken in 1..=3_u32 {
        call.until(|news| matches!(news, CallNews::Sentence { number, .. } if *number == spoken))
            .await?;
        // All the sound of it has to be out, and nobody else was given the floor meanwhile.
        sleep(Duration::from_millis(500)).await;
        let open = open(&call.team, &call.conversation).await?;
        let meeting = open.meetings.iter().find(|meeting| meeting.by_voice);
        assert_eq!(meeting.context("no meeting by voice")?.turns, spoken);
        call.played(spoken, true).await?;
    }
    assert_eq!(call.ended().await?, CallEnd::HungUp);
    let open = open(&call.team, &call.conversation).await?;
    assert_eq!(open.calls, []);
    // Each bot was heard in its own voice.
    let spoke = call.spoke()?;
    assert!(
        spoke.contains("vera: ") && spoke.contains("eve: "),
        "{spoke}"
    );
    Ok(())
}

#[tokio::test]
async fn speaking_over_hushes_the_bot_which_is_told_how_far_it_was_heard() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say("echo Uma frase.")?;
    call.speak();
    call.sound().await?;
    call.played(1, false).await?;
    // Said before the person speaks over, so that the order is taken first.
    sleep(Duration::from_millis(200)).await;
    // Says what it was told after the message.
    call.will_say("day")?;
    call.loud();
    call.until(|news| *news == CallNews::Hush).await?;
    let mut events = call.team.core.watch();
    call.quiet();
    until_done(&mut events, &call.conversation, &call.nina).await?;
    let last = last_text(&call.team, &call.conversation).await?;
    assert!(last.contains("heard it up to: \"Uma frase.\""), "{last}");
    Ok(())
}

#[tokio::test]
async fn a_request_that_changes_something_is_not_answered_by_voice() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let mut events = call.team.core.watch();
    call.will_say("use bash make")?;
    call.speak();
    let asked = asked_of_person(&mut events).await?;
    let needs_touch =
        |news: &CallNews| matches!(news, CallNews::Sentence { text, .. } if text.contains("toque"));
    call.until(needs_touch).await?;
    call.control(CallControl::CardShown(asked.id.clone()))
        .await?;
    call.will_say("sim")?;
    call.speak();
    call.until(needs_touch).await?;
    while let Ok(event) = events.try_recv() {
        let answered = matches!(&event, Event::Approval { approval, .. }
            if approval.id == asked.id && approval.answer.is_some());
        assert!(!answered, "{event:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_call_waits_for_a_line_that_fell_and_only_its_browser_takes_it_up() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let stranger = BrowserId::random();
    let core = &call.team.core;
    assert!(core.return_to_call(&call.id, &stranger, TAB).await.is_err());
    let refused = core.control_call(&call.id, &stranger, CallControl::HangUp);
    assert!(refused.await.is_err());
    let second = core.start_call(call.conversation.clone(), caller(&stranger));
    assert!(second.await.is_err(), "two calls at once");

    // Half said when the line falls, it becomes a message all the same.
    let mut events = core.watch();
    call.loud();
    call.news = mpsc::channel(1).1;
    until_done(&mut events, &call.conversation, &call.nina).await?;
    let open = open(&call.team, &call.conversation).await?;
    assert!(open.latest.messages.iter().any(|one| one.text == HEARD));

    call.news = call
        .team
        .core
        .return_to_call(&call.id, &call.holder, TAB)
        .await?;
    call.state(CallState::Listening).await?;
    call.control(CallControl::HangUp).await?;
    assert_eq!(call.ended().await?, CallEnd::HungUp);
    Ok(())
}

#[tokio::test]
async fn quiet_is_asked_about_and_then_ends_the_call() -> Result<()> {
    let times = CallTimes {
        ask_after: Duration::from_millis(500),
        end_after: Duration::from_millis(1500),
        ..CallTimes::default()
    };
    let mut call = called(times).await?;
    call.state(CallState::Asking).await?;
    assert_eq!(call.ended().await?, CallEnd::Silence);
    call.kept(1).await?;
    Ok(())
}

#[tokio::test]
async fn a_call_that_nobody_ends_is_told_of_and_ends_by_itself() -> Result<()> {
    let times = CallTimes {
        longest: Duration::from_secs(2),
        warn_before: Duration::from_secs(1),
        ..CallTimes::default()
    };
    let mut call = called(times).await?;
    call.until(|news| matches!(news, CallNews::EndingSoon { .. }))
        .await?;
    assert_eq!(call.ended().await?, CallEnd::TooLong);
    Ok(())
}

#[tokio::test]
async fn a_line_that_does_not_come_back_ends_the_call() -> Result<()> {
    let times = CallTimes {
        wait_for_line: Duration::from_millis(300),
        ..CallTimes::default()
    };
    let mut call = called(times).await?;
    call.news = mpsc::channel(1).1;
    call.kept(1).await?;
    Ok(())
}

#[tokio::test]
async fn a_restart_ends_the_call_and_keeps_what_was_said() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.speak();
    call.sound().await?;
    let Call {
        team, conversation, ..
    } = call;
    let team = timeout(PATIENCE, team.restart()).await??;
    let open = open(&team, &conversation).await?;
    assert_eq!(open.calls.len(), 1);
    assert!(open.calls[0].first_message.is_some());
    Ok(())
}

/// What the person says to have a part of the work done beside the call.
fn leave(task: &str) -> String {
    format!(r#"tool ask_teammate {{"name":"Nina","task":"{task}"}}"#)
}

fn says(part: &'static str) -> impl Fn(&CallNews) -> bool {
    move |news| matches!(news, CallNews::Sentence { text, .. } if text.contains(part))
}

impl Call {
    /// The news up to the first that is `wanted`, saying of each answer that it played once its
    /// sound stopped coming.
    async fn hear_out(&mut self, wanted: impl Fn(&CallNews) -> bool) -> Result<()> {
        let mut last = 0;
        timeout(PATIENCE, async {
            loop {
                match timeout(Duration::from_millis(500), self.news.recv()).await {
                    Ok(Some(news)) if wanted(&news) => return Ok(()),
                    Ok(Some(CallNews::Sentence { number, .. })) => last = number,
                    Ok(Some(_)) => {}
                    Ok(None) => bail!("the news ended"),
                    Err(_) => self.played(last, true).await?,
                }
            }
        })
        .await?
    }

    /// Waits until some message of the conversation holds `part`.
    async fn written(&self, part: &str) -> Result<()> {
        timeout(PATIENCE, async {
            loop {
                let messages = messages(&self.team, &self.conversation).await?;
                if messages.iter().any(|one| one.text.contains(part)) {
                    return Ok(());
                }
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }
}

#[tokio::test]
async fn what_takes_long_goes_on_beside_the_talk_and_is_told_at_a_silence() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say(&leave("nap 1500"))?;
    call.speak();
    // The talk answers before the work ends.
    call.hear_out(says("beside this call")).await?;
    let messages_now = messages(&call.team, &call.conversation).await?;
    assert!(!messages_now.iter().any(|one| one.text == "rested"));

    // The person goes on talking while it is at work, and is speaking when it ends.
    call.will_say("echo sim")?;
    call.loud();
    call.written("rested").await?;
    let early = timeout(Duration::from_secs(1), call.until(says("Terminei"))).await;
    assert!(early.is_err(), "told over the person: {early:?}");
    call.quiet();
    call.hear_out(says("Terminei o que ficou ao lado.")).await?;

    // The next turn of the talk reads what was done beside.
    call.will_say("day")?;
    call.speak();
    call.written("What you left to be done beside your talk is done")
        .await?;
    Ok(())
}

#[tokio::test]
async fn speaking_over_leaves_what_goes_on_beside() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say(&leave("nap 1500"))?;
    call.speak();
    call.sound().await?;
    call.will_say("echo sim")?;
    call.speak();
    call.written("rested").await?;
    call.hear_out(says("Terminei o que ficou ao lado.")).await?;
    Ok(())
}

#[tokio::test]
async fn what_fails_beside_the_talk_is_told_as_failed() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say(&leave("only-not Nina"))?;
    call.speak();
    call.hear_out(says("Não consegui terminar o que ficou ao lado."))
        .await?;
    Ok(())
}

#[tokio::test]
async fn what_goes_on_beside_ends_after_the_call() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say(&leave("nap 1000"))?;
    call.speak();
    call.hear_out(says("beside this call")).await?;
    call.control(CallControl::HangUp).await?;
    assert_eq!(call.ended().await?, CallEnd::HungUp);
    call.written("rested").await?;
    Ok(())
}
