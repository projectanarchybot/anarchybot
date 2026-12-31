//! Sending on to who makes anarchy what somebody reported: the reason, what they wrote and, only
//! when they say so, the answer. Nothing says which server, person, bot or conversation.

use std::{sync::Arc, time::Duration};

use anarchy_core::{CoreError, now};
use anarchy_store::{OutgoingReport, ReportReason};
use anarchy_tools::{Address, Http};
use anyhow::Result;
use serde::Serialize;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::{App, maker};

/// How often it is looked whether one is due.
const LOOK_EVERY: Duration = Duration::from_secs(60);
/// The most the other side takes of one report.
const MOST_BYTES: usize = 16 * 1024;
const MINUTE: i64 = 60 * 1000;
/// After this long one that never went through is given up.
const GIVEN_UP: i64 = 7 * 24 * 60 * MINUTE;

/// What a start of the server is told about it.
#[derive(Debug, Clone, Default)]
pub struct ReportsSetting {
    /// Whoever installs it asked for nothing to be sent on.
    pub off: bool,
    /// How often the server looks at what waits, when a test cannot wait a minute.
    pub look_every: Option<Duration>,
}

/// Where they go, when anywhere.
pub(crate) struct ReportsOut {
    address: Option<Address>,
    system: &'static str,
    look_every: Duration,
    /// Rung when there is a new one.
    pub(crate) new: Notify,
}

#[derive(Serialize)]
struct Sent<'a> {
    id: &'a str,
    version: &'static str,
    system: &'static str,
    app: &'a str,
    reason: ReportReason,
    note: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    answer: Option<&'a str>,
}

impl ReportsOut {
    /// # Errors
    ///
    /// Fails when another place is given that is not of this machine.
    pub(crate) fn new(
        setting: &ReportsSetting,
        other: Option<&str>,
        contained: bool,
    ) -> Result<Self> {
        let address = maker::place(other, "/report")?.filter(|_| !setting.off);
        Ok(Self {
            address,
            system: maker::system(contained),
            look_every: setting.look_every.unwrap_or(LOOK_EVERY),
            new: Notify::new(),
        })
    }

    /// Whether what is reported goes to who makes anarchy.
    pub(crate) fn on(&self) -> bool {
        self.address.is_some()
    }

    /// What goes, with less of the answer when the whole would not be taken.
    fn body(&self, report: &OutgoingReport) -> serde_json::Result<Vec<u8>> {
        let mut answer = report.answer.as_deref();
        loop {
            let body = serde_json::to_vec(&Sent {
                id: &report.id,
                version: env!("CARGO_PKG_VERSION"),
                system: self.system,
                app: &report.app,
                reason: report.reason,
                note: &report.note,
                answer,
            })?;
            match answer {
                Some(text) if body.len() > MOST_BYTES && !text.is_empty() => {
                    let kept = text
                        .floor_char_boundary(text.len().saturating_sub(body.len() - MOST_BYTES));
                    answer = Some(&text[..kept]);
                }
                _ => return Ok(body),
            }
        }
    }
}

/// How long after the try number `tries` that failed the next one is made.
fn wait_after(tries: u32) -> i64 {
    match tries {
        1 => MINUTE,
        2 => 5 * MINUTE,
        3 => 30 * MINUTE,
        _ => 6 * 60 * MINUTE,
    }
}

/// Sends what waits as it comes due, until the server stops.
pub(crate) async fn keep_sending(app: Arc<App>, stop: CancellationToken) {
    let out = &app.reports_out;
    loop {
        if let Err(error) = send_due(&app, &stop).await {
            tracing::debug!(%error, "could not look at the reports that wait");
        }
        tokio::select! {
            () = stop.cancelled() => break,
            () = out.new.notified() => {}
            () = tokio::time::sleep(out.look_every) => {}
        }
    }
}

async fn send_due(app: &App, stop: &CancellationToken) -> Result<(), CoreError> {
    let out = &app.reports_out;
    let Some(address) = &out.address else {
        return Ok(());
    };
    let due = app.core.reports_due(now()).await?;
    if due.is_empty() {
        return Ok(());
    }
    let Ok(http) = Http::new() else {
        return Ok(());
    };
    for report in due {
        if now() - report.at >= GIVEN_UP {
            app.core.drop_report_out(report.id).await?;
            continue;
        }
        let Ok(body) = out.body(&report) else {
            continue;
        };
        let taken = tokio::select! {
            () = stop.cancelled() => return Ok(()),
            taken = http.tell(address, body, maker::AGENT, maker::PATIENCE) => taken,
        };
        if taken {
            app.core.drop_report_out(report.id).await?;
        } else {
            let next = now() + wait_after(report.tries + 1);
            app.core.put_off_report_out(report.id, next).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_longer_each_time_up_to_six_hours() {
        let minutes: Vec<i64> = (1..=6).map(|tries| wait_after(tries) / MINUTE).collect();
        assert_eq!(minutes, [1, 5, 30, 360, 360, 360]);
    }

    #[test]
    fn an_answer_too_big_to_be_taken_goes_shorter() -> Result<()> {
        let out = ReportsOut::new(&ReportsSetting::default(), None, false)?;
        let report = OutgoingReport {
            id: "a".to_owned(),
            app: "web".to_owned(),
            reason: ReportReason::Wrong,
            note: String::new(),
            // Four bytes each, more than is taken.
            answer: Some("🌻".repeat(4_500)),
            at: 0,
            tries: 0,
        };

        let body = out.body(&report)?;

        assert!(body.len() <= MOST_BYTES, "{}", body.len());
        assert!(body.len() > MOST_BYTES - 8, "{}", body.len());
        Ok(())
    }
}
