//! What an installer leaves to say how it installed this program: `install.env` beside it, or the
//! file `ANARCHY_INSTALL` names. And changing or removing it by that installer.

use std::{env, ffi::OsString, fs, net::Ipv6Addr, path::PathBuf};

use anarchy_platform::program;
use anyhow::{Context, Result, bail};

use super::words;
use crate::{PORT, desktop, or_default};

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Note {
    /// Runs by itself, for who enters from other devices.
    pub(crate) server: bool,
    /// Put here by a package of the system, `deb` or `rpm`, which also changes and removes it.
    pub(crate) package: Option<&'static str>,
    pub(crate) data: Option<PathBuf>,
    pub(crate) files: Option<PathBuf>,
    pub(crate) port: Option<u16>,
    /// The name or the address in numbers that a server answers at.
    pub(crate) address: Option<String>,
    pub(crate) installer: Option<PathBuf>,
    /// The home of the tools of the bots, when it is not the one of who runs them.
    pub(crate) tools: Option<PathBuf>,
}

pub(crate) fn note() -> Option<Note> {
    let file = env::var_os("ANARCHY_INSTALL")
        .map(PathBuf::from)
        .or_else(|| Some(env::current_exe().ok()?.with_file_name("install.env")))?;
    fs::read_to_string(file).ok().map(|text| read(&text))
}

/// Lines like `PORT=4317`, as the settings of a server are written too.
fn read(text: &str) -> Note {
    let mut note = Note::default();
    let lines = text.trim_start_matches('\u{feff}').lines();
    for (name, value) in lines.filter_map(|line| line.trim().split_once('=')) {
        let path = || (!value.is_empty()).then(|| PathBuf::from(value));
        match name {
            "KIND" => {
                note.server = value == "server";
                note.package = ["deb", "rpm"].into_iter().find(|kind| *kind == value);
            }
            "DATA" => note.data = path(),
            "FILES" => note.files = path(),
            "PORT" => note.port = value.parse().ok(),
            "ADDRESS" => note.address = (!value.is_empty()).then(|| value.to_owned()),
            "INSTALLER" => note.installer = path(),
            "TOOLS" => note.tools = path(),
            _ => {}
        }
    }
    note
}

/// Where the server is: its data, the port on this machine and the address people open.
pub(crate) struct Place {
    pub(crate) data: PathBuf,
    pub(crate) port: u16,
    pub(crate) address: String,
}

pub(crate) fn place(note: Option<&Note>) -> Result<Place> {
    let data = or_default(note.and_then(|note| note.data.clone()))?;
    if let Some(note) = note
        && note.server
    {
        let port = note.port.unwrap_or(PORT);
        let address = match &note.address {
            Some(name) if name.parse::<Ipv6Addr>().is_ok() => format!("https://[{name}]"),
            Some(name) => format!("https://{name}"),
            None => format!("http://127.0.0.1:{port}"),
        };
        return Ok(Place {
            data,
            port,
            address,
        });
    }
    // On a computer, what the person wrote down for every start holds.
    let asked = desktop::asked(&["--data".into(), data.into()])?;
    Ok(Place {
        address: asked.address_here(),
        port: asked.port,
        data: asked.data,
    })
}

/// Gives the terminal to the installer that put the program here.
pub(super) fn change(note: Option<&Note>, verb: &str, rest: &[OsString]) -> Result<()> {
    if let Some(package) = note.and_then(|note| note.package) {
        bail!("{}", words::here().by_the_system(package, verb));
    }
    let installer = note.and_then(|note| note.installer.clone());
    let installer = installer.context(words::here().not_installed)?;
    let windows = installer.extension().is_some_and(|kind| kind == "ps1");
    let (shell, mut args): (&str, Vec<OsString>) = if windows {
        let options = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"];
        ("powershell.exe", options.map(Into::into).to_vec())
    } else {
        ("sh", Vec::new())
    };
    args.extend([installer.into_os_string(), verb.into()]);
    args.extend_from_slice(rest);
    program::hand_terminal_to(shell.as_ref(), &args).context("the installer did not start")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_installer_wrote_is_read() {
        let note = read(
            "\u{feff}KIND=server\nADDRESS=team.example.com\r\nPORT=4319\nDATA=/a b\nFILES=\nOTHER=1\n",
        );

        assert_eq!(
            note,
            Note {
                server: true,
                data: Some("/a b".into()),
                port: Some(4319),
                address: Some("team.example.com".to_owned()),
                ..Note::default()
            }
        );
        assert!(!read("KIND=computer").server);
        assert_eq!(read("KIND=deb").package, Some("deb"));
        assert_eq!(read("KIND=rpm").package, Some("rpm"));
        assert_eq!(read("KIND=computer").package, None);
    }

    #[test]
    fn a_server_answers_at_its_name_and_at_its_numbers() -> Result<()> {
        for (name, address) in [
            ("team.example.com", "https://team.example.com"),
            ("203.0.113.5", "https://203.0.113.5"),
            ("2001:db8::7", "https://[2001:db8::7]"),
        ] {
            let note = read(&format!("KIND=server\nDATA=/data\nADDRESS={name}"));
            assert_eq!(place(Some(&note))?.address, address);
        }
        Ok(())
    }
}
