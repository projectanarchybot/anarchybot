//! What a program started for the server sees: what the server said, with everything that is of
//! one account said again by the account of the bots.

use std::{
    env,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

/// What says where an account keeps its things and who it is.
const PERSONAL: [&str; 10] = [
    "USERPROFILE",
    "HOME",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "USERNAME",
    "TEMP",
    "TMP",
    "CODEX_HOME",
];

/// Of one account's `own` variables and those `given` by the server, those of the program. A folder
/// the server names is kept when it is in the home of the bots, which is where it puts the accounts
/// the person added; any other would be one they cannot open.
pub(super) fn of(
    own: impl IntoIterator<Item = (OsString, OsString)>,
    given: &[(OsString, OsString)],
    home: &Path,
) -> Vec<(OsString, OsString)> {
    let mut seen: Vec<(OsString, OsString)> = own.into_iter().collect();
    for (name, value) in given {
        let (name_is, theirs) = (upper(name), below(Path::new(value), home));
        match name_is.as_str() {
            "PATH" => put(&mut seen, name, path(value, home)),
            // Where it is by itself: said, Claude Code would keep its account elsewhere.
            "CLAUDE_CONFIG_DIR" if Path::new(value) == home.join(".claude") => {}
            "CLAUDE_CONFIG_DIR" if !theirs => {}
            "CODEX_HOME" if !theirs => put(&mut seen, name, home.join(".codex").into()),
            personal if PERSONAL.contains(&personal) && !theirs => {}
            _ => put(&mut seen, name, value.clone()),
        }
    }
    seen
}

/// The value of the variable `name`, however it is written.
pub(super) fn value<'a>(env: &'a [(OsString, OsString)], name: &str) -> Option<&'a OsStr> {
    env.iter()
        .find(|(one, _)| upper(one) == name)
        .map(|(_, value)| value.as_os_str())
}

fn upper(name: &OsStr) -> String {
    name.to_string_lossy().to_ascii_uppercase()
}

fn put(env: &mut Vec<(OsString, OsString)>, name: &OsStr, value: OsString) {
    let name_is = upper(name);
    env.retain(|(one, _)| upper(one) != name_is);
    env.push((name.to_owned(), value));
}

/// Whether `folder` is `home` or inside it, in any case and with nothing that goes back up.
fn below(folder: &Path, home: &Path) -> bool {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    let up = folder
        .components()
        .any(|part| part == std::path::Component::ParentDir);
    !up && lower(folder).starts_with(lower(home))
}

/// The tools put for the bots come first, then what the server looks in.
fn path(given: &OsStr, home: &Path) -> OsString {
    let first = home.join(".local").join("bin");
    let all = std::iter::once(first).chain(env::split_paths(given));
    env::join_paths(all).unwrap_or_else(|_| given.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(all: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        all.iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect()
    }

    #[test]
    fn what_is_of_the_account_of_the_server_is_said_again_by_the_one_of_the_bots() {
        let home = Path::new("/bots");
        let own = pairs(&[("USERPROFILE", "/bots"), ("TEMP", "/bots/temp")]);
        let given = pairs(&[
            ("UserProfile", "/data/home"),
            ("TEMP", "/data/tmp"),
            ("CODEX_HOME", "/data/codex"),
            ("CLAUDE_CONFIG_DIR", "/bots/.claude"),
            ("HOME", "/bots/.anarchy-accounts/../../data"),
            ("ANARCHY_BOT", "nina"),
        ]);

        let seen = of(own, &given, home);

        let read =
            |name: &str| value(&seen, name).map(|value| value.to_string_lossy().into_owned());
        assert_eq!(read("USERPROFILE").as_deref(), Some("/bots"));
        assert_eq!(read("TEMP").as_deref(), Some("/bots/temp"));
        let codex = home.join(".codex").to_string_lossy().into_owned();
        assert_eq!(read("CODEX_HOME"), Some(codex));
        assert_eq!(read("CLAUDE_CONFIG_DIR"), None);
        assert_eq!(read("HOME"), None, "a way out of the home of the bots");
        assert_eq!(read("ANARCHY_BOT").as_deref(), Some("nina"));
    }

    #[test]
    fn an_account_the_person_added_keeps_its_folder_and_the_tools_of_the_bots_come_first() {
        let home = Path::new("/bots");
        let account = "/bots/.anarchy-accounts/work";
        let given = pairs(&[("CLAUDE_CONFIG_DIR", account), ("PATH", "/usr/bin")]);

        let seen = of(pairs(&[("Path", "/other")]), &given, home);

        let read =
            |name: &str| value(&seen, name).map(|value| value.to_string_lossy().into_owned());
        assert_eq!(read("CLAUDE_CONFIG_DIR").as_deref(), Some(account));
        let path = read("PATH").unwrap_or_default();
        let bin = home
            .join(".local")
            .join("bin")
            .to_string_lossy()
            .into_owned();
        assert!(path.starts_with(&bin) && path.contains("/usr/bin") && !path.contains("/other"));
    }
}
