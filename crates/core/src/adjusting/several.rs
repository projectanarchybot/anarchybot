//! Several changes asked at once: one card, one yes and one undo, all of them or none.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Of, Setting};
use crate::{CoreError, Inner};

/// The setting of the row that stands for all of them.
pub(super) const MANY: &str = "many";

/// One change that was made, with what undoing it needs.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Step {
    pub(super) setting: String,
    pub(super) target: Option<String>,
    pub(super) before: String,
    pub(super) after: String,
    pub(super) kept: Option<Value>,
}

impl Inner {
    /// Gives the steps back, the last first. Those done are given back even when one fails.
    pub(super) async fn revert(self: &Arc<Self>, of: &Of, steps: &[Step]) -> Result<(), CoreError> {
        let mut failed = Ok(());
        for step in steps.iter().rev() {
            let Some(setting) = Setting::parse(&step.setting) else {
                continue;
            };
            let target = step.target.as_deref();
            match self
                .set(setting, of, target, &step.before, step.kept.as_ref())
                .await
            {
                Ok(Some(event)) => self.tell(event),
                Ok(None) => {}
                Err(error) => failed = Err(error),
            }
        }
        failed
    }

    /// Gives back all of them. Returns what one is now when someone changed it since, and then
    /// nothing is done.
    pub(super) async fn undo_several(
        self: &Arc<Self>,
        of: &Of,
        kept: Option<&Value>,
    ) -> Result<Option<String>, CoreError> {
        let steps: Vec<Step> = kept
            .and_then(|kept| serde_json::from_value(kept.clone()).ok())
            .ok_or(CoreError::Invalid("there is nothing to undo here"))?;
        let role = self.role_of(&of.person).await?;
        for step in &steps {
            let setting = Setting::parse(&step.setting)
                .ok_or(CoreError::Invalid("there is nothing to undo here"))?;
            if role < setting.role() {
                return Err(CoreError::Invalid("your role does not reach this"));
            }
            let now = self.current(setting, of, step.target.as_deref()).await?;
            if now.value != step.after {
                return Ok(Some(now.value));
            }
        }
        self.revert(of, &steps).await?;
        Ok(None)
    }
}
