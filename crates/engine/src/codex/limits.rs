//! What a Codex process says of the usage limits of its account.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::CodexServer;
use crate::{AccountLimits, EngineError, QuotaWindow};

/// The bucket of the account as a whole. The others are of something in it.
const MAIN: &str = "codex";

impl CodexServer {
    /// What the account may still use. Asking spends nothing.
    ///
    /// # Errors
    ///
    /// Fails when the process is gone, or the account has no sign-in that tells of limits.
    pub async fn limits(&self) -> Result<AccountLimits, EngineError> {
        let read: Read = self
            .shared
            .call("account/rateLimits/read", &Params {})
            .await?;
        Ok(read.into_limits())
    }
}

#[derive(Serialize)]
struct Params {}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Read {
    rate_limits: Option<Snapshot>,
    rate_limits_by_limit_id: Option<BTreeMap<String, Snapshot>>,
}

/// What the process tells by itself, about one bucket.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Updated {
    rate_limits: Snapshot,
}

impl Updated {
    pub(super) fn windows(self) -> Vec<QuotaWindow> {
        self.rate_limits.windows()
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Snapshot {
    limit_id: Option<String>,
    limit_name: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
    plan_type: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Window {
    used_percent: Option<f64>,
    window_duration_mins: Option<u64>,
    resets_at: Option<u64>,
}

impl Snapshot {
    fn windows(self) -> Vec<QuotaWindow> {
        let own = self.limit_id.filter(|id| id != MAIN);
        let name = own.map(|id| self.limit_name.unwrap_or(id));
        [self.primary, self.secondary]
            .into_iter()
            .flatten()
            .map(|window| QuotaWindow {
                name: name.clone(),
                minutes: window.window_duration_mins,
                used_percent: window.used_percent,
                resets_at: window.resets_at,
            })
            .collect()
    }
}

impl Read {
    fn into_limits(self) -> AccountLimits {
        let mut buckets = self.rate_limits_by_limit_id.unwrap_or_default();
        for (id, bucket) in &mut buckets {
            bucket.limit_id.get_or_insert_with(|| id.clone());
        }
        // The account as a whole comes first.
        let main = buckets.remove(MAIN).or(self.rate_limits);
        let plan = main.as_ref().and_then(|main| main.plan_type.clone());
        AccountLimits {
            plan: plan.filter(|plan| plan != "unknown"),
            windows: main
                .into_iter()
                .chain(buckets.into_values())
                .flat_map(Snapshot::windows)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_every_bucket_and_the_plan() -> Result<(), serde_json::Error> {
        let read: Read = serde_json::from_value(json!({
            "rateLimits": {"primary": {"usedPercent": 1}},
            "rateLimitsByLimitId": {
                "review": {"limitName": "Code review", "primary": {"usedPercent": 40}},
                "codex": {
                    "limitId": "codex",
                    "planType": "plus",
                    "primary": {"usedPercent": 12, "windowDurationMins": 300, "resetsAt": 90},
                    "secondary": null,
                    "credits": {"hasCredits": false},
                },
            },
        }))?;

        let limits = read.into_limits();

        assert_eq!(limits.plan.as_deref(), Some("plus"));
        let told: Vec<_> = limits
            .windows
            .iter()
            .map(|window| {
                (
                    window.name.as_deref(),
                    window.used_percent,
                    window.resets_at,
                )
            })
            .collect();
        assert_eq!(
            told,
            [
                (None, Some(12.0), Some(90)),
                (Some("Code review"), Some(40.0), None)
            ]
        );
        Ok(())
    }

    #[test]
    fn what_is_missing_stays_unknown() -> Result<(), serde_json::Error> {
        let read: Read = serde_json::from_value(json!({}))?;
        assert_eq!(read.into_limits(), AccountLimits::default());

        let read: Read = serde_json::from_value(json!({"rateLimits": {"primary": {}}}))?;
        let limits = read.into_limits();
        assert_eq!(limits.windows[0].used_percent, None);
        Ok(())
    }
}
