//! How paths and shell lines are read on Windows, where one file has many names: with either
//! slash, in any case, by a short name, with dots or spaces after it, through a junction, as a
//! stream of another or as a device. What is not plainly understood leads nowhere, and so is
//! asked about or refused.

use std::{
    borrow::Cow,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf, Prefix},
};

use anarchy_platform::files;

/// What a command line may hold, beside letters and digits, and still mean only what it says.
/// PowerShell joins what a comma separates and spreads what `@` names, so neither is here.
pub(super) const PLAIN: &str = " ._/:=+-";

/// Whether a pattern names a place by a way only this system has: a drive or a stream.
pub(super) fn names_another_place(pattern: &str) -> bool {
    pattern.contains(':')
}

/// A path that begins at the root of whatever drive one is on, said with the drive of `from`.
pub(super) fn on_drive<'a>(from: &Path, path: &'a str) -> Cow<'a, str> {
    let rooted = matches!(path.as_bytes(), [b'\\' | b'/', rest @ ..]
        if !matches!(rest.first(), Some(b'\\' | b'/')));
    match from.components().next() {
        Some(Component::Prefix(drive)) if rooted => {
            format!("{}{path}", drive.as_os_str().to_string_lossy()).into()
        }
        _ => path.into(),
    }
}

/// Where `full`, the folder and the `asked` path together, really leads.
pub(super) fn real(full: &Path, asked: &str) -> Option<PathBuf> {
    if !is_sound(asked) {
        return None;
    }
    let mut real = PathBuf::new();
    let mut linked = false;
    for part in full.components() {
        match part {
            // A folder of the network could be led anywhere by the other side.
            Component::Prefix(prefix) => {
                if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                    return None;
                }
                real.push(part);
            }
            Component::RootDir => real.push(part),
            Component::CurDir => {}
            // Windows takes `..` from what is written before it follows any link, and others
            // follow first: after a link the two lead to different places.
            Component::ParentDir => {
                if linked {
                    return None;
                }
                real.pop();
            }
            Component::Normal(name) => {
                real.push(name);
                match fs::symlink_metadata(&real) {
                    // The system gives the long name, in the case it was made with, with links
                    // and junctions followed. One that leads nowhere cannot be known.
                    Ok(found) => {
                        linked |= found.is_symlink();
                        real = files::canonicalize(&real).ok()?;
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(_) => return None,
                }
            }
        }
    }
    Some(real)
}

/// Whether a path means what it reads: on a drive said in full or relative to the folder, and
/// made only of names that name a file.
fn is_sound(path: &str) -> bool {
    let rest = match path.as_bytes() {
        [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic() => &path[3..],
        // A share, a device, or whatever drive the server happens to be on.
        [b'\\' | b'/', ..] => return false,
        _ => path,
    };
    rest.split(['\\', '/'])
        .all(|name| matches!(name, "" | "." | "..") || is_name(name))
}

fn is_name(name: &str) -> bool {
    // Dots and spaces at the end are dropped by the system, a colon names a stream of a file or
    // a drive.
    !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c < ' ' || r#":<>"|?*"#.contains(c))
        && !is_device(name)
}

/// The names that stand for devices, in any folder and with any extension.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end_matches(' ').to_ascii_uppercase();
    let numbered = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || numbered.is_some_and(|number| {
        let mut digits = number.chars();
        matches!(digits.next(), Some('0'..='9' | '¹' | '²' | '³')) && digits.next().is_none()
    })
}

/// A junction, made without any special right, as anything running as the person can.
#[cfg(test)]
pub(crate) fn junction(link: &Path, target: &Path) -> anyhow::Result<()> {
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .status()?;
    anyhow::ensure!(made.success(), "no junction");
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use tempfile::TempDir;

    use super::{
        super::{Place, bare_project, is_plain, place, stays_below},
        *,
    };

    /// A project with a repository and a secret beside it.
    fn project() -> Result<(TempDir, PathBuf)> {
        let (root, folder) = bare_project()?;
        fs::create_dir(folder.join(".githooks"))?;
        fs::write(folder.join("src").join("a.rs"), "")?;
        fs::write(root.path().join("other").join("secret"), "")?;
        Ok((root, folder))
    }

    fn all(folder: &Path, expected: Place, paths: &[&str]) {
        for path in paths {
            assert_eq!(place(folder, path), expected, "{path:?}");
        }
    }

    #[test]
    fn either_slash_and_any_case_name_the_same_file() -> Result<()> {
        let (_root, folder) = project()?;
        let whole = folder.join("src").join("a.rs").display().to_string();
        let shouted = whole.to_uppercase();

        all(
            &folder,
            Place::Inside,
            &[
                r"src\a.rs",
                "src/a.rs",
                r"SRC\A.RS",
                r".\new\file",
                &whole,
                &shouted,
            ],
        );
        all(
            &folder,
            Place::Protected,
            &[
                r".GIT\config",
                ".Git/config",
                r"src\..\.gIt\HEAD",
                r".CLAUDE\settings.json",
            ],
        );
        Ok(())
    }

    #[test]
    fn shares_devices_and_other_drives_are_outside() -> Result<()> {
        let (_root, folder) = project()?;
        let whole = folder.join("src").display().to_string();
        let verbatim = format!(r"\\?\{whole}");
        let device = format!(r"\\.\{whole}");

        all(
            &folder,
            Place::Outside,
            &[
                &verbatim,
                &device,
                r"\\localhost\c$\Windows",
                "//localhost/c$/Windows",
                r"\\.\pipe\x",
                r"\Windows\win.ini",
                "/etc/passwd",
                r"Q:\secret",
                r"C:\Windows\win.ini",
                // Relative to where the server last was on that drive.
                "C:secret",
                "C:",
                r"c:..\other\secret",
                r"..\other\secret",
                r"src\..\..\other",
                "~",
            ],
        );
        Ok(())
    }

    #[test]
    fn streams_reserved_names_and_trailing_marks_are_outside() -> Result<()> {
        let (_root, folder) = project()?;

        all(
            &folder,
            Place::Outside,
            &[
                r"src\a.rs:hidden",
                r"src\a.rs::$DATA",
                r".git::$INDEX_ALLOCATION\config",
                ".git:x",
                "NUL",
                "nul.txt",
                r"src\CON",
                "con .rs",
                "AUX",
                "COM1",
                "lpt9.log",
                "COM¹",
                "CONOUT$",
                // The system drops what is at the end, and would reach `.git` and `..`.
                r".git.\config",
                r".git \config",
                r".git. . \config",
                r".. \other\secret",
                r"...\x",
                "src/a.rs.",
                "a?b",
                "a*b",
                "a\u{1}b",
            ],
        );
        all(
            &folder,
            Place::Inside,
            &["console.log", "com10", "nullable.rs"],
        );
        Ok(())
    }

    #[test]
    fn a_short_name_is_read_as_the_long_one() -> Result<()> {
        let (_root, folder) = project()?;
        ensure!(
            folder.join("GITHOO~1").exists(),
            "short names are off on this drive: `fsutil 8dot3name set C: 0` turns them on"
        );

        all(
            &folder,
            Place::Protected,
            &[r"GITHOO~1\pre-commit", r"githoo~1"],
        );
        Ok(())
    }

    #[test]
    fn junctions_are_followed_to_where_they_lead() -> Result<()> {
        let (root, folder) = project()?;
        junction(&folder.join("out"), &root.path().join("other"))?;
        junction(&folder.join("innocent"), &folder.join(".git"))?;
        junction(&folder.join("code"), &folder.join("src"))?;
        junction(&folder.join("gone"), &root.path().join("other"))?;
        fs::create_dir(root.path().join("later"))?;
        junction(&folder.join("dangling"), &root.path().join("later"))?;
        fs::remove_dir(root.path().join("later"))?;

        all(
            &folder,
            Place::Outside,
            &[
                "out",
                r"out\secret",
                r"OUT\new",
                r"gone\x",
                r"dangling\x",
                // Where it leads depends on who reads it.
                r"code\..\x",
                r"out\..\app\src",
            ],
        );
        all(&folder, Place::Protected, &[r"innocent\config"]);
        all(&folder, Place::Inside, &[r"code\a.rs"]);
        Ok(())
    }

    #[test]
    fn a_pattern_may_not_name_a_drive_or_climb_out() {
        for pattern in [
            "C:/Windows/*",
            "C:*",
            "a:b",
            r"..\*",
            r"\Windows\*",
            "{C:,a}/*",
        ] {
            assert!(!stays_below(pattern), "{pattern}");
        }
        assert!(stays_below("**/*.rs"));
    }

    #[test]
    fn a_shell_line_with_what_powershell_reads_apart_is_not_plain() {
        for line in [
            "ls a,..",
            "ls a,/Windows",
            "ls @x",
            r"ls ..\x",
            "ls $HOME",
            "ls 'a'",
        ] {
            assert!(!is_plain(line), "{line}");
        }
    }
}
