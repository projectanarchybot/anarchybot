//! What is not fetched, so that pages come lighter and faster and are followed by fewer: a short
//! list of ours of advertising and trackers known by their address. The person turns it off for a
//! site it breaks.

use std::{
    collections::HashSet,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// These names and all under them.
const UNWANTED: [&str; 24] = [
    "adnxs.com",
    "adsrvr.org",
    "ads-twitter.com",
    "amazon-adsystem.com",
    "analytics.tiktok.com",
    "casalemedia.com",
    "clarity.ms",
    "connect.facebook.net",
    "criteo.com",
    "criteo.net",
    "doubleclick.net",
    "fullstory.com",
    "google-analytics.com",
    "googleadservices.com",
    "googlesyndication.com",
    "googletagmanager.com",
    "hotjar.com",
    "mixpanel.com",
    "outbrain.com",
    "pubmatic.com",
    "quantserve.com",
    "rubiconproject.com",
    "scorecardresearch.com",
    "taboola.com",
];

/// Whether a name, in lower case, is of advertising or of a tracker.
pub(crate) fn unwanted(name: &str) -> bool {
    UNWANTED.iter().any(|one| {
        name.strip_suffix(one)
            .is_some_and(|under| under.is_empty() || under.ends_with('.'))
    })
}

/// The sites where everything is fetched, as the person chose.
#[derive(Default)]
pub(crate) struct Whole(Mutex<HashSet<String>>);

impl Whole {
    fn sites(&self) -> MutexGuard<'_, HashSet<String>> {
        // Nothing done under this lock can panic halfway.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn has(&self, site: &str) -> bool {
        self.sites().contains(site)
    }

    pub(crate) fn set(&self, site: &str, whole: bool) {
        if whole {
            self.sites().insert(site.to_owned());
        } else {
            self.sites().remove(site);
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::unwanted;

    #[test]
    fn a_name_and_what_is_under_it_are_unwanted_and_no_other() -> Result<()> {
        ensure!(unwanted("doubleclick.net") && unwanted("stats.g.doubleclick.net"));
        ensure!(!unwanted("notdoubleclick.net") && !unwanted("doubleclick.net.example.com"));
        Ok(())
    }
}
