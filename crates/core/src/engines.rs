mod access;
mod records;

/// The level at which Claude Code splits the work among many helpers, by its tool `Workflow`.
const HELPERS: &str = "ultracode";

use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    sync::{self, Arc, MutexGuard, PoisonError},
    time::Instant,
};

use anarchy_engine::{
    BOT_VARIABLE, ClaudePool, Conversation as _, EngineError, FailureKind, Launch, OfferedTool,
    TokenUsage, TurnFailure, TurnOutcome, TurnStatus,
    acp::{AcpConversation, AcpOptions, AcpPool},
    claude::{ClaudeConversation, ClaudeOptions},
    codex::{CodexAccess, CodexConversation, CodexOptions, CodexServer},
};
use anarchy_store::{
    Agent, AgentId, Apart, Autonomy, Briefing, ConversationId, Engine, Profile, ReadyToStart,
    Resting, StartedTurn, Tools, make_folder, model_of,
};
use anarchy_tools::Translator;
use tokio::sync::{Mutex, OnceCell, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    assemble::{Taker, coordinate},
    effort::USUAL,
    gate::{converse, stopped},
    included::Included,
    models::Catalog,
    prompt,
    toolbox::Toolbox,
    turn::Draft,
    warm::{WARM_FOR, Warm, has_room},
};

pub use access::AccountFolders;
pub(crate) use access::{Access, Started};

/// Where the command line tools are.
#[derive(Debug, Clone)]
pub struct Programs {
    pub claude: PathBuf,
    pub codex: PathBuf,
}

/// What starting the other tools takes besides their own programs.
#[derive(Debug, Clone, Default)]
pub(crate) struct ToolsRun {
    /// Starts them as the user of the agents, where the server runs as another.
    pub(crate) runner: Option<PathBuf>,
    /// The program that carries our tools to them.
    pub(crate) bridge: Option<PathBuf>,
}

/// The engines, with whatever they keep alive between turns.
#[derive(Debug)]
pub(crate) struct Engines {
    /// See [`Settings::search_tools`](crate::Settings::search_tools).
    search_tools: bool,
    /// The programs the server was started with.
    programs: Programs,
    /// Those installed from the app, which take their place. They change while the server runs.
    installed: sync::RwLock<BTreeMap<Engine, PathBuf>>,
    /// Each turn that is being answered, by its tool and account.
    answering: watch::Sender<Vec<(Engine, String)>>,
    /// Where Codex keeps its own things, apart from the person's.
    codex_home: PathBuf,
    /// Where the first account of Claude Code keeps things, when not where it does by itself.
    claude_home: Option<PathBuf>,
    accounts: AccountFolders,
    runner: Option<PathBuf>,
    bridge: Option<PathBuf>,
    warm: sync::Mutex<Vec<Warm>>,
    /// The models each tool says it has.
    pub(crate) catalog: Catalog,
    /// The one kept for the next conversation of an assistant.
    spare: sync::Mutex<Option<Spare>>,
    claude: ClaudePool,
    acp: AcpPool,
    /// One process for each account or service in use.
    codex: Mutex<HashMap<String, Arc<CodexServer>>>,
    /// Stands between Codex and the services that have only Chat Completions.
    translator: OnceCell<Translator>,
    /// The account the server was started with.
    included: Option<Included>,
}

/// One turn being answered, until dropped.
pub(crate) struct Counted {
    answering: watch::Sender<Vec<(Engine, String)>>,
    turn: (Engine, String),
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.answering.send_modify(|turns| {
            if let Some(at) = turns.iter().position(|one| *one == self.turn) {
                turns.swap_remove(at);
            }
        });
    }
}

/// A process of a session no conversation has yet.
#[derive(Debug)]
struct Spare {
    agent_id: AgentId,
    session: Uuid,
    /// What it was told is kept in memory, which the turn that takes it must still be told.
    memory: String,
    since: Instant,
}

/// What a tool is given to answer, and the session of the tool that goes on.
pub(crate) struct Told<'a> {
    pub(crate) session: Option<&'a str>,
    /// What the session is told it is, above the prompt.
    pub(crate) briefing: &'a Briefing,
    pub(crate) prompt: &'a str,
    /// The pictures of the files told in it, for a tool that takes them with the turn.
    pub(crate) pictures: Vec<PathBuf>,
    /// Said in a call: the answer is heard, so it is not thought about for long.
    pub(crate) in_call: bool,
    /// What the person shows, a JPEG in base64: seen by this answer alone, kept by no session.
    pub(crate) picture: Option<&'a str>,
}

pub(crate) struct Answer {
    pub(crate) outcome: TurnOutcome,
    /// Absent when nothing reached the engine.
    pub(crate) session: Option<String>,
}

impl Engines {
    pub(crate) fn new(
        programs: Programs,
        (codex_home, claude_home): (PathBuf, Option<PathBuf>),
        accounts: AccountFolders,
        tools: ToolsRun,
        search_tools: bool,
        included: Option<Included>,
    ) -> Self {
        Self {
            search_tools,
            programs,
            installed: sync::RwLock::default(),
            answering: watch::Sender::default(),
            codex_home,
            claude_home,
            accounts,
            runner: tools.runner,
            bridge: tools.bridge,
            warm: sync::Mutex::default(),
            catalog: Catalog::default(),
            spare: sync::Mutex::default(),
            claude: ClaudePool::default(),
            acp: AcpPool::default(),
            codex: Mutex::default(),
            translator: OnceCell::new(),
            included,
        }
    }

    pub(crate) fn included(&self) -> Option<&Included> {
        self.included.as_ref()
    }

    /// The program of a tool with accounts that was installed from the app, when one was.
    pub(crate) fn installed(&self, engine: Engine) -> Option<PathBuf> {
        // What is kept under this lock is whole at every moment.
        let installed = self
            .installed
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        installed.get(&engine).cloned()
    }

    /// The program of a tool with accounts, as it is now.
    pub(crate) fn program(&self, engine: Engine) -> PathBuf {
        self.installed(engine)
            .unwrap_or_else(|| self.first_program(engine).clone())
    }

    fn first_program(&self, engine: Engine) -> &PathBuf {
        match engine {
            Engine::Codex => &self.programs.codex,
            _ => &self.programs.claude,
        }
    }

    pub(crate) fn set_installed(&self, engine: Engine, program: PathBuf) {
        let mut installed = self
            .installed
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        installed.insert(engine, program);
    }

    /// What starts a tool with accounts: the version installed from the app when `installed`, or
    /// else the one the server was started with. Where tools run as another user, the runner's link
    /// starts it, and this is the one place that tells it which version.
    pub(crate) fn start_of(
        &self,
        engine: Engine,
        installed: Option<PathBuf>,
        cwd: impl Into<PathBuf>,
    ) -> Launch {
        let Some(program) = installed else {
            return Launch::new(self.first_program(engine), cwd);
        };
        let mut launch = match self.runner {
            Some(_) => {
                let mut launch = Launch::new(self.first_program(engine), cwd);
                launch.env.push(("ANARCHY_PROGRAM".into(), program.into()));
                launch
            }
            None => Launch::new(program, cwd),
        };
        // The app is what keeps it in day, not the tool by itself.
        launch.env.push(("DISABLE_AUTOUPDATER".into(), "1".into()));
        launch
    }

    /// Waits until no turn that `of` picks, by its tool and account, is being answered.
    pub(crate) async fn idle(&self, of: impl Fn(Engine, &str) -> bool) {
        let mut answering = self.answering.subscribe();
        // The sender lives as long as this does.
        let _ = answering
            .wait_for(|turns| !turns.iter().any(|(engine, id)| of(*engine, id)))
            .await;
    }

    /// Counts a turn as being answered while what is returned is held.
    pub(crate) fn counted(&self, access: &Access) -> Counted {
        let turn = (access.engine, access.id.clone());
        self.answering.send_modify(|turns| turns.push(turn.clone()));
        Counted {
            answering: self.answering.clone(),
            turn,
        }
    }

    /// Ends what waits with the program a tool had. What is running keeps it until it ends.
    pub(crate) async fn changed(&self, engine: Engine) {
        self.forget_warm();
        self.catalog.forget(engine);
        match engine {
            Engine::Codex => self.codex.lock().await.clear(),
            _ => self.claude.clear(),
        }
    }

    /// Ends the processes nobody has used for a while.
    pub(crate) fn tidy(&self) {
        self.claude.evict_idle();
        self.acp.evict_idle();
    }

    /// Ends the processes waiting for a conversation that is gone. Codex has one for all.
    /// Those of other tools are told apart by their sessions alone.
    pub(crate) fn forget(&self, conversation_id: &ConversationId, sessions: &[String]) {
        let ahead: Vec<_> = self
            .warmed()
            .extract_if(.., |warm| warm.conversation_id == *conversation_id)
            .filter_map(|warm| warm.session)
            .collect();
        let known = sessions.iter().filter_map(|id| Uuid::parse_str(id).ok());
        for session_id in ahead.into_iter().chain(known) {
            self.claude.end(session_id);
        }
        for session in sessions {
            self.acp.end(session);
        }
    }

    /// Runs one turn, giving what happens in it to `draft`.
    pub(crate) async fn answer(
        &self,
        turn: &StartedTurn,
        access: &Access,
        told: Told<'_>,
        files: &Path,
        stop: &CancellationToken,
        draft: &mut Draft<'_>,
    ) -> Result<Answer, EngineError> {
        let Told {
            session,
            briefing,
            prompt,
            pictures,
            in_call,
            picture,
        } = told;
        if stop.is_cancelled() {
            return Ok(Answer {
                outcome: stopped(),
                session: None,
            });
        }
        let _counted = self.counted(access);
        let profile = &turn.agent.profile;
        // One a teammate asked for starts anew and ends with it.
        let asked = turn.errand.is_some();
        self.make_files_folder(files, profile.engine)?;
        match profile.engine {
            Engine::Claude => {
                self.prepare(access)
                    .map_err(|error| self.not_started(access.engine, error))?;
                let warmed = (!asked && picture.is_none())
                    .then(|| self.take_warm(&turn.conversation_id, &turn.agent.id))
                    .flatten();
                let known = session.and_then(|session| Uuid::parse_str(session).ok());
                let anew = !asked
                    && known.is_none()
                    && warmed.is_none()
                    && !turn.routine
                    && turn.step.is_none()
                    && turn.meeting.is_none()
                    && picture.is_none()
                    && !draft.toolbox.keeps_nothing();
                let spared = anew
                    .then(|| self.take_spare(&turn.agent.id, &briefing.memory))
                    .flatten();
                let session_id = known.or(warmed).or(spared).unwrap_or_else(Uuid::new_v4);
                let heard = in_call.then(|| self.catalog.lowest(profile));
                let options = ClaudeOptions {
                    offered: draft.toolbox.offered(),
                    whose: draft.toolbox.whose().to_owned(),
                    ephemeral: draft.toolbox.keeps_nothing(),
                    session_id,
                    resume: known.is_some(),
                    ..self.claude_options(access, &turn.agent, briefing, &turn.folder, files)
                };
                let options = ClaudeOptions {
                    effort: heard.or(options.effort),
                    ..options
                };
                if let Some(picture) = picture {
                    // Looked at by a process of its own, on a copy of the session when there is
                    // one: neither is kept, and the one waiting with the session would hold it.
                    if let Some(known) = known {
                        self.claude.end(known);
                    }
                    let options = ClaudeOptions {
                        ephemeral: true,
                        fork: known.is_some(),
                        ..options
                    };
                    let mut conversation = ClaudeConversation::start(options)?;
                    conversation.show(picture.to_owned());
                    let outcome = converse(&mut conversation, prompt, stop, draft).await?;
                    return Ok(Answer {
                        outcome,
                        session: None,
                    });
                }
                let keeps = (!options.ephemeral).then(|| session_id.to_string());
                if let Some(session) = &keeps {
                    draft.kept_on_disk(Engine::Claude, session);
                }
                let mut conversation = self.claude.checkout(options)?;
                let outcome = converse(&mut conversation, prompt, stop, draft).await;
                // Again, for one deleted while it was being written.
                if let Some(session) = &keeps {
                    draft.kept_on_disk(Engine::Claude, session);
                }
                let outcome = outcome?;
                // After a failure the next turn may not continue this session, and a process that
                // went silent serves no other.
                if !asked
                    && draft.silent.is_none()
                    && !matches!(outcome.status, TurnStatus::Failed(_))
                {
                    self.claude.checkin(conversation);
                }
                Ok(Answer {
                    outcome,
                    session: Some(session_id.to_string()),
                })
            }
            Engine::Codex => {
                if !asked {
                    self.take_warm(&turn.conversation_id, &turn.agent.id);
                }
                // A thread keeps the tools it began with: with others, it starts anew.
                let tools = draft.toolbox.fingerprint();
                let kept = session.map(|session| {
                    let (thread, began_with) = session.split_once('#').unwrap_or((session, ""));
                    (thread, began_with == tools)
                });
                if let Some((_, false)) = kept {
                    return Ok(forgotten());
                }
                // With a picture the thread is a new one that keeps nothing.
                let options = CodexOptions {
                    offered: draft.toolbox.offered(),
                    provider: self.provider_of(access).await?,
                    ephemeral: draft.toolbox.keeps_nothing() || picture.is_some(),
                    ..codex_options(turn, briefing, kept.map(|(thread, _)| thread), files)
                };
                // The level of the model is the thread's own, and is only said to undo what was
                // said before.
                let own = options.provider.is_none() && options.resume.is_some();
                let usual = || {
                    let offer = self.catalog.offer(profile.engine, &profile.model);
                    let level = offer.and_then(|offer| offer.default_effort);
                    level.unwrap_or_else(|| USUAL.to_owned())
                };
                let options = CodexOptions {
                    effort: in_call
                        .then(|| self.catalog.lowest(profile))
                        .or_else(|| self.catalog.level_of(profile))
                        .or_else(|| own.then(usual)),
                    ..options
                };
                let server = self.codex(access).await?;
                let mut limits = server.quota();
                limits.mark_unchanged();
                let mut conversation = server.open(turn.folder.as_ref(), &options).await?;
                conversation.attach(pictures);
                if let Some(picture) = picture {
                    conversation.show(picture.to_owned());
                }
                let keeps = (!options.ephemeral).then(|| conversation.thread_id().to_owned());
                if let Some(thread) = &keeps {
                    draft.kept_on_disk(Engine::Codex, thread);
                }
                let outcome = converse(&mut conversation, prompt, stop, draft).await;
                // Again, for one deleted while it was being written.
                if let Some(thread) = &keeps {
                    draft.kept_on_disk(Engine::Codex, thread);
                }
                let outcome = outcome?;
                if draft.quota.is_empty() {
                    draft.quota.clone_from(&limits.borrow());
                    draft.quota_is_old = !limits.has_changed().unwrap_or(false);
                }
                let thread = conversation.thread_id();
                let session = if tools.is_empty() {
                    thread.to_owned()
                } else {
                    format!("{thread}#{tools}")
                };
                Ok(Answer {
                    outcome,
                    session: picture.is_none().then_some(session),
                })
            }
            Engine::Acp => {
                // Another tool reads by itself, without asking: it cannot be kept to folders.
                if !turn.seen.is_empty() {
                    let why = io::Error::other("this bot is kept to folders");
                    return Err(self.not_started(access.engine, why));
                }
                if !asked {
                    self.take_warm(&turn.conversation_id, &turn.agent.id);
                }
                self.prepare(access)
                    .map_err(|error| self.not_started(access.engine, error))?;
                let mut options = AcpOptions {
                    offered: draft.toolbox.offered(),
                    instructions: format!("{}{}", briefing.rules, briefing.memory),
                    resume: session.map(str::to_owned),
                    ..self.acp_options(access, &turn.folder, &profile.model)
                };
                options.launch.env.push(told_as(&turn.agent.id));
                let mut conversation = self.acp.checkout(options).await?;
                let session = conversation.session_id().to_owned();
                let outcome = converse(&mut conversation, prompt, stop, draft).await?;
                if !asked
                    && draft.silent.is_none()
                    && !draft.unasked
                    && !matches!(outcome.status, TurnStatus::Failed(_))
                {
                    self.acp.checkin(conversation);
                }
                Ok(Answer {
                    outcome,
                    session: Some(session),
                })
            }
        }
    }

    /// Runs one turn that is in no conversation: a process of its own, with no tool but ours.
    #[expect(
        clippy::too_many_arguments,
        reason = "one call, and nothing to group them by"
    )]
    pub(crate) async fn consult(
        &self,
        access: &Access,
        model: &str,
        system: &str,
        tool: OfferedTool,
        folder: &Path,
        goal: &str,
        taker: &mut impl Taker,
        stop: &CancellationToken,
    ) -> Result<TurnOutcome, EngineError> {
        let engine = access.engine;
        self.make_files_folder(folder, engine)?;
        let offered: Arc<[OfferedTool]> = Arc::from([tool]);
        match engine {
            Engine::Claude => {
                self.prepare(access)
                    .map_err(|error| self.not_started(engine, error))?;
                let options = ClaudeOptions {
                    launch: self.claude_launch(access, &folder.to_string_lossy()),
                    model: model.to_owned(),
                    system_prompt: system.to_owned(),
                    memory: String::new(),
                    whose: String::new(),
                    ephemeral: true,
                    tools: Vec::new(),
                    offered,
                    read_also: Vec::new(),
                    session_id: Uuid::new_v4(),
                    resume: false,
                    fork: false,
                    effort: None,
                    search_tools: false,
                };
                let mut conversation = ClaudeConversation::start(options)?;
                coordinate(&mut conversation, goal, taker, stop).await
            }
            Engine::Codex => {
                let options = CodexOptions {
                    model: Some(model_of(model).1.to_owned()),
                    provider: self.provider_of(access).await?,
                    instructions: Some(system.to_owned()),
                    resume: None,
                    access: CodexAccess::ReadFolder,
                    shell: false,
                    web: false,
                    offered,
                    read_also: Vec::new(),
                    ephemeral: true,
                    effort: None,
                };
                let server = self.codex(access).await?;
                let mut conversation = server.open(folder, &options).await?;
                coordinate(&mut conversation, goal, taker, stop).await
            }
            Engine::Acp => {
                self.prepare(access)
                    .map_err(|error| self.not_started(engine, error))?;
                let options = AcpOptions {
                    offered,
                    instructions: system.to_owned(),
                    ..self.acp_options(access, &folder.to_string_lossy(), model)
                };
                let mut conversation = AcpConversation::start(options).await?;
                coordinate(&mut conversation, goal, taker, stop).await
            }
        }
    }

    /// A process on a copy of a session that rests, which it was told what it was and offered
    /// what a turn offers. The session stays as it was.
    pub(crate) fn copy_of(
        &self,
        access: &Access,
        resting: &Resting,
        files: &Path,
        offered: Arc<[OfferedTool]>,
    ) -> Result<ClaudeConversation, EngineError> {
        let session = Uuid::parse_str(&resting.session)
            .map_err(|error| self.not_started(access.engine, io::Error::other(error)))?;
        // Nothing comes back to the copy, so it leaves no record that would outlive the words.
        let options = ClaudeOptions {
            offered,
            ephemeral: true,
            ..self.claude_options(
                access,
                &resting.agent,
                &resting.briefing.began,
                &resting.folder,
                files,
            )
        };
        self.start_copy(access, files, Some(session), options)
    }

    /// A copy of the session a bot has in a conversation, or one of its own when there is none,
    /// that keeps nothing: for a question apart.
    pub(crate) fn claude_apart(
        &self,
        access: &Access,
        apart: &Apart,
        briefing: &Briefing,
        files: &Path,
        offered: Arc<[OfferedTool]>,
    ) -> Result<ClaudeConversation, EngineError> {
        let session = apart
            .session
            .as_ref()
            .and_then(|session| Uuid::parse_str(&session.session).ok());
        let options = ClaudeOptions {
            offered,
            ephemeral: true,
            ..self.claude_options(access, &apart.agent, briefing, &apart.folder, files)
        };
        self.start_copy(access, files, session, options)
    }

    /// A process on a copy of `session`, or on one of its own without it.
    fn start_copy(
        &self,
        access: &Access,
        files: &Path,
        session: Option<Uuid>,
        options: ClaudeOptions,
    ) -> Result<ClaudeConversation, EngineError> {
        self.make_files_folder(files, Engine::Claude)?;
        self.prepare(access)
            .map_err(|error| self.not_started(access.engine, error))?;
        if let Some(session_id) = session {
            // The one waiting with the session would hold it.
            self.claude.end(session_id);
        }
        ClaudeConversation::start(ClaudeOptions {
            session_id: session.unwrap_or_else(Uuid::new_v4),
            resume: session.is_some(),
            fork: session.is_some(),
            ..options
        })
    }

    /// The same with Codex, which has no copy of a thread: a thread of its own that only reads.
    pub(crate) async fn codex_apart(
        &self,
        access: &Access,
        apart: &Apart,
        briefing: &Briefing,
        files: &Path,
        seen: &[String],
    ) -> Result<CodexConversation, EngineError> {
        self.make_files_folder(files, Engine::Codex)?;
        let profile = &apart.agent.profile;
        let options = CodexOptions {
            model: Some(model_of(&profile.model).1.to_owned()),
            provider: self.provider_of(access).await?,
            instructions: Some(format!("{}{}", briefing.rules, briefing.memory)),
            resume: None,
            access: CodexAccess::ReadFolder,
            shell: profile.tools.files,
            web: false,
            offered: Arc::default(),
            read_also: read_also(&profile.tools, files, seen),
            ephemeral: true,
            effort: self.catalog.level_of(profile),
        };
        let server = self.codex(access).await?;
        server.open(apart.folder.as_ref(), &options).await
    }

    /// Starts what the next turn of this agent will use, when there is room.
    pub(crate) async fn warm(
        &self,
        conversation_id: ConversationId,
        ready: ReadyToStart,
        access: &Access,
        files: &Path,
        toolbox: &Toolbox,
    ) -> Result<(), EngineError> {
        let ReadyToStart {
            agent,
            folder,
            session,
            briefing,
            ..
        } = ready;
        // Another tool says only once it is open what session it gave, so none starts ahead.
        if agent.profile.engine == Engine::Acp
            || !has_room(&mut self.warmed(), &conversation_id, &agent.id)
        {
            return Ok(());
        }
        let session = session.and_then(|session| Uuid::parse_str(&session).ok());
        let reserved = match agent.profile.engine {
            Engine::Claude => {
                self.make_files_folder(files, Engine::Claude)?;
                self.prepare(access)
                    .map_err(|error| self.not_started(access.engine, error))?;
                let session_id = session.unwrap_or_else(Uuid::new_v4);
                let briefing = briefing.map_or_else(
                    || prompt::briefing(&agent, toolbox.brief()),
                    |kept| kept.began,
                );
                let options = ClaudeOptions {
                    offered: toolbox.offered(),
                    whose: toolbox.whose().to_owned(),
                    ephemeral: toolbox.keeps_nothing(),
                    session_id,
                    resume: session.is_some(),
                    ..self.claude_options(access, &agent, &briefing, &folder, files)
                };
                self.claude.prewarm(options)?;
                session.is_none().then_some(session_id)
            }
            // One process serves every thread.
            Engine::Codex => {
                self.codex(access).await?;
                None
            }
            Engine::Acp => None,
        };
        self.warmed().push(Warm {
            conversation_id,
            agent_id: agent.id,
            session: reserved,
            since: Instant::now(),
        });
        Ok(())
    }

    /// Starts the one kept for a next conversation, in the place of the one before. It is told of
    /// no folder of attached files, since there is no conversation yet: reading there is asked for
    /// and allowed.
    pub(crate) fn keep_spare(
        &self,
        access: &Access,
        agent: &Agent,
        briefing: Briefing,
        folder: &str,
        toolbox: &Toolbox,
    ) -> Result<(), EngineError> {
        self.prepare(access)
            .map_err(|error| self.not_started(access.engine, error))?;
        let session = Uuid::new_v4();
        let options = ClaudeOptions {
            offered: toolbox.offered(),
            whose: toolbox.whose().to_owned(),
            session_id: session,
            read_also: Vec::new(),
            ..self.claude_options(access, agent, &briefing, folder, Path::new(""))
        };
        self.claude.prewarm(options)?;
        let spare = Spare {
            agent_id: agent.id.clone(),
            session,
            memory: briefing.memory,
            since: Instant::now(),
        };
        if let Some(before) = self.spare().replace(spare) {
            self.claude.end(before.session);
        }
        Ok(())
    }

    fn take_spare(&self, agent_id: &AgentId, memory: &str) -> Option<Uuid> {
        let spare = self.spare().take_if(|spare| spare.agent_id == *agent_id)?;
        if spare.memory == memory && spare.since.elapsed() < WARM_FOR {
            Some(spare.session)
        } else {
            self.claude.end(spare.session);
            None
        }
    }

    fn spare(&self) -> MutexGuard<'_, Option<Spare>> {
        // Nothing done under this lock can panic.
        self.spare.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The session opened ahead for this agent, which its turn takes.
    fn take_warm(&self, conversation_id: &ConversationId, agent_id: &AgentId) -> Option<Uuid> {
        let mut warm = self.warmed();
        let at = warm.iter().position(|warm| {
            warm.conversation_id == *conversation_id && warm.agent_id == *agent_id
        })?;
        warm.swap_remove(at).session
    }

    /// Ends every process started ahead, when what it was told must no longer be told.
    pub(crate) fn forget_warm(&self) {
        if let Some(spare) = self.spare().take() {
            self.claude.end(spare.session);
        }
        for warm in self.warmed().drain(..) {
            if let Some(session_id) = warm.session {
                self.claude.end(session_id);
            }
        }
    }

    fn warmed(&self) -> MutexGuard<'_, Vec<Warm>> {
        // Nothing done under this lock can panic.
        self.warm.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn claude_options(
        &self,
        access: &Access,
        agent: &Agent,
        briefing: &Briefing,
        folder: &str,
        files: &Path,
    ) -> ClaudeOptions {
        let profile = &agent.profile;
        let effort = self.catalog.level_of(profile);
        let mut launch = self.claude_launch(access, folder);
        launch.env.push(told_as(&agent.id));
        ClaudeOptions {
            launch,
            model: profile.model.clone(),
            system_prompt: briefing.rules.clone(),
            memory: briefing.memory.clone(),
            whose: String::new(),
            ephemeral: false,
            tools: claude_tools(profile, effort.as_deref()),
            offered: Arc::default(),
            // Given from the start, so that a first attachment restarts no process.
            read_also: vec![files.to_owned()],
            // A new one, unless the caller continues one.
            session_id: Uuid::new_v4(),
            resume: false,
            fork: false,
            effort,
            search_tools: self.search_tools,
        }
    }

    /// Made right here: handing one system call to another thread costs more than it does, and
    /// the first word waits for it.
    fn make_files_folder(&self, files: &Path, engine: Engine) -> Result<(), EngineError> {
        make_folder(files).map_err(|source| self.not_started(engine, source))
    }

    /// What kept a folder a tool needs from being made keeps the tool from starting.
    pub(crate) fn not_started(&self, engine: Engine, source: io::Error) -> EngineError {
        let program = match engine {
            Engine::Claude | Engine::Codex => self.program(engine).display().to_string(),
            Engine::Acp => "tool".to_owned(),
        };
        EngineError::Spawn { program, source }
    }
}

/// What an engine leaves running is told as of this bot.
fn told_as(bot: &AgentId) -> (OsString, OsString) {
    (BOT_VARIABLE.into(), bot.to_string().into())
}

/// The built-in tools an agent is offered. At [`HELPERS`] it may run many helpers, each use of
/// which is judged as its own.
fn claude_tools(profile: &Profile, effort: Option<&str>) -> Vec<String> {
    let tools = &profile.tools;
    let changes = profile.autonomy != Autonomy::Read;
    let groups: [(bool, &[&str]); 5] = [
        (tools.files, &["Read", "Glob", "Grep"]),
        (tools.files && changes, &["Edit", "Write"]),
        (tools.commands && changes, &["Bash"]),
        (tools.web && changes, &["WebFetch", "WebSearch"]),
        (effort == Some(HELPERS) && changes, &["Workflow"]),
    ];
    groups
        .into_iter()
        .filter(|(offered, _)| *offered)
        .flat_map(|(_, names)| names.iter().map(|&name| name.to_owned()))
        .collect()
}

/// Codex reads files with commands, so reading needs its shell too. A bot kept to folders runs
/// them in the sandbox that reads nothing else, never in the one that reads everything.
fn codex_options(
    turn: &StartedTurn,
    briefing: &Briefing,
    session: Option<&str>,
    files: &Path,
) -> CodexOptions {
    let profile = &turn.agent.profile;
    let tools = &profile.tools;
    let changes = profile.autonomy != Autonomy::Read;
    let access = if !changes {
        CodexAccess::ReadFolder
    } else if tools.commands && turn.seen.is_empty() {
        CodexAccess::AskEverything
    } else {
        CodexAccess::AskToChange
    };
    CodexOptions {
        model: Some(model_of(&profile.model).1.to_owned()),
        instructions: Some(format!("{}{}", briefing.rules, briefing.memory)),
        resume: session.map(str::to_owned),
        access,
        shell: tools.files || (tools.commands && changes),
        web: tools.web && changes,
        offered: Arc::default(),
        provider: None,
        effort: None,
        read_also: read_also(tools, files, &turn.seen),
        ephemeral: false,
    }
}

/// What a sandbox of Codex reads besides the working folder: the attached files and the other
/// folders the bot is kept to.
fn read_also(tools: &Tools, files: &Path, seen: &[String]) -> Vec<PathBuf> {
    tools
        .files
        .then(|| files.to_owned())
        .into_iter()
        .chain(seen.iter().map(PathBuf::from))
        .collect()
}

/// The answer of a thread that cannot go on, which the turn takes to a new one.
fn forgotten() -> Answer {
    Answer {
        outcome: TurnOutcome {
            status: TurnStatus::Failed(TurnFailure {
                kind: FailureKind::SessionLost,
                message: "the tools of the agent changed".to_owned(),
            }),
            usage: TokenUsage::default(),
            cost_usd: None,
            context: 0,
            window: 0,
        },
        session: None,
    }
}
