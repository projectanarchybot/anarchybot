//! What a person takes with them: one ZIP of plain text files and their own files, which opens
//! without this program. It is written a piece at a time, so that a big account fills no memory.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs::File,
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
};

use anarchy_store::{Language, OwnKind, OwnTalk, PersonId};
use tokio::runtime::Handle;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{Core, CoreError, Inner};

/// What goes into the file of one person, gathered before it is written.
pub struct OwnData {
    inner: Arc<Inner>,
    person: PersonId,
    language: Language,
    /// The files written whole, each with its name.
    pages: Vec<(&'static str, String)>,
    talks: Vec<OwnTalk>,
    /// Where each of their files is, how it is to be called and how big it is.
    files: Vec<(String, PathBuf, i64)>,
}

impl Core {
    /// What `person` takes with them, in their language.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn own_data(&self, person: PersonId) -> Result<OwnData, CoreError> {
        let inner = &self.inner;
        let language = inner.language_of(person.clone()).await?;
        let mut pages: BTreeMap<&str, String> = BTreeMap::new();
        for note in inner.store.own_notes(person.clone()).await? {
            let name = match note.kind {
                OwnKind::Memory => language.pick("memoria.md", "memoria.md", "memory.md"),
                OwnKind::Thing => language.pick("coisas.md", "cosas.md", "things.md"),
                OwnKind::Routine => language.pick("rotinas.md", "rutinas.md", "routines.md"),
                OwnKind::Automation => {
                    language.pick("automacoes.md", "automatizaciones.md", "automations.md")
                }
            };
            let page = pages.entry(name).or_default();
            if !note.title.is_empty() {
                // Writing to a string never fails.
                let _ = write!(page, "## {}\n\n", note.title);
            }
            let _ = write!(page, "{}\n\n", note.text.trim_end());
        }
        let store = &inner.store;
        let mut files = Vec::new();
        let folder = language.pick("arquivos", "archivos", "files");
        for (number, id) in store
            .own_files(person.clone())
            .await?
            .into_iter()
            .enumerate()
        {
            let (conversation, file) = store.attachment(id).await?;
            let path = inner.files.path(&conversation, &file);
            let name = format!("{folder}/{number} {}", plain(&file.name));
            files.push((name, path, file.bytes));
        }
        Ok(OwnData {
            talks: store.own_talks(person.clone()).await?,
            inner: Arc::clone(inner),
            person,
            language,
            pages: pages.into_iter().collect(),
            files,
        })
    }
}

impl OwnData {
    /// Writes the ZIP. Called from a thread that may wait, never from the runtime's own.
    ///
    /// # Errors
    ///
    /// Fails when what is read cannot be, or `out` stops taking it.
    pub fn write(self, out: impl Write) -> io::Result<()> {
        let runtime = Handle::current();
        let mut zip = ZipWriter::new_stream(out);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, words) in &self.pages {
            zip.start_file(*name, options)?;
            zip.write_all(words.as_bytes())?;
        }
        let folder = self
            .language
            .pick("conversas", "conversaciones", "conversations");
        for (number, talk) in self.talks.into_iter().enumerate() {
            let person = self.person.clone();
            let transcript = self
                .inner
                .transcript(person, talk.conversation_id, !talk.alone);
            let mut transcript = runtime.block_on(transcript).map_err(io::Error::other)?;
            let name = format!("{folder}/{number} {}.md", plain(&transcript.title));
            zip.start_file(name, options)?;
            while let Some(piece) = runtime
                .block_on(transcript.next())
                .map_err(io::Error::other)?
            {
                zip.write_all(piece.as_bytes())?;
            }
        }
        for (name, path, bytes) in self.files {
            // One removed since it was listed is left out.
            let mut file = match File::open(path) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            zip.start_file(name, options.large_file(bytes >= i64::from(u32::MAX)))?;
            io::copy(&mut file, &mut zip)?;
        }
        zip.finish()?;
        Ok(())
    }
}

/// A name that stays one file in one folder, on any system.
fn plain(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|one| match one {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            _ if one.is_control() => '-',
            _ => one,
        })
        .take(80)
        .collect();
    plain.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn a_name_from_a_conversation_leaves_no_folder() {
        assert_eq!(plain("../../etc: a|b\n"), "..-..-etc- a-b-");
    }
}
