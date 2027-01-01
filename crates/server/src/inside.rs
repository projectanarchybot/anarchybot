//! The commands about what is inside a conversation: what one message may ask for, its room, the
//! pinned messages, a question apart, what a person chose of its bot and the tables of a bot.

use std::{collections::BTreeMap, sync::Arc};

use anarchy_core::{Aside, CoreError, Offered};
use anarchy_store::{
    About, AgentId, BotRow, BotTable, BotTableId, Column, ConversationId, Engine, Language,
    MessageId, NoticeChoice, Pin, Room, RowChange, Summary, VoteId, VoteRules, VoteTally,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{session::Session, wire::Payload};

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum InsideCommand {
    /// The skills and apps a message to these bots may ask for.
    Offered {
        agent_ids: Vec<AgentId>,
    },
    Room {
        conversation_id: ConversationId,
    },
    SummarizeNow {
        conversation_id: ConversationId,
    },
    Pins {
        conversation_id: ConversationId,
    },
    /// A vote of a conversation, as who asks sees it.
    Vote {
        conversation_id: ConversationId,
        vote_id: VoteId,
    },
    /// Opens a vote as a message of the person.
    PutVote {
        conversation_id: ConversationId,
        message_id: MessageId,
        id: VoteId,
        question: String,
        options: Vec<String>,
        several: bool,
        secret: bool,
        ends_at: i64,
    },
    CastVote {
        conversation_id: ConversationId,
        vote_id: VoteId,
        choices: Vec<u32>,
    },
    /// How the page ended under an answer, when the browser was the asker's.
    PagePicture {
        conversation_id: ConversationId,
        message_id: MessageId,
    },
    /// What stands for the older part of a long conversation.
    ConversationSummary {
        conversation_id: ConversationId,
    },
    PutConversationSummary {
        conversation_id: ConversationId,
        text: String,
    },
    SubjectNotes {
        conversation_id: ConversationId,
    },
    PutSubjectNotes {
        conversation_id: ConversationId,
        text: String,
    },
    Pin {
        conversation_id: ConversationId,
        message_id: MessageId,
        pinned: bool,
    },
    /// Answered when the bot has answered; `id` is what the screen knows the question by.
    AskApart {
        id: String,
        conversation_id: ConversationId,
        text: String,
    },
    KeepApart {
        id: String,
    },
    /// The folders a bot is kept to, and what this person chose to be told of it.
    BotRules {
        agent_id: AgentId,
    },
    SetBotFolders {
        agent_id: AgentId,
        folders: Vec<String>,
    },
    /// The bots this person is told of in their own way, whatever the channels say.
    NoticeChoices {},
    SetNoticeChoice {
        agent_id: AgentId,
        about: About,
        /// `all` kept as an exception, and not as following the channels again.
        #[serde(default)]
        exception: bool,
    },
    Tables {
        agent_id: AgentId,
    },
    Table {
        id: BotTableId,
    },
    PutTable {
        id: BotTableId,
        agent_id: AgentId,
        name: String,
        columns: Vec<Column>,
    },
    RemoveTable {
        id: BotTableId,
    },
    PutRows {
        table_id: BotTableId,
        rows: Vec<RowGiven>,
    },
    RemoveRows {
        table_id: BotTableId,
        ids: Vec<u32>,
    },
    TableCsv {
        id: BotTableId,
        language: Language,
    },
    /// Gives a bot another model from a conversation, which then says so.
    SetModel {
        agent_id: AgentId,
        engine: Engine,
        model: String,
        /// The level kept, by its name. Absent: that of the model.
        #[serde(default)]
        effort: Option<String>,
        conversation_id: Option<ConversationId>,
    },
}

/// A row as a tab writes it: values by the place of their columns. Without an id it is new.
#[derive(Debug, Deserialize)]
pub(crate) struct RowGiven {
    id: Option<u32>,
    values: Vec<(usize, Value)>,
}

/// The room of a conversation as a tab draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RoomView {
    agent_id: AgentId,
    used: u32,
    window: u32,
    memory: u32,
    files: u32,
    summarizes: bool,
}

impl From<Room> for RoomView {
    fn from(room: Room) -> Self {
        let Room {
            agent_id,
            used,
            window,
            memory,
            files,
            summarizes,
        } = room;
        Self {
            agent_id,
            used,
            window,
            memory,
            files,
            summarizes,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AsideView {
    agent_id: AgentId,
    text: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct BotRulesView {
    /// Under the home folder shortened with `~`.
    folders: Vec<String>,
    about: About,
}

#[derive(Debug, Serialize)]
pub(crate) struct TableView {
    table: BotTable,
    rows: Vec<BotRow>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CsvFile {
    name: String,
    text: String,
}

/// What this answers with.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Inside {
    Offered(Offered),
    /// Absent when no engine told it.
    Room(Option<RoomView>),
    Pins(Vec<Pin>),
    Vote(VoteTally),
    /// Absent when there is none for who asks.
    PagePicture(Option<String>),
    /// The summary, absent while the conversation has none.
    Summary(Option<Summary>),
    SubjectNotes(String),
    Aside(AsideView),
    BotRules(BotRulesView),
    NoticeChoices(Vec<NoticeChoice>),
    Tables(Vec<BotTable>),
    Table(TableView),
    Csv(CsvFile),
}

impl Session {
    /// Answers a question apart when the bot has, and the tab goes on meanwhile.
    pub(crate) fn ask_apart(
        &self,
        request: u64,
        id: String,
        conversation_id: ConversationId,
        text: String,
    ) {
        self.later(request, |app, who| async move {
            let asked = app.core.ask_apart(who.person, id, conversation_id, &text);
            let Aside { agent_id, text } = asked.await?;
            Ok(Payload::Inside(Inside::Aside(AsideView { agent_id, text })))
        });
    }

    /// Does one of the others.
    pub(crate) async fn inside(
        &mut self,
        command: InsideCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let app = Arc::clone(&self.app);
        let core = &app.core;
        let person = self.who.person.clone();
        let done = match command {
            // Answered apart, above.
            InsideCommand::AskApart { .. } => return Ok(None),
            InsideCommand::Offered { agent_ids } => {
                Inside::Offered(core.offered(person, &agent_ids).await?)
            }
            InsideCommand::Room { conversation_id } => {
                Inside::Room(core.room(conversation_id).await?.map(RoomView::from))
            }
            InsideCommand::Pins { conversation_id } => {
                Inside::Pins(core.pins(conversation_id).await?)
            }
            InsideCommand::Vote {
                conversation_id,
                vote_id,
            } => Inside::Vote(core.vote(conversation_id, vote_id, person).await?),
            InsideCommand::PutVote {
                conversation_id,
                message_id,
                id,
                question,
                options,
                several,
                secret,
                ends_at,
            } => {
                let rules = VoteRules {
                    question,
                    options,
                    several,
                    secret,
                    ends_at,
                };
                let by = self.who.other_than_owner();
                core.open_vote(conversation_id, (message_id, id), by, rules)
                    .await?;
                return Ok(None);
            }
            InsideCommand::CastVote {
                conversation_id,
                vote_id,
                choices,
            } => {
                core.cast_vote(conversation_id, vote_id, person, choices)
                    .await?;
                return Ok(None);
            }
            InsideCommand::PagePicture {
                conversation_id,
                message_id,
            } => Inside::PagePicture(
                core.page_picture(conversation_id, message_id, person)
                    .await?,
            ),
            InsideCommand::ConversationSummary { conversation_id } => {
                Inside::Summary(core.summary(conversation_id, person).await?)
            }
            InsideCommand::PutConversationSummary {
                conversation_id,
                text,
            } => {
                core.correct_summary(conversation_id, person, text).await?;
                return Ok(None);
            }
            InsideCommand::SubjectNotes { conversation_id } => {
                Inside::SubjectNotes(core.subject_notes(conversation_id).await?)
            }
            InsideCommand::PutSubjectNotes {
                conversation_id,
                text,
            } => {
                core.write_subject_notes(conversation_id, text).await?;
                return Ok(None);
            }
            InsideCommand::BotRules { agent_id } => {
                let folders = core.seen_folders(agent_id.clone()).await?;
                Inside::BotRules(BotRulesView {
                    folders: folders.iter().map(|one| app.home.shorten(one)).collect(),
                    about: core.notice_choice(person, agent_id).await?,
                })
            }
            InsideCommand::Tables { agent_id } => Inside::Tables(core.tables(agent_id).await?),
            InsideCommand::Table { id } => {
                let (table, rows) = core.table(id).await?;
                Inside::Table(TableView { table, rows })
            }
            InsideCommand::TableCsv { id, language } => {
                let (name, text) = core.table_csv(id, language).await?;
                Inside::Csv(CsvFile { name, text })
            }
            InsideCommand::SummarizeNow { conversation_id } => {
                core.summarize_now(conversation_id).await?;
                return Ok(None);
            }
            InsideCommand::Pin {
                conversation_id,
                message_id,
                pinned,
            } => {
                core.pin(conversation_id, message_id, person, pinned)
                    .await?;
                return Ok(None);
            }
            InsideCommand::KeepApart { id } => {
                core.keep_apart(person, &id).await?;
                return Ok(None);
            }
            InsideCommand::SetBotFolders { agent_id, folders } => {
                let folders = folders.iter().map(|one| app.home.expand(one)).collect();
                core.set_seen_folders(agent_id, folders).await?;
                return Ok(None);
            }
            InsideCommand::NoticeChoices {} => {
                Inside::NoticeChoices(core.notice_choices(person).await?)
            }
            InsideCommand::SetNoticeChoice {
                agent_id,
                about,
                exception,
            } => {
                core.set_notice_choice(person, agent_id, about, exception)
                    .await?;
                return Ok(None);
            }
            InsideCommand::PutTable {
                id,
                agent_id,
                name,
                columns,
            } => {
                core.put_table(agent_id, id, &name, columns).await?;
                return Ok(None);
            }
            InsideCommand::RemoveTable { id } => {
                core.remove_table(id).await?;
                return Ok(None);
            }
            InsideCommand::PutRows { table_id, rows } => {
                let changes = rows.into_iter().map(change_of).collect();
                core.put_rows(table_id, changes).await?;
                return Ok(None);
            }
            InsideCommand::RemoveRows { table_id, ids } => {
                core.remove_rows(table_id, ids).await?;
                return Ok(None);
            }
            InsideCommand::SetModel {
                agent_id,
                engine,
                model,
                effort,
                conversation_id,
            } => {
                core.set_model(agent_id, engine, model, effort, conversation_id)
                    .await?;
                return Ok(None);
            }
        };
        Ok(Some(Payload::Inside(done)))
    }
}

fn change_of(row: RowGiven) -> RowChange {
    RowChange {
        id: row.id,
        cells: row.values.into_iter().collect::<BTreeMap<_, _>>(),
    }
}
