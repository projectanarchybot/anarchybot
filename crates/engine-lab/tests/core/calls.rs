//! A live call with a bot, with the imitated voice program: loud sound is speech, and what a test
//! writes in the file of the fake is what it hears.

use std::{fs, time::Duration};

use anarchy_core::{
    CallControl, CallEnd, CallNews, CallState, CallTimes, Caller, Core, Ringing, Settings,
};
use anarchy_store::{Attachment, AttachmentId, Audience, BrowserId, CallId, MeetingState, Voice};
use anarchy_voice::Language;
use engine_lab::{Team, files_under};
use jiff::Timestamp;
use serde_json::json;
use tokio::{
    sync::mpsc,
    time::{sleep, timeout},
};

use super::{
    recall::{DENTIST, seed},
    *,
};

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

pub(super) fn caller(holder: &BrowserId) -> Caller {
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
    voiced_with(|settings| settings.call_times = times).await
}

/// A team whose voice is on, with other settings.
pub(super) async fn voiced_with(adjust: impl FnOnce(&mut Settings)) -> Result<Team> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.voice = Some(env!("CARGO_BIN_EXE_fake-voice").into());
        adjust(settings);
    })
    .await?;
    team.core.voice_install(false).await?;
    ready(&team).await?;
    Ok(team)
}

async fn ready(team: &Team) -> Result<()> {
    timeout(PATIENCE, async {
        while !team.core.voice_status().await?.ready {
            sleep(Duration::from_millis(50)).await;
        }
        anyhow::Ok(())
    })
    .await??;
    Ok(())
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
    answered(team, nina, conversation).await
}

/// Calls the bots of a conversation, which answer.
async fn answered(team: Team, nina: AgentId, conversation: ConversationId) -> Result<Call> {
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

    /// Ends the call by hand, as the person does.
    async fn hang_up(&mut self) -> Result<()> {
        self.control(CallControl::HangUp).await?;
        assert_eq!(self.ended().await?, CallEnd::HungUp);
        Ok(())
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
    answered(team, nina, conversation).await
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
async fn what_is_said_in_a_call_is_given_what_it_is_about() -> Result<()> {
    let team = voiced(CallTimes::default()).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let conversation = converse_and_wait(&team, &nina, "echo oi").await?;
    let team = seed(team, &nina, &conversation, &PersonId::owner(), DENTIST).await?;
    ready(&team).await?;
    let mut call = answered(team, nina, conversation).await?;
    let mut events = call.team.core.watch();

    // Says what it was told with the message.
    call.will_say("day o dentista")?;
    call.speak();
    until_done(&mut events, &call.conversation, &call.nina).await?;

    let last = last_text(&call.team, &call.conversation).await?;
    assert!(last.contains(DENTIST), "{last}");
    call.hang_up().await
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
    call.hang_up().await
}

#[tokio::test]
async fn a_call_ends_when_its_person_loses_the_bot_or_leaves() -> Result<()> {
    for lost in ["kept from it", "bot removed", "person removed"] {
        let team = voiced(CallTimes::default()).await?;
        let nina = team.agent("Nina", Engine::Claude).await?;
        let bia = joined(&team, "Bia").await?;
        let (mut events, conversation) = begun_by(&team, &nina, &bia, "echo oi").await?;
        until_done(&mut events, &conversation, &nina).await?;
        let holder = BrowserId::random();
        let by_bia = Caller {
            person: bia.clone(),
            ..caller(&holder)
        };
        let (id, news) = team.core.start_call(conversation.clone(), by_bia).await?;
        let mut call = Call {
            team,
            nina: nina.clone(),
            conversation,
            id,
            holder,
            news,
        };
        call.state(CallState::Listening).await?;
        let core = &call.team.core;
        match lost {
            "kept from it" => {
                core.set_bot_users(nina, PersonId::owner(), Audience::Mine, Vec::new())
                    .await?;
            }
            "bot removed" => core.remove_agent(nina, PersonId::owner()).await?,
            _ => {
                core.remove_person(bia).await?;
            }
        }
        assert_eq!(call.ended().await?, CallEnd::HungUp, "{lost}");
    }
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
        written_in(&self.team, &self.conversation, part).await
    }
}

async fn written_in(team: &Team, conversation: &ConversationId, part: &str) -> Result<()> {
    timeout(PATIENCE, async {
        loop {
            let messages = messages(team, conversation).await?;
            if messages.iter().any(|one| one.text.contains(part)) {
                return Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await?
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

    // The person goes on talking while it is at work, and is speaking when it ends. What
    // they say is answered by the next turn of the talk, which reads what was done beside.
    call.will_say("day")?;
    call.loud();
    call.written("rested").await?;
    let early = timeout(Duration::from_secs(1), call.until(says("Terminei"))).await;
    assert!(early.is_err(), "told over the person: {early:?}");
    call.quiet();
    call.hear_out(says("A tarefa paralela foi concluída."))
        .await?;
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
    call.hear_out(says("A tarefa paralela foi concluída."))
        .await?;
    Ok(())
}

#[tokio::test]
async fn what_fails_beside_the_talk_is_told_as_failed() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say(&leave("only-not Nina"))?;
    call.speak();
    call.hear_out(says("Não foi possível concluir a tarefa paralela."))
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

#[tokio::test]
async fn a_yes_said_aloud_allows_what_only_reads() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let mut events = call.team.core.watch();
    call.will_say("use read /etc/hosts")?;
    call.speak();
    let asked = asked_of_person(&mut events).await?;
    call.until(says("Diga sim")).await?;
    call.control(CallControl::CardShown(asked.id.clone()))
        .await?;
    call.will_say("Sim.")?;
    call.speak();
    events_until(&mut events, |event| {
        matches!(event, Event::Approval { approval, .. }
            if approval.id == asked.id && approval.answer.is_some())
    })
    .await?;
    until_done(&mut events, &call.conversation, &call.nina).await?;
    Ok(())
}

#[tokio::test]
async fn a_call_where_much_was_said_is_summed_up() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let mut events = call.team.core.watch();
    let long = "palavra ".repeat(25);
    call.will_say(&format!("echo {long}"))?;
    call.speak();
    until_done(&mut events, &call.conversation, &call.nina).await?;
    call.control(CallControl::HangUp).await?;
    assert_eq!(call.ended().await?, CallEnd::HungUp);
    let summary = timeout(PATIENCE, async {
        loop {
            let open = open(&call.team, &call.conversation).await?;
            if let Some(summary) = open.calls.first().and_then(|kept| kept.summary.clone()) {
                return anyhow::Ok(summary);
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await??;
    assert_eq!(summary, "Falaram da conta de luz.");
    Ok(())
}

#[tokio::test]
async fn what_was_noted_during_a_call_is_listed_with_it() -> Result<()> {
    let call = called(CallTimes::default()).await?;
    let mut events = call.team.core.watch();
    call.will_say(&items::put("Comprar o presente"))?;
    call.speak();
    until_done(&mut events, &call.conversation, &call.nina).await?;
    call.control(CallControl::HangUp).await?;
    let open = call.kept(1).await?;
    assert_eq!(open.calls[0].arranged, ["Comprar o presente"]);
    Ok(())
}

#[tokio::test]
async fn a_limit_of_use_reached_in_a_call_leaves_it_listening() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.state(CallState::Listening).await?;
    call.will_say("spent fake")?;
    call.speak();
    call.state(CallState::Thinking).await?;
    call.state(CallState::Listening).await?;
    call.hang_up().await
}

#[tokio::test]
async fn what_is_shown_goes_with_what_is_said_in_a_copy_of_the_session() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let picture = [0xFF, 0xD8, 0xFF, 7];
    call.team.core.show_in_call(&call.id, TAB, &picture);
    call.will_say("echo sim")?;
    call.speak();
    call.sound().await?;
    let seen = call.team.folder().join("seen-pictures");
    assert_eq!(fs::read_to_string(seen)?, "copy /9j/Bw==\n");
    Ok(())
}

/// A call taken up on a phone of the same person.
fn on_a_phone(holder: &BrowserId, tab: u64) -> Caller {
    Caller {
        tab,
        phone: true,
        ..caller(holder)
    }
}

#[tokio::test]
async fn a_call_is_taken_to_another_device_as_its_line_falls() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.state(CallState::Listening).await?;
    call.news = mpsc::channel(1).1;
    let phone = BrowserId::random();
    call.news = call.team.core.take_call(&call.id, on_a_phone(&phone, 2))?;
    call.state(CallState::Listening).await?;
    let core = &call.team.core;
    let back = core.return_to_call(&call.id, &call.holder, TAB).await;
    assert!(back.is_err());
    let ongoing = core.phone(&PersonId::owner()).ongoing.context("no call")?;
    assert!(ongoing.phone);
    call.holder = phone;
    call.hang_up().await
}

#[tokio::test]
async fn of_two_devices_that_take_a_call_only_the_last_has_it() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let (first, second) = (BrowserId::random(), BrowserId::random());
    let core = &call.team.core;
    let mut lost = core.take_call(&call.id, on_a_phone(&first, 2))?;
    let kept = core.take_call(&call.id, on_a_phone(&second, 3))?;
    call.until(|news| *news == CallNews::Moved).await?;
    timeout(PATIENCE, async {
        while lost.recv().await.context("the line ended")? != CallNews::Moved {}
        anyhow::Ok(())
    })
    .await??;
    call.news = kept;
    let refused = call
        .team
        .core
        .control_call(&call.id, &first, CallControl::HangUp);
    assert!(refused.await.is_err());
    call.holder = second;
    call.hang_up().await
}

/// The person has a tab of the app open.
fn open_app(team: &Team, person: &PersonId) {
    let browser = BrowserId::random();
    let look = adjusting::look("light");
    team.core.device(person.clone(), browser, TAB, look);
}

/// A reminder the person marked to be called about, whose time has come.
async fn reminded(team: &Team, person: &PersonId) -> Result<()> {
    let input = json!({"kind": "reminder", "title": "Tomar água", "date": "2099-01-01T09:00",
        "ring": true});
    let input = serde_json::from_value(input)?;
    team.core.save_item(person.clone(), input).await?;
    let at: Timestamp = "2099-01-02T00:00:00Z".parse()?;
    Ok(team.core.remind_due(at.as_millisecond()).await?)
}

/// A team with one bot, its owner there to be called.
async fn reachable(times: CallTimes) -> Result<Team> {
    let team = voiced(times).await?;
    team.agent("Nina", Engine::Claude).await?;
    open_app(&team, &PersonId::owner());
    Ok(team)
}

/// The same, with its owner rung about a reminder.
async fn rung(times: CallTimes) -> Result<(Team, Ringing)> {
    let team = reachable(times).await?;
    let owner = PersonId::owner();
    reminded(&team, &owner).await?;
    let ringing = team.core.phone(&owner).ringing.context("does not ring")?;
    Ok((team, ringing))
}

#[tokio::test]
async fn a_bot_calls_about_a_reminder_and_says_why_once_answered() -> Result<()> {
    let (team, ringing) = rung(CallTimes::default()).await?;
    let holder = BrowserId::random();
    let (id, news) = team.core.answer_ring(&ringing.id, caller(&holder)).await?;
    let mut call = Call {
        nina: ringing.agent_id,
        conversation: ringing.conversation_id,
        team,
        id,
        holder,
        news,
    };
    call.until(says("Estou ligando para lembrar: Tomar água."))
        .await?;
    call.written("Tomar água").await
}

#[tokio::test]
async fn a_call_nobody_takes_becomes_a_message_and_does_not_ring_again() -> Result<()> {
    let times = CallTimes {
        ring_for: Duration::from_millis(300),
        ..CallTimes::default()
    };
    let (team, ringing) = rung(times).await?;
    let owner = PersonId::owner();
    written_in(&team, &ringing.conversation_id, "Tomar água").await?;
    let at: Timestamp = "2099-01-03T00:00:00Z".parse()?;
    team.core.remind_due(at.as_millisecond()).await?;
    assert!(team.core.phone(&owner).ringing.is_none());
    Ok(())
}

#[tokio::test]
async fn a_bot_calls_two_people_of_the_house_each_on_their_own() -> Result<()> {
    let team = reachable(CallTimes::default()).await?;
    let (owner, bia) = (PersonId::owner(), joined(&team, "Bia").await?);
    open_app(&team, &bia);
    reminded(&team, &owner).await?;
    reminded(&team, &bia).await?;
    let mine = team.core.phone(&owner).ringing.context("does not ring")?;
    let theirs = team.core.phone(&bia).ringing.context("does not ring")?;
    assert_ne!(mine.conversation_id, theirs.conversation_id);
    // Only who it rings for can take it.
    assert!(team.core.decline_ring(&mine.id, &bia).await.is_err());
    team.core.decline_ring(&mine.id, &owner).await?;
    assert!(team.core.phone(&owner).ringing.is_none());
    assert!(team.core.phone(&bia).ringing.is_some());
    Ok(())
}

#[tokio::test]
async fn a_ring_taken_that_cannot_be_made_stops_ringing_everywhere() -> Result<()> {
    let (team, ringing) = rung(CallTimes::default()).await?;
    care::pause(&team, &ringing.agent_id).await?;
    let mut events = team.core.watch();
    let taken = team
        .core
        .answer_ring(&ringing.id, caller(&BrowserId::random()));
    assert!(taken.await.is_err());
    // The other screens of the person are told.
    events_until(
        &mut events,
        |event| matches!(event, Event::Phone { phone, .. } if phone.ringing.is_none()),
    )
    .await?;
    Ok(())
}

#[tokio::test]
async fn who_is_on_a_call_is_not_rung() -> Result<()> {
    let call = called(CallTimes::default()).await?;
    let owner = PersonId::owner();
    open_app(&call.team, &owner);
    reminded(&call.team, &owner).await?;
    let phone = call.team.core.phone(&owner);
    assert!(phone.ringing.is_none() && phone.ongoing.is_some());
    Ok(())
}

/// Sentences that are a goodbye and sentences that only sound like one. Which is which is judged
/// by the bot, so these lists are what a real engine is to be tried with.
const GOODBYES: [&str; 20] = [
    "Tchau.",
    "Tchau, até amanhã.",
    "Pode desligar.",
    "É só isso, obrigado.",
    "Então tá, um abraço.",
    "Valeu, falou.",
    "Era só isso mesmo.",
    "Pode encerrar a ligação.",
    "Vou desligar agora, até mais.",
    "Boa noite, até depois.",
    "Bye.",
    "Goodbye, talk soon.",
    "You can hang up now.",
    "That's all, thank you.",
    "Okay, see you.",
    "I'm done, thanks a lot.",
    "Please end the call.",
    "Have a good one.",
    "I have to go, bye.",
    "That will be all for today.",
];
const NOT_GOODBYES: [&str; 20] = [
    "Diga tchau para a Bia.",
    "Escreva um e-mail que termine com um abraço.",
    "Como se diz tchau em japonês?",
    "É só isso que sobrou na conta?",
    "Obrigado, e agora veja a agenda.",
    "Pode desligar o alarme das sete?",
    "O filme se chama Até Logo.",
    "Antes de eu desligar, anote uma coisa.",
    "Ela disse tchau e foi embora, lembra?",
    "Não desligue ainda.",
    "Tell Bia goodbye for me.",
    "How do you say bye in Italian?",
    "End the email with see you soon.",
    "Is that all that is left?",
    "Thanks, now check my calendar.",
    "Can you hang up the picture idea?",
    "The song is called Bye Bye.",
    "Don't hang up yet.",
    "Remind me to say goodbye to the neighbors.",
    "Turn off the lights note, please.",
];

/// Hears out the answer of one sentence that is coming.
async fn heard_out(call: &mut Call) -> Result<()> {
    let told = call.sound().await?;
    let number = told.iter().rev().find_map(|news| match news {
        CallNews::Sentence { number, .. } => Some(*number),
        _ => None,
    });
    // All the sound of it has to be out before it is said to have played.
    sleep(Duration::from_millis(500)).await;
    call.played(number.context("no sentence")?, true).await
}

#[tokio::test]
async fn a_goodbye_the_bot_takes_is_heard_out_and_then_ends_the_call() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say("tool call_end {}")?;
    call.speak();

    heard_out(&mut call).await?;

    assert_eq!(call.ended().await?, CallEnd::HungUp);
    Ok(())
}

#[tokio::test]
async fn speaking_while_the_goodbye_is_heard_keeps_the_call() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    call.will_say("tool call_end {}")?;
    call.speak();
    call.sound().await?;
    // Said before the person speaks over, so that the order is taken first.
    sleep(Duration::from_millis(200)).await;
    call.will_say("echo Continuo.")?;

    call.loud();
    call.until(|news| *news == CallNews::Hush).await?;
    call.quiet();

    heard_out(&mut call).await?;
    call.state(CallState::Listening).await?;
    call.hang_up().await
}

#[tokio::test]
async fn never_mind_stops_what_a_bot_began_as_the_button_does() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let mut events = call.team.core.watch();
    call.will_say("wait")?;
    call.speak();
    until_answering(&mut events, &call.nina).await?;
    call.will_say("Deixa pra lá.")?;
    call.speak();
    call.hear_out(says("Certo, interrompido.")).await?;
    let told = messages(&call.team, &call.conversation).await?;
    assert!(
        !told.iter().any(|one| one.text == "Deixa pra lá."),
        "{told:?}"
    );
    call.hang_up().await
}

#[tokio::test]
async fn never_mind_takes_back_what_still_waits_and_leaves_what_is_at_work() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let mut events = call.team.core.watch();
    call.will_say("nap 2000")?;
    call.speak();
    until_answering(&mut events, &call.nina).await?;
    call.will_say("echo depois")?;
    call.speak();
    call.written("echo depois").await?;
    call.will_say("Deixa pra lá.")?;
    call.speak();
    call.hear_out(says("Certo, cancelado.")).await?;
    call.written("rested").await?;
    let told = messages(&call.team, &call.conversation).await?;
    assert!(
        !told.iter().any(|one| one.text.contains("depois")),
        "{told:?}"
    );
    call.hang_up().await
}

#[tokio::test]
async fn no_words_end_a_call_by_themselves() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    for sentence in GOODBYES.iter().chain(&NOT_GOODBYES) {
        call.will_say(sentence)?;
        call.speak();
        heard_out(&mut call).await?;
        call.state(CallState::Listening)
            .await
            .with_context(|| format!("after {sentence}"))?;
    }
    call.hang_up().await
}

impl Call {
    /// Waits for what the person said to be told as `done` or not.
    async fn told_heard(&mut self, said: &str, done: bool) -> Result<()> {
        let wanted = CallNews::Heard {
            text: said.to_owned(),
            done,
        };
        self.until(|news| *news == wanted).await?;
        Ok(())
    }

    /// Records from here on, and waits for the bot to have said so.
    async fn record(&mut self) -> Result<()> {
        self.control(CallControl::Record(true)).await?;
        self.until(|news| *news == CallNews::Recording(Some(0)))
            .await?;
        self.sound().await?;
        self.played(1, true).await
    }

    /// The recording kept in the conversation.
    async fn recorded(&self) -> Result<Attachment> {
        timeout(PATIENCE, async {
            loop {
                let open = open(&self.team, &self.conversation).await?;
                let mut files = open.attachments.into_iter();
                if let Some(file) = files.find(|file| file.recorded.is_some()) {
                    return Ok(file);
                }
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }
}

/// A call that is on, waiting for what the person says.
async fn listening() -> Result<Call> {
    let mut call = called(CallTimes::default()).await?;
    call.state(CallState::Listening).await?;
    Ok(call)
}

/// A call that was recorded from end to end and hung up, and the recording kept of it.
async fn recorded_and_over() -> Result<(Call, Attachment)> {
    let mut call = listening().await?;
    call.record().await?;
    call.hang_up().await?;
    let file = call.recorded().await?;
    Ok((call, file))
}

/// A call where the person has just begun to hold, and how many messages there were before.
async fn holding() -> Result<(Call, usize)> {
    let call = listening().await?;
    let before = messages(&call.team, &call.conversation).await?.len();
    call.control(CallControl::Hold(true)).await?;
    sleep(Duration::from_millis(200)).await;
    Ok((call, before))
}

/// Catches a recording that loses a side of the call, or what was said in it, or that the bot
/// is handed as a file sent to it.
#[tokio::test]
async fn a_recording_keeps_both_sides_and_what_was_said() -> Result<()> {
    let mut call = listening().await?;
    call.record().await?;
    call.speak();
    call.sound().await?;
    // All the sound of the answer has to be out before it is said to have played.
    sleep(Duration::from_millis(500)).await;
    call.played(2, true).await?;
    call.control(CallControl::Record(false)).await?;
    call.until(|news| *news == CallNews::Recording(None))
        .await?;

    let file = call.recorded().await?;
    let recorded = file.recorded.as_ref().context("not a recording")?;
    assert_eq!(recorded.agent_id, call.nina);
    assert_eq!(file.message_id, None);
    let words = file.heard.as_deref().context("nothing written down")?;
    for said in [
        "Nina: Gravando esta ligação.",
        &format!(": {HEARD}"),
        "Nina: ok",
    ] {
        assert!(words.contains(said), "{words}");
    }
    let core = &call.team.core;
    let (_, path) = core
        .attachment(&PersonId::owner(), file.id.clone(), false)
        .await?;
    let bytes = fs::read(path)?;
    assert!(bytes.starts_with(b"RIFF") && bytes.len() > 44);
    assert_eq!(i64::try_from(bytes.len())?, file.bytes);
    core.set_hidden_word(PersonId::owner(), "conta", true)
        .await?;
    let read = call
        .recorded()
        .await?
        .heard
        .context("nothing written down")?;
    assert!(!read.contains("conta"), "{read}");
    call.hang_up().await
}

/// Brings back what was removed last.
async fn restore_last(core: &Core, owner: PersonId) -> Result<()> {
    let entry = core.bin(owner.clone()).await?.pop().context("not binned")?;
    core.restore_from_bin(owner, entry.id).await?;
    Ok(())
}

/// Catches a recording lost because the call ended before it was stopped, and one that does
/// not come back from the bin as the recording it was.
#[tokio::test]
async fn a_recording_is_kept_when_the_call_ends_and_comes_back_from_the_bin() -> Result<()> {
    let (call, file) = recorded_and_over().await?;

    let (core, owner) = (&call.team.core, PersonId::owner());
    let conversation = call.conversation.clone();
    core.remove_attachment(conversation.clone(), file.id.clone(), owner.clone())
        .await?;
    assert!(
        open(&call.team, &conversation)
            .await?
            .attachments
            .is_empty()
    );
    restore_last(core, owner).await?;

    assert_eq!(call.recorded().await?.recorded, file.recorded);
    Ok(())
}

/// Catches what is held to be said leaving in pieces, at each silence.
#[tokio::test]
async fn what_is_held_is_sent_whole_when_let_go() -> Result<()> {
    let (mut call, before) = holding().await?;
    call.speak();
    call.told_heard(HEARD, false).await?;
    call.speak();
    let both = format!("{HEARD} {HEARD}");
    call.told_heard(&both, false).await?;
    let held = messages(&call.team, &call.conversation).await?.len();
    assert_eq!(held, before, "sent before letting go");

    let mut events = call.team.core.watch();
    call.control(CallControl::Hold(false)).await?;
    call.told_heard(&both, true).await?;
    until_done(&mut events, &call.conversation, &call.nina).await?;
    let told = messages(&call.team, &call.conversation).await?;
    assert!(told.iter().any(|one| one.text == both), "{told:?}");
    call.hang_up().await
}

/// Catches letting go in the middle of a word waiting for a silence that the closed microphone
/// never sends, and a press with nothing said becoming a message.
#[tokio::test]
async fn letting_go_sends_at_once_and_nothing_when_nothing_was_said() -> Result<()> {
    let (mut call, before) = holding().await?;
    call.control(CallControl::Hold(false)).await?;
    sleep(Duration::from_millis(500)).await;
    let after = messages(&call.team, &call.conversation).await?.len();
    assert_eq!(after, before);

    call.control(CallControl::Hold(true)).await?;
    sleep(Duration::from_millis(200)).await;
    call.loud();
    call.control(CallControl::Hold(false)).await?;
    call.told_heard(HEARD, true).await?;
    call.hang_up().await
}

/// Catches the answer to a first letting go sending what is being held again.
#[tokio::test]
async fn holding_again_right_away_sends_nothing_until_let_go() -> Result<()> {
    let (mut call, _) = holding().await?;
    call.loud();
    for held in [false, true] {
        call.control(CallControl::Hold(held)).await?;
    }
    call.told_heard(HEARD, false).await?;
    call.control(CallControl::Hold(false)).await?;
    call.told_heard(HEARD, true).await?;
    call.hang_up().await
}

/// Whether more than the header of a recording being made is written already.
fn sound_is_on_disk(folder: &Path) -> Result<bool> {
    for path in files_under(folder)? {
        let incoming = path.parent().is_some_and(|one| one.ends_with(".incoming"));
        if incoming && path.extension().is_none() && fs::metadata(&path)?.len() > 44 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Catches a recording that vanishes in silence with a server that falls in the middle of it.
#[tokio::test]
async fn a_server_that_falls_in_a_recording_keeps_it_at_its_next_start() -> Result<()> {
    let mut call = listening().await?;
    call.record().await?;
    call.speak();
    call.sound().await?;
    let database = call.team.database();
    let folder = database.parent().context("no folder")?;
    // What is settled goes to the disk once a second, and later on a busy machine.
    timeout(PATIENCE, async {
        while !sound_is_on_disk(folder)? {
            sleep(Duration::from_millis(50)).await;
        }
        anyhow::Ok(())
    })
    .await??;
    // What a server that falls leaves behind, taken before this one ends the call properly.
    let left = AttachmentId::random().to_string();
    let mut copies = Vec::new();
    for path in files_under(folder)? {
        let incoming = path.parent().is_some_and(|one| one.ends_with(".incoming"));
        if incoming {
            // Not for a bot that runs as another user, while it is being written either.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;

                assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
            }
            let kind = path.extension().and_then(|one| one.to_str());
            let name = kind.map_or_else(|| left.clone(), |kind| format!("{left}.{kind}"));
            copies.push((path.with_file_name(name), fs::read(&path)?));
        }
    }
    assert_eq!(copies.len(), 2, "the sound and what is beside it");
    let Call {
        team, conversation, ..
    } = call;
    let team = timeout(
        PATIENCE,
        team.seeded(async |_| {
            for (path, bytes) in &copies {
                fs::write(path, bytes)?;
            }
            Ok(())
        }),
    )
    .await??;

    let open = open(&team, &conversation).await?;
    let kept = open
        .attachments
        .iter()
        .find(|one| one.id.to_string() == left);
    let kept = kept.context("the recording that was cut is gone")?;
    assert!(kept.bytes > 44);
    let words = kept.heard.as_deref().context("nothing written down")?;
    assert!(words.contains("Nina: Gravando esta ligação."), "{words}");
    Ok(())
}

/// Catches a recording left on the disk, or lost, when its whole conversation is deleted.
#[tokio::test]
async fn a_recording_goes_and_comes_back_with_its_whole_conversation() -> Result<()> {
    let (call, file) = recorded_and_over().await?;
    let (core, owner) = (&call.team.core, PersonId::owner());
    let database = call.team.database();
    let folder = database.parent().context("no folder")?;
    let sounds = || -> Result<usize> {
        let all = files_under(folder)?.into_iter();
        Ok(all
            .filter(|path| path.extension().is_some_and(|one| one == "wav"))
            .count())
    };

    core.remove_conversation(call.conversation.clone(), owner.clone())
        .await?;
    assert!(
        core.attachment(&owner, file.id.clone(), false)
            .await
            .is_err()
    );
    restore_last(core, owner.clone()).await?;
    assert_eq!(call.recorded().await?.recorded, file.recorded);

    core.remove_conversation(call.conversation.clone(), owner.clone())
        .await?;
    core.erase_bin(owner, None).await?;
    assert_eq!(sounds()?, 0);
    Ok(())
}

#[tokio::test]
async fn a_bot_brought_into_a_call_is_taken_out_again() -> Result<()> {
    let mut call = called(CallTimes::default()).await?;
    let ivo = call.team.agent("Ivo", Engine::Claude).await?;

    call.team
        .core
        .invite_to_call(&call.id, &call.holder, &PersonId::owner(), ivo.clone())
        .await?;
    let told = call
        .until(|news| matches!(news, CallNews::Cast { .. }))
        .await?;
    let came = matches!(told.last(), Some(CallNews::Cast { guests, .. })
        if guests.len() == 1 && guests[0].agent_id == ivo);
    assert!(came, "{told:?}");

    call.control(CallControl::Dismiss(ivo)).await?;

    let told = call
        .until(|news| matches!(news, CallNews::Cast { .. }))
        .await?;
    let left = matches!(told.last(), Some(CallNews::Cast { guests, .. }) if guests.is_empty());
    assert!(left, "{told:?}");
    call.control(CallControl::HangUp).await
}
