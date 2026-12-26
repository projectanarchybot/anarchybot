//! A check of a name by the DNS on its way (`dns-01`), between who asks the authority and who
//! can put the value in the record of the name.

use std::sync::Arc;

use tokio::sync::watch;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Step {
    #[default]
    Nothing,
    /// The authority asks for this value in the record.
    Wanted(String),
    /// Every name server gives it.
    Published(String),
    /// The authority looked, however it went.
    Over,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Dns(Arc<watch::Sender<Step>>);

impl Dns {
    pub(crate) fn subscribe(&self) -> watch::Receiver<Step> {
        self.0.subscribe()
    }

    /// The record holds `value`. Nothing when another is wanted by now.
    pub(crate) fn published(&self, value: &str) {
        self.0.send_if_modified(|step| {
            let wanted = matches!(step, Step::Wanted(wanted) if wanted == value);
            if wanted {
                *step = Step::Published(value.to_owned());
            }
            wanted
        });
    }

    /// Asks for `value` to be in the record, and waits until it is.
    pub(super) async fn publish(&self, value: String) {
        let mut steps = self.0.subscribe();
        self.0.send_replace(Step::Wanted(value.clone()));
        let published = Step::Published(value);
        // It ends with an error only when nothing is left to say it, and this holds who says.
        let _ = steps.wait_for(|step| *step == published).await;
    }

    pub(crate) fn over(&self) {
        self.0.send_if_modified(|step| {
            let asked = matches!(step, Step::Wanted(_) | Step::Published(_));
            if asked {
                *step = Step::Over;
            }
            asked
        });
    }
}
