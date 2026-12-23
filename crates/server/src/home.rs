//! The home folder, shown as `~` and typed as `~`.

use std::path::PathBuf;

use anarchy_platform::files;

#[derive(Debug, Default)]
pub(crate) struct Home(Option<String>);

impl Home {
    /// Blocks for a moment.
    pub(crate) fn new(folder: Option<PathBuf>) -> Self {
        // Project folders are kept by their real path.
        let folder = folder.and_then(|folder| files::canonicalize(&folder).ok());
        let folder = folder.and_then(|folder| folder.into_os_string().into_string().ok());
        let folder = folder.map(|folder| files::slashed(&folder).into_owned());
        // Under the root, everything would be "home".
        Self(folder.filter(|folder| folder != "/"))
    }

    /// As it is shown, which is also how it can be typed back.
    pub(crate) fn shorten(&self, path: &str) -> String {
        let path = &*files::slashed(path);
        match self.0.as_deref().and_then(|home| path.strip_prefix(home)) {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
            _ => path.to_owned(),
        }
    }

    pub(crate) fn expand(&self, path: &str) -> String {
        match (&self.0, path.strip_prefix('~')) {
            (Some(home), Some(rest)) if rest.is_empty() || rest.starts_with('/') => {
                format!("{home}{rest}")
            }
            _ => path.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_inside_home_is_shortened() {
        let home = Home(Some("/home/ana".to_owned()));

        assert_eq!(home.shorten("/home/ana"), "~");
        assert_eq!(home.shorten("/home/ana/code"), "~/code");
        assert_eq!(home.shorten("/home/anabel"), "/home/anabel");
        assert_eq!(home.expand("~/code"), "/home/ana/code");
        assert_eq!(home.expand("~other"), "~other");
        assert_eq!(Home::default().expand("~/code"), "~/code");
    }
}
