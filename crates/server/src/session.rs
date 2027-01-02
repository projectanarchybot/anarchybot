//! What a tab may ask, done on its behalf.

use std::{
    collections::HashMap,
    future::{Future, ready},
    pin::Pin,
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_core::{
    Accepted, AlarmAnswer, Along, ByKey, Changer, CoreError, ListPace, NewAssistant,
    OpenConversation, Phone, READY_BOTS, READY_SERVICES, READY_TEAMS, ReadyAi, Registering,
    Request, Secret, Span, Who, ready_ai,
};
use anarchy_store::{
    AgentId, Answer, ApprovalId, BinId, BrowserId, Choices, ConnectorId, ConversationId, Engine,
    EntryKind, FindingId, FlowId, ItemFilter, ListFolder, Listing, LongView, May, Me, Message,
    MessageId, Month, Move, Named, NewEntry, NewReport, NoticeWay, Onward, PersonId, PhotoChange,
    Profile, ProjectId, ProposalAnswer, ProposalId, ProviderId, PushSubscription, Role, RoutineId,
    Sign, Skill, StoreError,
};
use axum::extract::ws::{Utf8Bytes, close_code};
use tokio_util::task::AbortOnDropHandle;

use crate::{
    App,
    access::Place,
    account_entry, errors,
    faces::sent_photo,
    folders, general,
    group::GroupCommand,
    help, http,
    hub::{Moment, Tab},
    inside::InsideCommand,
    named::{self, Thing},
    oauth,
    programs::ProgramsPlace,
    record,
    roles::{self, may_bring_back},
    settings,
    shelf::{self, FilesCommand},
    talking, team_care, tools,
    wire::{
        AiModel, AiMoney, AiReport, AutomationsShown, CallAddress, CameFrom, Change, ClientTyped,
        Command, Conversation, Doing, EntryCommand, Findings, GeneralCommand, Listed, Notice,
        OfferingSet, Older, Payload, Reason, Recap, Refusal, Shown, Stamped, Topic, TriedRead,
        Written, frame, service_problem,
    },
    workspace,
    workspace::summaries,
};

/// Messages sent at once when a conversation is opened, and in each older page. The same as `PAGE`
/// in the screen: enough to fill a tall window, few enough to open at once.
const PAGE: u32 = 15;
const NOT_YOURS: &str = "your role does not reach this";
/// How often an open tab notes that its browser is in use.
const SEEN_EVERY: Duration = Duration::from_secs(60 * 60);

pub(crate) struct Session {
    pub(crate) app: Arc<App>,
    pub(crate) tab: Tab,
    /// Read when the tab connected: a change of role ends the tab.
    pub(crate) who: Who,
    /// The address of the server the tab is at.
    pub(crate) at: Place,
    /// Where its new conversations go.
    project: Option<ProjectId>,
    seen: Instant,
    /// The call this tab is in.
    pub(crate) call: Option<talking::Held>,
    /// The engine being started for the conversation on screen, given up when the tab looks away.
    opening: Option<AbortOnDropHandle<()>>,
}

impl Drop for Session {
    fn drop(&mut self) {
        // A tab that left shows nothing.
        self.app.core.left(self.tab.id());
        self.app.core.device_left(&self.who.browser, self.tab.id());
    }
}

impl Session {
    pub(crate) fn new(app: Arc<App>, tab: Tab, who: Who, at: Place) -> Self {
        Self {
            app,
            tab,
            who,
            at,
            project: None,
            seen: Instant::now(),
            call: None,
            opening: None,
        }
    }

    pub(crate) fn close(&self, code: Option<u16>) {
        self.tab.close(code);
    }

    /// Said once, before the tab is shown anything.
    pub(crate) fn takes_parts(&self) {
        self.tab.takes_parts();
    }

    /// Shows the tab its project and catches it up with what it shows. `false` when that could not
    /// be done.
    pub(crate) async fn start(
        &mut self,
        run: Option<String>,
        open: Vec<Shown>,
        project_id: Option<ProjectId>,
        zone: Option<String>,
    ) -> bool {
        // A zone this computer does not know changes nothing: the one kept stays.
        if let Some(zone) = zone
            && let Err(error) = self.app.core.set_zone(self.who.person.clone(), zone).await
        {
            explain(&error);
        }
        // Ahead of the workspace, so that the lists are first drawn in their order.
        let tab = &self.tab;
        let told = self.app.core.arrangement(self.who.person.clone(), |order| {
            tab.send(frame(&Notice::Arranged { order }));
        });
        if let Err(error) = told.await {
            explain(&error);
        }
        let told = self
            .app
            .core
            .background(self.who.person.clone(), |background| {
                tab.send(frame(&Notice::Background { background }));
            });
        if let Err(error) = told.await {
            explain(&error);
        }
        if let Err(error) = self.switch(project_id.as_ref()).await {
            explain(&error);
            return false;
        }
        // After the workspace, which has the bot that calls. A tab starts with no call to show,
        // and forgets the ones it had when its line falls.
        let phone = self.app.core.phone(&self.who.person);
        if phone != Phone::default() {
            self.tab.send(frame(&Notice::Phone { phone: &phone }));
        }
        for asked in self.app.core.alarm_asks(&self.who.browser) {
            self.tab.send(frame(&Notice::Alarm { asked: &asked }));
        }
        // Numbers of another run mean nothing here.
        let same_run = run.is_some_and(|run| run == self.app.run);
        let seen: HashMap<_, _> = open
            .iter()
            .filter_map(|shown| Some((shown.id.clone(), shown.seq.filter(|_| same_run)?)))
            .collect();
        // Whoever visits reads no conversation, whatever their tab says it shows.
        let open = match self.who.role {
            Role::Visitor => Vec::new(),
            _ => open,
        };
        // Only what the person still sees is followed again.
        let asked = open
            .iter()
            .map(|shown| Named::Conversation(shown.id.clone()))
            .collect();
        let may = match self.app.core.may(&self.who.person, asked).await {
            Ok(may) => may,
            Err(error) => {
                explain(&error);
                return false;
            }
        };
        let mut seen = seen;
        for (shown, may) in open.iter().zip(may) {
            if may == May::Nothing {
                seen.remove(&shown.id);
            }
        }
        let lost = self.tab.resume(&seen);
        let outdated: Vec<_> = open
            .into_iter()
            .map(|shown| shown.id)
            .filter(|id| !seen.contains_key(id) || lost.contains(id))
            .collect();
        outdated.is_empty() || self.refresh(&outdated).await
    }

    /// Sends the whole state of conversations again.
    pub(crate) async fn refresh(&self, conversation_ids: &[ConversationId]) -> bool {
        match self.show(conversation_ids).await {
            // One the tab shows but has not managed to create yet: it sends it again next.
            Ok(()) => true,
            Err(error) if is_missing(&error) => true,
            Err(error) => {
                explain(&error);
                false
            }
        }
    }

    /// Refuses a command that is not known or not whole.
    /// Its own reason, so that an app newer than this server can leave out what it lacks.
    pub(crate) fn refuse_unknown(&self, request: u64) {
        let why = "this command is not known";
        self.tab.send(refused(request, Reason::Unknown, why));
    }

    /// Boxed where it is born: what answers a command is the largest future of a connection, and
    /// each caller that held it by value carried it on a stack of 2 MB.
    pub(crate) fn handle(
        &mut self,
        request: u64,
        command: Command,
    ) -> Pin<Box<impl Future<Output = ()> + use<'_>>> {
        Box::pin(self.answer_command(request, command))
    }

    async fn answer_command(&mut self, request: u64, mut command: Command) {
        self.note_use().await;
        // A visit ends at its moment, between two looks of the watch too.
        if self.who.role == Role::Visitor && !self.app.visits.is_inside(&self.who.browser) {
            return self.close(Some(close_code::POLICY));
        }
        // The one place where a role is held to what it may ask.
        if !roles::allows(self.who.role, &command)
            || !self.who.answers && roles::is_answer(&command)
        {
            return self.tab.send(refused(request, Reason::Role, NOT_YOURS));
        }
        // What it names is then held to what the person sees.
        let barred = match self.beyond_member(&command).await {
            Ok(false) => self.keep_to_sight(&mut command).await,
            answer => answer,
        };
        match barred {
            Ok(false) => {}
            Ok(true) => return self.tab.send(refused(request, Reason::Role, NOT_YOURS)),
            Err(error) => return self.tab.send(reply(request, Err(error))),
        }
        let app = Arc::clone(&self.app);
        let core = &app.core;
        let done = match command {
            // Only comes first, and the connection sees to it.
            Command::Start { .. } => return,
            Command::Older {
                conversation_id,
                before,
                until,
            } => return self.older(request, conversation_id, before, until).await,
            Command::Settings => return self.settings_later(request, true, ready(Ok(()))),
            Command::General(command) => return self.general_later(request, command),
            Command::Care(command) => return self.care(request, command),
            Command::Files(command) => return self.files_app(request, command),
            Command::SetKey { engine, key } => {
                let done = core.set_api_key(engine, key).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::PutSecret {
                id,
                name,
                value,
                agent_ids,
            } => {
                let done = core.put_secret(id, &name, value, agent_ids).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::RemoveSecret { id } => {
                let done = core.remove_secret(id).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::RemoveConnector { id } => {
                let done = core.remove_connector(id).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::LinkService { service, house } => {
                return self.link_service(request, service, house);
            }
            Command::SetServiceLevels { id, levels } => {
                let (app, who) = (Arc::clone(&self.app), self.who.clone());
                let levels = levels.into_iter().map(|one| (one.agent_id, one.level));
                let levels = levels.collect();
                let set =
                    async move { app.core.set_service_levels(id, changer(&who), levels).await };
                return self.settings_later(request, false, set);
            }
            Command::UnlinkService { id } => {
                let (app, who) = (Arc::clone(&self.app), self.who.clone());
                let unlinked = async move { app.core.unlink_service(id, changer(&who)).await };
                return self.settings_later(request, false, unlinked);
            }
            // The service is asked first, which may take a while.
            Command::Register {
                provider,
                values,
                house,
                agents,
                language,
            } => {
                let (app, who) = (Arc::clone(&self.app), self.who.clone());
                let new = Registering {
                    provider,
                    values,
                    house,
                    agents,
                    language,
                };
                let registered = async move { app.core.register(changer(&who), new).await };
                return self.settings_later(request, false, registered);
            }
            Command::Unregister { provider, house } => {
                let (app, who) = (Arc::clone(&self.app), self.who.clone());
                let forgot =
                    async move { app.core.unregister(changer(&who), provider, house).await };
                return self.settings_later(request, false, forgot);
            }
            Command::SetVaultBots {
                provider,
                house,
                agents,
            } => {
                let (app, who) = (Arc::clone(&self.app), self.who.clone());
                let set = async move {
                    let by = changer(&who);
                    app.core.set_vault_bots(by, provider, house, agents).await
                };
                return self.settings_later(request, false, set);
            }
            Command::SignOut { id } => {
                let app = Arc::clone(&self.app);
                let left = async move { app.core.sign_out(id).await };
                return self.settings_later(request, false, left);
            }
            Command::FinishSignIn { address } => {
                let app = Arc::clone(&self.app);
                let browser = self.who.browser.clone();
                let finished = async move { oauth::finish(&app, &browser, &address).await };
                return self.settings_later(request, false, finished);
            }
            Command::AskAtTheComputer { name, awake } => {
                let person = self.who.person.clone();
                match awake {
                    true => core.ask_to_allow_awake(person),
                    false => core.ask_at_the_computer(&name, person),
                }
                Ok(None)
            }
            Command::SignIn { id, client } => return self.sign_in(request, id, client),
            Command::UseAccount { id } => {
                let done = core.use_account(id).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::MoveAccount { id, before } => {
                let done = core.move_account(id, before).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetAccountChoices {
                auto_switch,
                auto_wait,
            } => {
                let choices = Choices {
                    auto_switch,
                    auto_wait,
                };
                let done = core.set_choices(choices).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::PutAccount {
                id,
                engine,
                name,
                key,
            } => {
                let done = core.put_account(id, engine, &name, key).await;
                return self.settings_later(request, false, ready(done));
            }
            // These take long, and the tab goes on meanwhile.
            Command::RemoveAccount { id } => {
                let app = Arc::clone(&self.app);
                let removed = async move { app.core.remove_account(id).await };
                return self.settings_later(request, false, removed);
            }
            Command::PutProvider {
                id,
                name,
                address,
                key,
                models,
            } => {
                let app = Arc::clone(&self.app);
                let put = async move {
                    app.core
                        .put_provider(id, &name, &address, key, models)
                        .await
                };
                return self.settings_later(request, false, put);
            }
            Command::RemoveProvider { id } => {
                let done = core.remove_provider(id).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::TestProvider { id, address, key } => {
                return self.test_provider(request, id, address, key);
            }
            Command::LinkAi { id, key, models } => {
                return self.ai_later(request, id, |app, service, _| async move {
                    let linked = app.core.link_ai(service, key, models).await?;
                    Ok(AiReport {
                        problem: linked.err().map(service_problem),
                        ..AiReport::default()
                    })
                });
            }
            Command::EnterAi { id } => {
                let origin = self.at.origin.clone();
                return self.ai_later(request, id, |app, _, id| async move {
                    Ok(AiReport {
                        url: app.core.enter_ai(&id, &origin)?,
                        ..AiReport::default()
                    })
                });
            }
            Command::AiModels { id } => {
                return self.ai_later(request, id, |app, service, _| async move {
                    let listed = app.core.ai_models(service).await?;
                    Ok(match listed {
                        Ok(models) => AiReport {
                            models: Some(models.iter().map(AiModel::from).collect()),
                            ..AiReport::default()
                        },
                        Err(problem) => AiReport {
                            problem: Some(service_problem(problem)),
                            ..AiReport::default()
                        },
                    })
                });
            }
            Command::AiBalance { id } => {
                return self.ai_later(request, id, |app, service, _| async move {
                    let balance = app.core.ai_balance(service).await?;
                    Ok(match balance {
                        Ok(balance) => AiReport {
                            balance: balance.map(AiMoney::from),
                            ..AiReport::default()
                        },
                        Err(problem) => AiReport {
                            problem: Some(service_problem(problem)),
                            ..AiReport::default()
                        },
                    })
                });
            }
            Command::PutConnector {
                id,
                name,
                address,
                key,
                on,
                by_key,
                command,
                agreed,
            } => {
                let app = Arc::clone(&self.app);
                let here = self.at.here;
                let person = self.who.person.clone();
                let put = async move {
                    if let Some(command) = command {
                        if app.programs.asked(here) != ProgramsPlace::Here {
                            return Err(CoreError::Invalid(
                                "a program is added at the computer it runs on",
                            ));
                        }
                        let core = &app.core;
                        return core
                            .put_program_connector(id, &name, &command, on, &person, agreed)
                            .await;
                    }
                    match by_key {
                        Some(by_key) => {
                            app.core
                                .put_keyed_connector(id, &name, &address, key, on, by_key)
                                .await
                        }
                        None => app.core.put_connector(id, &name, &address, key, on).await,
                    }
                };
                return self.settings_later(request, false, put);
            }
            Command::TestConnector {
                id,
                address,
                key,
                by_key,
            } => return self.test_connector(request, id, address, key, by_key),
            Command::Connect { engine } => {
                let app = Arc::clone(&self.app);
                let connected = async move { app.core.connect(engine).await };
                return self.settings_later(request, true, connected);
            }
            // The tool takes a while to say where to sign in.
            Command::Entry(EntryCommand::Start { id }) => {
                return self.later(request, |app, _| async move {
                    app.core.enter_account(id).await.map(account_entry::told)
                });
            }
            Command::Entry(EntryCommand::Look { id }) => Ok(Some(
                core.account_entry(&id)
                    .map_or(Payload::Entry(None), account_entry::told),
            )),
            Command::Entry(EntryCommand::Code { id, code }) => core
                .type_account_code(&id, &code)
                .map(|entry| Some(account_entry::told(entry))),
            Command::Entry(EntryCommand::Stop { id }) => {
                core.stop_entry(&id);
                Ok(None)
            }
            // Waits for who is answering with the account.
            Command::Entry(EntryCommand::Leave { id }) => {
                let app = Arc::clone(&self.app);
                let left = async move { app.core.leave_account(id).await };
                return self.settings_later(request, true, left);
            }
            Command::BackUp => {
                let app = Arc::clone(&self.app);
                let made = async move {
                    app.backups.make(&app.core, &app.history).await;
                    Ok(())
                };
                return self.settings_later(request, false, made);
            }
            Command::EndSession { id } => return self.end_session(request, id).await,
            command @ (Command::EraseAccount
            | Command::Entries
            | Command::DisownEntry { .. }
            | Command::OwnData
            | Command::SetAudioDays { .. }
            | Command::Stay
            | Command::TakeOwnData) => return self.own_data(request, command).await,
            Command::Subscribe {
                endpoint,
                p256dh,
                auth,
                language,
                app,
            } => {
                let subscription = PushSubscription {
                    browser_id: self.who.browser.clone(),
                    endpoint,
                    p256dh,
                    auth,
                    language,
                };
                let done = if app {
                    core.subscribe_app(subscription).await
                } else {
                    core.subscribe(subscription).await
                };
                return self.settings_later(request, false, ready(done));
            }
            Command::Unsubscribe => {
                let done = core.unsubscribe(self.who.browser.clone()).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetNotices { way, kinds } => {
                let done = core.set_notice_kinds(way, kinds).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetNoticeText { on } => {
                let done = core.set_notice_text(on).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetRemindUnread { on } => {
                let done = core.set_remind_unread(on).await;
                return self.settings_later(request, false, ready(done));
            }
            // The services of the browsers and of the chats take a while to answer.
            Command::TestNotices { language } => {
                return self.later(request, |app, who| async move {
                    let tried = app.core.test_notices(&who.browser, &who.person, language);
                    tried.await.map(Payload::Trials)
                });
            }
            // Telegram may take a while to answer.
            Command::ConnectTelegram { token, language } => {
                let app = Arc::clone(&self.app);
                let connected = async move { app.core.connect_telegram(token, language).await };
                return self.settings_later(request, false, connected);
            }
            // So may our service.
            Command::LinkTelegram { language } => {
                let app = Arc::clone(&self.app);
                let linked = async move { app.core.link_telegram(language).await };
                return self.settings_later(request, false, linked);
            }
            Command::DisconnectTelegram => {
                let done = core.disconnect_telegram().await;
                return self.settings_later(request, false, ready(done));
            }
            // And so may WhatsApp.
            Command::ConnectWhatsapp {
                token,
                secret,
                phone_id,
                language,
            } => {
                let app = Arc::clone(&self.app);
                let connected = async move {
                    let core = &app.core;
                    core.connect_whatsapp(token, secret, &phone_id, language)
                        .await
                };
                return self.settings_later(request, false, connected);
            }
            Command::DisconnectWhatsapp => {
                let done = core.disconnect_whatsapp().await;
                return self.settings_later(request, false, ready(done));
            }
            // Tells the chat it was tied, which takes as long as its service does.
            Command::PickChatNumber { way, number } => {
                let (app, person) = (Arc::clone(&self.app), self.who.person.clone());
                let picked = async move { app.core.pick_chat_number(way, person, number).await };
                return self.settings_later(request, false, picked);
            }
            command @ (Command::NewTelegramCode
            | Command::NewWhatsappCode
            | Command::RetryWhatsapp
            | Command::AwaitChat { .. }
            | Command::EndChatWait { .. }
            | Command::UntieChat { .. }) => {
                let person = self.who.person.clone();
                let done = match command {
                    Command::NewTelegramCode => core.new_chat_code(NoticeWay::Telegram, person),
                    Command::NewWhatsappCode => core.new_chat_code(NoticeWay::Whatsapp, person),
                    Command::RetryWhatsapp => {
                        core.retry_whatsapp();
                        Ok(())
                    }
                    Command::AwaitChat { way } => core.await_chat(way, &person),
                    Command::EndChatWait { way } => {
                        core.end_chat_wait(way, &person);
                        Ok(())
                    }
                    Command::UntieChat { way } => core.untie_chat(way, person).await,
                    _ => Ok(()),
                };
                return self.settings_later(request, false, ready(done));
            }
            Command::WholeFile {
                conversation_id,
                path,
            } => return self.whole_file(request, conversation_id, path),
            // Takes as long as an answer does, and the tab goes on meanwhile: it may stop it.
            Command::Assemble {
                goal,
                engine,
                model,
            } => return self.assemble(request, goal, engine, model),
            Command::SetLimit { limit_usd } => {
                let done = core.set_limit(limit_usd).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetDayLimit { limit_usd } => {
                let done = core.set_day_limit(limit_usd).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetKeptPercent { percent } => {
                let done = core.set_kept_percent(percent).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetLargestFile { bytes } => {
                let done = core.set_largest_file(bytes).await;
                return self.settings_later(request, false, ready(done));
            }
            Command::SetSpare { spare, at } => {
                let mut done = core.set_spare(spare).await;
                if done.is_ok()
                    && let Some(percent) = at
                {
                    done = core.set_spare_at(percent).await;
                }
                return self.settings_later(request, false, ready(done));
            }
            Command::SetDailyBackup { on } => {
                let done = core.set_daily_backup(on).await;
                return self.settings_later(request, false, ready(done));
            }
            command @ (Command::Computer
            | Command::Upkeep
            | Command::SetAutostart { .. }
            | Command::SetAwake { .. }
            | Command::SetOpening { .. }
            | Command::ShutDown
            | Command::SetBotsFolder { .. }) => return self.setup(request, command).await,
            Command::AccountLimits => return self.account_limits(request),
            Command::Call(command) => self.in_call(command).await,
            Command::Meeting(command) => self.meetings(command).await,
            Command::Noting(command) => self.noting(command).await,
            command @ (Command::Voice
            | Command::VoiceInstall { .. }
            | Command::VoiceCancel
            | Command::VoiceRemove) => return self.voice(request, command),
            command @ (Command::Tools { .. }
            | Command::InstallTool { .. }
            | Command::UpdateTool { .. }
            | Command::StopInstalling
            | Command::RemoveTool { .. }
            | Command::TryTool { .. }
            | Command::SaveTool { .. }
            | Command::SetNewBot { .. }) => return self.tools(request, command),
            command @ (Command::Terminals
            | Command::OpenTerminal { .. }
            | Command::ResizeTerminal { .. }
            | Command::CloseTerminal { .. }
            | Command::PreviewPorts
            | Command::OpenPreview { .. }
            | Command::ExportPlan
            | Command::Export { .. }) => return self.desk(request, command).await,
            Command::SetTerminal { on, code } => return self.set_terminal(request, on, code).await,
            Command::LearnFrom {
                conversation_id,
                message_id,
            } => return self.learn(request, conversation_id, message_id),
            Command::ProveSkill { proposal_id } => return self.try_change(request, proposal_id),
            Command::JoinSkills { id } => return self.join_skills(request, id),
            command @ (Command::Account(_) | Command::Places | Command::Pair) => {
                return self.places(request, command);
            }
            Command::LinkExtension => return self.link_extension(request),
            Command::EndVisit => return self.end_visit(request),
            // Takes as long as an answer does.
            Command::Inside(InsideCommand::AskApart {
                id,
                conversation_id,
                text,
            }) => return self.ask_apart(request, id, conversation_id, text),
            Command::Explain { approval_id } => return self.explain_request(request, approval_id),
            Command::Inside(command) => self.inside(command).await,
            Command::Ties(command) => self.ties(command).await,
            Command::Machines(command) => self.machines(command).await,
            // A model is asked, which takes as long as an answer does.
            Command::Group(GroupCommand::SumUpMissed { conversation_id }) => {
                return self.sum_up_missed(request, conversation_id);
            }
            Command::Group(command) => self.group(command).await,
            // Boxed, so that what answers any command stays as small as it was.
            Command::Prepared(command) => match self.prepare_apart(request, command) {
                Some(command) => Box::pin(self.prepared(command)).await,
                None => return,
            },
            command => self.acting(command).await,
        };
        self.tab.send(reply(request, done));
    }

    /// A skill as this person is shown it, without the bots they do not use.
    async fn shown_skill(&self, mut skill: Skill) -> Result<Option<Payload>, CoreError> {
        let unused = self.app.core.bot_limits(&self.who.person).await?.unused;
        named::out_of_sight(&mut skill.card.agent_ids, &unused);
        Ok(Some(Payload::Skill(skill)))
    }

    /// The commands about taking a bot elsewhere and receiving one.
    async fn sharing(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        match command {
            Command::BotFile {
                agent_ids,
                skills,
                tasks,
            } => {
                let along = Along { skills, tasks };
                let file = core.bot_file(agent_ids, along, person).await?;
                return Ok(Some(Payload::BotDownload(file)));
            }
            Command::DuplicateBot {
                agent_id,
                new_id,
                skills,
                tasks,
            } => {
                let along = Along { skills, tasks };
                let project = self.project()?;
                core.duplicate_bot(agent_id, new_id, along, project, person)
                    .await?;
            }
            Command::ReadBots { files } => {
                let read = core.read_bots(files).await?;
                return Ok(Some(Payload::BotsRead(Box::new(read))));
            }
            Command::AcceptBots {
                files,
                chosen,
                agent_id,
                ready,
            } => {
                let accepted = Accepted {
                    sources: files,
                    chosen,
                    agent_id,
                    ready,
                };
                core.accept_bots(accepted, self.project()?, person).await?;
            }
            _ => {}
        }
        Ok(None)
    }

    /// The commands about what the bots may do without asking, what they did and what is asked
    /// of them in plain words, and the other servers the person goes to.
    async fn trusting(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        match command {
            Command::Trust { agent_id } => {
                return Ok(Some(Payload::Trust(core.trust(agent_id).await?)));
            }
            Command::SetTrust { agent_id, trust } => core.set_trust(agent_id, trust).await?,
            Command::Standing => {
                let leaves = core.standing(person).await?;
                return Ok(Some(Payload::Standing { leaves }));
            }
            Command::TakeBack { key } => core.take_back_leave(person, key).await?,
            Command::RequestWaits => {
                let waits = core.waiting_of_person(person).await?;
                return Ok(Some(Payload::RequestWaits(waits)));
            }
            Command::SetRequestWaits { lasts, mail } => {
                core.set_waiting(person, lasts, mail).await?;
            }
            Command::AnswerCode { approval_id } => {
                let code = core.chat_code(person, approval_id).await?;
                return Ok(Some(Payload::AnswerCode { code }));
            }
            Command::PayAlone { agent_id } => {
                let choice = core.pay_alone(person, agent_id).await?;
                return Ok(Some(Payload::PayAlone { choice }));
            }
            Command::SetPayAlone { agent_id, choice } => {
                core.set_pay_alone(person, agent_id, choice).await?;
            }
            Command::AppTools { connector_id, .. } => {
                let tools = core.app_tools(&connector_id, &person).await?;
                return Ok(Some(Payload::AppTools(tools)));
            }
            Command::Rules => return Ok(Some(Payload::Rules(core.rules(person).await?))),
            Command::AddRule { text } => core.add_rule(person, &text).await?,
            Command::RemoveRule { id } => core.remove_rule(person, id).await?,
            Command::KeptServers => {
                return Ok(Some(Payload::KeptServers(core.kept_servers(person).await?)));
            }
            Command::KeepServer { id, name, address } => {
                core.keep_server(person, id, &name, &address).await?;
            }
            Command::ForgetServer { id } => core.forget_server(person, id).await?,
            Command::Deeds { agent_id } => {
                return Ok(Some(Payload::Deeds(core.deeds(person, agent_id).await?)));
            }
            Command::UndoDeed { id } => core.undo_deed(person, &id).await?,
            Command::WriteFrom { what, sentence } => {
                let written = core.write_from(person, what, &sentence).await?;
                return Ok(Some(Payload::FilledForm(written)));
            }
            _ => {}
        }
        Ok(None)
    }

    /// A model is asked, and the tab goes on meanwhile.
    fn learn(&self, request: u64, conversation_id: ConversationId, message_id: MessageId) {
        self.later(request, |app, who| async move {
            let learned = app
                .core
                .learn(who.person, conversation_id, message_id)
                .await;
            learned.map(Payload::LearnedSkill)
        });
    }

    /// Asked of a model too, twice for each example.
    fn try_change(&self, request: u64, proposal_id: ProposalId) {
        self.later(request, |app, who| async move {
            let proved = app.core.prove_skill(proposal_id, who.sight()).await;
            proved.map(Payload::Proved)
        });
    }

    /// Asked of a model too.
    fn join_skills(&self, request: u64, id: FindingId) {
        self.later(request, |app, who| async move {
            let joined = app.core.join_skills(who.person, id).await;
            joined.map(Payload::JoinedSkill)
        });
    }

    /// Asked of a model, which takes as long as an answer does.
    fn explain_request(&self, request: u64, approval_id: ApprovalId) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let done = app.core.explain(approval_id).await;
            sender.send(reply(request, done.map(|()| None)));
        });
    }

    /// The commands about what the person keeps and what is known of them, all theirs alone.
    async fn known(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let (person, sight) = (self.who.person.clone(), self.who.sight());
        match command {
            Command::PrivateConversations => {
                let open = core.unkept_conversations(self.project()?, person).await?;
                let agents = core.agents().await?;
                return Ok(Some(Payload::Private(summaries(open, &agents))));
            }
            Command::Facts { archived, page } => {
                let facts = core.facts(sight, archived, page).await?;
                return Ok(Some(Payload::Facts(facts)));
            }
            Command::CorrectFact {
                id,
                text,
                subject,
                until,
            } => {
                core.correct_fact(sight, id, &text, subject, until.as_deref())
                    .await?;
            }
            Command::RestoreFact { id } => core.restore_fact(sight, id).await?,
            Command::PinFact { id, pinned } => core.pin_fact(sight, id, pinned).await?,
            Command::ConfirmFact { id } => core.confirm_fact(sight, id).await?,
            Command::FactHistory { id } => {
                let former = core.fact_history(sight, id).await?;
                return Ok(Some(Payload::Former(former)));
            }
            Command::ImportMemory { text } => {
                let put = core.import_memory(person, self.project()?, &text).await?;
                return Ok(Some(Payload::Imported(put)));
            }
            Command::DocumentFiles => {
                return Ok(Some(Payload::DocumentFiles(core.documents(sight).await?)));
            }
            Command::AnswerImports { keep } => core.answer_imports(person, keep).await?,
            Command::MemoryFindings => {
                let (list, every) = core.findings(person).await?;
                return Ok(Some(Payload::Findings(Findings { list, every })));
            }
            Command::AnswerFinding { id, verdict } => {
                core.answer_finding(person, id, verdict).await?;
            }
            Command::SetTidying { every } => core.set_tidy_every(person, every).await?,
            Command::KeepDocument {
                attachment_id,
                title,
            } => {
                let item = core.keep_document(person, attachment_id, title).await?;
                return Ok(Some(Payload::Item(Box::new(item))));
            }
            _ => {}
        }
        Ok(None)
    }

    /// [`Self::act`], boxed for the same reason as what answers a command.
    fn acting(
        &mut self,
        command: Command,
    ) -> Pin<Box<impl Future<Output = Result<Option<Payload>, CoreError>> + use<'_>>> {
        Box::pin(self.act(command))
    }

    /// The commands that are answered once done.
    async fn act(&mut self, command: Command) -> Result<Option<Payload>, CoreError> {
        let app = Arc::clone(&self.app);
        let core = &app.core;
        match command {
            Command::Open { conversation_id } => self.show(&[conversation_id]).await?,
            Command::Create {
                conversation_id,
                agent_ids,
                message,
                folder_id,
                keeps_nothing,
            } => {
                let (id, project) = (conversation_id.clone(), self.project()?);
                core.spoke_from(id.clone(), Some(self.who.browser.clone()));
                if message.driving {
                    core.driving(id.clone());
                }
                let request = self.said(message);
                if keeps_nothing {
                    let person = self.who.person.clone();
                    core.create_unkept_conversation(id, project, agent_ids, request, person)
                        .await?;
                } else {
                    core.create_conversation(id, project, agent_ids, request)
                        .await?;
                }
                if folder_id.is_some() {
                    core.move_conversation(conversation_id.clone(), folder_id)
                        .await?;
                }
                self.show_made(conversation_id).await?;
            }
            Command::Send {
                conversation_id,
                message,
            } => {
                core.spoke_from(conversation_id.clone(), Some(self.who.browser.clone()));
                if message.driving {
                    core.driving(conversation_id.clone());
                }
                core.send_typed(conversation_id, self.said(message)).await?;
            }
            Command::SplitRows {
                conversation_id,
                message_id,
            } => {
                let person = self.who.person.clone();
                let rows = core.split_rows(person, conversation_id, message_id).await?;
                return Ok(Some(Payload::SplitRows(rows)));
            }
            Command::LookAgain {
                conversation_id,
                message_id,
            } => {
                let person = self.who.person.clone();
                core.look_again(self.project()?, person, conversation_id, message_id)
                    .await?;
            }
            Command::AskOnce {
                conversation_id,
                agent_id,
                message,
            } => {
                let person = self.who.person.clone();
                core.ask_once(person, conversation_id, agent_id, self.said(message))
                    .await?;
            }
            Command::Usual { conversation_id } => {
                let person = self.who.person.clone();
                let usual = core.usual(conversation_id, person).await?;
                return Ok(Some(Payload::Usual(usual)));
            }
            Command::Topics { conversation_id } => {
                let topics = core.topics(conversation_id).await?;
                let topics = topics.into_iter().map(Topic::from).collect();
                return Ok(Some(Payload::Topics(topics)));
            }
            Command::AnswerServiceOffer {
                conversation_id,
                message_id,
                link,
            } => {
                let person = self.who.person.clone();
                core.answer_service_offer(conversation_id, message_id, person, link)
                    .await?;
            }
            Command::KeepHere {
                conversation_id,
                message_id,
            } => {
                let person = self.who.person.clone();
                core.keep_here(conversation_id, message_id, person).await?;
            }
            Command::Separate {
                conversation_id,
                message_id,
                new_conversation_id,
            } => {
                let to = new_conversation_id.clone();
                let person = self.who.person.clone();
                core.separate(conversation_id, message_id, to, person)
                    .await?;
                self.show_made(new_conversation_id).await?;
            }
            Command::Steer {
                conversation_id,
                agent_id,
                message,
            } => {
                core.spoke_from(conversation_id.clone(), Some(self.who.browser.clone()));
                core.steer(conversation_id, self.said(message), agent_id)
                    .await?;
            }
            Command::Reassign {
                conversation_id,
                message_id,
                agent_id,
            } => {
                core.reassign(conversation_id, message_id, agent_id).await?;
            }
            Command::RenameConversation {
                conversation_id,
                title,
            } => core.rename_conversation(conversation_id, &title).await?,
            Command::React {
                conversation_id,
                message_id,
                sign,
                say,
            } => {
                let person = self.who.person.clone();
                let say = say.map(|say| self.said(say));
                // A thumbs up is a yes only from who may answer what the bot asks.
                if sign == Some(Sign::Yes) && self.who.answers {
                    let (at, on) = (conversation_id.clone(), message_id.clone());
                    core.approve_by_sign(at, on, self.who.other_than_owner())
                        .await?;
                }
                core.react(conversation_id, message_id, person, sign, say)
                    .await?;
            }
            Command::StopAndSend {
                conversation_id,
                agent_id,
                message,
            } => {
                core.spoke_from(conversation_id.clone(), Some(self.who.browser.clone()));
                core.stop_and_send(conversation_id, self.said(message), agent_id)
                    .await?;
            }
            Command::TakeAside {
                conversation_id,
                message_id,
                new_conversation_id,
            } => {
                let to = new_conversation_id.clone();
                core.take_aside(conversation_id, message_id, to).await?;
                self.show_made(new_conversation_id).await?;
            }
            Command::BringBack {
                conversation_id,
                message_id,
            } => core.bring_back(conversation_id, message_id).await?,
            Command::LinkCard {
                conversation_id,
                message_id,
                url,
            } => {
                let card = core.link_card(conversation_id, message_id, url).await?;
                return Ok(Some(Payload::LinkCard(card)));
            }
            Command::SetLinkCards { on } => core.set_link_cards(on).await?,
            Command::RemoveConversation { conversation_id } => {
                core.remove_conversation(conversation_id, self.who.person.clone())
                    .await?;
            }
            Command::Mend {
                conversation_id,
                message_id,
                message,
            } => {
                core.spoke_from(conversation_id.clone(), Some(self.who.browser.clone()));
                core.mend(conversation_id, message_id, self.said(message))
                    .await?;
            }
            Command::ShowVersion {
                conversation_id,
                message_id,
                version,
            } => {
                let person = self.who.person.clone();
                core.show_version(conversation_id, message_id, version, person)
                    .await?;
            }
            Command::Erase {
                conversation_id,
                message_id,
                attachment_id,
            } => {
                let person = self.who.person.clone();
                core.erase(conversation_id, message_id, attachment_id, person)
                    .await?;
            }
            Command::ReportAnswer {
                conversation_id,
                message_id,
                reason,
                note,
                answer,
            } => {
                let out = &self.app.reports_out;
                let onward = out.on().then(|| Onward {
                    browser: self.who.browser.clone(),
                    answer,
                });
                core.report_answer(NewReport {
                    conversation_id,
                    message_id,
                    person: self.who.person.clone(),
                    reason,
                    note,
                    onward,
                })
                .await?;
                out.new.notify_one();
            }
            Command::ReportsOnward => {
                let on = self.app.reports_out.on();
                return Ok(Some(Payload::ReportsOnward(on)));
            }
            Command::AnswerReports => {
                let reports = core.answer_reports().await?;
                return Ok(Some(Payload::AnswerReports(reports)));
            }
            Command::CloseAnswerReport { id } => {
                let reports = core.close_answer_report(id).await?;
                return Ok(Some(Payload::AnswerReports(reports)));
            }
            Command::Leaving => {
                let leaving = core.leaving(self.who.person.clone()).await?;
                return Ok(Some(Payload::Leaving(leaving)));
            }
            Command::LeaveOld { months } => {
                let leaving = core.leave_old(self.who.person.clone(), months).await?;
                return Ok(Some(Payload::Leaving(leaving)));
            }
            Command::KeepOld { conversation_id } => {
                let person = self.who.person.clone();
                let leaving = core.keep_old(person, conversation_id).await?;
                return Ok(Some(Payload::Leaving(leaving)));
            }
            Command::Handoffs { since } => {
                return Ok(Some(Payload::Handoffs(
                    core.handoffs(since, Some(self.who.person.clone())).await?,
                )));
            }
            Command::StopAssembly => core.stop_assembling(),
            Command::Stop {
                conversation_id,
                agent_id,
            } => core.stop(conversation_id, agent_id).await?,
            Command::Resume {
                conversation_id,
                agent_id,
            } => core.resume(conversation_id, agent_id).await?,
            Command::WaitReset {
                conversation_id,
                agent_id,
            } => core.wait_reset(conversation_id, agent_id).await?,
            Command::Answer {
                approval_id,
                answer,
                text,
                way,
                why,
                together,
            } => {
                if let Some(to) = way {
                    core.choose_way(approval_id.clone(), to).await?;
                }
                if let Some(text) = text {
                    core.add_to_step(approval_id.clone(), &text).await?;
                }
                let by = self.who.other_than_owner();
                match why {
                    _ if together => core.answer_together(approval_id, answer, by).await?,
                    Some(why) if answer == Answer::Refuse => {
                        core.refuse_saying(approval_id, &why, by).await?;
                    }
                    _ => core.answer_by(approval_id, answer, by).await?,
                }
            }
            // Answered like the rest, after the part it asked for.
            Command::ListMore => self.tab.more(),
            Command::Watching {
                conversation_id,
                here,
            } => {
                self.tab.watching(conversation_id.clone());
                let (person, shown) = (&self.who.person, conversation_id.clone());
                core.watching(self.tab.id(), person, shown, here);
                // Who only reads asks for nothing.
                self.opening = conversation_id
                    .filter(|_| self.who.role > Role::Viewer)
                    .map(|id| core.open_ahead(id, self.who.person.clone()));
            }
            Command::Home => {
                let home = core.home(self.project()?, self.who.person.clone()).await?;
                return Ok(Some(Payload::Home(home)));
            }
            Command::AnswerSaid {
                approval_id,
                said,
                language,
            } => {
                let by = self.who.other_than_owner();
                let spoken = core.answer_said(approval_id, &said, language, by).await?;
                return Ok(Some(Payload::Said(spoken)));
            }
            Command::Listening { language } => {
                let listened = core.listening(self.who.person.clone(), language).await?;
                return Ok(Some(Payload::Listening(listened)));
            }
            Command::Answered => {
                return Ok(Some(Payload::Answered(
                    core.answered(Some(self.who.person.clone())).await?,
                )));
            }
            Command::Sources {
                conversation_id,
                message_id,
            } => {
                let person = self.who.person.clone();
                let sources = core.sources(conversation_id, message_id, person).await?;
                return Ok(Some(Payload::Sources(sources)));
            }
            Command::Search {
                text,
                project_id,
                filters,
            } => {
                let sight = Some(self.who.person.clone());
                return Ok(Some(Payload::Found(
                    core.search(&text, project_id, sight, filters).await?,
                )));
            }
            Command::Favourite {
                conversation_id,
                message_id,
                on,
            } => {
                let person = self.who.person.clone();
                core.favourite(conversation_id, message_id, person, on)
                    .await?;
            }
            Command::Queue {
                conversation_id,
                change,
            } => {
                let person = self.who.person.clone();
                core.change_queue(conversation_id, person, change).await?;
            }
            Command::Schedule {
                conversation_id,
                message,
                at,
            } => {
                core.schedule(conversation_id, self.said(message), at)
                    .await?
            }
            Command::Reschedule {
                conversation_id,
                message_id,
                text,
                at,
            } => {
                let person = self.who.person.clone();
                core.reschedule(conversation_id, person, message_id, text, at)
                    .await?;
            }
            Command::Unschedule {
                conversation_id,
                message_id,
            } => {
                let person = self.who.person.clone();
                core.unschedule(conversation_id, person, message_id).await?;
            }
            Command::SendOn {
                conversation_id,
                message_id,
                targets,
            } => {
                let targets = targets
                    .into_iter()
                    .map(|to| (to.conversation_id, to.message_id))
                    .collect();
                let person = self.who.person.clone();
                core.send_on(conversation_id, message_id, targets, person)
                    .await?;
            }
            Command::Usage { month, offset } => {
                let month = Month {
                    name: month,
                    offset_minutes: offset,
                };
                let mut usage = core.usage(month, self.who.spends()).await?;
                // A bot one does not use has no line.
                let unused = core.bot_limits(&self.who.person).await?.unused;
                usage.agents.retain(|one| !unused.contains(&one.agent_id));
                return Ok(Some(Payload::Usage(usage)));
            }
            Command::MyYear { offset } => {
                let year = core.my_year(self.who.person.clone(), offset).await?;
                return Ok(Some(Payload::MyYear(year)));
            }
            Command::Typing {
                conversation_id,
                text,
            } => {
                // Starting a tool takes a while, and nothing waits for it.
                let warming = Arc::clone(&app);
                let person = self.who.person.clone();
                app.spawn(async move {
                    if let Err(error) = warming.core.warm(conversation_id, &text, person).await {
                        explain(&error);
                    }
                });
            }
            Command::CreateAgent { agent_id, profile } => {
                let owner = Some(self.who.person.clone());
                core.create_agent(agent_id, self.typed(profile), owner)
                    .await?;
            }
            Command::UpdateAgent { agent_id, profile } => {
                core.update_agent(agent_id, self.typed(profile)).await?;
            }
            Command::RemoveAgent { agent_id } => {
                core.remove_agent(agent_id, self.who.person.clone()).await?;
            }
            Command::TeamCare(command) => return team_care::run(core, &self.who, command).await,
            Command::Help(command) => return help::run(core, &self.who, command).await,
            command @ (Command::BotFile { .. }
            | Command::DuplicateBot { .. }
            | Command::ReadBots { .. }
            | Command::AcceptBots { .. }) => return self.sharing(command).await,
            Command::SetDevice { look } => {
                let person = self.who.person.clone();
                core.device(person, self.who.browser.clone(), self.tab.id(), look);
            }
            Command::Arrange {
                kind,
                id,
                pinned,
                before,
            } => {
                let moved = Move {
                    kind,
                    id,
                    pinned,
                    before,
                };
                core.arrange(self.who.person.clone(), moved).await?;
            }
            Command::WhyNotice {
                conversation_id,
                message_id,
                language,
            } => {
                let person = self.who.person.clone();
                let why = core.why_notice(person, conversation_id, message_id, language);
                return Ok(Some(Payload::WhyNotice(why.await?)));
            }
            Command::QuietNotice {
                conversation_id,
                message_id,
                quiet,
            } => {
                let person = self.who.person.clone();
                core.quiet_notice(person, conversation_id, message_id, quiet)
                    .await?;
            }
            Command::Mute {
                kind,
                id,
                lasting,
                routines,
            } => {
                core.mute(self.who.person.clone(), kind, id, lasting, routines)
                    .await?;
            }
            Command::Shelve {
                agent_id,
                folder_id,
            } => {
                core.shelve(self.who.person.clone(), agent_id, folder_id)
                    .await?;
            }
            Command::StartMenu { keys } => {
                core.start_menu(self.who.person.clone(), keys).await?;
            }
            Command::SetBackground(choice) => {
                core.set_background(self.who.person.clone(), choice).await?;
            }
            Command::RemoveBackgroundPhoto => {
                core.remove_background_photo(self.who.person.clone())
                    .await?;
            }
            Command::UndoAdjustment { id } => {
                let changed = core.undo_adjustment(self.who.person.clone(), id).await?;
                return Ok(changed.map(Payload::ChangedSince));
            }
            Command::SetMe {
                name,
                calls_me,
                color,
                photo,
                drop_photo,
                hides_reading,
            } => {
                let photo = match photo {
                    Some(photo) => PhotoChange::New(sent_photo(&photo)?),
                    None if drop_photo => PhotoChange::Drop,
                    None => PhotoChange::Same,
                };
                let me = Me {
                    name,
                    calls_me,
                    color,
                    photo,
                    hides_reading,
                };
                core.set_me(self.who.person.clone(), me).await?;
            }
            Command::SetMode { advanced } => {
                core.set_advanced(self.who.person.clone(), advanced).await?;
            }
            Command::VoiceOwn => {
                let own = core.voice_own(self.who.person.clone()).await?;
                return Ok(Some(Payload::VoiceOwn(own)));
            }
            Command::SetVoiceOwn { own } => {
                core.set_voice_own(self.who.person.clone(), own).await?;
            }
            Command::Persona => {
                let persona = core.persona(self.who.person.clone()).await?;
                return Ok(Some(Payload::Persona(persona)));
            }
            Command::SetPersona { persona } => {
                core.set_persona(self.who.person.clone(), persona).await?;
            }
            Command::ReadyBots => return Ok(Some(Payload::ReadyBots(&READY_BOTS))),
            Command::AddBot { bot } => core.add_bot(self.who.person.clone(), bot).await?,
            Command::ReadyTeams => return Ok(Some(Payload::ReadyTeams(&READY_TEAMS))),
            Command::ReadyServices => return Ok(Some(Payload::ReadyServices(&READY_SERVICES))),
            Command::MakeTeam { team } => core.make_team(self.who.person.clone(), team).await?,
            Command::LinkTeam {
                conversation_id,
                linked,
                app,
            } => {
                let person = self.who.person.clone();
                core.link_team(person, conversation_id, linked, app).await?;
            }
            Command::StartAssistant {
                bot,
                conversation_id,
                message_id,
                greeting,
            } => {
                let new = NewAssistant {
                    bot,
                    conversation_id: conversation_id.clone(),
                    message_id,
                    project_id: self.project.clone(),
                    greeting,
                };
                core.start_assistant(self.who.person.clone(), new).await?;
                self.show(&[conversation_id]).await?;
            }
            Command::Prepare { step } => core.prepare(step).await?,
            Command::GetBrowser => core.get_browser(),
            Command::BotLater => {
                let owner = self.who.role == Role::Owner;
                core.bot_later(self.who.person.clone(), owner).await?;
            }
            Command::RemoveAttachment {
                conversation_id,
                id,
            } => {
                core.remove_attachment(conversation_id, id, self.who.person.clone())
                    .await?;
            }
            Command::Profile { agent_id } => {
                return Ok(Some(Payload::Profile(self.profile(&agent_id).await?)));
            }
            Command::Project { project_id } => {
                let chosen = self.switch(Some(&project_id)).await?;
                // Which one opens next is not for whoever only reads to decide.
                if self.who.role >= Role::Member {
                    core.use_project(chosen).await?;
                }
            }
            Command::Folders { path } => return self.folders(path).await,
            Command::AddProject { path } => {
                let id = core.open_project(&app.home.expand(&path)).await?;
                return Ok(Some(Payload::ProjectId(id)));
            }
            Command::EndLink => {
                app.access.end_link().map_err(|error| {
                    tracing::error!(%error, "could not make another link");
                    CoreError::Crypto
                })?;
                let person = self.who.person.clone();
                let entry = NewEntry {
                    place: record::place(&self.at),
                    ..NewEntry::of(person, EntryKind::CodeChanged)
                };
                app.core.note_entry(entry).await;
            }
            Command::PutGroup {
                project_id,
                id,
                name,
                agent_ids,
            } => {
                core.save_group(project_id, id, &name, agent_ids).await?;
            }
            Command::RemoveGroup { id } => core.remove_group(id).await?,
            Command::PutFolder {
                project_id,
                id,
                name,
            } => {
                core.save_folder(project_id, id, &name, self.who.person.clone())
                    .await?;
            }
            Command::RemoveFolder { id } => core.remove_folder(id).await?,
            Command::MoveConversation {
                conversation_id,
                folder_id,
            } => core.move_conversation(conversation_id, folder_id).await?,
            Command::Flows => return self.flows().await,
            Command::PutFlow {
                id,
                name,
                steps,
                on_fail,
            } => {
                let (project, by) = (self.project()?, self.who.person.clone());
                core.save_flow(project, id, &name, steps, on_fail, by)
                    .await?;
                return self.flows().await;
            }
            Command::AcceptFlow { id } => {
                core.accept_flow(id, self.who.person.clone()).await?;
                return self.flows().await;
            }
            Command::FlowVersions { id } => {
                self.flow_shown(&id).await?;
                let versions = core.flow_versions(id, self.who.person.clone()).await?;
                return Ok(Some(Payload::FlowVersions(versions)));
            }
            Command::RestoreFlow { id, number } => {
                self.flow_shown(&id).await?;
                let (project, by) = (self.project()?, self.who.person.clone());
                core.restore_flow(project, id, number, by).await?;
                return self.flows().await;
            }
            Command::FlowSources { flow_id } => {
                self.flow_shown(&flow_id).await?;
                let (person, sight) = (self.who.person.clone(), self.who.sight());
                let sources = core.flow_sources(flow_id, person, sight).await?;
                return Ok(Some(Payload::FlowSources(sources)));
            }
            Command::RunFlowItems {
                id,
                flow_id,
                source,
                at_once,
                first_alone,
            } => {
                self.flow_shown(&flow_id).await?;
                let (person, sight) = (self.who.person.clone(), self.who.sight());
                let pace = ListPace {
                    at_once,
                    first_alone,
                };
                core.run_flow_items(id, flow_id, source, pace, person, sight)
                    .await?;
            }
            Command::StopFlowItems { id } => {
                core.stop_flow_items(id, self.who.person.clone()).await?;
            }
            Command::GoFlowItems { id } => {
                core.go_flow_items(id, self.who.person.clone()).await?;
            }
            Command::MendStep { run_id, step, mend } => {
                core.mend_step(run_id, step, mend, self.who.person.clone())
                    .await?;
            }
            Command::RemoveFlow { id } => {
                core.remove_flow(id, self.who.person.clone()).await?;
                return self.flows().await;
            }
            Command::PauseFlow { id, paused } => {
                core.pause_flow(id, paused).await?;
                return self.flows().await;
            }
            Command::RunFlow {
                id,
                conversation_id,
                message,
            } => {
                core.run_flow(id, conversation_id.clone(), self.said(message))
                    .await?;
                self.show(&[conversation_id]).await?;
            }
            Command::StopFlow { run_id } => core.stop_flow(run_id).await?,
            Command::Items {
                kind,
                list,
                text,
                from,
                to,
                done,
                stage,
                agent_id,
                done_since,
                parts,
                page,
            } => {
                let filter = ItemFilter {
                    kind,
                    list,
                    text,
                    from,
                    to,
                    done,
                    stage,
                    agent_id,
                    done_since,
                    parts,
                    ..ItemFilter::default()
                };
                let items = core.items(self.who.sight(), filter, page).await?;
                return Ok(Some(Payload::Items(items)));
            }
            Command::SaveItem { item } => {
                let saved = core.save_item(self.who.person.clone(), item).await?;
                return Ok(Some(Payload::Item(Box::new(saved))));
            }
            Command::FinishItem { id, done, at } => {
                let person = self.who.person.clone();
                match at {
                    Some(time) => core.finish_dose(person, id, time, done).await?,
                    None => core.finish_item(person, id, done).await?,
                }
            }
            Command::Performance {
                period,
                conversation_id,
            } => {
                let (person, money) = (self.who.person.clone(), self.who.spends());
                let how = core
                    .performance(person, conversation_id, money, period)
                    .await?;
                return Ok(Some(Payload::Performance(Box::new(how))));
            }
            Command::Money { month } => {
                let money = core.money(self.who.sight(), &month).await?;
                return Ok(Some(Payload::Money(Box::new(money))));
            }
            Command::ItemLists => {
                let lists = core.item_lists(self.who.sight()).await?;
                return Ok(Some(Payload::ItemLists(lists)));
            }
            Command::ItemChanges { kind, list } => {
                let changes = core.item_changes(self.who.sight(), kind, list).await?;
                return Ok(Some(Payload::ItemChanges(changes)));
            }
            Command::ChangeList {
                list,
                to,
                everybody,
                remove,
            } => {
                let person = self.who.person.clone();
                core.change_list(person, list, to, everybody, remove)
                    .await?;
            }
            Command::MoveItem { id, stage, before } => {
                core.move_item(self.who.person.clone(), id, stage, before)
                    .await?;
            }
            Command::AnswerRow { id, text } => {
                let person = self.who.person.clone();
                core.answer_row(self.project()?, person, id, &text).await?;
            }
            Command::StartItem { id } => {
                core.start_item(self.project()?, self.who.person.clone(), id)
                    .await?;
            }
            Command::TaskTeam { id } => {
                let team = core.task_team(self.who.person.clone(), id).await?;
                return Ok(Some(Payload::TaskTeam(Box::new(team))));
            }
            Command::JoinTask { id, who, bot } => {
                core.join_task(self.who.person.clone(), id, who, bot)
                    .await?;
            }
            Command::LeaveTask { id, who } => {
                core.leave_task(self.who.person.clone(), id, who).await?;
            }
            Command::LeadTask { id, who } => {
                core.lead_task(self.who.person.clone(), id, who).await?;
            }
            Command::FinishPart { id, who, done } => {
                core.finish_part(self.who.person.clone(), id, who, done)
                    .await?;
            }
            Command::Deliver {
                id,
                text,
                documents,
            } => {
                let person = self.who.person.clone();
                core.deliver(person, id, &text, documents).await?;
            }
            Command::Judge {
                delivery,
                approved,
                why,
            } => {
                let person = self.who.person.clone();
                core.judge(person, delivery, approved, &why).await?;
            }
            Command::PeopleUse => {
                return Ok(Some(Payload::PeopleUse(core.people_use().await?)));
            }
            Command::SetPersonLimit { id, limit_usd } => {
                core.set_person_limit(id, limit_usd).await?;
                return Ok(Some(Payload::PeopleUse(core.people_use().await?)));
            }
            Command::RemoveItem { id } => core.remove_item(self.who.person.clone(), id).await?,
            Command::UndoItem { id } => core.undo_item(self.who.person.clone(), id).await?,
            Command::ItemHistory { id } => {
                let changes = core.item_history(self.who.sight(), id).await?;
                return Ok(Some(Payload::ItemHistory(changes)));
            }
            Command::RevealItemField { id, field } => {
                let value = core.reveal_item_field(self.who.sight(), id, &field).await?;
                return Ok(Some(Payload::Revealed(value.expose().to_owned())));
            }
            Command::Way { set } => {
                let until = core.change_way(self.who.person.clone(), set).await?;
                return Ok(Some(Payload::Way(until)));
            }
            Command::Quiet { set } => {
                let person = self.who.person.clone();
                if let Some(quiet) = set {
                    core.set_quiet(person.clone(), quiet).await?;
                }
                return Ok(Some(Payload::Quiet(core.quiet(person).await?)));
            }
            Command::Offering { set } => {
                let person = self.who.person.clone();
                let state = match set {
                    Some(OfferingSet { on, reach, topics }) => {
                        if let Some(topics) = topics {
                            core.set_offer_topics(person.clone(), topics).await?;
                        }
                        core.set_offering(person, self.project()?, on, reach)
                            .await?
                    }
                    None => core.offering(person).await?,
                };
                return Ok(Some(Payload::Offering(state)));
            }
            Command::AnswerOffer { id, yes } => {
                core.answer_offer(self.who.person.clone(), id, yes).await?;
            }
            command @ (Command::LivePages
            | Command::LivePage { .. }
            | Command::MadeBy { .. }
            | Command::TickPage { .. }
            | Command::KeepPage { .. }
            | Command::SharePage { .. }
            | Command::RestorePage { .. }
            | Command::RemovePage { .. }
            | Command::LinkPage { .. }
            | Command::UnlinkPage { .. }) => return self.pages(command).await,
            command @ (Command::FlowForm { .. }
            | Command::PutFlowForm { .. }
            | Command::SwitchFlowForm { .. }
            | Command::NewFlowFormLink { .. }) => return self.flow_form(command).await,
            Command::Routines => return self.routines().await,
            Command::RoutineCalendar(span) => return self.routine_calendar(span).await,
            Command::RoutineCalls { id } => {
                let calls = core.routine_calls(id).await?;
                return Ok(Some(Payload::RoutineCalls(calls)));
            }
            Command::RoutineFolders { change } => {
                core.arrange_folders(self.who.person.clone(), Listing::Routines, change)
                    .await?;
                return self.routines().await;
            }
            Command::AutomationFolders { change } => {
                core.arrange_folders(self.who.person.clone(), Listing::Automations, change)
                    .await?;
                return self.automations().await;
            }
            Command::PutRoutine { routine } => {
                let by = self.who.person.clone();
                core.save_routine(self.project()?, routine, by).await?;
                return self.routines().await;
            }
            Command::RemoveRoutine { id } => {
                core.remove_routine(id, self.who.person.clone()).await?;
                return self.routines().await;
            }
            Command::RunRoutine { id } => {
                core.run_routine(id, self.who.person.clone()).await?;
                return self.routines().await;
            }
            Command::AnswerRecipe { id, keep } => {
                core.answer_recipe(id, keep).await?;
                return self.routines().await;
            }
            Command::NewCallAddress { id } => return self.new_call_address(id).await,
            Command::Calendars => return self.calendars().await,
            Command::AddCalendar { calendar } => {
                core.add_calendar(self.who.person.clone(), calendar).await?;
                return self.calendars().await;
            }
            Command::RemoveCalendar { id } => {
                core.remove_calendar(self.who.person.clone(), id).await?;
                return self.calendars().await;
            }
            Command::RefreshCalendars => {
                core.refresh_calendars(self.who.person.clone()).await?;
                return self.calendars().await;
            }
            Command::PutEvent { event } => {
                core.put_event(self.who.person.clone(), event).await?;
            }
            Command::MailAccounts => return self.mail_accounts().await,
            Command::AddMailAccount { account } => {
                core.add_mail_account(self.who.person.clone(), account)
                    .await?;
                return self.mail_accounts().await;
            }
            Command::RemoveMailAccount { id } => {
                core.remove_mail_account(self.who.person.clone(), id)
                    .await?;
                return self.mail_accounts().await;
            }
            Command::RefreshMail => {
                core.refresh_mail(self.who.person.clone()).await?;
                return self.mail_accounts().await;
            }
            Command::MailList {
                account,
                sent,
                unread,
                folder,
                starred,
            } => {
                let person = self.who.person.clone();
                let list = if starred || folder.is_some() {
                    core.mail_in(person, account, folder, starred).await?
                } else {
                    core.mail_list(person, account, sent, unread).await?
                };
                return Ok(Some(Payload::Mail(list)));
            }
            Command::MailFolders { account } => {
                let folders = core.mail_folders(self.who.person.clone(), account).await?;
                return Ok(Some(Payload::MailFolders(folders)));
            }
            Command::StarMail { id, on } => {
                core.star_mail(self.who.person.clone(), &id, on).await?;
            }
            Command::MailRules => return self.mail_rules().await,
            Command::TryMailRule { rule } => {
                let count = core.try_mail_rule(self.who.person.clone(), rule).await?;
                return Ok(Some(Payload::MailRuleCount(count)));
            }
            Command::SaveMailRule { rule } => {
                core.add_mail_rule(self.who.person.clone(), rule).await?;
                return self.mail_rules().await;
            }
            Command::RemoveMailRule { id } => {
                core.remove_mail_rule(self.who.person.clone(), id).await?;
                return self.mail_rules().await;
            }
            Command::MailReplies { id } => {
                let replies = core.mail_replies(self.who.person.clone(), &id).await?;
                return Ok(Some(Payload::MailReplies(replies)));
            }
            Command::InviteToEvent { id, guests } => {
                core.invite_to_event(self.who.person.clone(), &id, &guests)
                    .await?;
            }
            Command::FreeBusyChoices => return self.free_busy_choices().await,
            Command::SetFreeBusy { person, on } => {
                core.set_free_busy(self.who.person.clone(), person, on)
                    .await?;
                return self.free_busy_choices().await;
            }
            Command::FreeBusy { person, day } => {
                let busy = core.free_busy(self.who.person.clone(), person, &day);
                return Ok(Some(Payload::Busy(busy.await?)));
            }
            Command::MailMessage { id } => {
                let message = core.mail_message(self.who.person.clone(), &id).await?;
                return Ok(Some(Payload::MailMessage(Box::new(message))));
            }
            Command::MailDrafts => return self.mail_drafts().await,
            Command::PutMailDraft { draft } => {
                let draft = core.put_mail_draft(self.who.person.clone(), draft).await?;
                return Ok(Some(Payload::MailDraft(Box::new(draft))));
            }
            Command::RemoveMailDraft { id } => {
                core.remove_mail_draft(self.who.person.clone(), id).await?;
                return self.mail_drafts().await;
            }
            Command::SendMailDraft {
                id,
                changed_at,
                chase_days,
            } => {
                core.send_mail_draft(self.who.person.clone(), id, changed_at, chase_days)
                    .await?;
                return self.mail_drafts().await;
            }
            Command::SortMail { ids, to } => {
                core.sort_mail(self.who.person.clone(), &ids, &to).await?;
            }
            Command::UndoMailSort => core.undo_mail_sort(self.who.person.clone()).await?,
            Command::UnsubscribeMail { id } => {
                core.unsubscribe_mail(self.who.person.clone(), &id).await?;
            }
            Command::UnsendMail { id } => {
                core.unsend_mail(self.who.person.clone(), id).await?;
                return self.mail_drafts().await;
            }
            Command::SaveMailIdentity {
                id,
                signature,
                other,
                use_other,
            } => {
                let person = self.who.person.clone();
                core.set_mail_identity(person, id, signature, other, use_other)
                    .await?;
                return self.mail_accounts().await;
            }
            Command::AttachMailFile { id, file_id } => {
                let (person, sight) = (self.who.person.clone(), self.who.sight());
                let draft = core.attach_file_to_mail(person, sight, id, file_id);
                return Ok(Some(Payload::MailDraft(Box::new(draft.await?))));
            }
            Command::RemoveMailDraftFile { id, seq } => {
                let draft = core.remove_mail_file(self.who.person.clone(), id, seq);
                return Ok(Some(Payload::MailDraft(Box::new(draft.await?))));
            }
            Command::KeepMailFile {
                id,
                part,
                folder_id,
            } => {
                let (person, sight) = (self.who.person.clone(), self.who.sight());
                core.keep_mail_file(person, sight, &id, &part, folder_id)
                    .await?;
            }
            Command::MailSeen => core.mail_seen(self.who.person.clone()).await?,
            Command::MailAwaited => return self.mail_awaited().await,
            Command::StopAwaitingMail {
                account_id,
                message_id,
            } => {
                core.stop_awaiting_mail(self.who.person.clone(), account_id, message_id)
                    .await?;
                return self.mail_awaited().await;
            }
            Command::Agenda { from, to } => {
                let agenda = core.agenda(self.who.sight(), &from, &to).await?;
                return Ok(Some(Payload::Agenda(Box::new(agenda))));
            }
            Command::NewCalendarFeed => {
                let secret = core.new_calendar_feed(self.who.person.clone()).await?;
                let address = self.app.access.address();
                let url = format!("{address}{}/{}.ics", http::FEED, secret.expose());
                return Ok(Some(Payload::CalendarAddress(url)));
            }
            Command::EndCalendarFeed => core.end_calendar_feed(self.who.person.clone()).await?,
            Command::Waits => return self.waits().await,
            Command::CancelWait { id } => {
                core.cancel_wait(self.who.person.clone(), id).await?;
                return self.waits().await;
            }
            Command::WhoWaits { agent_id, drop } => {
                let person = self.who.person.clone();
                let waiting = core.who_waits(person, agent_id, drop).await?;
                return Ok(Some(Payload::WhoWaits(waiting)));
            }
            Command::ReadyMessages { approval_id, texts } => {
                let texts = texts.into_iter().map(|one| (one.id, one.text)).collect();
                let person = self.who.person.clone();
                let waiting = core.ready_messages(person, approval_id, texts).await?;
                return Ok(Some(Payload::WhoWaits(waiting)));
            }
            Command::KeepRoutines { keep } => {
                core.keep_routines(self.who.person.clone(), keep).await?;
            }
            Command::Bin => return self.bin().await,
            Command::BinBack { id } => return self.restore_from_bin(id).await,
            Command::BinErase { id } => {
                core.erase_bin(self.who.person.clone(), Some(id)).await?;
                return self.bin().await;
            }
            Command::BinEmpty => {
                core.erase_bin(self.who.person.clone(), None).await?;
                return self.bin().await;
            }
            Command::Automations => return self.automations().await,
            Command::PutAutomation { automation } => {
                let by = self.who.person.clone();
                core.save_automation(self.project()?, automation, by)
                    .await?;
                return self.automations().await;
            }
            Command::SetAutomation { id, on } => {
                core.set_automation(self.who.person.clone(), id, on).await?;
                return self.automations().await;
            }
            Command::RemoveAutomation { id } => {
                core.remove_automation(self.who.person.clone(), id).await?;
                return self.automations().await;
            }
            Command::TestAutomation {
                automation,
                conversation_id,
            } => {
                let by = self.who.person.clone();
                let project = self.project()?;
                core.test_automation(project, by, automation, conversation_id.clone())
                    .await?;
                self.show(&[conversation_id]).await?;
            }
            Command::AutomationPast { automation } => {
                let past = core
                    .automation_past(self.who.person.clone(), automation)
                    .await?;
                return Ok(Some(Payload::AutomationPast(Box::new(past))));
            }
            Command::AutomationRuns { id } => {
                let runs = core.automation_runs(self.who.person.clone(), id).await?;
                return Ok(Some(Payload::AutomationRuns(runs)));
            }
            Command::UndoRun { id, run } => {
                let left = core.undo_run(self.who.person.clone(), id, run).await?;
                return Ok(Some(Payload::RunLeft(left)));
            }
            Command::MarkPlace {
                name,
                latitude,
                longitude,
            } => {
                let by = self.who.person.clone();
                core.mark_place(by, &name, latitude, longitude).await?;
                return self.automations().await;
            }
            Command::RemovePlace { id } => {
                core.remove_place(self.who.person.clone(), id).await?;
                return self.automations().await;
            }
            Command::ReportPosition {
                latitude,
                longitude,
                accuracy,
            } => {
                let by = self.who.person.clone();
                core.report_position(by, latitude, longitude, accuracy)
                    .await?;
            }
            Command::TakePhoneNotices { notices } => {
                let by = self.who.person.clone();
                core.take_phone_notices(by, notices).await?;
            }
            Command::PhoneNotices => {
                let kept = core.phone_notices(self.who.person.clone()).await?;
                return Ok(Some(Payload::PhoneNotices(kept)));
            }
            Command::Memory => {
                let memory = core.memory(self.project()?, self.who.sight()).await?;
                return Ok(Some(Payload::Memory(memory)));
            }
            Command::MemoryPage { id } => {
                let page = core.memory_page(self.project()?, id).await?;
                return Ok(Some(Payload::MemoryPage(page)));
            }
            Command::PutMemoryPage { page } => {
                let page = core
                    .save_memory_page(self.project()?, page, self.who.person.clone())
                    .await?;
                return Ok(Some(Payload::MemoryPage(page)));
            }
            Command::RemoveMemoryPage { id } => {
                core.remove_memory_page(self.project()?, id, self.who.person.clone())
                    .await?;
            }
            Command::MemoryVersions { id } => {
                let versions = core.memory_versions(self.project()?, id).await?;
                return Ok(Some(Payload::Versions(versions)));
            }
            Command::RestoreMemoryVersion { id, version } => {
                let project = self.project()?;
                let page = core.restore_memory_version(project, id, version).await?;
                return Ok(Some(Payload::MemoryPage(page)));
            }
            Command::SearchMemory { text } => {
                let found = core
                    .search_memory(self.project()?, &text, self.who.sight())
                    .await?;
                return Ok(Some(Payload::MemoryFound(found)));
            }
            Command::MemoryNotes { agent_id } => {
                let notes = core.memory_notes(agent_id, self.who.sight()).await?;
                return Ok(Some(Payload::Notes(notes)));
            }
            Command::RemoveMemoryNote { id } => {
                core.remove_memory_note(self.who.sight(), id, self.who.person.clone())
                    .await?;
            }
            Command::AnswerProposal {
                id,
                keep,
                text,
                everyone,
            } => {
                let answer = ProposalAnswer {
                    project_id: self.project()?,
                    id,
                    keep,
                    text,
                    everyone,
                };
                core.answer_proposal(self.who.sight(), answer).await?;
            }
            command @ (Command::PrivateConversations
            | Command::Facts { .. }
            | Command::CorrectFact { .. }
            | Command::DocumentFiles
            | Command::RestoreFact { .. }
            | Command::PinFact { .. }
            | Command::ConfirmFact { .. }
            | Command::FactHistory { .. }
            | Command::ImportMemory { .. }
            | Command::AnswerImports { .. }
            | Command::MemoryFindings
            | Command::AnswerFinding { .. }
            | Command::SetTidying { .. }
            | Command::KeepDocument { .. }) => return self.known(command).await,
            command @ (Command::Trust { .. }
            | Command::SetTrust { .. }
            | Command::Standing
            | Command::TakeBack { .. }
            | Command::RequestWaits
            | Command::SetRequestWaits { .. }
            | Command::AnswerCode { .. }
            | Command::PayAlone { .. }
            | Command::SetPayAlone { .. }
            | Command::AppTools { .. }
            | Command::Rules
            | Command::AddRule { .. }
            | Command::RemoveRule { .. }
            | Command::KeptServers
            | Command::KeepServer { .. }
            | Command::ForgetServer { .. }
            | Command::Deeds { .. }
            | Command::UndoDeed { .. }
            | Command::WriteFrom { .. }) => return self.trusting(command).await,
            Command::Skills => {
                let mut shown = core.skills(self.who.sight()).await?;
                let unused = core.bot_limits(&self.who.person).await?.unused;
                for skill in &mut shown.skills {
                    named::out_of_sight(&mut skill.agent_ids, &unused);
                }
                return Ok(Some(Payload::Skills(shown)));
            }
            Command::Skill { id } => return self.shown_skill(core.skill(id).await?).await,
            Command::PutSkill { skill, answers } => {
                let skill = core.save_skill(skill, answers).await?;
                return self.shown_skill(skill).await;
            }
            Command::RemoveSkill { id } => core.remove_skill(id).await?,
            Command::SkillVersions { id } => {
                let versions = core.skill_versions(id).await?;
                return Ok(Some(Payload::SkillVersions(versions)));
            }
            Command::RestoreSkillVersion { id, version } => {
                let skill = core.restore_skill_version(id, version).await?;
                return self.shown_skill(skill).await;
            }
            Command::RefuseSkillProposal { id } => core.refuse_skill_proposal(id).await?,
            Command::SkillFindings => {
                let findings = core.skill_findings(anarchy_core::now()).await?;
                return Ok(Some(Payload::SkillFindings(findings)));
            }
            Command::AnswerSkillFinding { id, answer } => {
                core.answer_skill_finding(id, answer).await?;
            }
            Command::AlarmDone {
                id,
                problem,
                alarms,
            } => {
                let answer = AlarmAnswer { problem, alarms };
                core.alarm_done(&self.who.browser, &id, answer)?;
            }
            Command::ShareLocation {
                approval_id,
                latitude,
                longitude,
            } => {
                let person = self.who.person.clone();
                core.share_location(approval_id, person, latitude, longitude)
                    .await?;
            }
            command @ (Command::People
            | Command::Invite { .. }
            | Command::InviteLink { .. }
            | Command::RemoveInvite { .. }
            | Command::AnswerJoin { .. }
            | Command::SetRole { .. }
            | Command::PutRole { .. }
            | Command::RemoveRole { .. }
            | Command::BotPeople { .. }
            | Command::SetBotPeople { .. }
            | Command::Shares
            | Command::SetShare { .. }
            | Command::RemovePerson { .. }
            | Command::Rename { .. }) => return self.people(command).await,
            Command::SignedInSites => {
                let sites = core.signed_in_sites(self.who.person.clone()).await?;
                return Ok(Some(Payload::SignedSites(sites)));
            }
            Command::LeaveSite { site } => {
                let person = self.who.person.clone();
                core.leave_sites(person.clone(), site).await?;
                let sites = core.signed_in_sites(person).await?;
                return Ok(Some(Payload::SignedSites(sites)));
            }
            Command::VisitedAddresses => {
                let visited = core.visited_addresses(self.who.person.clone()).await?;
                return Ok(Some(Payload::Visited(visited)));
            }
            Command::Uncover {
                conversation_id,
                message_id,
            } => {
                let person = self.who.person.clone();
                let values = core.uncover(person, conversation_id, message_id).await?;
                return Ok(Some(Payload::Uncovered(values)));
            }
            command @ (Command::BrowserProfiles
            | Command::PutBrowserProfile { .. }
            | Command::RemoveBrowserProfile { .. }) => return self.profiles(command).await,
            command @ (Command::KeptForPages
            | Command::PutSitePassword { .. }
            | Command::RemoveSitePassword { .. }
            | Command::ImportSitePasswords { .. }
            | Command::PutCertificate { .. }
            | Command::RemoveCertificate { .. }
            | Command::PutCard { .. }
            | Command::RemoveCard
            | Command::SetCardCeilings { .. }
            | Command::SetHiddenWord { .. }
            | Command::PutPersonalData { .. }
            | Command::WriteSignIn { .. }
            | Command::WritePayment { .. }) => return self.kept(command).await,
            Command::SkillFolder { path } => {
                let found = core.read_skill_folder(&app.home.expand(&path)).await?;
                return Ok(Some(Payload::SkillFolder(found)));
            }
            Command::SkillFolderFiles { path } => {
                let kept = core
                    .keep_skill_folder_files(&app.home.expand(&path))
                    .await?;
                return Ok(Some(Payload::SkillFiles(kept)));
            }
            Command::SkillExamples { skill_id } => {
                let examples = core.skill_examples(skill_id, self.who.sight()).await?;
                return Ok(Some(Payload::SkillExamples(examples)));
            }
            Command::KeepExample {
                id,
                skill_id,
                conversation_id,
                asked,
            } => {
                let person = self.who.person.clone();
                core.keep_skill_example(id, skill_id, conversation_id, &asked, person)
                    .await?;
            }
            Command::RemoveExample { id } => {
                core.remove_skill_example(id, self.who.sight()).await?;
            }
            Command::ProofCost { proposal_id } => {
                let cost = core.proof_cost(proposal_id, self.who.sight()).await?;
                return Ok(Some(Payload::ProofCost(cost)));
            }
            // Dealt with before: they answer in their own way.
            Command::Start { .. }
            | Command::Older { .. }
            | Command::Settings
            | Command::Tools { .. }
            | Command::InstallTool { .. }
            | Command::General(_)
            | Command::Files(_)
            | Command::Care(_)
            | Command::Inside(_)
            | Command::Ties(_)
            | Command::Machines(_)
            | Command::Group(_)
            | Command::Prepared(_)
            | Command::SetKey { .. }
            | Command::Connect { .. }
            | Command::Entry(_)
            | Command::PutAccount { .. }
            | Command::UseAccount { .. }
            | Command::MoveAccount { .. }
            | Command::RemoveAccount { .. }
            | Command::RemoveTool { .. }
            | Command::UpdateTool { .. }
            | Command::SetAccountChoices { .. }
            | Command::SetNewBot { .. }
            | Command::PutProvider { .. }
            | Command::RemoveProvider { .. }
            | Command::TestProvider { .. }
            | Command::LinkAi { .. }
            | Command::EnterAi { .. }
            | Command::AiModels { .. }
            | Command::AiBalance { .. }
            | Command::TestConnector { .. }
            | Command::TryTool { .. }
            | Command::SaveTool { .. }
            | Command::PutSecret { .. }
            | Command::RemoveSecret { .. }
            | Command::PutConnector { .. }
            | Command::RemoveConnector { .. }
            | Command::LinkService { .. }
            | Command::SetServiceLevels { .. }
            | Command::UnlinkService { .. }
            | Command::Register { .. }
            | Command::Unregister { .. }
            | Command::SetVaultBots { .. }
            | Command::SignIn { .. }
            | Command::AskAtTheComputer { .. }
            | Command::FinishSignIn { .. }
            | Command::SignOut { .. }
            | Command::BackUp
            | Command::StopInstalling
            | Command::EndSession { .. }
            | Command::EraseAccount
            | Command::Entries
            | Command::DisownEntry { .. }
            | Command::OwnData
            | Command::SetAudioDays { .. }
            | Command::Stay
            | Command::TakeOwnData
            | Command::WholeFile { .. }
            | Command::Assemble { .. }
            | Command::LearnFrom { .. }
            | Command::ProveSkill { .. }
            | Command::JoinSkills { .. }
            | Command::Explain { .. }
            | Command::SetLimit { .. }
            | Command::SetDayLimit { .. }
            | Command::SetKeptPercent { .. }
            | Command::SetLargestFile { .. }
            | Command::SetSpare { .. }
            | Command::SetOpening { .. }
            | Command::ShutDown
            | Command::SetDailyBackup { .. }
            | Command::Computer
            | Command::Upkeep
            | Command::SetAutostart { .. }
            | Command::SetAwake { .. }
            | Command::SetBotsFolder { .. }
            | Command::AccountLimits
            | Command::Call(_)
            | Command::Meeting(_)
            | Command::Noting(_)
            | Command::Voice
            | Command::VoiceInstall { .. }
            | Command::VoiceCancel
            | Command::VoiceRemove
            | Command::Subscribe { .. }
            | Command::EndVisit
            | Command::Unsubscribe
            | Command::SetNotices { .. }
            | Command::SetNoticeText { .. }
            | Command::SetRemindUnread { .. }
            | Command::TestNotices { .. }
            | Command::ConnectTelegram { .. }
            | Command::LinkTelegram { .. }
            | Command::NewTelegramCode
            | Command::DisconnectTelegram
            | Command::ConnectWhatsapp { .. }
            | Command::NewWhatsappCode
            | Command::RetryWhatsapp
            | Command::DisconnectWhatsapp
            | Command::AwaitChat { .. }
            | Command::PickChatNumber { .. }
            | Command::EndChatWait { .. }
            | Command::UntieChat { .. }
            | Command::Terminals
            | Command::OpenTerminal { .. }
            | Command::ResizeTerminal { .. }
            | Command::CloseTerminal { .. }
            | Command::SetTerminal { .. }
            | Command::Places
            | Command::Pair
            | Command::LinkExtension
            | Command::PreviewPorts
            | Command::OpenPreview { .. }
            | Command::ExportPlan
            | Command::Export { .. }
            | Command::Account(_) => {}
        }
        Ok(None)
    }

    /// What the tab wrote, from whoever it is.
    fn said(&self, written: Written) -> Request {
        let Written {
            id,
            text,
            quotes,
            uses,
            ..
        } = written;
        Request {
            id,
            text,
            quotes,
            uses,
            by: self.who.other_than_owner(),
        }
    }

    /// Asks the one rule about everything of somebody's the command names. What may not be seen
    /// is made to name nothing, so that it answers as what does not exist. `true` when it is a bot
    /// the person uses and may not change.
    async fn keep_to_sight(&self, command: &mut Command) -> Result<bool, CoreError> {
        let mut things = named::things(command);
        // A list emptied of what is in sight still has what is out of it to keep.
        if things.is_empty() {
            return Ok(false);
        }
        let asked: Vec<Named> = things.iter().flat_map(Thing::named).collect();
        let may = self.app.core.may(&self.who.person, asked).await?;
        let mut may = may.into_iter();
        for thing in &mut things {
            if let Thing::Bots(ids, list) = thing {
                let asked: Vec<_> = may.by_ref().take(ids.len()).collect();
                let mut asked = asked.into_iter();
                ids.retain(|_| asked.next().is_some_and(|may| may > May::Nothing));
                if let Some(list) = list.take() {
                    let person = self.who.person.clone();
                    ids.extend(self.app.core.bots_out_of_sight(list, person).await?);
                }
                continue;
            }
            match (may.next().unwrap_or(May::Nothing), thing) {
                (May::Nothing, Thing::Made(_)) => {
                    return Err(StoreError::NotFound("conversation").into());
                }
                (May::Nothing, thing) => thing.vanish(),
                (May::Use, Thing::ChangedBot(_)) => return Ok(true),
                _ => {}
            }
        }
        Ok(false)
    }

    /// Whether this changes of an agent what only the owner decides: what it may spend, and which
    /// folders of the machine are worked in.
    async fn beyond_member(&self, command: &Command) -> Result<bool, CoreError> {
        let (agent_id, profile) = match command {
            Command::CreateAgent { profile, .. } => (None, profile),
            Command::UpdateAgent { agent_id, profile } => (Some(agent_id), profile),
            _ => return Ok(false),
        };
        if self.who.role == Role::Owner {
            return Ok(false);
        }
        let saved = match agent_id {
            Some(agent_id) => Some(self.profile(agent_id).await?),
            None => None,
        };
        if profile.limit_usd != saved.as_ref().and_then(|saved| saved.limit_usd) {
            return Ok(true);
        }
        let unchanged = saved
            .as_ref()
            .is_some_and(|saved| saved.folder == profile.folder);
        let Some(folder) = profile.folder.as_ref().filter(|_| !unchanged) else {
            return Ok(false);
        };
        let projects = self.app.core.projects().await?;
        Ok(!projects
            .iter()
            .any(|one| self.app.home.shorten(&one.path) == *folder))
    }

    pub(crate) fn project(&self) -> Result<ProjectId, CoreError> {
        let project = self.project.clone();
        Ok(project.ok_or(StoreError::NotFound("project"))?)
    }

    /// Fails for a flow the person is not shown.
    pub(crate) async fn flow_shown(&self, id: &FlowId) -> Result<(), CoreError> {
        match self.flows().await? {
            Some(Payload::Flows(flows)) if flows.iter().any(|flow| flow.id == *id) => Ok(()),
            _ => Err(StoreError::NotFound("flow").into()),
        }
    }

    async fn bin(&self) -> Result<Option<Payload>, CoreError> {
        let entries = self.app.core.bin(self.who.person.clone()).await?;
        Ok(Some(Payload::Bin(entries)))
    }

    async fn restore_from_bin(&self, id: BinId) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let entries = core.bin(person.clone()).await?;
        let held = entries
            .iter()
            .find(|one| one.id == id || one.subject == id.as_str())
            .is_some_and(|one| !may_bring_back(self.who.role, one.kind));
        if held {
            return Err(CoreError::Invalid("your role cannot bring this back"));
        }
        let back = core.restore_from_bin(person, id).await?;
        Ok(Some(Payload::BroughtBack(back)))
    }

    async fn flows(&self) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let flows = core.flows_shown(self.project()?, &self.who.person).await?;
        Ok(Some(Payload::Flows(flows)))
    }

    async fn waits(&self) -> Result<Option<Payload>, CoreError> {
        let waits = self.app.core.waits(self.who.sight()).await?;
        Ok(Some(Payload::Waits(waits)))
    }

    async fn automations(&self) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let (watches, places) = match self.who.sight() {
            Some(person) => (
                core.watched(person.clone()).await?,
                core.places(person).await?,
            ),
            None => Default::default(),
        };
        let automations = AutomationsShown {
            listed: Listed {
                list: core.automations(self.who.sight()).await?,
                public: self.app.access.web_address().is_some(),
                folders: self.folders_of(Listing::Automations).await?,
            },
            watches,
            places,
        };
        Ok(Some(Payload::Automations(Box::new(automations))))
    }

    async fn calendars(&self) -> Result<Option<Payload>, CoreError> {
        let calendars = self.app.core.calendars(self.who.person.clone()).await?;
        Ok(Some(Payload::Calendars(calendars)))
    }

    async fn mail_accounts(&self) -> Result<Option<Payload>, CoreError> {
        let accounts = self.app.core.mail_accounts(self.who.person.clone()).await?;
        Ok(Some(Payload::MailAccounts(accounts)))
    }

    async fn mail_rules(&self) -> Result<Option<Payload>, CoreError> {
        let rules = self.app.core.mail_rules(self.who.person.clone()).await?;
        Ok(Some(Payload::MailRules(rules)))
    }

    async fn free_busy_choices(&self) -> Result<Option<Payload>, CoreError> {
        let choices = self.app.core.free_busy_choices(self.who.person.clone());
        Ok(Some(Payload::FreeBusyChoices(choices.await?)))
    }

    async fn mail_drafts(&self) -> Result<Option<Payload>, CoreError> {
        let drafts = self.app.core.mail_drafts(self.who.person.clone()).await?;
        Ok(Some(Payload::MailDrafts(drafts)))
    }

    async fn mail_awaited(&self) -> Result<Option<Payload>, CoreError> {
        let awaited = self.app.core.mail_awaited(self.who.person.clone()).await?;
        Ok(Some(Payload::MailAwaited(awaited)))
    }

    async fn routines(&self) -> Result<Option<Payload>, CoreError> {
        let mut list = self
            .app
            .core
            .routines(self.project()?, Some(self.who.person.clone()))
            .await?;
        // Who only looks is told nothing of what was learned.
        if self.who.role < Role::Member {
            list.iter_mut().for_each(|routine| routine.learned = None);
        }
        let routines = Listed {
            list,
            public: self.app.access.web_address().is_some(),
            folders: self.folders_of(Listing::Routines).await?,
        };
        Ok(Some(Payload::Routines(routines)))
    }

    async fn folders_of(&self, list: Listing) -> Result<Vec<ListFolder>, CoreError> {
        self.app
            .core
            .list_folders(self.who.person.clone(), list)
            .await
    }

    async fn routine_calendar(&self, span: Span) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let (project, person) = (self.project()?, self.who.person.clone());
        let agenda = core.routine_calendar(project, person, span, anarchy_core::now());
        Ok(Some(Payload::RoutineCalendar(Box::new(agenda.await?))))
    }

    async fn new_call_address(&self, id: RoutineId) -> Result<Option<Payload>, CoreError> {
        let secret = self
            .app
            .core
            .new_call_secret(id.clone(), self.who.person.clone())
            .await?;
        Ok(Some(Payload::CallAddress(CallAddress {
            url: format!("{}{}/{id}", self.app.access.address(), http::CALL),
            secret: secret.expose().to_owned(),
        })))
    }

    async fn switch(&mut self, project_id: Option<&ProjectId>) -> Result<ProjectId, CoreError> {
        let chosen = workspace::switch(&self.app, &self.tab, &self.who, project_id).await?;
        self.project = Some(chosen.clone());
        Ok(chosen)
    }

    /// A profile as the core takes it: the person writes their home as `~`.
    fn typed(&self, mut profile: Profile) -> Profile {
        profile.folder = profile.folder.map(|folder| self.app.home.expand(&folder));
        profile
    }

    async fn profile(&self, agent_id: &AgentId) -> Result<Profile, CoreError> {
        let agents = self.app.core.agents().await?;
        let agent = agents
            .into_iter()
            .find(|agent| agent.id == *agent_id && !agent.removed)
            .ok_or(StoreError::NotFound("agent"))?;
        let mut profile = agent.profile;
        profile.folder = profile.folder.map(|folder| self.app.home.shorten(&folder));
        Ok(profile)
    }

    async fn folders(&self, path: String) -> Result<Option<Payload>, CoreError> {
        let projects = self.app.core.projects().await?;
        let app = Arc::clone(&self.app);
        let listed =
            tokio::task::spawn_blocking(move || folders::list(&app.home, &path, &projects)).await;
        let folders = listed.ok().flatten();
        let folders = folders.ok_or(CoreError::Folder)?;
        Ok(Some(Payload::Folders(folders)))
    }

    /// Answers with the settings once `change` is done, without keeping the tab waiting.
    pub(crate) fn settings_later(
        &self,
        request: u64,
        ask_again: bool,
        change: impl Future<Output = Result<(), CoreError>> + Send + 'static,
    ) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        let who = self.who.clone();
        let here = self.at.here;
        self.app.spawn(async move {
            let settings = match change.await {
                Ok(()) => settings::read(&app, &who, here, ask_again).await,
                Err(error) => Err(error),
            };
            sender.send(reply(
                request,
                settings.map(|it| Some(Payload::Settings(Box::new(it)))),
            ));
        });
    }

    /// Answers when what takes a while is done, and the tab goes on meanwhile.
    pub(crate) fn later<F>(&self, request: u64, work: impl FnOnce(Arc<App>, Who) -> F)
    where
        F: Future<Output = Result<Payload, CoreError>> + Send + 'static,
    {
        let done = work(Arc::clone(&self.app), self.who.clone());
        let sender = self.tab.sender();
        self.app.spawn(async move {
            sender.send(reply(request, done.await.map(Some)));
        });
    }

    /// Seeing what runs takes a while.
    fn general_later(&self, request: u64, command: GeneralCommand) {
        self.later(request, |app, who| async move {
            let done = general::change(&app, &who, command).await;
            done.map(Payload::General)
        });
    }

    /// Reading a long sheet may take a while, and the tab goes on meanwhile.
    fn files_app(&self, request: u64, command: FilesCommand) {
        let (app, who) = (Arc::clone(&self.app), self.who.clone());
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let outside = app.access.web_address();
            let done = shelf::run(&app.core, &who, command, outside).await;
            sender.send(reply(request, done.map(Option::<Payload>::from)));
        });
    }

    /// Reading it may take a while, and the tab goes on meanwhile.
    fn whole_file(&self, request: u64, conversation_id: ConversationId, path: String) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let lines = app.core.whole_file(conversation_id, &path).await;
            sender.send(reply(
                request,
                lines.map(|lines| Some(Payload::Lines(lines))),
            ));
        });
    }

    /// As a service of models, one read by its key may take a while to answer.
    fn test_connector(
        &self,
        request: u64,
        id: Option<ConnectorId>,
        address: String,
        key: Option<Secret>,
        by_key: ByKey,
    ) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let tried = app.core.test_connector(id, &address, key, by_key).await;
            let tried = tried.map(|tried| {
                let read = |(name, problem)| TriedRead { name, problem };
                Some(Payload::Tried(tried.into_iter().map(read).collect()))
            });
            sender.send(reply(request, tried));
        });
    }

    /// What is asked of a service of models known by itself, which takes a while.
    fn ai_later<F>(
        &self,
        request: u64,
        id: ProviderId,
        ask: impl FnOnce(Arc<App>, &'static ReadyAi, ProviderId) -> F,
    ) where
        F: Future<Output = Result<AiReport, CoreError>> + Send + 'static,
    {
        let Some(service) = ready_ai(id.as_str()) else {
            let unknown = Err(CoreError::Invalid("no such service"));
            return self.tab.send(reply(request, unknown));
        };
        let asked = ask(Arc::clone(&self.app), service, id);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            sender.send(reply(
                request,
                asked.await.map(|report| Some(Payload::Ai(report))),
            ));
        });
    }

    /// A service may take a while to answer, and the tab goes on meanwhile.
    fn test_provider(
        &self,
        request: u64,
        id: Option<ProviderId>,
        address: String,
        key: Option<Secret>,
    ) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let tried = app.core.test_provider(id, &address, key).await;
            sender.send(reply(
                request,
                tried.map(|tried| Some(Payload::Service(tried.into()))),
            ));
        });
    }

    /// The tools are asked, and the tab goes on meanwhile.
    fn account_limits(&self, request: u64) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let limits = app.core.account_limits().await;
            sender.send(reply(
                request,
                limits.map(|limits| Some(Payload::AccountLimits(limits))),
            ));
        });
    }

    /// The voice program may take a while to start or to remove, and the tab goes on.
    fn voice(&self, request: u64, command: Command) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let core = &app.core;
            let status = match command {
                Command::VoiceInstall { english } => core.voice_install(english).await,
                Command::VoiceCancel => core.voice_cancel().await,
                Command::VoiceRemove => core.voice_remove().await,
                _ => core.voice_status().await,
            };
            sender.send(reply(
                request,
                status.map(|status| Some(Payload::Voice(status))),
            ));
        });
    }

    /// The other tools may take a while to answer, and the tab goes on.
    fn tools(&self, request: u64, command: Command) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let payload = tools::answer(&app.core, command).await;
            sender.send(reply(request, payload.map(Some)));
        });
    }

    fn assemble(&self, request: u64, goal: String, engine: Engine, model: String) {
        let app = Arc::clone(&self.app);
        let sender = self.tab.sender();
        self.app.spawn(async move {
            let proposed = app.core.assemble(&goal, engine, &model).await;
            sender.send(reply(
                request,
                proposed.map(|team| Some(Payload::Proposals(team))),
            ));
        });
    }

    /// Asks the service far away, so the tab goes on meanwhile.
    fn link_service(&self, request: u64, service: String, house: bool) {
        let (app, sender) = (Arc::clone(&self.app), self.tab.sender());
        let (who, origin) = (self.who.clone(), self.at.origin.clone());
        self.app.spawn(async move {
            let linked = app
                .core
                .link_service(&service, changer(&who), house, who.browser.clone(), &origin)
                .await;
            let next = linked.map(|linked| Some(Payload::Linked(oauth::linked(linked))));
            sender.send(reply(request, next));
        });
    }

    /// Asks servers far away, so the tab goes on meanwhile.
    fn sign_in(&self, request: u64, id: ConnectorId, client: Option<ClientTyped>) {
        let (app, sender) = (Arc::clone(&self.app), self.tab.sender());
        let (browser, origin) = (self.who.browser.clone(), self.at.origin.clone());
        self.app.spawn(async move {
            let next = oauth::begin(&app, id, browser, &origin, client).await;
            sender.send(reply(request, next.map(|next| Some(Payload::SignIn(next)))));
        });
    }

    /// Anyone of the house sends away whoever is helping, and they may leave by it too.
    fn end_visit(&self, request: u64) {
        let ended = self.app.visits.end_all().map_err(|error| {
            tracing::error!(%error, "could not end the visits");
            CoreError::Invalid("could not end the help")
        });
        self.tab.send(reply(request, ended.map(|()| None)));
    }

    /// Each ends their own sessions, and the owner anyone's.
    async fn end_session(&self, request: u64, id: BrowserId) {
        let of = (self.who.role != Role::Owner).then(|| self.who.person.clone());
        let theirs = of.is_some();
        match self.app.core.remove_browser(id.clone(), of).await {
            Ok(false) if theirs => {
                return self.tab.send(refused(request, Reason::Role, NOT_YOURS));
            }
            Ok(_) => {}
            Err(error) => return self.tab.send(reply(request, Err(error))),
        }
        self.cut_off(&id);
        let settings = settings::read(&self.app, &self.who, self.at.here, false).await;
        let done = settings.map(|it| Some(Payload::Settings(Box::new(it))));
        let ended_itself = done.is_ok() && id == self.who.browser;
        self.tab.send(reply(request, done));
        // Its own tab goes only after it has the answer.
        if ended_itself {
            self.tab.close(Some(close_code::POLICY));
        }
    }

    /// Ends all that a browser has open, but this tab, which is left to say goodbye by itself.
    pub(crate) fn cut_off(&self, id: &BrowserId) {
        self.app.hub.cut(id, &self.tab);
        self.app.terminals.end_browser(id);
        self.app.viewers.end_browser(id);
        self.app.preview.end_browser(id);
    }

    /// A tab open for days keeps its browser from ending for lack of use.
    async fn note_use(&mut self) {
        if self.seen.elapsed() < SEEN_EVERY {
            return;
        }
        self.seen = Instant::now();
        if let Err(error) = self.app.core.see_browser(self.who.browser.clone()).await {
            explain(&error);
        }
    }

    /// Shows a conversation that was just asked for: a message that had already arrived makes
    /// none.
    async fn show_made(&self, id: ConversationId) -> Result<(), CoreError> {
        match self.show(&[id]).await {
            Err(error) if is_missing(&error) => Ok(()),
            shown => shown,
        }
    }

    async fn show(&self, conversation_ids: &[ConversationId]) -> Result<(), CoreError> {
        loop {
            let moment = self.tab.hold(conversation_ids);
            let mut follow = Vec::with_capacity(conversation_ids.len());
            let mut frames = Vec::with_capacity(conversation_ids.len());
            let mut failed = Ok(());
            for id in conversation_ids {
                let opened = match self.app.core.reach(&self.who.person, id).await {
                    Ok(()) => tokio::try_join!(
                        self.app.core.open(id.clone(), PAGE),
                        self.app.core.long_view(id.clone(), self.who.person.clone()),
                    ),
                    Err(error) => Err(error),
                };
                match opened {
                    Ok((open, beside)) => {
                        follow.push(id.clone());
                        frames.push(match self.who.role {
                            Role::Guest => snapshot(&moment, said_only(open), LongView::default()),
                            _ => snapshot(&moment, of_theirs(open, &self.who.person), beside),
                        });
                    }
                    // Anything else matters more than a conversation that is not there.
                    Err(error) => {
                        // Deleted while the tab was away: it may still be showing it.
                        if matches!(error, CoreError::Store(StoreError::Removed)) {
                            let change = Change::Removed {
                                conversation_id: id.clone(),
                            };
                            frames.push(frame(&Stamped {
                                seq: moment.seq,
                                change: &change,
                            }));
                        }
                        if failed.is_ok() || !is_missing(&error) {
                            failed = Err(error);
                        }
                    }
                }
            }
            if self.tab.release(moment.seq, &follow, &frames) {
                return failed;
            }
        }
    }

    /// Answers with the page before a message, followed by what changed while it was read.
    async fn older(
        &self,
        request: u64,
        conversation_id: ConversationId,
        before: MessageId,
        until: Option<MessageId>,
    ) {
        loop {
            let moment = self.tab.hold(std::slice::from_ref(&conversation_id));
            let page = self
                .app
                .core
                .older(conversation_id.clone(), before.clone(), until.clone(), PAGE)
                .await;
            let frame = match page {
                Ok(mut page) => {
                    moment.settle(&mut page.messages);
                    if self.who.role == Role::Guest {
                        bare(&mut page.messages);
                    }
                    let older = Older {
                        messages: page.messages,
                        has_older: page.has_older,
                    };
                    reply(request, Ok(Some(Payload::Older(older))))
                }
                Err(error) => reply(request, Err(error)),
            };
            if self.tab.release(moment.seq, &[], &[frame]) {
                return;
            }
        }
    }
}

/// A conversation as a guest reads it: what was said and the meetings, without what was done on
/// the machine or kept with it.
fn said_only(mut open: OpenConversation) -> OpenConversation {
    bare(&mut open.latest.messages);
    open.attachments.clear();
    open.changes = None;
    open.calls.clear();
    open
}

/// A conversation as a person reads it: with no recording but theirs.
fn of_theirs(mut open: OpenConversation, person: &PersonId) -> OpenConversation {
    open.attachments.retain(|file| file.theirs(person));
    open
}

fn bare(messages: &mut [Message]) {
    for message in messages {
        message.steps.clear();
        message.approval = None;
        message.sourced = false;
        message.adjustments.clear();
    }
}

fn snapshot(moment: &Moment, open: OpenConversation, beside: LongView) -> Utf8Bytes {
    let OpenConversation {
        conversation,
        mut latest,
        activities,
        waiting,
        attachments,
        changes,
        calls,
        meetings,
    } = open;
    moment.settle(&mut latest.messages);
    let change = Change::Conversation {
        conversation: Box::new(Conversation {
            id: conversation.id,
            title: conversation.title,
            agent_ids: conversation.agent_ids,
            messages: latest.messages,
            has_older: latest.has_older,
            activities: activities.into_iter().map(Doing::from).collect(),
            attachments,
            changes,
            calls,
            meetings,
            recap: beside.recap.map(|recap| Recap {
                text: recap.text,
                at: recap.at,
                after: recap.after,
            }),
            offer: beside.offer,
            from: beside.from.map(|(id, title)| CameFrom { id, title }),
            trips: beside.trips,
            model_changes: beside.model_changes,
            pins: beside.pins,
            service_offers: beside.service_offers,
            owned: beside.owned,
            waiting,
            favourites: beside.favourites,
            scheduled: beside.scheduled,
            apart: beside.apart,
            group: beside.group,
            missed: beside.missed,
        }),
    };
    frame(&Stamped {
        seq: moment.seq,
        change: &change,
    })
}

pub(crate) fn reply(request: u64, done: Result<Option<Payload>, CoreError>) -> Utf8Bytes {
    let (refusal, payload) = match done {
        Ok(payload) => (None, payload),
        Err(error) => (Some(refusal(&error)), None),
    };
    frame(&Notice::Reply {
        request,
        refusal,
        payload: payload.map(Box::new),
    })
}

/// A refusal the server decided on its own, with words for the log.
pub(crate) fn refused(request: u64, reason: Reason, why: &str) -> Utf8Bytes {
    frame(&Notice::Reply {
        request,
        refusal: Some(Refusal {
            error: why.to_owned(),
            reason,
            code: matches!(reason, Reason::Server)
                .then(|| errors::note(errors::REFUSED, why.to_owned())),
        }),
        payload: None,
    })
}

/// Which accounts of services `who` may change.
fn changer(who: &Who) -> Changer<'_> {
    Changer {
        person: &who.person,
        runs_house: who.role >= Role::Admin,
    }
}

fn is_missing(error: &CoreError) -> bool {
    matches!(
        error,
        CoreError::Store(StoreError::NotFound(_) | StoreError::Removed)
    )
}

/// Why a command was refused: a kind the screen has words for, and a text for the log.
fn refusal(error: &CoreError) -> Refusal {
    let reason = match error {
        CoreError::Store(StoreError::NotFound(_) | StoreError::Removed) => Reason::Missing,
        CoreError::Store(StoreError::Taken) => Reason::Taken,
        CoreError::Folder => Reason::Folder,
        CoreError::NotInstalled => Reason::NotInstalled,
        CoreError::NotSignedIn => Reason::NotSignedIn,
        CoreError::OverLimit => Reason::Limit,
        CoreError::Offline => Reason::Offline,
        CoreError::Invalid(_) | CoreError::Store(StoreError::Refused(_)) => Reason::Invalid,
        CoreError::Busy => Reason::Busy,
        CoreError::Paused => Reason::Paused,
        CoreError::NotCopied => Reason::NotCopied,
        CoreError::Store(StoreError::Changed) => Reason::Changed,
        CoreError::Store(StoreError::NoRoom(_)) => Reason::NoRoom,
        CoreError::Store(StoreError::Masked) => Reason::Masked,
        _ => Reason::Server,
    };
    let (error, code) = explain(error);
    Refusal {
        error,
        reason,
        code,
    }
}

/// What the person can correct is told as it is. The rest is recorded under a code.
fn explain(error: &CoreError) -> (String, Option<String>) {
    match error {
        CoreError::Invalid(_)
        | CoreError::Folder
        | CoreError::NotInstalled
        | CoreError::NotSignedIn
        | CoreError::OverLimit
        | CoreError::Offline
        | CoreError::Busy
        | CoreError::Paused
        | CoreError::NotCopied
        | CoreError::Store(
            StoreError::NotFound(_)
            | StoreError::Removed
            | StoreError::Taken
            | StoreError::Changed
            | StoreError::NoRoom(_)
            | StoreError::Masked
            | StoreError::Refused(_),
        ) => (error.to_string(), None),
        _ => {
            let code = errors::note(errors::number(error), errors::cause(error));
            ("the server could not do this".to_owned(), Some(code))
        }
    }
}
