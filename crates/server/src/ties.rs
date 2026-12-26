//! The commands about ties with other systems: a bot at a site, groups of Telegram, another system
//! told of what ends, a folder of notes, an AI of this machine and why an app did not connect.

use std::sync::Arc;

use anarchy_core::{CoreError, DeskPlan, LocalAi, NotesFolder, Secret, TellOf, Telling, WhyNot};
use anarchy_store::{AgentId, ConnectorId, ItemId, SiteLine, TelegramGroup, TellCall, Visiting};
use serde::{Deserialize, Serialize};

use crate::{session::Session, site_window::WINDOWS, wire::Payload};

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum TiesCommand {
    /// The bot at a site. The answer is [`Ties::Desk`], as for the change.
    SiteDesk {
        agent_id: AgentId,
    },
    PutSiteDesk {
        agent_id: AgentId,
        live: bool,
        site: String,
        document: Option<ItemId>,
        daily_usd: f64,
    },
    SiteVisitors {
        agent_id: AgentId,
    },
    SiteVisit {
        agent_id: AgentId,
        visit: String,
    },
    AnswerVisitor {
        agent_id: AgentId,
        visit: String,
        text: String,
    },
    TelegramGroups,
    AllowTelegramGroup {
        chat: String,
        allowed: bool,
    },
    Tell,
    PutTell {
        /// Absent or empty: the one kept stays.
        link: Option<Secret>,
        routines: bool,
        flows: bool,
        requests: bool,
        #[serde(default)]
        new_key: bool,
    },
    RemoveTell,
    SendTellAgain {
        id: String,
    },
    LocalAi,
    DismissLocalAi {
        address: String,
    },
    WhyNotConnected {
        id: ConnectorId,
        /// What was typed of one that nothing answered, and so was not kept.
        address: Option<String>,
    },
    NotesFolder,
    SetNotesFolder {
        folder: Option<String>,
    },
}

#[derive(Debug, Serialize)]
pub(crate) struct DeskView {
    live: bool,
    site: String,
    document: Option<String>,
    #[serde(rename = "dailyUsd")]
    daily_usd: f64,
}

#[derive(Debug, Serialize)]
pub(crate) struct ShownDesk {
    desk: Option<DeskView>,
    /// The window of the desk, to be put in the site. Absent until the server is reached from the
    /// web.
    window: Option<String>,
    /// Whether the engine of the bot lets it face strangers.
    able: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TellingView {
    host: String,
    routines: bool,
    flows: bool,
    requests: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct ShownTell {
    telling: Option<TellingView>,
    calls: Vec<TellCall>,
    /// The key that signs the calls, shown this once.
    key: Option<String>,
}

/// What this answers with.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Ties {
    Desk(ShownDesk),
    Visitors(Vec<Visiting>),
    Visit(Vec<SiteLine>),
    TelegramGroups(Vec<TelegramGroup>),
    Tell(ShownTell),
    LocalAi(Vec<LocalAi>),
    WhyNot(WhyNot),
    NotesFolder(NotesFolder),
}

impl Session {
    async fn shown_desk(&self, agent: AgentId) -> Result<Ties, CoreError> {
        let (desk, able) = self.app.core.desk(agent).await?;
        let outside = self.app.access.web_address();
        let window = desk
            .as_ref()
            .zip(outside)
            .map(|(desk, outside)| format!("{outside}{WINDOWS}/{}", desk.token));
        let desk = desk.map(|desk| DeskView {
            live: desk.live,
            site: desk.site,
            document: desk.document,
            daily_usd: desk.daily_usd,
        });
        Ok(Ties::Desk(ShownDesk { desk, window, able }))
    }

    async fn shown_tell(&self, key: Option<Secret>) -> Result<Ties, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let telling = core.telling(person.clone()).await?;
        Ok(Ties::Tell(ShownTell {
            telling: telling.map(|Telling { host, of }| TellingView {
                host,
                routines: of.routines,
                flows: of.flows,
                requests: of.requests,
            }),
            calls: core.tell_calls(person).await?,
            key: key.map(|key| key.expose().to_owned()),
        }))
    }

    pub(crate) async fn ties(
        &mut self,
        command: TiesCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let done = match command {
            TiesCommand::SiteDesk { agent_id } => self.shown_desk(agent_id).await?,
            TiesCommand::PutSiteDesk {
                agent_id,
                live,
                site,
                document,
                daily_usd,
            } => {
                let plan = DeskPlan {
                    live,
                    site,
                    document,
                    daily_usd,
                };
                core.put_desk(person, agent_id.clone(), plan).await?;
                self.shown_desk(agent_id).await?
            }
            TiesCommand::SiteVisitors { agent_id } => {
                Ties::Visitors(core.visitors(agent_id).await?)
            }
            TiesCommand::SiteVisit { agent_id, visit } => {
                Ties::Visit(core.visit_talk(agent_id, visit).await?)
            }
            TiesCommand::AnswerVisitor {
                agent_id,
                visit,
                text,
            } => {
                core.answer_visitor(agent_id.clone(), visit.clone(), &text)
                    .await?;
                Ties::Visit(core.visit_talk(agent_id, visit).await?)
            }
            TiesCommand::TelegramGroups => {
                Ties::TelegramGroups(core.telegram_groups(person).await?)
            }
            TiesCommand::AllowTelegramGroup { chat, allowed } => {
                core.allow_group(person.clone(), chat, allowed).await?;
                Ties::TelegramGroups(core.telegram_groups(person).await?)
            }
            TiesCommand::Tell => self.shown_tell(None).await?,
            TiesCommand::PutTell {
                link,
                routines,
                flows,
                requests,
                new_key,
            } => {
                let of = TellOf {
                    routines,
                    flows,
                    requests,
                };
                let key = core.put_telling(person, link, of, new_key).await?;
                self.shown_tell(key).await?
            }
            TiesCommand::RemoveTell => {
                core.remove_telling(person).await?;
                self.shown_tell(None).await?
            }
            TiesCommand::SendTellAgain { id } => {
                core.tell_again(person, id).await?;
                self.shown_tell(None).await?
            }
            TiesCommand::LocalAi => Ties::LocalAi(core.local_ai().await?),
            TiesCommand::DismissLocalAi { address } => {
                core.dismiss_local_ai(address).await?;
                Ties::LocalAi(core.local_ai().await?)
            }
            TiesCommand::WhyNotConnected { id, address } => {
                Ties::WhyNot(core.why_not_connected(person, id, address).await?)
            }
            TiesCommand::NotesFolder => Ties::NotesFolder(core.notes_folder(person).await?),
            TiesCommand::SetNotesFolder { folder } => {
                core.set_notes_folder(person.clone(), folder).await?;
                Ties::NotesFolder(core.notes_folder(person).await?)
            }
        };
        Ok(Some(Payload::Ties(done)))
    }
}
