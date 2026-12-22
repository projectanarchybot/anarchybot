//! Links made beside a running server, for whoever keeps it and has the person already known to
//! them. Each one enters once. Only the hash of its token is left, as the name of a file in the
//! data folder, which nobody else can write to.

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
const TOKEN_BYTES: usize = 32;

/// Makes a link that enters the server of `data`, reached at `address`, as its owner.
///
/// # Errors
///
/// Fails when there is no server at `data`, or `address` is not one.
pub fn link(data: &Path, address: &str) -> Result<String> {
    let address = access::address(address)?;
    ensure!(data.is_dir(), "there is no data at {}", data.display());
    let folder = data.join(FOLDER);
    private_folder(&folder)?;
    forget_old(&folder)?;
    let token = access::random_hex::<TOKEN_BYTES>()?;
    File::create_new(folder.join(access::hex(&access::hash(&token))))
        .context("could not keep the link")?;
    Ok(format!("{address}/enter?once={token}"))
}

/// Whether this is the query of a link still good, which is then spent.
pub(crate) fn spend(folder: &Path, query: Option<&str>) -> bool {
    let Some(token) = query.and_then(|query| query.strip_prefix("once=")) else {
        return false;
    };
    let kept = folder.join(access::hex(&access::hash(token)));
    let good = is_fresh(&kept);
    // Of two who follow it together, only one takes the file away.
    fs::remove_file(&kept).is_ok() && good
}

fn is_fresh(kept: &Path) -> bool {
    let made = fs::metadata(kept).and_then(|kept| kept.modified());
    // One from the future, after the clock was set back, is not good.
    made.is_ok_and(|made| made.elapsed().is_ok_and(|age| age < LASTS))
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
