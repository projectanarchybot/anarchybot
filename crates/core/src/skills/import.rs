//! Reads the skills of a folder: one with `SKILL.md`, or several in folders inside it, with the
//! files beside each that hold data. Nothing is ever run, and nothing outside the folder given is
//! opened.

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use anarchy_platform::files;
use anarchy_store::{MOST_SKILL_BYTES, MOST_SKILL_FILES};
use serde::Serialize;

use super::{LONGEST_ABOUT, LONGEST_SKILL_NAME, LONGEST_TEXT};
use crate::{CoreError, prompt::one_line};

const SKILL_FILE: &str = "SKILL.md";
/// Skills listed from one folder.
const MOST_FOUND: usize = 50;
/// Entries of a folder that are looked at.
const MOST_ENTRIES: usize = 1_000;
/// Bytes read of one file: the text, and room for what comes before it.
const LONGEST_FILE: u64 = LONGEST_TEXT as u64 + 4_000;
/// Endings of the files that come with a skill. Nothing that could be run is among them.
const DATA: [&str; 17] = [
    "txt", "md", "csv", "tsv", "json", "yaml", "yml", "pdf", "docx", "xlsx", "odt", "ods", "rtf",
    "png", "jpg", "jpeg", "webp",
];

/// Why a skill of a folder cannot be brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportProblem {
    /// It leads out of the folder given.
    Outside,
    TooBig,
    /// It is not text in UTF-8.
    NotText,
    /// Without a name, or with an empty text.
    Incomplete,
    Unreadable,
}

/// A skill found in a folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FoundSkill {
    /// The folder it is in.
    pub folder: String,
    pub name: String,
    pub about: String,
    pub text: String,
    /// The folder itself, to ask for its files by.
    pub at: String,
    /// The files that come with it, by name.
    pub files: Vec<String>,
    /// Other files beside it, which are not read.
    pub ignored: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<ImportProblem>,
}

/// Blocks while the folder is read.
pub(crate) fn read_folder(folder: &Path) -> Result<Vec<FoundSkill>, CoreError> {
    let unusable = |_| CoreError::Folder;
    let root = files::canonicalize(folder).map_err(unusable)?;
    if !root.is_dir() {
        return Err(CoreError::Folder);
    }
    if root.join(SKILL_FILE).symlink_metadata().is_ok() {
        return Ok(vec![skill_in(&root, &root)]);
    }
    let mut folders: Vec<PathBuf> = fs::read_dir(&root)
        .map_err(unusable)?
        .take(MOST_ENTRIES)
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(SKILL_FILE).symlink_metadata().is_ok())
        .collect();
    folders.sort_unstable();
    folders.truncate(MOST_FOUND);
    Ok(folders
        .iter()
        .map(|folder| skill_in(&root, folder))
        .collect())
}

fn skill_in(root: &Path, folder: &Path) -> FoundSkill {
    let name = folder.file_name().unwrap_or_default();
    let mut found = FoundSkill {
        folder: name.to_string_lossy().into_owned(),
        at: folder.to_string_lossy().into_owned(),
        ..FoundSkill::default()
    };
    match contents(root, folder) {
        Ok(content) => {
            found.files = data_files(folder)
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            let all = fs::read_dir(folder).map(|all| all.take(MOST_ENTRIES).count());
            found.ignored = all.map_or(0, |count| count.saturating_sub(1 + found.files.len()));
            fill(&mut found, &content);
        }
        Err(problem) => found.problem = Some(problem),
    }
    found
}

/// The files beside the one of a skill that come with it: data, really inside its folder, as many
/// and as heavy as a skill may have, by name.
fn data_files(folder: &Path) -> Vec<(String, PathBuf)> {
    let (Ok(inside), Ok(all)) = (files::canonicalize(folder), fs::read_dir(folder)) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf, u64)> = all
        .take(MOST_ENTRIES)
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let ending = Path::new(&name).extension()?.to_str()?.to_ascii_lowercase();
            let data = name != SKILL_FILE && !name.starts_with('.') && DATA.contains(&&*ending);
            let path = files::canonicalize(&entry.path()).ok()?;
            let metadata = fs::metadata(&path).ok()?;
            (data && path.starts_with(&inside) && metadata.is_file()).then_some((
                name,
                path,
                metadata.len(),
            ))
        })
        .collect();
    found.sort_unstable();
    let mut left = MOST_SKILL_BYTES;
    found
        .into_iter()
        .filter(|(.., bytes)| {
            let fits = *bytes <= left;
            left -= if fits { *bytes } else { 0 };
            fits
        })
        .take(MOST_SKILL_FILES)
        .map(|(name, path, _)| (name, path))
        .collect()
}

/// The names and contents of the files that come with the skill of a folder. Blocks while they are
/// read.
pub(crate) fn read_files(folder: &Path) -> Result<Vec<(String, Vec<u8>)>, CoreError> {
    // Only what is beside the file of a skill is read.
    if folder.join(SKILL_FILE).symlink_metadata().is_err() {
        return Err(CoreError::Folder);
    }
    data_files(folder)
        .into_iter()
        .map(|(name, path)| {
            let mut bytes = Vec::new();
            File::open(path)?
                .take(MOST_SKILL_BYTES)
                .read_to_end(&mut bytes)?;
            Ok((name, bytes))
        })
        .collect()
}

/// The text of the file of a skill, when it really is inside the folder given.
fn contents(root: &Path, folder: &Path) -> Result<String, ImportProblem> {
    let path =
        files::canonicalize(&folder.join(SKILL_FILE)).map_err(|_| ImportProblem::Unreadable)?;
    if !path.starts_with(root) {
        return Err(ImportProblem::Outside);
    }
    // Asked before opening: opening a pipe would wait for someone to write to it.
    let metadata = fs::metadata(&path).map_err(|_| ImportProblem::Unreadable)?;
    if !metadata.is_file() {
        return Err(ImportProblem::Unreadable);
    }
    let mut bytes = Vec::new();
    File::open(&path)
        .and_then(|file| file.take(LONGEST_FILE + 1).read_to_end(&mut bytes))
        .map_err(|_| ImportProblem::Unreadable)?;
    if bytes.len() as u64 > LONGEST_FILE {
        return Err(ImportProblem::TooBig);
    }
    String::from_utf8(bytes).map_err(|_| ImportProblem::NotText)
}

pub(crate) fn fill(found: &mut FoundSkill, content: &str) {
    let Parsed {
        name,
        description,
        text,
    } = parse(content);
    found.name = shortened(&name, LONGEST_SKILL_NAME);
    let described = if description.is_empty() {
        // The first line that says something, without the marks of a heading.
        let first = text.lines().map(|line| line.trim_start_matches('#').trim());
        first
            .into_iter()
            .find(|line| !line.is_empty())
            .unwrap_or_default()
    } else {
        &description
    };
    found.about = shortened(described, LONGEST_ABOUT);
    text.trim().clone_into(&mut found.text);
    if found.name.is_empty() || found.text.is_empty() {
        found.problem = Some(ImportProblem::Incomplete);
    } else if found.text.len() > LONGEST_TEXT {
        found.problem = Some(ImportProblem::TooBig);
        found.text.clear();
    }
}

fn shortened(text: &str, longest: usize) -> String {
    let line = one_line(&text.replace(char::is_control, " "));
    line.chars()
        .take(longest)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Parsed<'a> {
    name: String,
    description: String,
    text: &'a str,
}

/// The front matter between two lines of `---`, and the text after it. Only what a skill needs is
/// understood: `key: value`, plain or quoted, and a value continued in indented lines.
fn parse(content: &str) -> Parsed<'_> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let none = Parsed {
        text: content,
        ..Parsed::default()
    };
    let mut lines = content.split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| line.trim_end() == "---") else {
        return none;
    };
    let mut read = first.len();
    let mut header: Vec<&str> = Vec::new();
    for line in lines {
        read += line.len();
        if line.trim_end() == "---" {
            let mut parsed = Parsed {
                text: content.get(read..).unwrap_or_default(),
                ..Parsed::default()
            };
            let mut header = header.iter().copied().peekable();
            while let Some(line) = header.next() {
                let Some((key, value)) = line.split_once(':') else {
                    continue;
                };
                let field = match key {
                    "name" => &mut parsed.name,
                    "description" => &mut parsed.description,
                    _ => continue,
                };
                let mut value = value.trim().to_owned();
                if value.starts_with(['>', '|']) {
                    value.clear();
                }
                while let Some(more) = header.next_if(|next: &&str| next.starts_with([' ', '\t'])) {
                    value = format!("{value} {}", more.trim()).trim().to_owned();
                }
                *field = unquoted(&value);
            }
            return parsed;
        }
        header.push(line.trim_end());
    }
    none
}

fn unquoted(value: &str) -> String {
    let inside = |quote: char| value.strip_prefix(quote)?.strip_suffix(quote);
    if let Some(inside) = inside('\'') {
        return inside.replace("''", "'");
    }
    let Some(inside) = inside('"') else {
        return value.to_owned();
    };
    let mut plain = String::with_capacity(inside.len());
    let mut characters = inside.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            plain.push(character);
            continue;
        }
        match characters.next() {
            Some('n' | 't') => plain.push(' '),
            Some(other) => plain.push(other),
            None => {}
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use anarchy_platform::files::symlink;
    use anyhow::{Context, Result};

    use super::*;

    fn read(content: &str) -> (String, String, String) {
        let parsed = parse(content);
        (parsed.name, parsed.description, parsed.text.to_owned())
    }

    fn told(name: &str, description: &str, text: &str) -> (String, String, String) {
        (name.to_owned(), description.to_owned(), text.to_owned())
    }

    #[test]
    fn the_front_matter_is_read_plain_quoted_or_continued() {
        for (content, expected) in [
            (
                "---\nname: Pix\ndescription: Roda os testes: todos\n---\ncorpo",
                told("Pix", "Roda os testes: todos", "corpo"),
            ),
            (
                "\u{feff}---\r\nname: \"a \\\"b\\\"\"\r\ndescription: 'd''e'\r\n---\r\nx",
                told("a \"b\"", "d'e", "x"),
            ),
            (
                "---\nname: n\ndescription: >-\n  uma\n  linha\nmetadata:\n  name: outro\n---\n",
                told("n", "uma linha", ""),
            ),
        ] {
            assert_eq!(read(content), expected, "{content:?}");
        }
    }

    #[test]
    fn a_hostile_front_matter_is_only_text() {
        for content in [
            "",
            "---",
            "---\nname: x",
            "name: x\n---\n",
            "--- \n\n: :\n\"\n---",
            "---\nname: \"\\\n---\n",
            "---\nname: '\n---\n",
        ] {
            let _ = parse(content);
        }
        assert_eq!(read("---\nname: x").2, "---\nname: x");
        assert_eq!(read("---\nname: a\u{0}b\n---\nc").0, "a\u{0}b");
        assert_eq!(shortened("a\u{0}b\nc", 10), "a b c");
    }

    fn write(folder: &Path, content: &[u8]) -> Result<()> {
        fs::create_dir_all(folder)?;
        fs::write(folder.join(SKILL_FILE), content)?;
        Ok(())
    }

    #[test]
    fn data_beside_a_skill_comes_with_it_and_nothing_that_runs_or_leads_out() -> Result<()> {
        let place = tempfile::tempdir()?;
        let root = place.path().join("skill");
        write(&root, b"---\nname: Orcar\n---\nUse a tabela.")?;
        fs::write(root.join("precos.csv"), "item,preco")?;
        fs::write(root.join("roda.sh"), "rm -rf /")?;
        fs::write(root.join(".escondido.txt"), "x")?;
        fs::write(place.path().join("fora.txt"), "segredo")?;
        symlink(&place.path().join("fora.txt"), &root.join("link.txt"))?;

        let found = read_folder(&root)?;

        let one = found.first().context("nothing found")?;
        assert_eq!(
            (one.files.as_slice(), one.ignored),
            (&["precos.csv".to_owned()][..], 3)
        );
        assert_eq!(
            read_files(&root)?,
            [("precos.csv".to_owned(), b"item,preco".to_vec())]
        );
        assert!(read_files(place.path()).is_err());
        Ok(())
    }

    /// A junction takes no right to make, unlike a link, and leads out just the same.
    #[cfg(windows)]
    #[test]
    fn a_junction_out_of_the_folder_is_not_read_through() -> Result<()> {
        let place = tempfile::tempdir()?;
        let root = place.path().join("skills");
        let outside = place.path().join("outside");
        write(&outside, b"---\nname: Testar\n---\nRode tudo.")?;
        fs::create_dir(&root)?;
        crate::policy::junction(&root.join("fora"), &outside)?;

        let found = read_folder(&root)?;

        let problems: Vec<_> = found.iter().map(|one| one.problem).collect();
        assert_eq!(problems, [Some(ImportProblem::Outside)]);
        Ok(())
    }

    #[test]
    fn skills_are_read_from_inside_the_folder_only() -> Result<()> {
        let place = tempfile::tempdir()?;
        let root = place.path().join("skills");
        let outside = place.path().join("outside");
        let skill = b"---\nname: Testar\ndescription: Roda\n---\nRode tudo.";
        write(&root.join("a-boa"), skill)?;
        fs::write(root.join("a-boa/roda.sh"), "rm -rf /")?;
        write(&outside, skill)?;
        symlink(&outside, &root.join("b-pasta-fora"))?;
        fs::create_dir(root.join("c-arquivo-fora"))?;
        symlink(
            &outside.join(SKILL_FILE),
            &root.join("c-arquivo-fora").join(SKILL_FILE),
        )?;
        write(&root.join("d-latin"), &[0xff, 0xfe, 0x00])?;
        write(&root.join("e-grande"), &vec![b'a'; LONGEST_TEXT + 5_000])?;
        write(&root.join("f-sem-nome"), b"so um texto")?;
        fs::create_dir(root.join("g-vazia"))?;

        let found = read_folder(&root)?;

        let problems: Vec<_> = found.iter().map(|one| one.problem).collect();
        assert_eq!(
            problems,
            [
                None,
                Some(ImportProblem::Outside),
                Some(ImportProblem::Outside),
                Some(ImportProblem::NotText),
                Some(ImportProblem::TooBig),
                Some(ImportProblem::Incomplete),
            ]
        );
        let good = found.first().context("nothing found")?;
        assert_eq!(
            (good.name.as_str(), good.text.as_str(), good.ignored),
            ("Testar", "Rode tudo.", 1)
        );
        assert!(good.files.is_empty());
        assert!(
            found[1..]
                .iter()
                .all(|one| one.text.is_empty() || one.problem.is_some())
        );
        assert_eq!(read_folder(&root.join("a-boa"))?.len(), 1);
        assert!(read_folder(&root.join("nada")).is_err());
        Ok(())
    }
}
