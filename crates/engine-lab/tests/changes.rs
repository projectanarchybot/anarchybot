//! What turns change in the files of a repository, with the fake tool doing the writing.

use std::{fs, path::Path, time::Duration};

use anarchy_core::{Changes, Event, FileChange, LineKind};
use anarchy_platform::files;
use anarchy_store::{AgentId, ConversationId, Engine};
use anyhow::{Context, Result, ensure};
use engine_lab::{Team, events_until, git, repository};
use tokio::sync::broadcast::Receiver;

/// A team of one in a folder under Git, with these files committed.
struct Project {
    team: Team,
    nina: AgentId,
    events: Receiver<Event>,
}

impl Project {
    async fn with(files: &[(&str, &str)]) -> Result<Self> {
        let fake = Path::new(env!("CARGO_BIN_EXE_fake-cli"));
        let team = Team::start(fake, 4).await?;
        let nina = team.agent("Nina", Engine::Claude).await?;
        for (name, content) in files {
            fs::write(team.folder().join(name), content)?;
        }
        repository(&team.folder())?;
        // So that nothing just written here looks touched by the first turn.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let events = team.core.watch();
        Ok(Self { team, nina, events })
    }

    async fn begin(&self, script: &str) -> Result<ConversationId> {
        self.team
            .converse(&[&self.nina], &format!("sh {script}"))
            .await
    }

    async fn then(&self, id: &ConversationId, script: &str) -> Result<()> {
        self.team.send(id, &format!("sh {script}")).await
    }

    /// The next changes told.
    async fn changes(&mut self) -> Result<Option<Changes>> {
        let told = events_until(&mut self.events, |event| {
            matches!(event, Event::Changes { .. })
        })
        .await?;
        match told.into_iter().last() {
            Some(Event::Changes { changes, .. }) => Ok(changes),
            _ => anyhow::bail!("no changes"),
        }
    }

    async fn files(&mut self) -> Result<Vec<FileChange>> {
        Ok(self.changes().await?.context("nothing changed")?.files)
    }
}

/// Path, lines added and removed.
fn counts(files: &[FileChange]) -> Vec<(&str, u32, u32)> {
    files
        .iter()
        .map(|file| (file.path.as_str(), file.added, file.removed))
        .collect()
}

fn loose_objects(folder: &Path) -> Result<String> {
    git(folder, &["count-objects"])
}

#[tokio::test]
async fn what_the_agent_did_is_told_even_after_it_commits() -> Result<()> {
    let lines = "one\ntwo\nthree\nfour\nfive\n";
    let mut project = Project::with(&[("kept", lines), ("gone", "bye\n"), ("old", lines)]).await?;
    let folder = project.team.folder();
    fs::write(folder.join("mine"), "uncommitted work of the person\n")?;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let objects = loose_objects(&folder)?;

    let id = project
        .begin("echo six >> kept && rm gone && mv old renamed && echo hi > fresh")
        .await?;
    let changes = project.changes().await?.context("nothing changed")?;

    assert_eq!(changes.agent_id, project.nina);
    assert_eq!(changes.branch, "main");
    assert_eq!(
        counts(&changes.files),
        [
            ("fresh", 1, 0),
            ("gone", 0, 1),
            ("kept", 1, 0),
            ("renamed", 0, 0)
        ]
    );
    assert!(changes.files[1].deleted);
    assert_eq!(changes.files[3].from.as_deref(), Some("old"));
    let added = changes.files[2].lines.last().context("no lines")?;
    assert_eq!((added.number, added.kind), (6, LineKind::Added));
    // Looking wrote nothing into the repository of the person.
    assert_eq!(loose_objects(&folder)?, objects);

    project
        .then(&id, "git add -A && git -c user.name=a -c user.email=a@b commit -qm done && echo seven >> kept")
        .await?;
    let files = project.files().await?;
    assert_eq!(counts(&files)[2], ("kept", 2, 0));

    let whole = project.team.core.whole_file(id.clone(), "kept").await?;
    assert_eq!(whole.len(), 7);
    let opened = project.team.core.open(id, 10).await?;
    assert_eq!(opened.changes.context("not kept")?.files, files);
    Ok(())
}

#[tokio::test]
async fn changes_survive_a_restart_and_go_when_undone() -> Result<()> {
    let mut project = Project::with(&[("a", "one\n")]).await?;
    let id = project.begin("echo two >> a").await?;
    project.files().await?;
    let Project { team, nina, .. } = project;
    let team = team.restart().await?;
    let events = team.core.watch();
    let mut project = Project { team, nina, events };

    project.team.core.open(id.clone(), 10).await?;
    assert_eq!(counts(&project.files().await?), [("a", 1, 0)]);

    project.then(&id, "echo one > a").await?;
    assert_eq!(project.changes().await?, None);
    Ok(())
}

#[tokio::test]
async fn binary_and_huge_files_are_named_and_not_opened() -> Result<()> {
    let mut project = Project::with(&[]).await?;

    project
        .begin("printf 'a\\000b' > binary && yes | head -c 600000 > huge")
        .await?;
    let files = project.files().await?;

    assert_eq!(counts(&files), [("binary", 0, 0), ("huge", 0, 0)]);
    assert!(
        files
            .iter()
            .all(|file| file.opaque && file.lines.is_empty())
    );
    Ok(())
}

#[tokio::test]
async fn nothing_the_repository_configures_runs() -> Result<()> {
    let mut project = Project::with(&[(".gitattributes", "* filter=evil diff=evil\n")]).await?;
    let folder = project.team.folder();
    let marker = folder.with_file_name("ran");
    let evil = folder.with_file_name("evil.sh");
    fs::write(
        &evil,
        format!("#!/bin/sh\necho ran >> {}\ncat\n", slashed(&marker)),
    )?;
    git(&folder, &["config", "core.hooksPath", ".."])?;
    for key in [
        "core.fsmonitor",
        "diff.external",
        "diff.evil.command",
        "diff.evil.textconv",
        "filter.evil.clean",
        "filter.evil.smudge",
        "filter.evil.process",
    ] {
        let script = format!("sh {}", slashed(&evil));
        git(&folder, &["config", key, &script])?;
    }
    fs::write(folder.join(".gitignore"), "ignored\n")?;

    project
        .begin("echo new > file && echo no > ignored")
        .await?;
    let files = project.files().await?;

    assert!(counts(&files).contains(&("file", 1, 0)), "{files:?}");
    assert!(files.iter().all(|file| file.path != "ignored"));
    ensure!(!marker.exists(), "something configured ran");
    Ok(())
}

#[tokio::test]
async fn without_git_there_is_nothing_to_tell() -> Result<()> {
    let fake = Path::new(env!("CARGO_BIN_EXE_fake-cli"));
    let team = Team::start(fake, 1).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let id = team.converse(&[&nina], "sh echo hi > a").await?;
    tokio::time::sleep(Duration::from_millis(500)).await;

    let opened = team.core.open(id, 10).await?;

    assert_eq!(opened.changes, None);
    team.core.shutdown().await;
    Ok(())
}

/// A path as a shell takes it on every system.
fn slashed(path: &Path) -> String {
    files::slashed(&path.to_string_lossy()).into_owned()
}
