//! What the account of Claude Code says of its own limits, asked without a turn.

use std::time::Duration;

use jiff::Timestamp;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::{FIVE_HOURS, SEVEN_DAYS, ask::Asker};
use crate::{AccountLimits, EngineError, Launch, QuotaWindow};

const REQUEST: &str = "get_usage";

/// Asks a process of its own, which is ended once it answered or after `limit`. Nothing is sent
/// to the model, so nothing is spent.
///
/// # Errors
///
/// Fails when the program cannot be started, refuses the question or does not answer in time.
pub async fn account_limits(
    launch: &Launch,
    limit: Duration,
) -> Result<AccountLimits, EngineError> {
    let mut asker = Asker::start(launch)?;
    let answer = timeout(limit, asker.ask(REQUEST, json!({"skip_behaviors": true})))
        .await
        .map_err(|_| EngineError::TimedOut { method: REQUEST })?;
    asker.end().await;
    Ok(limits_of(&answer?))
}

/// Each field is read on its own: one that is missing, or of another shape, is only unknown.
fn limits_of(answer: &Value) -> AccountLimits {
    let limits = &answer["rate_limits"];
    let kinds = [("five_hour", FIVE_HOURS), ("seven_day", SEVEN_DAYS)];
    let general = kinds.into_iter().filter_map(|(kind, minutes)| {
        let window = limits.get(kind).filter(|window| window.is_object())?;
        Some(window_of(window, None, Some(minutes)))
    });
    let scoped = limits["model_scoped"].as_array().into_iter().flatten();
    let scoped = scoped.filter_map(|window| {
        let name = window["display_name"].as_str()?.to_owned();
        Some(window_of(window, Some(name), None))
    });
    AccountLimits {
        plan: answer["subscription_type"].as_str().map(str::to_owned),
        windows: general.chain(scoped).collect(),
    }
}

fn window_of(window: &Value, name: Option<String>, minutes: Option<u64>) -> QuotaWindow {
    let used = window["utilization_precise"]
        .as_f64()
        .or_else(|| window["utilization"].as_f64());
    let resets_at = window["resets_at"]
        .as_str()
        .and_then(|at| at.parse::<Timestamp>().ok())
        .and_then(|at| u64::try_from(at.as_second()).ok());
    QuotaWindow {
        name,
        minutes,
        used_percent: used,
        resets_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-23T01:00:00Z.
    const RESET: u64 = 1_797_987_600;

    #[test]
    fn reads_the_windows_and_the_plan() {
        let answer = json!({
            "subscription_type": "max",
            "rate_limits": {
                "five_hour": {"utilization": 56, "resets_at": "2026-12-23T01:00:00+00:00"},
                "seven_day": {"utilization": 21, "utilization_precise": 20.5, "resets_at": null},
                "seven_day_opus": null,
                "model_scoped": [{"display_name": "Fable", "utilization": 0}],
            },
        });

        let limits = limits_of(&answer);

        let window = |name: Option<&str>, minutes, used_percent, resets_at| QuotaWindow {
            name: name.map(str::to_owned),
            minutes,
            used_percent,
            resets_at,
        };
        assert_eq!(limits.plan.as_deref(), Some("max"));
        assert_eq!(
            limits.windows,
            [
                window(None, Some(300), Some(56.0), Some(RESET)),
                window(None, Some(10_080), Some(20.5), None),
                window(Some("Fable"), None, Some(0.0), None),
            ]
        );
    }

    #[test]
    fn what_is_missing_stays_unknown() {
        assert_eq!(limits_of(&json!({})), AccountLimits::default());

        let limits = limits_of(&json!({"rate_limits": {"five_hour": {"resets_at": "soon"}}}));

        assert_eq!(limits.windows.len(), 1);
        assert_eq!(limits.windows[0].used_percent, None);
        assert_eq!(limits.windows[0].resets_at, None);
    }
}
