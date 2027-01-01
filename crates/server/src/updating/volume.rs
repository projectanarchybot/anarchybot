//! Inside a container the image is never written. A newer program, signed, is kept in the data, and
//! the program of the image hands over to it at every start, checking it again by the keys of the
//! image: what does not check, is not newer than the image or does not stay up is not run. The one
//! that was kept before is tried next, and then the image's.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read as _, Write as _},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use anarchy_core::hex;
use anarchy_platform::{files::create_private_folder, process};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use super::{VERSION, channel, package, write_whole};

/// Where, inside the folder of updating, the programs are kept.
const FOLDER: &str = "volume";
/// The newest, and the one that was the newest before it.
const NOW: &str = "now";
const BEFORE: &str = "before";
/// What is unpacked and run, made again at every start.
const RUN: &str = "run";
const PACKAGE: &str = "package";
/// How many times a server of it started without saying it is well.
const STARTS: &str = "starts";
/// Left when one is given up on, for the next program to put the data back if it has to.
const GONE_BACK: &str = "gone-back";
const FALLS: u8 = 2;
/// A server up for this long is well: turning the machine off later says nothing of the program.
pub(super) const STAYS_UP: Duration = Duration::from_secs(2 * 60);

/// Tells the program that was handed over to which program of the image to start again by.
pub const IMAGE_PROGRAM: &str = "ANARCHY_IMAGE_PROGRAM";

/// Keeps `packed`, which the file of `channel` in `updating` names, as the newest.
pub(super) fn keep(updating: &Path, channel: &str, packed: &Path) -> io::Result<()> {
    let kept = updating.join(FOLDER);
    let now = kept.join(NOW);
    // Only one that was started is worth going back to: the server that asks is up, so it is that
    // one.
    if now.join(STARTS).exists() {
        remove(&kept.join(BEFORE))?;
        fs::rename(&now, kept.join(BEFORE))?;
    }
    remove(&now)?;
    create_private_folder(&now)?;
    let name = channel::file(channel);
    for name in [format!("{name}.sig"), name] {
        fs::copy(updating.join(&name), now.join(&name))?;
    }
    fs::rename(packed, now.join(PACKAGE))
}

/// The server of a kept program is up, or was asked to stop while up.
pub(super) fn proven(updating: &Path) {
    let starts = updating.join(FOLDER).join(NOW).join(STARTS);
    // None counted says it was started, and stayed.
    if starts.exists()
        && let Err(error) = write_whole(&starts, &[0])
    {
        tracing::error!(%error, "could not note that the newer program is well");
    }
}

/// Says it is well once the server has been up for `after`, unless it is asked to stop before.
pub(super) async fn proven_after(updating: PathBuf, after: Duration, stop: CancellationToken) {
    if stop
        .run_until_cancelled(tokio::time::sleep(after))
        .await
        .is_some()
    {
        proven(&updating);
    }
}

/// Whether one was given up on since this was last asked.
pub(super) fn gone_back(updating: &Path) -> bool {
    fs::remove_file(updating.join(FOLDER).join(GONE_BACK)).is_ok()
}

fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn sum_of(file: &Path) -> io::Result<String> {
    let mut file = fs::File::open(file)?;
    let mut sum = Sha256::new();
    let mut piece = vec![0; 128 * 1024];
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hex(&sum.finalize())),
            read => sum.update(&piece[..read]),
        }
    }
}

/// The version of the package kept in `folder`, when one of `keys` signed the file that names it,
/// it is the one that file names and it is newer than `current`.
fn checked(folder: &Path, keys: &[channel::Key], current: &str) -> Option<String> {
    let told = [channel::STABLE, channel::TEST]
        .into_iter()
        .find_map(|channel| {
            let file = folder.join(channel::file(channel));
            let bytes = fs::read(&file).ok()?;
            let signature = fs::read(file.with_extension("json.sig")).ok()?;
            channel::signed(&bytes, &signature, keys, channel)
        })?;
    let offer = told.offer(current, &package(None)).ok()??;
    let sum = sum_of(&folder.join(PACKAGE)).ok()?;
    (sum == offer.sha256).then_some(offer.version)
}

/// Which kept program is to run, if any, counting this start when a server is started.
fn choose(updating: &Path, keys: &[channel::Key], current: &str, serving: bool) -> Option<PathBuf> {
    let kept = updating.join(FOLDER);
    [NOW, BEFORE].into_iter().find_map(|slot| {
        let folder = kept.join(slot);
        checked(&folder, keys, current)?;
        if !serving || slot == BEFORE {
            return Some(folder);
        }
        let starts = fs::read(folder.join(STARTS)).ok();
        let starts = starts.and_then(|bytes| bytes.first().copied()).unwrap_or(0);
        if starts < FALLS {
            write_whole(&folder.join(STARTS), &[starts + 1]).ok()?;
            return Some(folder);
        }
        tracing::warn!("the newer program did not stay up: going back");
        let given_up = remove(&folder).and_then(|()| write_whole(&kept.join(GONE_BACK), b""));
        if let Err(error) = given_up {
            tracing::error!(%error, "could not give the newer program up");
        }
        None
    })
}

/// Unpacks the package of `folder` again and gives its server.
fn unpack(folder: &Path) -> Result<PathBuf> {
    let run = folder.with_file_name(RUN);
    remove(&run)?;
    create_private_folder(&run)?;
    let unpacked = Command::new("tar")
        .arg("-xf")
        .arg(folder.join(PACKAGE))
        .arg("-C")
        .arg(&run)
        .status()?;
    ensure!(unpacked.success(), "the package could not be opened");
    let server = run.join("anarchy-bot");
    ensure!(server.is_file(), "the package has no server");
    Ok(server)
}

/// The value of `--data`, by which every command over the data of a container is run.
fn data_of(args: &[OsString]) -> Option<&OsStr> {
    let at = args.iter().position(|arg| arg == "--data")?;
    args.get(at + 1).map(OsString::as_os_str)
}

/// Run by the program of the image: becomes the kept program, when there is one that is to run
/// over the data these words name. Comes back when there is none.
pub(super) fn hand_over(keys: &[channel::Key], args: &[OsString]) {
    let Some(data) = data_of(args) else {
        return;
    };
    let updating = Path::new(data).join(super::FOLDER);
    let serving = args
        .first()
        .is_some_and(|first| first.to_str().is_some_and(|first| first.starts_with("--")));
    let Some(folder) = choose(&updating, keys, VERSION, serving) else {
        return;
    };
    let became = unpack(&folder).and_then(|server| {
        let image = env::current_exe()?;
        // Said to the next program by `env`, which is how a word is added without changing those
        // of this one.
        let mut words: Vec<OsString> = vec![
            [OsStr::new(IMAGE_PROGRAM), image.as_os_str()].join(OsStr::new("=")),
            server.into(),
        ];
        words.extend_from_slice(args);
        process::restart(Path::new("env"), &words).context("it did not start")
    });
    if let Err(error) = became {
        let _ = writeln!(
            io::stderr(),
            "anarchy-bot: the newer program did not run: {error:#}"
        );
    }
}

#[cfg(test)]
mod tests {
    use ring::signature::Ed25519KeyPair;

    use super::*;

    /// Puts in `folder` a package and the signed file of `version` that names it.
    fn release(updating: &Path, pair: &Ed25519KeyPair, version: &str) -> Result<()> {
        create_private_folder(updating)?;
        let packed = updating.join("packed");
        fs::write(&packed, version)?;
        let sum = hex(&Sha256::digest(version));
        let told = format!(
            r#"{{"channel":"stable","version":"{version}","serial":1,"share":100,"stopped":[],
            "packages":[{{"name":"{}","size":{},"sha256":"{sum}"}}]}}"#,
            package(None),
            version.len()
        );
        fs::write(updating.join("stable.json"), &told)?;
        fs::write(updating.join("stable.json.sig"), pair.sign(told.as_bytes()))?;
        keep(updating, channel::STABLE, &packed)?;
        Ok(())
    }

    fn version_of(chosen: Option<PathBuf>) -> Option<String> {
        fs::read_to_string(chosen?.join(PACKAGE)).ok()
    }

    #[test]
    fn only_a_signed_untouched_package_newer_than_the_image_is_run() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let updating = temp.path();
        let (pair, line) = channel::tests::pair()?;
        let keys = channel::keys(&line)?;
        let (_, stranger) = channel::tests::pair()?;
        let chosen =
            |current, keys: &[channel::Key]| version_of(choose(updating, keys, current, false));
        release(updating, &pair, "2.0.0")?;

        assert_eq!(chosen("1.0.0", &keys).as_deref(), Some("2.0.0"));
        // The image was changed for one as new or newer.
        assert_eq!(chosen("2.0.0", &keys), None);
        assert_eq!(chosen("3.0.0", &keys), None);
        assert_eq!(chosen("1.0.0", &channel::keys(&stranger)?), None);
        fs::write(updating.join(FOLDER).join(NOW).join(PACKAGE), "other")?;
        assert_eq!(chosen("1.0.0", &keys), None);
        Ok(())
    }

    #[test]
    fn only_a_program_that_was_started_is_the_one_to_go_back_to() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let updating = temp.path();
        let (pair, line) = channel::tests::pair()?;
        let keys = channel::keys(&line)?;
        let start = || version_of(choose(updating, &keys, "1.0.0", true));
        release(updating, &pair, "2.0.0")?;
        // Replaced before any server of it started.
        release(updating, &pair, "3.0.0")?;

        assert_eq!(start().as_deref(), Some("3.0.0"));
        assert_eq!(start().as_deref(), Some("3.0.0"));
        assert_eq!(start(), None);

        release(updating, &pair, "4.0.0")?;
        assert_eq!(start().as_deref(), Some("4.0.0"));
        // Replaced by a server that is up, before it had stayed long enough.
        release(updating, &pair, "5.0.0")?;
        assert_eq!(start().as_deref(), Some("5.0.0"));
        assert_eq!(start().as_deref(), Some("5.0.0"));
        assert_eq!(start().as_deref(), Some("4.0.0"));
        Ok(())
    }

    #[tokio::test]
    async fn one_that_stayed_up_is_not_given_up_for_being_turned_off_later() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let updating = temp.path();
        let (pair, line) = channel::tests::pair()?;
        let keys = channel::keys(&line)?;
        let start = || version_of(choose(updating, &keys, "1.0.0", true));
        release(updating, &pair, "2.0.0")?;

        for _ in 0..3 {
            assert_eq!(start().as_deref(), Some("2.0.0"));
            proven_after(
                updating.to_owned(),
                Duration::ZERO,
                CancellationToken::new(),
            )
            .await;
        }
        Ok(())
    }

    #[test]
    fn one_that_does_not_stay_up_gives_way_to_the_one_before_and_to_the_image() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let updating = temp.path();
        let (pair, line) = channel::tests::pair()?;
        let keys = channel::keys(&line)?;
        let start = || version_of(choose(updating, &keys, "1.0.0", true));
        release(updating, &pair, "2.0.0")?;
        assert_eq!(start().as_deref(), Some("2.0.0"));
        proven(updating);
        release(updating, &pair, "3.0.0")?;

        assert_eq!(start().as_deref(), Some("3.0.0"));
        assert_eq!(start().as_deref(), Some("3.0.0"));
        assert!(!gone_back(updating));
        assert_eq!(start().as_deref(), Some("2.0.0"));
        assert!(gone_back(updating));
        assert!(!gone_back(updating));

        // With none before, the image's.
        remove(&updating.join(FOLDER).join(BEFORE))?;
        assert_eq!(start(), None);
        Ok(())
    }
}
