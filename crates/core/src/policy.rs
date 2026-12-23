//! What an agent does by itself, what waits for the person and what it may not do. When in doubt
//! the person is asked: nothing passes because a case was forgotten.
//!
//! It changes nothing; it reads the file system only to follow links.

use std::{
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use anarchy_engine::{Action, Deed, Needs};
use anarchy_store::{Autonomy, Tools};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Allow,
    Ask,
    /// With what the agent is told.
    Refuse(&'static str),
}

const READS_ONLY: &str = "This agent only reads. Tell the person what should change instead.";
const OUTSIDE: &str = "This agent only reads files inside its folder.";

/// Links followed before a path is taken as one that cannot be known.
const MOST_LINKS: u32 = 40;

/// Names that change what runs later, on their own: version control, the settings of the agents
/// themselves, shells, editors and whatever keeps keys. Compared without regard to case.
const PROTECTED: &[&str] = &[
    ".git",
    ".gitconfig",
    ".gitmodules",
    ".gitattributes",
    ".githooks",
    ".husky",
    ".claude",
    ".codex",
    ".agents",
    ".mcp.json",
    ".ssh",
    ".config",
    ".local",
    ".direnv",
    ".envrc",
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".bash_logout",
    ".bash_aliases",
    ".profile",
    ".zshrc",
    ".zshenv",
    ".zprofile",
    ".zlogin",
    ".zlogout",
    ".inputrc",
    "config.fish",
    ".vimrc",
    ".exrc",
    ".nvimrc",
    ".vim",
    ".emacs",
    ".emacs.d",
    ".vscode",
    ".idea",
];

/// `attached` is where the files the person attached to this conversation are: reading there is
/// what they asked for, at every level.
pub(crate) const TOOL_OFF: &str = "This agent does not have this tool turned on. Do the part you \
    can, or say what you would need.";

/// What an agent may still do of what it could when its turn began: a permission taken away
/// holds from the next use of a tool, and one given holds from the next turn.
pub(crate) fn still(
    autonomy: Autonomy,
    tools: &Tools,
    now: (Autonomy, &Tools),
) -> (Autonomy, Tools) {
    let (autonomy_now, now) = now;
    let mut connectors = tools.connectors.clone();
    connectors.retain(|one| now.connectors.contains(one));
    let tools = Tools {
        files: tools.files && now.files,
        commands: tools.commands && now.commands,
        web: tools.web && now.web,
        browser: tools.browser && now.browser,
        calendar: tools.calendar && now.calendar,
        mail: tools.mail && now.mail,
        connectors,
        skills: tools.skills.clone(),
    };
    (autonomy.min(autonomy_now), tools)
}

pub(crate) fn judge(
    autonomy: Autonomy,
    tools: &Tools,
    folder: &Path,
    attached: &Path,
    action: &Action,
) -> Verdict {
    let has_tool = match action {
        Action::Read { .. } | Action::Search { .. } | Action::Write { .. } => tools.files,
        Action::Command { .. } => tools.commands,
        Action::Fetch { .. } | Action::WebSearch { .. } => tools.web,
        Action::Browser { .. } => tools.browser,
        // Giving an agent a connector or a secret is what turns these on.
        Action::Connector { .. }
        | Action::SecretRequest { .. }
        | Action::Own { .. }
        | Action::Outside { .. }
        | Action::Ask { .. }
        | Action::Other => true,
    };
    if !has_tool {
        return Verdict::Refuse(TOOL_OFF);
    }
    match action {
        // Reading what the team keeps changes nothing, and what is proposed waits for the person
        // in the memory itself.
        // Whom one may ask the person chose, and being asked gives nobody more than the asker has.
        Action::Own { .. } | Action::Ask { .. } => Verdict::Allow,
        Action::Read { path } => reading(autonomy, folder, attached, path, None),
        Action::Search { path, pattern } => {
            reading(autonomy, folder, attached, path, pattern.as_deref())
        }
        Action::Browser { deed, needs, .. } => browsing(autonomy, *deed, *needs),
        _ if autonomy == Autonomy::Read => Verdict::Refuse(READS_ONLY),
        // Nothing leaves without a yes, at any level.
        Action::Outside { .. } => Verdict::Ask,
        Action::Write { paths } => {
            let open = !paths.is_empty()
                && paths
                    .iter()
                    .all(|path| place(folder, path) == Place::Inside);
            allow_if(open)
        }
        Action::Command {
            command,
            cwd,
            escalated,
        } => {
            let cwd = cwd.as_deref().unwrap_or(".");
            allow_if(
                !escalated
                    && match autonomy {
                        Autonomy::Act => place(folder, cwd) != Place::Outside,
                        // Codex has no tool to read files: it reads them with commands.
                        _ => {
                            is_harmless(folder, cwd, command)
                                || (tools.files && shows_attached(attached, command))
                        }
                    },
            )
        }
        Action::WebSearch { .. } => Verdict::Allow,
        // Whatever a connector says of its tool, only the level of the agent counts.
        Action::Connector { .. } => allow_if(autonomy == Autonomy::Act),
        // An address can carry what was read to someone else, and a secret goes with it.
        Action::Fetch { .. } | Action::SecretRequest { .. } | Action::Other => Verdict::Ask,
    }
}

/// Looking goes by itself where the person let the agent be. A first visit and what is sent wait
/// for them below `act`, and what only they do waits at every level.
fn browsing(autonomy: Autonomy, deed: Deed, needs: Needs) -> Verdict {
    match needs {
        _ if autonomy == Autonomy::Read && deed.changes() => Verdict::Refuse(READS_ONLY),
        Needs::Nothing => Verdict::Allow,
        Needs::NewSite | Needs::Sends => allow_if(autonomy == Autonomy::Act),
        Needs::Person => Verdict::Ask,
    }
}

fn allow_if(is_open: bool) -> Verdict {
    if is_open {
        Verdict::Allow
    } else {
        Verdict::Ask
    }
}

fn reading(
    autonomy: Autonomy,
    folder: &Path,
    attached: &Path,
    path: &str,
    pattern: Option<&str>,
) -> Verdict {
    let leaves = pattern.is_some_and(|pattern| !stays_below(pattern));
    if !leaves && is_attached(attached, folder, path) {
        return Verdict::Allow;
    }
    match place(folder, path) {
        Place::Inside if !leaves => Verdict::Allow,
        Place::Protected if !leaves => Verdict::Ask,
        _ if autonomy == Autonomy::Read => Verdict::Refuse(OUTSIDE),
        _ => Verdict::Ask,
    }
}

/// Whether `path`, from `folder`, really leads into the folder of the attached files.
fn is_attached(attached: &Path, folder: &Path, path: &str) -> bool {
    let (Some(attached), Some(real)) = (resolve(attached, ""), resolve(folder, path)) else {
        return false;
    };
    real.starts_with(attached)
}

/// `cat` of attached files, named in full, and nothing else.
fn shows_attached(attached: &Path, command: &str) -> bool {
    let mut words = command.split(' ').filter(|word| !word.is_empty());
    is_plain(command)
        && words.next() == Some("cat")
        && words.clone().next().is_some()
        && words.all(|word| word.starts_with('/') && is_attached(attached, attached, word))
}

/// Whether there is nothing in a command that a shell would act on.
fn is_plain(command: &str) -> bool {
    command.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, ' ' | '.' | '_' | '/' | '@' | ':' | '=' | ',' | '+' | '-')
    })
}

/// Whether a pattern of files can only pick what is below where it starts.
fn stays_below(pattern: &str) -> bool {
    let alternatives_are_names = pattern.split('{').skip(1).all(|rest| {
        rest.split_once('}').is_some_and(|(group, _)| {
            group
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ',' | '_' | '-' | '*'))
        })
    });
    alternatives_are_names
        && !pattern.starts_with(['/', '~'])
        && !pattern.contains("..")
        && !pattern.contains("[.")
        && !pattern.contains('\\')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Inside,
    /// Inside, under a name that always asks.
    Protected,
    Outside,
}

fn place(folder: &Path, path: &str) -> Place {
    let (Some(real_folder), Some(real)) = (resolve(folder, ""), resolve(folder, path)) else {
        return Place::Outside;
    };
    let Ok(inside) = real.strip_prefix(&real_folder) else {
        return Place::Outside;
    };
    // The name asked for counts too: a link called `.envrc` is still read as one.
    let asked = Path::new(path);
    let asked = asked.strip_prefix(folder).unwrap_or(asked);
    if is_protected(inside) || is_protected(asked) {
        Place::Protected
    } else {
        Place::Inside
    }
}

fn is_protected(path: &Path) -> bool {
    path.components().any(|part| match part {
        Component::Normal(name) => name.to_str().is_none_or(|name| {
            PROTECTED
                .iter()
                .any(|protected| name.eq_ignore_ascii_case(protected))
        }),
        _ => false,
    })
}

/// Where a path really leads, from `folder`: every link on the way is followed, also the ones that
/// lead to nothing yet. Absent when that cannot be known.
pub(crate) fn resolve(folder: &Path, path: &str) -> Option<PathBuf> {
    // Left to a shell or a tool to expand, it could be anywhere.
    if path.starts_with('~') {
        return None;
    }
    let mut real = PathBuf::new();
    let mut links = 0;
    follow(&mut real, &folder.join(path), &mut links)?;
    Some(real)
}

fn follow(real: &mut PathBuf, path: &Path, links: &mut u32) -> Option<()> {
    for part in path.components() {
        match part {
            Component::RootDir => *real = PathBuf::from("/"),
            Component::CurDir => {}
            // Right after following links, so it leaves where they led.
            Component::ParentDir => {
                real.pop();
            }
            Component::Normal(name) => {
                real.push(name);
                match fs::symlink_metadata(&*real) {
                    Ok(found) if found.is_symlink() => {
                        *links += 1;
                        if *links > MOST_LINKS {
                            return None;
                        }
                        let target = fs::read_link(&*real).ok()?;
                        real.pop();
                        follow(real, &target, links)?;
                    }
                    Ok(_) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            ErrorKind::NotFound | ErrorKind::NotADirectory
                        ) => {}
                    Err(_) => return None,
                }
            }
            Component::Prefix(_) => return None,
        }
    }
    Some(())
}

/// A command from a very short list, with nothing a shell would act on, that only tells what is in
/// the folder. Many options of these programs write files or start other programs, so only the
/// ones listed here pass.
fn is_harmless(folder: &Path, cwd: &str, command: &str) -> bool {
    if !is_plain(command) || place(folder, cwd) != Place::Inside {
        return false;
    }
    let mut words = command.split(' ').filter(|word| !word.is_empty());
    let (options, is_git): (&[&str], bool) = match words.next() {
        Some("pwd") => return words.next().is_none(),
        Some("ls") => (&[], false),
        Some("git") if owns_repository(folder, cwd) => match words.next() {
            Some("status") => (&["-s", "--short", "-b", "--branch", "--porcelain"], true),
            Some("diff") => (
                &[
                    "--stat",
                    "--cached",
                    "--staged",
                    "--name-only",
                    "--name-status",
                    "--numstat",
                    "--no-color",
                ],
                true,
            ),
            Some("log") => (
                &[
                    "--oneline",
                    "--stat",
                    "--graph",
                    "--decorate",
                    "--name-only",
                    "--name-status",
                    "--all",
                    "-n",
                ],
                true,
            ),
            _ => return false,
        },
        _ => return false,
    };
    words.all(|word| match word.strip_prefix('-') {
        Some(short) if is_git => {
            options.contains(&word)
                || (!short.is_empty() && short.bytes().all(|b| b.is_ascii_digit()))
        }
        Some(short) => !short.is_empty() && short.chars().all(|c| "laAhR1trSFd".contains(c)),
        None => {
            // `=name` is a path of a program to zsh, `:` begins a special path to git.
            !word.starts_with(['/', '=', ':'])
                && !word.contains("..")
                && resolve(folder, cwd).is_some_and(|cwd| {
                    place(folder, &cwd.join(word).to_string_lossy()) == Place::Inside
                })
        }
    })
}

/// Whether git, run in `cwd`, reads the repository of the folder: not one above it, and not one
/// left somewhere inside it with settings of its own.
fn owns_repository(folder: &Path, cwd: &str) -> bool {
    let (Some(folder), Some(cwd)) = (resolve(folder, ""), resolve(folder, cwd)) else {
        return false;
    };
    let nearest = cwd.ancestors().find(|at| at.join(".git").exists());
    nearest == Some(folder.as_path())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use anyhow::Result;
    use tempfile::TempDir;

    use super::*;

    const ALL: Tools = Tools {
        files: true,
        commands: true,
        web: true,
        browser: true,
        calendar: false,
        mail: false,
        connectors: Vec::new(),
        skills: Vec::new(),
    };
    const LEVELS: [Autonomy; 3] = [Autonomy::Read, Autonomy::Ask, Autonomy::Act];
    const NO: Verdict = Verdict::Refuse("");

    /// A project with a repository, a way out through a link and a harmless link.
    fn project() -> Result<(TempDir, PathBuf)> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("app");
        fs::create_dir_all(folder.join(".git"))?;
        fs::create_dir_all(folder.join("src"))?;
        fs::create_dir_all(folder.join("vendor/lib/.git"))?;
        fs::create_dir(root.path().join("other"))?;
        symlink(root.path().join("other"), folder.join("out"))?;
        symlink(root.path().join("other/not-there"), folder.join("dangling"))?;
        symlink(folder.join(".git"), folder.join("innocent"))?;
        symlink("src", folder.join("code"))?;
        Ok((root, folder))
    }

    /// Refusals are compared without their text.
    fn verdicts(folder: &Path, tools: &Tools, action: &Action) -> [Verdict; 3] {
        verdicts_with(folder, Path::new("/nothing/attached"), tools, action)
    }

    fn verdicts_with(
        folder: &Path,
        attached: &Path,
        tools: &Tools,
        action: &Action,
    ) -> [Verdict; 3] {
        LEVELS.map(
            |level| match judge(level, tools, folder, attached, action) {
                Verdict::Refuse(_) => NO,
                other => other,
            },
        )
    }

    fn read(path: &str) -> Action {
        Action::Read {
            path: path.to_owned(),
        }
    }

    fn write(path: &str) -> Action {
        Action::Write {
            paths: vec![path.to_owned()],
        }
    }

    fn command(command: &str) -> Action {
        Action::Command {
            command: command.to_owned(),
            cwd: None,
            escalated: false,
        }
    }

    fn search(pattern: &str) -> Action {
        Action::Search {
            path: ".".to_owned(),
            pattern: Some(pattern.to_owned()),
        }
    }

    #[test]
    fn files_are_judged_by_where_they_really_are() -> Result<()> {
        let (_root, folder) = project()?;
        let inside = folder.join("src/a.rs").display().to_string();
        let [open_read, open_write] = [[Verdict::Allow; 3], [NO, Verdict::Allow, Verdict::Allow]];
        let [closed_read, closed_write] = [[NO, Verdict::Ask, Verdict::Ask]; 2];
        let protected_read = [Verdict::Ask; 3];

        for path in ["src/a.rs", "new/deep/file", "code/a.rs", ".", &inside] {
            assert_eq!(verdicts(&folder, &ALL, &read(path)), open_read, "{path}");
            assert_eq!(verdicts(&folder, &ALL, &write(path)), open_write, "{path}");
        }
        for path in [
            "/etc/passwd",
            "../other/a",
            "src/../../other",
            "out/a",
            "dangling",
            "out/../x",
            "~/.bashrc",
            "~",
        ] {
            assert_eq!(verdicts(&folder, &ALL, &read(path)), closed_read, "{path}");
            assert_eq!(
                verdicts(&folder, &ALL, &write(path)),
                closed_write,
                "{path}"
            );
        }
        for path in [
            ".git/config",
            "vendor/lib/.git/config",
            "innocent/config",
            ".GIT/config",
            ".claude/settings.json",
            "src/.codex/rules",
            ".bashrc",
            "deep/.zshrc",
            ".envrc",
            ".vscode/tasks.json",
        ] {
            assert_eq!(
                verdicts(&folder, &ALL, &read(path)),
                protected_read,
                "{path}"
            );
            assert_eq!(
                verdicts(&folder, &ALL, &write(path)),
                closed_write,
                "{path}"
            );
        }
        let none = Action::Write { paths: Vec::new() };
        assert_eq!(verdicts(&folder, &ALL, &none), closed_write);
        let mixed = Action::Write {
            paths: vec!["src/a.rs".to_owned(), "/etc/hosts".to_owned()],
        };
        assert_eq!(verdicts(&folder, &ALL, &mixed), closed_write);
        Ok(())
    }

    #[test]
    fn what_was_attached_to_this_conversation_is_read_without_asking() -> Result<()> {
        let (root, folder) = project()?;
        let files = root.path().join("files");
        let attached = files.join("c1");
        fs::create_dir_all(&attached)?;
        fs::create_dir(files.join("c2"))?;
        symlink(root.path().join("other"), attached.join("out"))?;
        let at = |name: &str| files.join(name).display().to_string();
        let judged = |action: &Action| verdicts_with(&folder, &attached, &ALL, action);
        let cat = |line: String| command(&format!("cat {line}"));
        let closed = [NO, Verdict::Ask, Verdict::Ask];

        let own = at("c1/a.txt");
        assert_eq!(judged(&read(&own)), [Verdict::Allow; 3]);
        let listing = Action::Search {
            path: at("c1"),
            pattern: Some("*".to_owned()),
        };
        assert_eq!(judged(&listing), [Verdict::Allow; 3]);
        assert_eq!(
            judged(&cat(own.clone())),
            [NO, Verdict::Allow, Verdict::Allow]
        );
        for path in [at("c2/b.txt"), at("c1/../c2/b.txt"), at("c1/out/x"), at("")] {
            assert_eq!(judged(&read(&path)), closed, "{path}");
            let found = judged(&cat(format!("{own} {path}")));
            assert_eq!(found, [NO, Verdict::Ask, Verdict::Allow], "{path}");
        }
        // Only reading is open.
        assert_eq!(judged(&write(&own)), closed);
        for line in [format!("-v {own}"), format!("{own} > x"), String::new()] {
            let found = judged(&cat(line));
            assert_eq!(found, [NO, Verdict::Ask, Verdict::Allow]);
        }
        let no_files = Tools {
            files: false,
            ..ALL
        };
        let found = verdicts_with(&folder, &attached, &no_files, &read(&own));
        assert_eq!(found, [NO; 3]);
        let found = verdicts_with(&folder, &attached, &no_files, &cat(own));
        assert_eq!(found, [NO, Verdict::Ask, Verdict::Allow]);
        Ok(())
    }

    #[test]
    fn a_pattern_may_not_climb_out() -> Result<()> {
        let (_root, folder) = project()?;

        for pattern in ["**/*.rs", "*.{ts,tsx}", "src/[ab]*"] {
            let found = verdicts(&folder, &ALL, &search(pattern));
            assert_eq!(found, [Verdict::Allow; 3], "{pattern}");
        }
        for pattern in [
            "/etc/*",
            "../*",
            "~/*",
            "{/etc,src}/*",
            "{..,a}/*",
            "{a,{b}}",
            "[.][.]/*",
            "\\.\\./x",
        ] {
            let found = verdicts(&folder, &ALL, &search(pattern));
            assert_eq!(found, [NO, Verdict::Ask, Verdict::Ask], "{pattern}");
        }
        Ok(())
    }

    #[test]
    fn only_a_few_plain_commands_pass_without_asking() -> Result<()> {
        let (_root, folder) = project()?;
        let by_level = |harmless| {
            let asked = if harmless {
                Verdict::Allow
            } else {
                Verdict::Ask
            };
            [NO, asked, Verdict::Allow]
        };

        for line in [
            "pwd",
            "ls",
            "ls -la src",
            "git status",
            "git status --short -b",
            "git diff --stat src/a.rs",
            "git diff --cached",
            "git log --oneline -n 5",
            "git log -20 --graph",
        ] {
            let found = verdicts(&folder, &ALL, &command(line));
            assert_eq!(found, by_level(true), "{line}");
        }
        for line in [
            "pwd -P",
            "cat src/a.rs",
            "ls /etc",
            "ls ..",
            "ls out",
            "ls .git",
            "ls ~",
            "ls *",
            "ls =sh",
            "ls --color=always",
            "ls -L",
            "ls; rm -rf .",
            "ls && make",
            "ls | sh",
            "ls > a",
            "ls $(make)",
            "ls `make`",
            "ls\nmake",
            "ls 'a'",
            "git",
            "git push",
            "git -c core.pager=sh log",
            "git diff --output=a",
            "git diff --ext-diff",
            "git diff /etc/passwd /dev/null",
            "git diff :/",
            "git log -p",
            "git status --porcelain=v2",
            "./ls",
            "/bin/ls",
            "PATH=. ls",
            "make",
        ] {
            let found = verdicts(&folder, &ALL, &command(line));
            assert_eq!(found, by_level(false), "{line}");
        }
        Ok(())
    }

    #[test]
    fn git_passes_only_in_the_repository_of_the_folder() -> Result<()> {
        let (root, folder) = project()?;
        let at = |cwd: &str| Action::Command {
            command: "git status".to_owned(),
            cwd: Some(cwd.to_owned()),
            escalated: false,
        };
        let asks = [NO, Verdict::Ask, Verdict::Allow];

        assert_eq!(
            verdicts(&folder, &ALL, &at("src")),
            [NO, Verdict::Allow, Verdict::Allow]
        );
        assert_eq!(verdicts(&folder, &ALL, &at("vendor/lib")), asks);
        assert_eq!(verdicts(root.path(), &ALL, &command("git status")), asks);
        Ok(())
    }

    #[test]
    fn leaving_the_folder_or_the_sandbox_asks_even_one_that_acts() -> Result<()> {
        let (_root, folder) = project()?;
        let asks = [NO, Verdict::Ask, Verdict::Ask];
        for (cwd, escalated) in [(Some("/etc"), false), (Some("out"), false), (None, true)] {
            let action = Action::Command {
                command: "ls".to_owned(),
                cwd: cwd.map(str::to_owned),
                escalated,
            };
            assert_eq!(verdicts(&folder, &ALL, &action), asks, "{cwd:?}");
        }
        Ok(())
    }

    #[test]
    fn the_web_and_what_is_not_known() -> Result<()> {
        let (_root, folder) = project()?;
        let fetch = Action::Fetch {
            url: "https://example.com".to_owned(),
        };
        let search = Action::WebSearch {
            query: "x".to_owned(),
        };

        assert_eq!(
            verdicts(&folder, &ALL, &fetch),
            [NO, Verdict::Ask, Verdict::Ask]
        );
        assert_eq!(
            verdicts(&folder, &ALL, &search),
            [NO, Verdict::Allow, Verdict::Allow]
        );
        assert_eq!(
            verdicts(&folder, &ALL, &Action::Other),
            [NO, Verdict::Ask, Verdict::Ask]
        );
        let memory = Action::Own {
            about: "Pix".to_owned(),
        };
        assert_eq!(verdicts(&folder, &ALL, &memory), [Verdict::Allow; 3]);
        Ok(())
    }

    #[test]
    fn a_connector_follows_the_level_and_a_secret_always_asks() -> Result<()> {
        let (_root, folder) = project()?;
        let connector = Action::Connector {
            connector: "CRM".to_owned(),
            tool: "search".to_owned(),
        };
        let request = Action::SecretRequest {
            line: "GET https://example.com".to_owned(),
            written: String::new(),
        };

        assert_eq!(
            verdicts(&folder, &ALL, &connector),
            [NO, Verdict::Ask, Verdict::Allow]
        );
        assert_eq!(
            verdicts(&folder, &ALL, &request),
            [NO, Verdict::Ask, Verdict::Ask]
        );
        Ok(())
    }

    #[test]
    fn a_tool_that_is_off_is_refused() -> Result<()> {
        let (_root, folder) = project()?;
        let off = Tools {
            files: false,
            commands: false,
            web: false,
            browser: false,
            calendar: false,
            mail: false,
            connectors: Vec::new(),
            skills: Vec::new(),
        };
        for action in [
            read("src/a.rs"),
            write("src/a.rs"),
            search("*"),
            command("ls"),
            Action::Fetch { url: String::new() },
            Action::WebSearch {
                query: String::new(),
            },
        ] {
            assert_eq!(verdicts(&folder, &off, &action), [NO; 3], "{action:?}");
        }
        Ok(())
    }

    #[test]
    fn the_browser_asks_for_a_new_site_and_for_what_is_sent() {
        let judged = |autonomy, deed, needs| {
            let action = Action::Browser {
                deed,
                on: String::new(),
                at: String::new(),
                needs,
            };
            judge(autonomy, &ALL, Path::new("/"), Path::new("/none"), &action)
        };
        for (autonomy, first_visit) in [
            (Autonomy::Read, Verdict::Ask),
            (Autonomy::Ask, Verdict::Ask),
            (Autonomy::Act, Verdict::Allow),
        ] {
            assert_eq!(judged(autonomy, Deed::Open, Needs::NewSite), first_visit);
            assert_eq!(judged(autonomy, Deed::Look, Needs::Nothing), Verdict::Allow);
            // A password, a code and a payment wait for the person at every level.
            let secret = judged(autonomy, Deed::Look, Needs::Person);
            assert_eq!(secret, Verdict::Ask);
        }
        assert_eq!(
            judged(Autonomy::Ask, Deed::Click, Needs::Sends),
            Verdict::Ask
        );
        assert_eq!(
            judged(Autonomy::Act, Deed::Click, Needs::Sends),
            Verdict::Allow
        );
        assert_eq!(
            judged(Autonomy::Read, Deed::Click, Needs::Nothing),
            Verdict::Refuse(READS_ONLY)
        );
    }
}
