//! A video without captions, written by the voice from its sound: in the background, one at a
//! time, out of the way of a call, and stopped by the person.

use std::{fs, path::PathBuf, time::Duration};

use anarchy_store::{Answer, BrowserId};
use anarchy_voice::{HEARD_RATE, wav_file};
use engine_lab::serve_folder;
use tokio::{
    process::Child,
    time::{sleep, timeout},
};

use super::{
    calls::{caller, voiced_with},
    *,
};

const PAGE: &str = r#"<title>Lesson</title><h1>Lesson</h1><video src="clip.wav"></video>"#;
/// Longer than any step of these tests takes.
const PATIENCE: Duration = Duration::from_secs(60);

struct Lesson {
    team: Team,
    url: String,
    _site: Child,
}

impl Lesson {
    /// A team with a browser and a voice, in a project that serves a video of so many seconds.
    async fn new(seconds: usize) -> Result<Self> {
        let team = voiced_with(|settings| {
            settings.browsing.program = anarchy_browser::find(None);
        })
        .await?;
        let silence = vec![0; seconds * HEARD_RATE as usize * 2];
        fs::write(team.folder().join("index.html"), PAGE)?;
        fs::write(
            team.folder().join("clip.wav"),
            wav_file(HEARD_RATE, &silence),
        )?;
        let (site, url) = serve_folder(&team.folder()).await?;
        Ok(Self {
            team,
            url,
            _site: site,
        })
    }

    /// Where the voice keeps what a test tells it and what it is hearing.
    fn data(&self, name: &str) -> PathBuf {
        self.team.database().with_file_name(name)
    }

    fn pieces_kept(&self) -> usize {
        fs::read_dir(self.data("noting")).map_or(0, Iterator::count)
    }

    async fn pieces_are(&self, some: bool) -> Result<()> {
        timeout(PATIENCE, async {
            while (self.pieces_kept() > 0) != some {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .context("the pieces of sound")
    }

    /// A bot asked to open the page and tell what its video says, allowed to.
    async fn asked(
        &self,
        name: &str,
        events: &mut Receiver<Event>,
    ) -> Result<(ConversationId, AgentId)> {
        let agent = self
            .team
            .agent_with(name, Engine::Claude, |profile| {
                profile.autonomy = Autonomy::Ask;
                profile.tools.browser = true;
            })
            .await?;
        let open = format!(r#"all tool browser_open {{"url": "{}"}}"#, self.url);
        let text = format!("{open} && tool browser_video {{}}");
        let conversation = self.team.converse(&[&agent], &text).await?;
        let request = asked_of_person(events).await?;
        self.team.core.answer(request.id, Answer::Once).await?;
        Ok((conversation, agent))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_video_without_captions_is_written_from_its_sound_and_nothing_of_it_is_kept() -> Result<()>
{
    let lesson = Lesson::new(40).await?;
    let mut events = lesson.team.core.watch();

    let (conversation, nina) = lesson.asked("Nina", &mut events).await?;
    until_done(&mut events, &conversation, &nina).await?;

    let said = last_text(&lesson.team, &conversation).await?;
    assert!(said.contains("written from its sound"), "{said}");
    assert!(said.contains("[00:00:00] Lembra de pagar"), "{said}");
    assert_eq!(lesson.pieces_kept(), 0);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_writing_stops_when_the_person_says_and_the_sound_is_let_go() -> Result<()> {
    let lesson = Lesson::new(120).await?;
    fs::write(lesson.data("fake-voice-slow"), "")?;
    let mut events = lesson.team.core.watch();
    let (conversation, nina) = lesson.asked("Nina", &mut events).await?;
    lesson.pieces_are(true).await?;

    lesson
        .team
        .core
        .stop(conversation.clone(), nina.clone())
        .await?;

    until_stopped(&mut events, &conversation, &nina).await?;
    lesson.pieces_are(false).await
}

#[tokio::test(flavor = "multi_thread")]
async fn one_video_is_written_at_a_time_and_a_call_takes_the_voice_from_it() -> Result<()> {
    let lesson = Lesson::new(120).await?;
    let mut events = lesson.team.core.watch();
    let ivo = lesson.team.agent("Ivo", Engine::Claude).await?;
    let talk = lesson.team.converse(&[&ivo], "echo oi").await?;
    until_done(&mut events, &talk, &ivo).await?;
    fs::write(lesson.data("fake-voice-slow"), "")?;
    let (conversation, nina) = lesson.asked("Nina", &mut events).await?;
    lesson.pieces_are(true).await?;

    let (second, lia) = lesson.asked("Lia", &mut events).await?;
    until_done(&mut events, &second, &lia).await?;
    let said = last_text(&lesson.team, &second).await?;
    assert!(said.contains("another video is being written"), "{said}");

    let holder = BrowserId::random();
    // Kept: a call whose line is dropped ends.
    let _call = lesson.team.core.start_call(talk, caller(&holder)).await?;
    until_done(&mut events, &conversation, &nina).await?;

    let said = last_text(&lesson.team, &conversation).await?;
    assert!(said.contains("needed for a call"), "{said}");
    assert!(said.contains("browser_video with from="), "{said}");
    lesson.pieces_are(false).await
}
