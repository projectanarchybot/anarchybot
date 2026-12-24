//! A flow done once for each item of a list: what a list can be read from, and the list on its
//! way. The database sees to the items, a few at a time.

use anarchy_store::{
    AgentId, BatchId, BotTableId, FlowId, ItemFilter, ItemToDo, KindCount, MOST_ITEMS, May, Named,
    NewBatch, PersonId, Sight, Stopping,
};
use serde::{Deserialize, Serialize};

use crate::{Core, CoreError, Inner, LONGEST_TASK, named, now, tables::shown};

/// Where the items of a list are read from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "of", rename_all = "camelCase")]
pub enum ItemSource {
    /// The rows of a table a bot keeps.
    Table { id: BotTableId },
    /// What is still to be done of a list of things.
    List { kind: String, list: String },
    /// The rows of a file with columns, read by whoever sends them.
    Rows {
        name: String,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

/// What a list may be read from, and what the flow cost the last time.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sources {
    pub tables: Vec<SourceTable>,
    pub lists: Vec<KindCount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceTable {
    pub id: BotTableId,
    /// The bot that keeps it.
    pub agent_id: AgentId,
    pub name: String,
    pub rows: u32,
}

/// How a list is to be done.
#[derive(Debug, Clone)]
pub struct ListPace {
    pub at_once: u32,
    /// The first item goes alone, and is shown before the others begin.
    pub first_alone: bool,
}

impl Core {
    /// What `person` may make a list from, for a flow.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_sources(
        &self,
        flow_id: FlowId,
        person: PersonId,
        sight: Sight,
    ) -> Result<Sources, CoreError> {
        let inner = &self.inner;
        let mut tables = Vec::new();
        let team = inner.team_of(Some(person)).await?;
        for agent in team.into_iter().filter(|agent| !agent.removed) {
            let kept = inner.store.bot_tables(agent.id).await?;
            tables.extend(
                kept.into_iter()
                    .filter(|table| table.rows > 0)
                    .map(|table| SourceTable {
                        id: table.id,
                        agent_id: table.agent_id,
                        name: table.name,
                        rows: table.rows,
                    }),
            );
        }
        let mut lists = self.item_lists(sight).await?;
        lists.retain(|list| list.open > 0);
        Ok(Sources {
            tables,
            lists,
            cost_usd: inner.store.flow_cost(flow_id).await?,
        })
    }

    /// Runs a flow once for each item of a list, with what each item says. Asking again with the
    /// same id is harmless.
    ///
    /// # Errors
    ///
    /// Fails when the list is empty or too long, or the flow or a bot of it is not there.
    pub async fn run_flow_items(
        &self,
        id: BatchId,
        flow_id: FlowId,
        source: ItemSource,
        pace: ListPace,
        person: PersonId,
        sight: Sight,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let (name, items) = inner.listed(source, &person, sight).await?;
        let batch = NewBatch {
            id,
            flow_id,
            person,
            name,
            items,
            at_once: pace.at_once,
            first_alone: pace.first_alone,
            at: now(),
        };
        inner.store.start_batch(batch).await?;
        inner.runs_moved(Stopping::default()).await;
        Ok(())
    }

    /// Stops a list and everything it is doing.
    ///
    /// # Errors
    ///
    /// Fails when there is no such list of the person.
    pub async fn stop_flow_items(&self, id: BatchId, person: PersonId) -> Result<(), CoreError> {
        let stopping = self.inner.store.stop_batch(id, person, now()).await?;
        self.inner.runs_moved(stopping).await;
        Ok(())
    }

    /// Goes on with the others of a list whose first item the person was shown.
    ///
    /// # Errors
    ///
    /// Fails when there is no such list of the person waiting for that.
    pub async fn go_flow_items(&self, id: BatchId, person: PersonId) -> Result<(), CoreError> {
        self.inner.store.go_batch(id, person, now()).await?;
        self.inner.runs_moved(Stopping::default()).await;
        Ok(())
    }
}

impl Inner {
    /// The name and the items of a list.
    async fn listed(
        &self,
        source: ItemSource,
        person: &PersonId,
        sight: Sight,
    ) -> Result<(String, Vec<ItemToDo>), CoreError> {
        match source {
            ItemSource::Table { id } => {
                let may = self
                    .store
                    .may(person.clone(), vec![Named::BotTable(id.clone())])
                    .await?;
                if may.contains(&May::Nothing) {
                    return Err(CoreError::Invalid("there is no such table"));
                }
                let language = self.language_of(person.clone()).await?;
                let (table, rows) = self.store.bot_table(id.clone()).await?;
                let columns: Vec<_> = table
                    .columns
                    .iter()
                    .map(|column| column.name.clone())
                    .collect();
                let items = rows.into_iter().map(|row| {
                    let cells = table.columns.iter().zip(&row.cells);
                    let cells: Vec<_> = cells
                        .map(|(column, value)| shown(column, value, language))
                        .collect();
                    item(&columns, &cells, Some((id.clone(), row.id)))
                });
                Ok((table.name, items.collect()))
            }
            ItemSource::List { kind, list } => {
                let filter = ItemFilter {
                    kind: Some(kind),
                    list: Some(list.clone()),
                    done: Some(false),
                    // One more, so that a list too long is told from one that just fits.
                    limit: u32::try_from(MOST_ITEMS + 1).unwrap_or(u32::MAX),
                    ..ItemFilter::default()
                };
                let things = self.store.items(sight, filter).await?;
                let items = things.into_iter().map(|thing| {
                    let text = format!("{}\n{}", thing.title, thing.text);
                    ItemToDo {
                        text: text.trim().to_owned(),
                        label: thing.title,
                        row: None,
                    }
                });
                Ok((list, items.collect()))
            }
            ItemSource::Rows {
                name,
                columns,
                rows,
            } => {
                let items: Vec<_> = rows.iter().map(|row| item(&columns, row, None)).collect();
                if items.iter().any(|item| item.text.len() > LONGEST_TASK) {
                    return Err(CoreError::Invalid("a row of the file is too long"));
                }
                Ok((named(&name)?, items))
            }
        }
    }
}

/// An item from a row: called by its first value, and told column by column.
fn item(columns: &[String], cells: &[String], row: Option<(BotTableId, u32)>) -> ItemToDo {
    let told: Vec<_> = columns
        .iter()
        .zip(cells)
        .filter(|(_, value)| !value.trim().is_empty())
        .map(|(column, value)| format!("{column}: {}", value.trim()))
        .collect();
    let mut said = cells.iter().map(String::as_str).map(str::trim);
    let label = said.find(|cell| !cell.is_empty());
    ItemToDo {
        label: label.unwrap_or("—").to_owned(),
        text: told.join("\n"),
        row,
    }
}
