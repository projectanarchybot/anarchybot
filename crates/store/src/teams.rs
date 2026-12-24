//! The teams a person put together: several bots, the conversation of their group and the page
//! of its panel. All of it is made in one write, or none of it.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, Color, Conversation, ConversationId, LivePageId, MessageId, NewLivePage, PersonId,
    Profile, Store, StoreError,
    agents::{first_of, free_name, insert_agent},
    conversations::greet,
    live_pages,
};

/// How the system the person already uses is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Linked {
    App,
    Key,
    File,
}

impl Linked {
    const fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Key => "key",
            Self::File => "file",
        }
    }
}

/// A team as the screen is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub conversation_id: ConversationId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready: Option<String>,
    pub icon: String,
    pub color: Color,
    pub page_id: LivePageId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked: Option<Linked>,
}

/// A team about to be made. The first of `bots` conducts it.
#[derive(Debug, Clone)]
pub struct NewTeam {
    pub owner: PersonId,
    pub conversation: Conversation,
    pub message_id: MessageId,
    pub greeting: String,
    pub bots: Vec<(AgentId, Profile)>,
    pub ready: Option<String>,
    pub icon: String,
    pub color: Color,
    pub page: NewLivePage,
    pub at: i64,
}

impl Store {
    /// Makes the bots, the conversation of the group and its panel. Asking again for the same
    /// conversation, after a lost answer, changes nothing.
    ///
    /// # Errors
    ///
    /// Fails, making nothing, when a name is taken or the database cannot be written.
    pub async fn create_team(&self, new: NewTeam) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM teams WHERE conversation_id = ?1)";
            if connection.query_row(sql, [&new.conversation.id], |row| row.get(0))? {
                return Ok(());
            }
            for (id, profile) in &new.bots {
                free_name(connection, &profile.name, id, &new.owner)?;
                if insert_agent(connection, Some(&new.owner), id, profile, new.at)? {
                    first_of(connection, &new.owner, id)?;
                }
            }
            let conversation_id = new.conversation.id.clone();
            let page_id = new.page.id.clone();
            // Never a team over a conversation that is already something else.
            if !greet(
                connection,
                &new.owner,
                new.conversation,
                &new.message_id,
                &new.greeting,
                new.at,
            )? {
                return Err(StoreError::Refused("that conversation exists".to_owned()));
            }
            live_pages::insert(connection, new.page)?;
            let sql = "INSERT INTO teams (conversation_id, ready, icon, color, page_id)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(
                sql,
                params![conversation_id, new.ready, new.icon, new.color, page_id],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Every team. Who sees which is told by who sees its conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn teams(&self) -> Result<Vec<Team>, StoreError> {
        self.read(|connection| {
            let sql = format!("{TEAM} ORDER BY conversation_id");
            let mut query = connection.prepare_cached(&sql)?;
            let teams = query.query_map([], read)?;
            Ok(teams.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn team(&self, id: ConversationId) -> Result<Option<Team>, StoreError> {
        self.read(move |connection| {
            let sql = format!("{TEAM} WHERE conversation_id = ?1");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([&id], read)
                .optional()?)
        })
        .await
    }

    /// The conversation of the team whose panel this page is, when it is one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn team_of_panel(
        &self,
        id: LivePageId,
    ) -> Result<Option<ConversationId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT conversation_id FROM teams WHERE page_id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such team.
    pub async fn set_team_linked(
        &self,
        id: ConversationId,
        linked: Linked,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE teams SET linked = ?2 WHERE conversation_id = ?1";
            match connection.execute(sql, params![id, linked.name()])? {
                0 => Err(StoreError::NotFound("team")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}

const TEAM: &str = "SELECT conversation_id, ready, icon, color, page_id, linked FROM teams";

fn read(row: &Row<'_>) -> rusqlite::Result<Team> {
    let linked: Option<String> = row.get(5)?;
    let linked = linked.and_then(|linked| {
        [Linked::App, Linked::Key, Linked::File]
            .into_iter()
            .find(|one| one.name() == linked)
    });
    Ok(Team {
        conversation_id: row.get(0)?,
        ready: row.get(1)?,
        icon: row.get(2)?,
        color: row.get(3)?,
        page_id: row.get(4)?,
        linked,
    })
}
