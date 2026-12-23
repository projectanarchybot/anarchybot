//! Git, run so that the repository of the person is only read and none of their configuration is
//! obeyed: it gets a repository folder of our own, which only borrows their files and objects.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anarchy_platform::{env, files, process};
use anarchy_store::{Before, MessageId};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

use super::Context;
use crate::CoreError;

/// A repository too slow to read in this time gets no card.
const PATIENCE: Duration = Duration::from_secs(10);
/// More output than this is not something to show.
const OUTPUT_LIMIT: u64 = 32 * 1024 * 1024;
/// How many times the files of a folder that changes meanwhile are looked at.
const ADDED_AT_MOST: usize = 3;
/// A link to another repository, whose files are not ours to show.
const GITLINK: u32 = 0o160_000;
/// Files bigger than this are named but not opened.
const BIG_FILE: &str = "core.bigFileThreshold=512k";

/// Where the parts of a repository are. Found by looking at the files, without running Git in it.
#[derive(Debug)]
pub(super) struct Repository {
    root: PathBuf,
    git: PathBuf,
    common: PathBuf,
}

impl Repository {
    /// The repository a folder is in.
    pub(super) fn find(folder: &Path) -> Option<Self> {
        let (root, dot) = folder.ancestors().find_map(|root| {
            let dot = root.join(".git");
            dot.exists().then(|| (root.to_owned(), dot))
        })?;
        // In a linked working tree `.git` is a file that says where the folder is.
        let git = match fs::read_to_string(&dot) {
            Ok(link) => root.join(link.strip_prefix("gitdir:")?.trim()),
            Err(_) => dot,
        };
        let common = match fs::read_to_string(git.join("commondir")) {
            Ok(common) => git.join(common.trim()),
            Err(_) => git.clone(),
        };
        common
            .join("objects")
            .is_dir()
            .then_some(Self { root, git, common })
    }

    /// The branch, or the start of the commit when on none.
    fn branch(&self) -> String {
        let head = fs::read_to_string(self.git.join("HEAD")).unwrap_or_default();
        let head = head.trim();
        head.strip_prefix("ref: refs/heads/")
            .map_or_else(|| head.chars().take(7).collect(), str::to_owned)
    }

    fn uses_sha256(&self) -> bool {
        let config = fs::read_to_string(self.common.join("config")).unwrap_or_default();
        let config = config.to_ascii_lowercase().replace([' ', '\t'], "");
        config.contains("objectformat=sha256")
    }
}

/// One file that differs between two trees.
pub(super) struct Entry {
    pub(super) path: String,
    /// The mode and blob on the first side. Absent when it was not there.
    pub(super) before: Option<(u32, String)>,
    /// The blob on the second side. Absent when it is not there.
    pub(super) after: Option<String>,
}

/// A repository folder of our own for one piece of work, removed with it.
#[derive(Debug)]
pub(super) struct Git {
    repository: Repository,
    scratch: PathBuf,
    /// Object folders only read.
    alternates: Vec<PathBuf>,
}

impl Drop for Git {
    fn drop(&mut self) {
        // What is left behind goes when the server starts again.
        let _ = fs::remove_dir_all(&self.scratch);
    }
}

impl Git {
    /// `data` is never part of a snapshot, even when it is inside the repository.
    pub(super) fn new(repository: Repository, scratch: &Path, data: &Path) -> io::Result<Self> {
        let scratch = scratch.join(MessageId::random().to_string());
        let git = Self {
            alternates: vec![repository.common.join("objects")],
            repository,
            scratch,
        };
        let own = git.scratch.join("git");
        for folder in ["git/refs", "git/info", "objects"] {
            fs::create_dir_all(git.scratch.join(folder))?;
        }
        fs::write(own.join("HEAD"), "ref: refs/heads/none\n")?;
        let format = if git.repository.uses_sha256() {
            "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\n"
        } else {
            "[core]\nrepositoryformatversion = 0\n"
        };
        fs::write(own.join("config"), format)?;
        let theirs = git.repository.common.join("info/exclude");
        let mut excluded = fs::read_to_string(theirs).unwrap_or_default();
        if let Ok(inside) = data.strip_prefix(&git.repository.root) {
            let inside = inside.to_string_lossy();
            excluded.push_str(&format!("\n/{}/\n", files::slashed(&inside)));
        }
        fs::write(own.join("info/exclude"), excluded)?;
        Ok(git)
    }

    /// Also reads the objects kept in `folder`.
    pub(super) fn with_kept(mut self, folder: &Path) -> Self {
        self.alternates.push(folder.to_owned());
        self
    }

    pub(super) fn root(&self) -> &Path {
        &self.repository.root
    }

    pub(super) fn branch(&self) -> String {
        self.repository.branch()
    }

    /// Starts from the index of the person, so that only what changed has to be read. Its time is
    /// kept: Git reads again whatever is not older than the index.
    pub(super) fn copy_index(&self) -> io::Result<()> {
        let theirs = self.repository.git.join("index");
        let ours = self.scratch.join("index");
        match fs::copy(&theirs, &ours) {
            Ok(_) => {
                let written = fs::metadata(&theirs)?.modified()?;
                fs::File::options()
                    .write(true)
                    .open(ours)?
                    .set_modified(written)
            }
            // A repository with nothing added yet.
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub(super) async fn write_tree(&self) -> Result<String, CoreError> {
        let id = self.run("index", &["write-tree"], Vec::new()).await?;
        Ok(String::from_utf8_lossy(&id).trim().to_owned())
    }

    /// The tree of the working folder.
    pub(super) async fn add_all(&self) -> Result<String, CoreError> {
        let add = ["add", "--all", "--ignore-errors"];
        for _ in 0..ADDED_AT_MOST {
            match self.run("index", &add, Vec::new()).await {
                Ok(_) => break,
                // A file that cannot be read is left out. One that goes away while Git looks at it
                // makes it give up on all of them, so it looks again.
                Err(CoreError::Git(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.write_tree().await
    }

    /// The files that differ between two trees.
    pub(super) async fn differences(&self, from: &str, to: &str) -> Result<Vec<Entry>, CoreError> {
        let args = [
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--no-abbrev",
            from,
            to,
        ];
        let raw = self.run("index", &args, Vec::new()).await?;
        let mut fields = raw.split(|byte| *byte == 0);
        let mut entries = Vec::new();
        while let (Some(meta), Some(path)) = (fields.next(), fields.next()) {
            let meta = String::from_utf8_lossy(meta);
            let mut meta = meta.trim_start_matches(':').split(' ');
            let mode = |text: Option<&str>| text.and_then(|text| u32::from_str_radix(text, 8).ok());
            let (old, new) = (mode(meta.next()), mode(meta.next()));
            let (was, is) = (meta.next(), meta.next());
            if old == Some(GITLINK) || new == Some(GITLINK) {
                continue;
            }
            // Paths that are not text cannot be shown.
            let Ok(path) = String::from_utf8(path.to_owned()) else {
                continue;
            };
            let there = |mode: &u32| *mode != 0;
            entries.push(Entry {
                path,
                before: old.filter(there).zip(was.map(str::to_owned)),
                after: new.filter(there).and(is.map(str::to_owned)),
            });
        }
        Ok(entries)
    }

    /// Writes into `folder` a copy of its own of the blobs, which the repository of the person may
    /// drop one day.
    pub(super) async fn keep(&self, blobs: &[&str], folder: &Path) -> Result<(), CoreError> {
        if blobs.is_empty() {
            return Ok(());
        }
        let pack = folder.join("pack");
        fs::create_dir_all(&pack)?;
        let name = pack.join("before");
        let name = name.to_string_lossy();
        let list = format!("{}\n", blobs.join("\n")).into_bytes();
        self.run("index", &["pack-objects", "-q", &name], list)
            .await?;
        Ok(())
    }

    /// A tree with these files as they were.
    pub(super) async fn tree_of(&self, files: &[Before]) -> Result<String, CoreError> {
        let mut list = Vec::new();
        for Before { path, blob } in files {
            if let Some((mode, id)) = blob {
                list.extend_from_slice(format!("{mode:06o} {id}\t{path}\0").as_bytes());
            }
        }
        self.tree("before", &["update-index", "-z", "--index-info"], list)
            .await
    }

    /// A tree with these files as they are on disk.
    pub(super) async fn tree_now(&self, files: &[Before]) -> Result<String, CoreError> {
        let mut list = Vec::new();
        for Before { path, .. } in files {
            list.extend_from_slice(path.as_bytes());
            list.push(0);
        }
        let args = ["update-index", "--add", "--remove", "-z", "--stdin"];
        self.tree("now", &args, list).await
    }

    async fn tree(&self, index: &str, fill: &[&str], list: Vec<u8>) -> Result<String, CoreError> {
        match self.run(index, fill, list).await {
            // A path that became something else is left out.
            Ok(_) | Err(CoreError::Git(_)) => {}
            Err(error) => return Err(error),
        }
        let id = self.run(index, &["write-tree"], Vec::new()).await?;
        Ok(String::from_utf8_lossy(&id).trim().to_owned())
    }

    /// The changes from one tree to another, renames found: the list of files, then their patches.
    pub(super) async fn patch(
        &self,
        from: &str,
        to: &str,
        context: Context<'_>,
    ) -> Result<Vec<u8>, CoreError> {
        let lines = match context {
            Context::Near => "--unified=3",
            Context::Whole(_) => "--unified=1000000",
        };
        let args = [
            "diff-tree",
            "-r",
            "-M",
            "-z",
            "--raw",
            "--patch",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            lines,
            from,
            to,
        ];
        self.run("index", &args, Vec::new()).await
    }

    async fn run(&self, index: &str, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>, CoreError> {
        let alternates = std::env::join_paths(&self.alternates).map_err(io::Error::other)?;
        let mut command = Command::new("git");
        process::without_window(&mut command);
        let mut child = command
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
            ])
            .args(["-c", "core.quotePath=false", "-c", BIG_FILE])
            .args(env::GIT_SETTINGS)
            .args(args)
            .current_dir(&self.repository.root)
            .env_clear()
            .envs(env::present(env::GIT))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_DIR", self.scratch.join("git"))
            .env("GIT_WORK_TREE", &self.repository.root)
            .env("GIT_INDEX_FILE", self.scratch.join(index))
            .env("GIT_OBJECT_DIRECTORY", self.scratch.join("objects"))
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", alternates)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let write = async {
            if let Some(mut stdin) = stdin {
                // One that ends without reading everything says why by how it ends.
                let _ = stdin.write_all(&input).await;
            }
        };
        let read = async {
            let mut output = Vec::new();
            if let Some(stdout) = stdout {
                stdout
                    .take(OUTPUT_LIMIT + 1)
                    .read_to_end(&mut output)
                    .await?;
            }
            Ok::<_, io::Error>(output)
        };
        let finished = timeout(PATIENCE, async {
            let ((), output) = tokio::join!(write, read);
            let output = output?;
            if output.len() as u64 > OUTPUT_LIMIT {
                return Err(CoreError::Git("too much output"));
            }
            if !child.wait().await?.success() {
                return Err(CoreError::Git("a command failed"));
            }
            Ok(output)
        });
        finished
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
    }
}
