//! Other tools beside Claude Code and Codex, by the Agent Client Protocol: those of our list,
//! installed from their makers only after the yes of the person, and those the person adds by
//! their command.

mod install;
mod list;
mod trial;

use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{self, Arc, MutexGuard, PoisonError, atomic::AtomicBool, atomic::Ordering},
    time::Instant,
};

use anarchy_platform::{env::moved_home, program};
use anarchy_store::{AcpRelease, AcpTool, Engine, ProviderId, Via};

pub use install::{InstallFailure, InstallStep, Installation};
pub(crate) use install::{failure_of, make_room, written};
pub use trial::ToolTrial;
pub(crate) use trial::words;

use self::list::Listed;
use crate::{
    Core, CoreError, Event, Inner,
    account_entry::Way,
    engines::{Access, Started},
    log, now,
};

/// A newer version is looked for at most this often.
const LOOK_EVERY_MS: i64 = 24 * 60 * 60 * 1000;

/// What the server keeps of the other tools while it runs.
#[derive(Debug)]
pub(crate) struct AcpTools {
    /// Where those of our list are installed, one folder for each.
    pub(crate) folder: PathBuf,
    /// Where their files are asked for instead of the makers, to test with.
    pub(crate) site: Option<String>,
    installing: sync::Mutex<Option<install::Installing>>,
    /// The last one tried, by its words.
    tried: sync::Mutex<Option<(Vec<String>, ToolTrial)>>,
    /// Whether they are being asked how they stand.
    looking: AtomicBool,
    /// When a newer version of a program of a tool with accounts was last looked for, and the one
    /// found.
    news: sync::Mutex<BTreeMap<Engine, (Instant, Option<String>)>>,
}

impl AcpTools {
    pub(crate) fn new(folder: PathBuf, site: Option<String>) -> Self {
        Self {
            folder,
            site,
            installing: sync::Mutex::default(),
            tried: sync::Mutex::default(),
            looking: AtomicBool::new(false),
            news: sync::Mutex::default(),
        }
    }

    pub(crate) fn news(&self) -> MutexGuard<'_, BTreeMap<Engine, (Instant, Option<String>)>> {
        // Nothing done under this lock can panic.
        self.news.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn installing(&self) -> MutexGuard<'_, Option<install::Installing>> {
        // Nothing done under this lock can panic.
        self.installing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn tried(&self) -> MutexGuard<'_, Option<(Vec<String>, ToolTrial)>> {
        // Nothing done under this lock can panic.
        self.tried.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The folder of one version of a tool of our list.
    fn folder_of(&self, id: &str, version: &str) -> PathBuf {
        self.folder.join(id).join(version)
    }
}

/// A tool the person has, installed or added.
#[derive(Debug, Clone)]
pub struct AddedTool {
    pub tool: AcpTool,
    /// Of one of our list.
    pub licence: Option<&'static str>,
    pub from: Option<&'static str>,
    /// It is not signed in, and may be from the screen.
    pub sign_in: bool,
}

/// A tool of our list that may be installed.
#[derive(Debug, Clone, Copy)]
pub struct ToolOffer {
    pub id: &'static str,
    pub name: &'static str,
    pub licence: &'static str,
    pub from: &'static str,
    pub bytes: u64,
    /// It needs Node, which this computer does not have.
    pub lacks_node: bool,
}

#[derive(Debug, Clone)]
pub struct ToolsStatus {
    pub added: Vec<AddedTool>,
    pub offers: Vec<ToolOffer>,
    pub installing: Option<Installation>,
    /// Whether the person may add one of their own, which is not so where only keys are taken:
    /// there the computer is not theirs.
    pub own_allowed: bool,
    /// The newer versions of the programs of the tools with accounts.
    pub newer_programs: Vec<(Engine, String)>,
}

/// How a tool of the person is started, from its program and words.
fn own_started(words: &[String], unasked: bool) -> Started {
    let (first, rest) = words
        .split_first()
        .map_or(("", &[][..]), |(first, rest)| (first.as_str(), rest));
    // One that cannot be found says so when it is started.
    let (program, before) =
        program::resolve(Path::new(first)).unwrap_or_else(|_| (first.into(), Vec::new()));
    let before = before
        .into_iter()
        .map(|word| word.to_string_lossy().into_owned());
    Started {
        program,
        args: before.chain(rest.iter().cloned()).collect(),
        env: Vec::new(),
        unasked,
    }
}

/// The one of our list that a tool is, when it signs in on a page of its maker.
fn by_page(tool: &AcpTool) -> Option<&'static Listed> {
    list::find(tool.id.as_str()).filter(|listed| tool.command.is_none() && listed.sign_in.is_some())
}

/// Where the program of one of our list is, and the script it runs, when it runs one.
fn parts(listed: &Listed, folder: &Path) -> (PathBuf, Option<String>) {
    let program = match listed.program {
        Some(names) => folder.join(names[usize::from(cfg!(windows))]),
        // Without one, starting says Node was not found.
        None => program::find(Path::new("node")).unwrap_or_else(|| "node".into()),
    };
    let script = listed
        .script
        .map(|script| folder.join(script).to_string_lossy().into_owned());
    (program, script)
}

/// What one of our list reads of where to keep its things and how to behave.
fn environment(listed: &Listed, home: &Path, held: bool) -> Vec<(OsString, OsString)> {
    let kept = home.to_string_lossy();
    let own = listed.env.iter().map(|(name, value)| {
        (
            OsString::from(name),
            value.replace("{folder}", &kept).into(),
        )
    });
    // For the runner to make the folder and begin in it, as the user of the agents.
    let runner = held.then(|| ("ANARCHY_TOOL_HOME".into(), home.into()));
    moved_home(home)
        .map(|(name, folder)| (name.into(), folder))
        .chain(own)
        .chain(runner)
        .collect()
}

impl Inner {
    /// Whether a program of a tool is being downloaded right now.
    pub(crate) fn installs_now(&self) -> bool {
        let installing = self.acp.installing();
        installing
            .as_ref()
            .is_some_and(install::Installing::running)
    }

    /// How a tool is started. None for one of our list that is no longer in it.
    pub(crate) fn tool_access(&self, tool: &AcpTool) -> Option<Access> {
        let id = tool.id.as_str();
        let started = if let Some(words) = &tool.command {
            own_started(words, tool.unasked)
        } else {
            let listed = list::find(id)?;
            self.listed_started(listed, &tool.version, tool.unasked)
        };
        Some(self.engines.tool_access(id, started))
    }

    fn listed_started(&self, listed: &Listed, version: &str, unasked: bool) -> Started {
        let folder = self.acp.folder_of(listed.id, version);
        let (program, script) = parts(listed, &folder);
        let args = listed.args.iter().map(|&word| word.to_owned());
        let home = self.engines.folder_of(listed.id);
        Started {
            program,
            args: script.into_iter().chain(args).collect(),
            env: environment(listed, &home, self.engines.is_held()),
            unasked,
        }
    }

    /// How a tool of our list that signs in on a page of its maker is started to do it: where,
    /// and with which words. None for one that has no such way.
    pub(crate) fn tool_entry(&self, tool: &AcpTool) -> Option<(Access, Vec<String>)> {
        let listed = by_page(tool)?;
        let folder = self.acp.folder_of(listed.id, &tool.version);
        let script = parts(listed, &folder).1;
        let access = self.tool_access(tool)?;
        let words = listed.sign_in?.words.iter().map(|&word| word.to_owned());
        let words = self
            .engines
            .tool_words(&access, script.into_iter().chain(words));
        Some((access, words))
    }

    fn added(&self, tool: AcpTool) -> AddedTool {
        let listed = list::find(tool.id.as_str()).filter(|_| tool.command.is_none());
        let sign_in = !tool.signed_in && !self.accounts.keys_only() && by_page(&tool).is_some();
        AddedTool {
            licence: listed.map(|listed| listed.licence),
            from: listed.map(|listed| listed.source.host()),
            sign_in,
            tool,
        }
    }

    /// Stops a tool from acting on its own again, after it did something without asking.
    pub(crate) async fn tool_did_not_ask(&self, id: ProviderId) {
        let marked = self.store.change_acp_tool(id, |tool| tool.unasked = true);
        if let Err(error) = marked.await {
            log("could not note that a tool did not ask", &error);
        }
        self.engines.discard_tools();
        self.tell(Event::Workspace);
    }

    /// Asks those not signed in whether they are now, and looks for newer versions of those not
    /// looked at for a day. The screens are told of what changed.
    async fn look_at_tools(self: Arc<Self>) {
        if self.acp.looking.swap(true, Ordering::AcqRel) {
            return;
        }
        let tools = self.store.acp_tools().await.unwrap_or_else(|error| {
            log("could not read the tools", &error);
            Vec::new()
        });
        let at = now();
        for tool in tools {
            if !tool.signed_in {
                self.greet_again(&tool).await;
            }
            let due = tool
                .looked_at
                .is_none_or(|looked| at.saturating_sub(looked) >= LOOK_EVERY_MS);
            if tool.command.is_none() && due {
                self.look_for_newer(&tool).await;
            }
        }
        self.acp.looking.store(false, Ordering::Release);
    }

    pub(crate) async fn greet_again(&self, tool: &AcpTool) {
        let Some(access) = self.tool_access(tool) else {
            return;
        };
        match self.greet(&access).await {
            Ok(greeting) if greeting.signed_in => {
                let signed = self.store.change_acp_tool(tool.id.clone(), |tool| {
                    tool.signed_in = true;
                    tool.models = greeting.models;
                });
                if let Err(error) = signed.await {
                    log("could not note that a tool is signed in", &error);
                }
                self.tell(Event::Workspace);
            }
            Ok(_) => {}
            Err(error) => tracing::debug!(%error, "a tool did not answer"),
        }
    }
}

impl Core {
    /// What the person has of other tools and may have. When `look`, those that are not signed in
    /// are asked again, and newer versions are looked for, without keeping the answer waiting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tools_status(&self, look: bool) -> Result<ToolsStatus, CoreError> {
        let inner = &self.inner;
        let tools = inner.store.acp_tools().await?;
        if look && !tools.is_empty() {
            inner.spawn(Arc::clone(inner).look_at_tools());
        }
        if look && !inner.accounts.keys_only() {
            inner.spawn(Arc::clone(inner).look_for_program_news());
        }
        let node = program::find(Path::new("node")).is_some();
        let offers = list::LIST
            .iter()
            // One that only signs in at a terminal would be installed and then stuck.
            .filter(|listed| listed.sign_in.is_some())
            .filter(|listed| tools.iter().all(|tool| tool.id.as_str() != listed.id))
            .filter_map(|listed| {
                Some(ToolOffer {
                    id: listed.id,
                    name: listed.name,
                    licence: listed.licence,
                    from: listed.source.host(),
                    bytes: listed.build()?.bytes,
                    lacks_node: listed.program.is_none() && !node,
                })
            })
            .collect();
        Ok(ToolsStatus {
            added: tools.into_iter().map(|tool| inner.added(tool)).collect(),
            offers,
            installing: inner.installation(),
            own_allowed: !inner.accounts.keys_only(),
            newer_programs: inner.program_news(),
        })
    }

    /// The tools that can answer, with the models each said it offers.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn ready_tools(&self) -> Result<Vec<AcpTool>, CoreError> {
        let mut tools = self.inner.store.acp_tools().await?;
        tools.retain(|tool| tool.signed_in);
        Ok(tools)
    }

    /// Takes a tool away with all it kept.
    ///
    /// # Errors
    ///
    /// Fails when there is no such tool, or its files cannot be removed.
    pub async fn remove_tool(&self, id: ProviderId) -> Result<(), CoreError> {
        let inner = &self.inner;
        let installing = inner
            .acp
            .installing()
            .as_ref()
            .is_some_and(|one| one.of(&id));
        if installing {
            return Err(CoreError::Invalid("it is being installed"));
        }
        inner.store.remove_acp_tool(id.clone()).await?;
        inner.engines.discard_tools();
        inner.engines.remove_tool_folder(id.as_str()).await?;
        match tokio::fs::remove_dir_all(inner.acp.folder.join(id.as_str())).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => {
                inner.tell(Event::Workspace);
                Ok(())
            }
        }
    }

    /// The folders of tools of our list that were taken away and left something behind. Nothing
    /// while one is being downloaded.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn removed_tool_folders(&self) -> Result<Vec<PathBuf>, CoreError> {
        let inner = &self.inner;
        let added = inner.store.acp_tools().await?;
        if inner.installs_now() {
            return Ok(Vec::new());
        }
        Ok(list::LIST
            .iter()
            .filter(|listed| added.iter().all(|tool| tool.id.as_str() != listed.id))
            .map(|listed| inner.acp.folder.join(listed.id))
            .filter(|folder| folder.is_dir())
            .collect())
    }

    /// What a new bot answers with, when the person chose.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn new_bot(&self) -> Result<Option<(Engine, String)>, CoreError> {
        Ok(self.inner.store.new_bot().await?)
    }

    /// Keeps what a new bot answers with.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing that answers with this engine and model.
    pub async fn set_new_bot(&self, engine: Engine, model: String) -> Result<(), CoreError> {
        let store = &self.inner.store;
        if model.is_empty() || store.via_of(engine, model.clone()).await? == Via::Gone {
            return Err(CoreError::Invalid("this model cannot be used"));
        }
        store.set_new_bot(engine, model).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

/// The release of one of our list that is installed where none newer was looked for.
fn pinned(listed: &Listed) -> Option<AcpRelease> {
    let build = listed.build()?;
    Some(AcpRelease {
        version: listed.version.to_owned(),
        file: build.file.to_owned(),
        bytes: Some(build.bytes),
        sum: Some(build.sum.to_owned()),
    })
}

/// How a tool signs in on a page, when it does.
pub(crate) fn way_of(tool: &AcpTool) -> Option<Way> {
    Some(by_page(tool)?.sign_in?.way)
}

#[cfg(test)]
pub(crate) fn way_of_listed(id: &str) -> Option<Way> {
    Some(list::find(id)?.sign_in?.way)
}

/// Where a tool is started when it is only asked how it stands.
fn aside() -> String {
    env::temp_dir().to_string_lossy().into_owned()
}
