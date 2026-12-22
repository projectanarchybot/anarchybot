//! The Chromium of the machine: nothing is ever downloaded.

use std::{
    env,
    path::{Path, PathBuf},
};

/// In the order they are preferred. A packaged Chromium may be kept from the folder of its
/// profile, so the others come first.
const NAMES: [&str; 6] = [
    "google-chrome",
    "google-chrome-stable",
    "microsoft-edge",
    "microsoft-edge-stable",
    "chromium",
    "chromium-browser",
];

#[cfg(target_os = "macos")]
const APPLICATIONS: [&str; 3] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
];
#[cfg(not(target_os = "macos"))]
const APPLICATIONS: [&str; 0] = [];

/// The program asked for, or the first found. `None` when there is none.
#[must_use]
pub fn find(asked: Option<&Path>) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let folders: Vec<_> = env::split_paths(&path).collect();
    match asked {
        Some(asked) if asked.components().count() > 1 => {
            Some(asked.to_owned()).filter(|p| p.is_file())
        }
        Some(asked) => in_folders(&folders, asked),
        None => NAMES
            .iter()
            .find_map(|name| in_folders(&folders, Path::new(name)))
            .or_else(|| {
                APPLICATIONS
                    .iter()
                    .map(PathBuf::from)
                    .find(|program| program.is_file())
            }),
    }
}

fn in_folders(folders: &[PathBuf], name: &Path) -> Option<PathBuf> {
    folders
        .iter()
        .map(|folder| folder.join(name))
        .find(|program| program.is_file())
}
