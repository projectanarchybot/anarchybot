//! The common folder of a project, what of the files a bot reaches beyond its conversation, and
//! where a file a bot makes goes.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, FileId, FolderId, May, PersonId, ProjectId, Sight, Store, StoreError,
    access::{self, may_file, owner_of_new},
    people::guest_of,
    shelf,
};

/// What of the files a bot reaches is told of, at most.
const MOST_REACHED: usize = 500;
/// The files of the person looked at to say where a new one goes.
const LOOKED_AT: u32 = 200;
/// The newest of those alike whose folder counts.
const ALIKE: usize = 5;
/// A word of a name says what two files are about from this many letters.
const SHORTEST_WORD: usize = 4;

/// What a bot reaches of the files, beyond those of its conversation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotFiles {
    /// The common folder of the project, once made.
    pub common: Option<FolderId>,
    /// Their ids and names, by name.
    pub files: Vec<(FileId, String)>,
}

/// The common folder of the project of a conversation, as a person has it.
fn common_of(
    connection: &Connection,
    person: &PersonId,
    conversation: &ConversationId,
) -> rusqlite::Result<Option<(FolderId, String)>> {
    connection
        .prepare_cached(
            "SELECT f.id, f.name FROM shelf_folders f
                JOIN conversations c ON c.project_id = f.project_id
                WHERE c.id = ?1 AND (f.owner IS NULL OR f.owner = ?2)
                ORDER BY f.owner IS NULL LIMIT 1",
        )?
        .query_row(params![conversation, person], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()
}

/// The name of a file that is still kept.
fn name_of(connection: &Connection, file: &FileId) -> rusqlite::Result<Option<String>> {
    connection
        .prepare_cached(
            "SELECT a.name FROM attachments a JOIN conversations c ON c.id = a.conversation_id
                WHERE a.id = ?1 AND c.removed_at IS NULL AND c.unkept_of IS NULL
            UNION ALL SELECT name FROM documents WHERE item_id = ?1",
        )?
        .query_row([file], |row| row.get(0))
        .optional()
}

fn reached(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
    agent: &AgentId,
    conversation: &ConversationId,
) -> rusqlite::Result<BotFiles> {
    if guest_of(connection, person)?.is_some() {
        return Ok(BotFiles::default());
    }
    let common = common_of(connection, person, conversation)?.map(|(id, _)| id);
    let mut ids: Vec<FileId> = access::shared_with(connection, person)?
        .into_keys()
        .collect();
    for file in access::lent_to_bot(connection, agent)?.into_keys() {
        if may_file(connection, person, sight, &file, None)? != May::Nothing {
            ids.push(file);
        }
    }
    if let Some(folder) = &common {
        let sql = "SELECT file_id FROM common_files WHERE folder_id = ?1";
        let held = connection
            .prepare_cached(sql)?
            .query_map([folder], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<FileId>>>()?;
        ids.extend(held);
    }
    let mut files = Vec::new();
    let mut known = HashSet::new();
    for id in ids {
        if files.len() < MOST_REACHED
            && known.insert(id.clone())
            && let Some(name) = name_of(connection, &id)?
        {
            files.push((id, name));
        }
    }
    files.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(BotFiles { common, files })
}

/// A file the person put in a folder of theirs.
struct Placed {
    folder: FolderId,
    name: String,
    extension: String,
}

/// The words of a name that may say what it is about, without its ending.
fn words(name: &str) -> Vec<String> {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.to_lowercase()
        .split(|letter: char| !letter.is_alphabetic())
        .filter(|word| word.chars().count() >= SHORTEST_WORD)
        .map(str::to_owned)
        .collect()
}

/// The folder where the latest files like `name` are: those that share a word of it, or else
/// those of its kind. `placed` comes from the newest.
fn folder_alike<'a>(placed: &'a [Placed], name: &str, extension: &str) -> Option<&'a FolderId> {
    let wanted = words(name);
    let shares = |other: &str| words(other).iter().any(|word| wanted.contains(word));
    let mut alike: Vec<&FolderId> = placed
        .iter()
        .filter(|one| shares(&one.name))
        .map(|one| &one.folder)
        .take(ALIKE)
        .collect();
    if alike.is_empty() {
        alike = placed
            .iter()
            .filter(|one| one.extension == extension)
            .map(|one| &one.folder)
            .take(ALIKE)
            .collect();
    }
    let mut counts: HashMap<&FolderId, usize> = HashMap::new();
    for folder in &alike {
        *counts.entry(folder).or_default() += 1;
    }
    let most = counts.values().copied().max()?;
    alike.into_iter().find(|folder| counts[folder] == most)
}

impl Store {
    /// Makes the common folder of a project, with its name. Making it again changes nothing.
    ///
    /// # Errors
    ///
    /// Fails when there is no such project.
    pub async fn make_common_folder(
        &self,
        person: PersonId,
        project: ProjectId,
        id: FolderId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT name FROM projects WHERE id = ?1";
            let name: String = connection
                .prepare_cached(sql)?
                .query_row([&project], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("project"))?;
            let owner = owner_of_new(connection, &person)?;
            let sql = "INSERT OR IGNORE INTO shelf_folders
                (id, person_id, name, parent, at, project_id, owner)
                VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6)";
            connection.execute(sql, params![id, person, name, at, project, owner])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes a file out of a common folder the person sees. The file stays.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_from_common(
        &self,
        person: PersonId,
        file_id: FileId,
        folder: FolderId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM common_files WHERE folder_id = ?1 AND file_id = ?2
                AND folder_id IN (SELECT id FROM shelf_folders
                    WHERE project_id IS NOT NULL AND (owner IS NULL OR owner = ?3))";
            connection.execute(sql, params![folder, file_id, person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What a bot that acts for a person reaches of the files beyond its conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_files(
        &self,
        person: PersonId,
        sight: Sight,
        agent: AgentId,
        conversation: ConversationId,
    ) -> Result<BotFiles, StoreError> {
        self.read(move |connection| {
            Ok(reached(connection, &person, &sight, &agent, &conversation)?)
        })
        .await
    }

    /// Puts a file into the common folder of the project of a conversation, and names the folder.
    ///
    /// # Errors
    ///
    /// Fails when there is no common folder, or the file is not the person's to give.
    pub async fn put_in_common(
        &self,
        person: PersonId,
        file_id: FileId,
        conversation: ConversationId,
        at: i64,
    ) -> Result<String, StoreError> {
        let change = move |connection: &Connection| {
            let (folder, name) = common_of(connection, &person, &conversation)?
                .ok_or(StoreError::NotFound("folder"))?;
            shelf::put_common(connection, &person, &file_id, &folder, at)?;
            Ok(name)
        };
        self.writer.write(change).await
    }

    /// Puts a new file in the folder where the person keeps those like it, and names the folder.
    /// With none alike in a folder, it is left loose.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn place_like(
        &self,
        person: PersonId,
        file_id: FileId,
        name: String,
        extension: String,
    ) -> Result<Option<String>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT p.folder_id, x.name, x.extension FROM shelf_places p
                JOIN shelf_folders f ON f.id = p.folder_id AND f.person_id = p.person_id
                    AND f.project_id IS NULL
                JOIN (SELECT id, name, extension, at FROM attachments
                    UNION ALL SELECT item_id, name, extension, at FROM documents) x
                    ON x.id = p.file_id
                WHERE p.person_id = ?1 AND p.file_id <> ?2 ORDER BY x.at DESC LIMIT ?3";
            let placed = connection
                .prepare_cached(sql)?
                .query_map(params![person, file_id, LOOKED_AT], |row| {
                    Ok(Placed {
                        folder: row.get(0)?,
                        name: row.get(1)?,
                        extension: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let Some(folder) = folder_alike(&placed, &name, &extension) else {
                return Ok(None);
            };
            let sql = "INSERT OR REPLACE INTO shelf_places (person_id, file_id, folder_id)
                VALUES (?1, ?2, ?3)";
            connection.execute(sql, params![person, file_id, folder])?;
            let sql = "SELECT name FROM shelf_folders WHERE id = ?1";
            let folder = connection
                .prepare_cached(sql)?
                .query_row([folder], |row| row.get(0))?;
            Ok(Some(folder))
        };
        self.writer.write(change).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    /// A file put in the folder of any other file would be lost to the person.
    #[test]
    fn a_new_file_goes_with_those_alike_or_stays_loose() -> Result<()> {
        let folder = |id: &str| id.parse::<FolderId>();
        let held = |id: &str, name: &str, extension: &str| {
            folder(id).map(|folder| Placed {
                folder,
                name: name.to_owned(),
                extension: extension.to_owned(),
            })
        };
        let placed = [
            held("fotos", "praia.jpg", "jpg")?,
            held("notas", "lista.md", "md")?,
            held("contas", "relatorio-maio.md", "md")?,
        ];

        let by_word = folder_alike(&placed, "relatorio-junho.pdf", "pdf");
        let by_kind = folder_alike(&placed, "ata.md", "md");

        assert_eq!(by_word, Some(&folder("contas")?));
        assert_eq!(by_kind, Some(&folder("notas")?));
        assert_eq!(folder_alike(&placed, "plano.docx", "docx"), None);
        Ok(())
    }
}
