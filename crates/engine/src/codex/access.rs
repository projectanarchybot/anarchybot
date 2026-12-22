//! What a thread may touch by itself, and how Codex is kept from deciding that on its own.

use std::{
    env, fs, io,
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};

/// How much Codex asks before doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CodexAccess {
    /// Commands run without asking, in a sandbox that reads the working folder and nothing more.
    /// Everything else is refused by Codex itself.
    #[default]
    ReadFolder,
    /// The same sandbox, but changing files asks, and so does leaving the sandbox.
    AskToChange,
    /// Every command and every change asks. What is allowed runs in a sandbox that writes only in
    /// the working folder, and leaving it asks again.
    AskEverything,
}

/// The permission profile made here.
const PROFILE: &str = "anarchy";

impl CodexAccess {
    pub(super) fn approval_policy(self) -> &'static str {
        match self {
            Self::ReadFolder => "never",
            Self::AskToChange => "on-request",
            Self::AskEverything => "untrusted",
        }
    }

    pub(super) fn sandbox(self) -> Option<&'static str> {
        (self == Self::AskEverything).then_some("workspace-write")
    }
}

/// The settings of one thread. `package` is where Codex itself is installed, which its sandbox has
/// to read to run anything, and `read_also` what else it may read.
pub(super) fn thread_config(
    cwd: &Path,
    access: CodexAccess,
    shell: bool,
    web: bool,
    package: Option<&Path>,
    read_also: &[PathBuf],
) -> Value {
    // A trusted folder may bring rules that run commands without asking, and Codex trusts by
    // itself the folder it may write in. So the folder and all above it are said not to be.
    let untrusted: Map<_, _> = cwd
        .ancestors()
        .map(|folder| {
            let folder = folder.to_string_lossy().into_owned();
            (folder, json!({"trust_level": "untrusted"}))
        })
        .collect();
    let mut config = json!({
        "projects": untrusted,
        "project_root_markers": [],
        "features": {
            "shell_tool": shell,
            // These read files or start work that never asks.
            "view_image": false,
            "multi_agent": false,
            "goals": false,
        },
        "web_search": if web { "live" } else { "disabled" },
    });
    if access != CodexAccess::AskEverything {
        let mut filesystem = json!({":minimal": "read", ":workspace_roots": {".": "read"}});
        for folder in package
            .into_iter()
            .chain(read_also.iter().map(PathBuf::as_path))
        {
            filesystem[folder.to_string_lossy().as_ref()] = "read".into();
        }
        config["default_permissions"] = PROFILE.into();
        config["permissions"] = json!({PROFILE: {"filesystem": filesystem}});
    }
    config
}

/// The folder Codex runs from: the package of the launcher script, or the folder of the binary.
pub(super) fn package_of(program: &Path) -> Option<PathBuf> {
    let found = if program.components().count() > 1 {
        program.to_owned()
    } else {
        let paths = env::var_os("PATH")?;
        env::split_paths(&paths)
            .map(|folder| folder.join(program))
            .find(|path| path.is_file())?
    };
    let real = fs::canonicalize(found).ok()?;
    let folder = real.parent()?;
    let is_launcher = real.extension().is_some_and(|extension| extension == "js");
    let package = if is_launcher {
        folder.parent()?
    } else {
        folder
    };
    Some(package.to_owned())
}

/// Makes `home` a Codex home that shares only the account of the person. Their own settings,
/// rules, hooks and servers would let things run without asking.
///
/// # Errors
///
/// Fails when the folder cannot be prepared.
pub fn private_home(home: &Path) -> io::Result<()> {
    const ACCOUNT: &str = "auth.json";

    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(home)?;
    for name in ["config.toml", "hooks.json"] {
        ignore_missing(fs::remove_file(home.join(name)))?;
    }
    ignore_missing(fs::remove_dir_all(home.join("rules")))?;

    let theirs = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".codex")));
    let Some(theirs) = theirs.filter(|theirs| theirs != home) else {
        return Ok(());
    };
    let link = home.join(ACCOUNT);
    match fs::symlink_metadata(&link) {
        // Codex wrote a newer account over the link: that one stays.
        Ok(found) if !found.is_symlink() => return Ok(()),
        Ok(_) => fs::remove_file(&link)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    symlink(theirs.join(ACCOUNT), link)
}

fn ignore_missing(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(access: CodexAccess) -> Value {
        thread_config(
            Path::new("/work/app"),
            access,
            true,
            false,
            Some(Path::new("/opt/codex")),
            &[PathBuf::from("/data/files/c1")],
        )
    }

    #[test]
    fn never_trusts_the_folder_nor_what_is_above_it() {
        let config = config(CodexAccess::AskEverything);

        for folder in ["/work/app", "/work", "/"] {
            assert_eq!(config["projects"][folder]["trust_level"], "untrusted");
        }
        assert_eq!(config["web_search"], "disabled");
        assert!(config["permissions"].is_null());
    }

    #[test]
    fn what_runs_unasked_reads_only_the_folder() {
        for access in [CodexAccess::ReadFolder, CodexAccess::AskToChange] {
            let filesystem = &config(access)["permissions"][PROFILE]["filesystem"];

            assert_eq!(filesystem[":workspace_roots"]["."], "read", "{access:?}");
            assert_eq!(filesystem["/opt/codex"], "read");
            assert_eq!(filesystem["/data/files/c1"], "read");
            assert_eq!(filesystem.as_object().map(Map::len), Some(4));
        }
    }
}
