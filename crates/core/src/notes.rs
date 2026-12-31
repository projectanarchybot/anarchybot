//! A folder of notes in Markdown, read and searched where it is: what is kept here is only an index
//! of their words and links. A bot writes there after a yes, and never out of the folder.

use std::{
    collections::HashMap,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_platform::program::home_folder;
use anarchy_store::{IndexedNote, PersonId, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::spawn_blocking;

use crate::{
    Core, CoreError, Inner,
    mail::tools::agreed_to,
    notices::note_words,
    prompt::marked,
    toolbox::{own_use, synced_reply},
};

pub(crate) const FIND: &str = "notes_find";
pub(crate) const READ: &str = "notes_read";
const WRITE: &str = "notes_write";

const MOST_NOTES: usize = 5_000;
const LARGEST_NOTE: u64 = 256 * 1024;
const DEEPEST: usize = 8;
const LONGEST_WRITE: usize = 20_000;
/// How much of one note a bot is given at once: a whole archive must not fill a turn.
const LONGEST_READ: usize = 32_000;
const LONGEST_NAME: usize = 200;
/// Characters of the line shown beside a note that was found.
const SHOWN_LINE: usize = 200;

const UNREADABLE: CoreError = CoreError::Invalid("the folder of notes cannot be read");
const OUTSIDE: CoreError = CoreError::Invalid("give the name of a note inside the folder");

/// The folder of a person, as their settings show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotesFolder {
    pub folder: Option<String>,
    /// Whether it can be read now.
    pub readable: bool,
    pub notes: usize,
    /// Folders of notes found on this machine, to be chosen with no typing.
    pub found: Vec<String>,
}

fn is_note(name: &str) -> bool {
    let end = name.len().checked_sub(3).and_then(|at| name.get(at..));
    name.len() > 3 && end.is_some_and(|end| end.eq_ignore_ascii_case(".md"))
}

/// What a note is called: its file, without the folders and the ending.
fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = is_note(name).then(|| name.len() - 3);
    ending.and_then(|at| name.get(..at)).unwrap_or(name)
}

/// The names a note links to: `[[name]]`, with or without other words, and links to `.md` files.
fn links_of(text: &str) -> Vec<String> {
    let wiki = text
        .split("[[")
        .skip(1)
        .filter_map(|rest| rest.split_once("]]"))
        .map(|(inside, _)| inside);
    let plain = text
        .split("](")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .map(|(inside, _)| inside)
        .filter(|to| !to.contains("://") && is_note(to));
    let mut names: Vec<String> = wiki
        .chain(plain)
        .filter_map(|link| {
            let name = stem(link.split(['|', '#']).next()?.trim());
            (!name.is_empty() && !name.contains('\n')).then(|| name.to_owned())
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn from_root(root: &Path, path: &Path) -> Option<String> {
    let parts = path.strip_prefix(root).ok()?.components();
    let parts: Option<Vec<_>> = parts.map(|part| part.as_os_str().to_str()).collect();
    Some(parts?.join("/"))
}

fn modified(metadata: &fs::Metadata) -> i64 {
    let since = metadata.modified().ok();
    let since = since.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

/// What changed in the folder since `known`, and what of it is gone. Hidden files and links to
/// elsewhere are left alone.
fn scan(
    root: &Path,
    mut known: HashMap<String, i64>,
) -> io::Result<(Vec<IndexedNote>, Vec<String>)> {
    let mut changed = Vec::new();
    let mut seen = 0;
    let mut folders = vec![(root.to_path_buf(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            // A folder that is gone must not read as one with no notes.
            Err(error) if depth == 0 => return Err(error),
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let (Some(name), Ok(kind)) = (name.to_str(), entry.file_type()) else {
                continue;
            };
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if depth < DEEPEST {
                    folders.push((entry.path(), depth + 1));
                }
                continue;
            }
            if !is_note(name) || seen >= MOST_NOTES {
                continue;
            }
            let (Some(path), Ok(metadata)) = (from_root(root, &entry.path()), entry.metadata())
            else {
                continue;
            };
            if metadata.len() > LARGEST_NOTE {
                continue;
            }
            seen += 1;
            let at = modified(&metadata);
            if known.remove(&path) == Some(at) {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            changed.push(IndexedNote {
                links: links_of(&text),
                // Its name is searched too.
                text: format!("{}\n{text}", stem(&path)),
                path,
                changed: at,
            });
        }
    }
    Ok((changed, known.into_keys().collect()))
}

/// The place of a note inside the folder: never out of it, hidden, or through a link.
fn placed(root: &Path, name: &str) -> Result<PathBuf, CoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(OUTSIDE);
    }
    let mut parts: Vec<String> = name.split(['/', '\\']).map(str::to_owned).collect();
    if let Some(last) = parts.last_mut()
        && !is_note(last)
    {
        last.push_str(".md");
    }
    let mut path = root.to_path_buf();
    for part in parts {
        let odd = part.contains(':') || part.chars().any(char::is_control);
        if part.is_empty() || part.starts_with('.') || odd {
            return Err(OUTSIDE);
        }
        path.push(part);
        if path.symlink_metadata().is_ok_and(|it| it.is_symlink()) {
            return Err(OUTSIDE);
        }
    }
    Ok(path)
}

/// The note that goes by a name: its path, or else the shortest path of a file of that name.
fn named<'a>(known: &'a HashMap<String, i64>, name: &str) -> Option<&'a String> {
    let wanted = name.trim().to_lowercase();
    let with_ending = format!("{wanted}.md");
    let written = known.keys().find(|path| {
        let path = path.to_lowercase();
        path == wanted || path == with_ending
    });
    written.or_else(|| {
        let same = known
            .keys()
            .filter(|path| stem(path).to_lowercase() == wanted);
        same.min_by_key(|path| (path.len(), *path))
    })
}

/// The folders of the vaults of Obsidian and the usual folders of notes that exist here.
fn found_folders() -> Vec<String> {
    let Some(home) = home_folder() else {
        return Vec::new();
    };
    let mut registries = vec![
        home.join(".config/obsidian/obsidian.json"),
        home.join(".var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json"),
        home.join("Library/Application Support/obsidian/obsidian.json"),
    ];
    registries.extend(
        std::env::var_os("APPDATA").map(|data| PathBuf::from(data).join("obsidian/obsidian.json")),
    );
    let mut found: Vec<PathBuf> = registries
        .iter()
        .filter_map(|registry| fs::read(registry).ok())
        .flat_map(|read| vaults_in(&read))
        .collect();
    let usual = ["Notes", "Notas", "Documents/Notes", "Documentos/Notas"];
    found.extend(usual.map(|folder| home.join(folder)));
    found.retain(|folder| folder.is_dir());
    let mut found: Vec<String> = found
        .iter()
        .filter_map(|folder| folder.to_str().map(str::to_owned))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The folders written in the list of vaults of Obsidian.
fn vaults_in(registry: &[u8]) -> Vec<PathBuf> {
    #[derive(Deserialize)]
    struct Registry {
        vaults: HashMap<String, Vault>,
    }
    #[derive(Deserialize)]
    struct Vault {
        path: PathBuf,
    }
    let read: Option<Registry> = serde_json::from_slice(registry).ok();
    let vaults = read.into_iter().flat_map(|read| read.vaults);
    vaults.map(|(_, vault)| vault.path).collect()
}

/// The tools of the notes, with the one that writes for a bot that may change things.
pub(crate) fn notes_tools(writes: bool) -> Vec<OfferedTool> {
    let mut tools = vec![
        OfferedTool::new(
            FIND,
            "Searches the person's own folder of notes in Markdown. Gives the notes with all the \
             words.",
            &[("words", text_property("Words to look for"))],
            &["words"],
        ),
        OfferedTool::new(
            READ,
            "Reads a note of that folder, with the names of the notes that link to it.",
            &[("name", text_property("Its name, as the search gave it"))],
            &["name"],
        ),
    ];
    if writes {
        tools.push(OfferedTool::new(
            WRITE,
            "Writes in that folder: a new note, or text added at the end of one that exists. The \
             person is asked first. Link notes as [[name]].",
            &[
                ("name", text_property("Name of the note, with its folder")),
                ("text", text_property("Markdown to write")),
            ],
            &["name", "text"],
        ));
    }
    tools
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum FolderRequest {
    #[serde(rename = "notes_find")]
    Search { words: String },
    #[serde(rename = "notes_read")]
    Read { name: String },
    #[serde(rename = "notes_write")]
    Write { name: String, text: String },
}

impl FolderRequest {
    /// `None` for any other tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[FIND, READ, WRITE], tool, input)
    }

    /// What it is about, never what would be written.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Search { words } => words.clone(),
            Self::Read { name } | Self::Write { name, .. } => name.clone(),
        }
    }
}

/// A write that can be done.
struct Planned {
    path: PathBuf,
    text: String,
    /// What the person reads before saying yes.
    shown: String,
}

/// Where one turn of a bot uses the notes of a person from.
#[derive(Debug)]
pub(crate) struct NotesDesk {
    inner: Arc<Inner>,
    person: PersonId,
}

impl NotesDesk {
    pub(crate) fn new(inner: Arc<Inner>, person: PersonId) -> Self {
        Self { inner, person }
    }

    async fn planned(&self, name: &str, text: &str) -> Result<Planned, CoreError> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > LONGEST_WRITE {
            return Err(CoreError::Invalid("write up to twenty thousand characters"));
        }
        let root = self.inner.noted(&self.person).await?;
        let path = placed(&root, name)?;
        let words = note_words(self.inner.language_of(self.person.clone()).await?);
        let way = match path.is_file() {
            true => words.add_to,
            false => words.create,
        };
        let written = from_root(&root, &path).ok_or(OUTSIDE)?;
        Ok(Planned {
            shown: format!("{way} {written}:\n{text}"),
            text: text.to_owned(),
            path,
        })
    }

    /// What a use would write, when it writes and can be done at all.
    pub(crate) async fn would_write(&self, request: &FolderRequest) -> Option<String> {
        let FolderRequest::Write { name, text } = request else {
            return None;
        };
        Some(self.planned(name, text).await.ok()?.shown)
    }

    /// `agreed` is what the person was shown and said yes to, without which nothing is written.
    pub(crate) async fn run(&self, request: FolderRequest, agreed: Option<&str>) -> ToolReply {
        let done = match request {
            FolderRequest::Search { words } => self.find(words).await,
            FolderRequest::Read { name } => self.read(&name).await,
            FolderRequest::Write { name, text } => self.write(&name, &text, agreed).await,
        };
        let mut reply = synced_reply(
            done,
            [
                "There is no note of that name.",
                "It changed meanwhile. Try again.",
            ],
            "a bot could not use the notes",
            "The notes could not be used.",
        );
        self.inner.store.mask().hide(&mut reply.text);
        reply
    }

    async fn find(&self, words: String) -> Result<String, CoreError> {
        let root = self.inner.noted(&self.person).await?;
        let store = &self.inner.store;
        let found = store
            .search_note_files(self.person.clone(), words.clone())
            .await?;
        if found.is_empty() {
            return Ok("No note has those words.".to_owned());
        }
        let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        let mut listed = String::new();
        for path in found {
            let Ok(file) = placed(&root, &path) else {
                continue;
            };
            let text = tokio::fs::read_to_string(file).await.unwrap_or_default();
            let line = text.lines().find(|line| {
                let line = line.to_lowercase();
                words.iter().any(|word| line.contains(word.as_str()))
            });
            let line = line.map_or_else(String::new, |line| {
                line.trim().chars().take(SHOWN_LINE).collect()
            });
            listed.push_str(&format!("- {path}: {line}\n"));
        }
        Ok(marked(&listed))
    }

    async fn read(&self, name: &str) -> Result<String, CoreError> {
        let root = self.inner.noted(&self.person).await?;
        let store = &self.inner.store;
        let known = store.noted_files(self.person.clone()).await?;
        let gone = || CoreError::from(StoreError::NotFound("note"));
        let path = named(&known, name).ok_or_else(gone)?;
        let file = placed(&root, path)?;
        let mut told = tokio::fs::read_to_string(file).await.map_err(|_| gone())?;
        if let Some((end, _)) = told.char_indices().nth(LONGEST_READ) {
            told.truncate(end);
            told.push_str("\n\n(The note goes on. Only its start is given.)");
        }
        let name = stem(path).to_owned();
        let linking = store.notes_linking(self.person.clone(), name).await?;
        if !linking.is_empty() {
            told.push_str(&format!("\n\nLinked from: {}", linking.join(", ")));
        }
        Ok(marked(&told))
    }

    async fn write(
        &self,
        name: &str,
        text: &str,
        agreed: Option<&str>,
    ) -> Result<String, CoreError> {
        let planned = self.planned(name, text).await?;
        agreed_to(agreed, &planned.shown)?;
        let Planned { path, text, .. } = planned;
        let written = spawn_blocking(move || -> io::Result<()> {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            let mut file = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)?;
            // What was there stays, a blank line above what is added.
            let gap = match file.metadata()?.len() {
                0 => "",
                _ => "\n",
            };
            writeln!(file, "{gap}{text}")
        });
        let failed = CoreError::Invalid("the note could not be written");
        match written.await {
            Ok(Ok(())) => Ok("It was written.".to_owned()),
            _ => Err(failed),
        }
    }
}

impl Inner {
    /// Brings the index up to what is in the folder of a person now, and gives the folder.
    async fn noted(&self, person: &PersonId) -> Result<PathBuf, CoreError> {
        let Some(folder) = self.store.note_folder(person.clone()).await? else {
            return Err(CoreError::Invalid("no folder of notes is chosen"));
        };
        let root = PathBuf::from(folder);
        let known = self.store.noted_files(person.clone()).await?;
        let looked = root.clone();
        let read = spawn_blocking(move || scan(&looked, known)).await;
        let Ok(Ok((changed, gone))) = read else {
            return Err(UNREADABLE);
        };
        if !changed.is_empty() || !gone.is_empty() {
            self.store
                .index_notes(person.clone(), changed, gone)
                .await?;
        }
        Ok(root)
    }

    /// Whether the bots of a person have notes to use.
    pub(crate) async fn has_notes(&self, person: &PersonId) -> Result<bool, CoreError> {
        Ok(self.store.note_folder(person.clone()).await?.is_some())
    }
}

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notes_folder(&self, person: PersonId) -> Result<NotesFolder, CoreError> {
        let inner = &self.inner;
        let folder = inner.store.note_folder(person.clone()).await?;
        let readable = folder.is_some() && inner.noted(&person).await.is_ok();
        let notes = inner.store.noted_files(person).await?.len();
        let mut found = spawn_blocking(found_folders).await.unwrap_or_default();
        found.retain(|one| folder.as_ref() != Some(one));
        Ok(NotesFolder {
            folder,
            readable,
            notes,
            found,
        })
    }

    /// Chooses the folder of notes of a person, or none. Only the owner of the server is let in
    /// here: it reads from the machine of the server.
    ///
    /// # Errors
    ///
    /// Fails when the folder is not one that can be used.
    pub async fn set_notes_folder(
        &self,
        person: PersonId,
        folder: Option<String>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let folder = match folder {
            Some(typed) => {
                let typed = PathBuf::from(typed.trim());
                let refused = CoreError::Invalid("choose a folder that exists on this machine");
                if !typed.is_absolute() {
                    return Err(refused);
                }
                let Ok(real) = tokio::fs::canonicalize(typed).await else {
                    return Err(refused);
                };
                let data = tokio::fs::canonicalize(&inner.data).await;
                let data = data.map_err(|_| UNREADABLE)?;
                if real.starts_with(&data) || data.starts_with(&real) {
                    return Err(CoreError::Invalid(
                        "that folder holds what the program keeps",
                    ));
                }
                let Some(real) = real.to_str().filter(|_| real.is_dir()) else {
                    return Err(refused);
                };
                Some(real.to_owned())
            }
            None => None,
        };
        let chosen = folder.is_some();
        inner.store.set_note_folder(person.clone(), folder).await?;
        if chosen {
            inner.noted(&person).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_never_leaves_the_folder() {
        let root = Path::new("/notes");
        assert_eq!(
            placed(root, "Trips/Rome").ok(),
            Some(PathBuf::from("/notes/Trips/Rome.md"))
        );
        for name in [
            "",
            "..",
            "../secret",
            "a/../../secret",
            "/etc/passwd",
            ".obsidian/app",
            "C:\\Windows\\win",
            "a//b",
            "line\nbreak",
        ] {
            assert!(placed(root, name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn links_between_notes_are_read_by_name() {
        let text = "See [[Rome|the city]], [[trips/Paris#food]] and [it](places/Oslo.md).\n\
                    Not [a site](https://example.com/a.md) nor [[]].";
        assert_eq!(links_of(text), ["Oslo", "Paris", "Rome"]);
    }

    #[test]
    fn the_vaults_of_obsidian_are_read_from_its_list() {
        let registry = br#"{"vaults":{"a1":{"path":"/home/x/Vault","ts":1}},"frame":0}"#;
        assert_eq!(vaults_in(registry), [PathBuf::from("/home/x/Vault")]);
        assert!(vaults_in(b"not this").is_empty());
    }
}
