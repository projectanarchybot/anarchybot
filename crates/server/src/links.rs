//! Links and codes made beside a running server: links for whoever keeps it and has the person
//! already known to them, and codes for the person when the program has no window to show its own.
//! Each one is good once. Only its hash is left, as the name of a file in the data folder, which
//! nobody else can write to.

use std::{
    fs::{self, File},
    io::ErrorKind,
    path::Path,
    time::Duration,
};

use anyhow::{Context, Result, ensure};

use crate::{access, private_folder};

pub(crate) const FOLDER: &str = "links";
/// How long a link is good: enough to be followed at once by the page that asked for it.
const LASTS: Duration = Duration::from_secs(2 * 60);
/// A code is read in one place and typed in another.
const CODE_LASTS: Duration = Duration::from_secs(5 * 60);
/// Tells the codes from the links in the folder.
const CODE: &str = "code-";
const TOKEN_BYTES: usize = 32;

/// Makes a link that enters the server of `data`, reached at `address`, as its owner.
///
/// # Errors
///
/// Fails when there is no server at `data`, or `address` is not one.
pub fn link(data: &Path, address: &str) -> Result<String> {
    let address = access::address(address)?;
    let token = access::random_hex::<TOKEN_BYTES>()?;
    keep(data, &hashed(&token)).context("could not keep the link")?;
    Ok(format!("{address}/enter?once={token}"))
}

/// Makes a code that does once what the one in the window of the server of `data` does.
///
/// # Errors
///
/// Fails when there is no server at `data`.
pub fn code(data: &Path) -> Result<String> {
    let code = access::random_code()?;
    keep(data, &code_name(&code)).context("could not keep the code")?;
    Ok(code)
}

fn keep(data: &Path, name: &str) -> Result<()> {
    ensure!(data.is_dir(), "there is no data at {}", data.display());
    let folder = data.join(FOLDER);
    private_folder(&folder)?;
    forget_old(&folder)?;
    File::create_new(folder.join(name))?;
    Ok(())
}

pub(crate) fn hashed(secret: &str) -> String {
    access::hex(&access::hash(secret))
}

fn code_name(code: &str) -> String {
    format!("{CODE}{}", hashed(code))
}

/// Whether this is the query of a link still good, which is then spent.
pub(crate) fn spend(folder: &Path, query: Option<&str>) -> bool {
    let Some(token) = query.and_then(|query| query.strip_prefix("once=")) else {
        return false;
    };
    take(&folder.join(hashed(token)))
}

/// Whether this is a code still good, which is then spent. It is short: whoever asks counts the
/// wrong ones.
pub(crate) fn spend_code(folder: &Path, code: &str) -> bool {
    take(&folder.join(code_name(code)))
}

fn take(kept: &Path) -> bool {
    let good = is_fresh(kept);
    // Of two who use it together, only one takes the file away.
    fs::remove_file(kept).is_ok() && good
}

fn is_fresh(kept: &Path) -> bool {
    let made = fs::metadata(kept).and_then(|kept| kept.modified());
    // One from the future, after the clock was set back, is not good.
    let name = kept.file_name().and_then(|name| name.to_str());
    let lasts = match name.is_some_and(|name| name.starts_with(CODE)) {
        true => CODE_LASTS,
        false => LASTS,
    };
    made.is_ok_and(|made| made.elapsed().is_ok_and(|age| age < lasts))
}

fn forget_old(folder: &Path) -> Result<()> {
    for kept in fs::read_dir(folder)? {
        let kept = kept?.path();
        if is_fresh(&kept) {
            continue;
        }
        match fs::remove_file(&kept) {
            // The server spent it meanwhile.
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}
