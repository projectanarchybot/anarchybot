//! Where the person is, asked in their own browser for the turn that needs it: rounded to what the
//! request needs, kept in memory while that turn lasts and never written down.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use anarchy_engine::{OfferedTool, text_property};
use anarchy_store::{Answer, ApprovalId, PersonId, StepKind};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Core, CoreError};

pub(crate) const LOCATE: &str = "browser_locate";
const LONGEST_WHY: usize = 200;

/// How close the place has to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Precision {
    City,
    Neighbourhood,
    Street,
}

impl Precision {
    /// What the step carries, for the screen to round by before it sends.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::City => "city",
            Self::Neighbourhood => "neighbourhood",
            Self::Street => "street",
        }
    }

    fn named(name: &str) -> Self {
        match name {
            "street" => Self::Street,
            "neighbourhood" => Self::Neighbourhood,
            _ => Self::City,
        }
    }

    /// About 11 km, 1 km or 100 m.
    fn round(self, degrees: f64) -> f64 {
        let parts = match self {
            Self::City => 10.0,
            Self::Neighbourhood => 100.0,
            Self::Street => 1000.0,
        };
        (degrees * parts).round() / parts
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Wanted {
    pub(crate) why: String,
    pub(crate) precision: Precision,
}

pub(crate) fn parse(input: &Value) -> Result<Wanted, String> {
    let mut wanted: Wanted =
        serde_json::from_value(input.clone()).map_err(|error| error.to_string())?;
    wanted.why = wanted.why.chars().take(LONGEST_WHY).collect();
    Ok(wanted)
}

pub(crate) fn locate_tool() -> OfferedTool {
    OfferedTool::new(
        LOCATE,
        "Asks the person where they are now, for this request only, when what they asked depends \
         on it. It answers with a latitude and a longitude, rounded. Do not write the place down.",
        &[
            (
                "why",
                text_property("What it is for, in few words, as the person will read it"),
            ),
            (
                "precision",
                json!({"type": "string", "enum": ["city", "neighbourhood", "street"],
                    "description": "No closer than the request needs"}),
            ),
        ],
        &["why", "precision"],
    )
}

/// The places shared in the turns under way, by conversation.
#[derive(Debug, Default)]
pub(crate) struct Places(Mutex<HashMap<String, (f64, f64)>>);

impl Places {
    fn all(&self) -> MutexGuard<'_, HashMap<String, (f64, f64)>> {
        // Nothing done under this lock can panic halfway.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn has(&self, conversation: &str) -> bool {
        self.all().contains_key(conversation)
    }

    /// What the bot is told.
    pub(crate) fn told(&self, conversation: &str) -> Option<String> {
        let place = self.all().get(conversation).copied();
        place.map(|(latitude, longitude)| {
            format!("The person is near latitude {latitude}, longitude {longitude}.")
        })
    }

    pub(crate) fn forget(&self, conversation: &str) {
        self.all().remove(conversation);
    }
}

impl Core {
    /// The person says where they are, which answers the request for it.
    ///
    /// # Errors
    ///
    /// Fails when nothing waits for it, it was not asked of this person, or it is no place.
    pub async fn share_location(
        &self,
        approval: ApprovalId,
        person: PersonId,
        latitude: f64,
        longitude: f64,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        let found = store.waiting_request(approval.clone()).await?;
        let asked = found.filter(|(_, asked)| asked.approval.kind == StepKind::Location);
        let Some((turn, asked)) = asked else {
            return Err(CoreError::Invalid("nothing waits for a place"));
        };
        if store.turn_asker(turn).await? != Some(person.clone()) {
            return Err(CoreError::Invalid("only who asked says where they are"));
        }
        if !(latitude.abs() <= 90.0 && longitude.abs() <= 180.0) {
            return Err(CoreError::Invalid("this is no place"));
        }
        let precision = Precision::named(asked.approval.command.as_deref().unwrap_or_default());
        let place = (precision.round(latitude), precision.round(longitude));
        let conversation = asked.conversation_id.to_string();
        self.inner.places.all().insert(conversation, place);
        let by = Some(person).filter(|by| *by != PersonId::owner());
        // Who may give it was judged above: a plain yes is refused for this request.
        self.inner.settle_request(approval, Answer::Once, by).await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::Precision;

    #[test]
    fn a_place_is_rounded_to_what_was_asked() -> Result<()> {
        ensure!(Precision::City.round(-23.55052) == -23.6);
        ensure!(Precision::Neighbourhood.round(-23.55052) == -23.55);
        ensure!(Precision::Street.round(-46.633308) == -46.633);
        Ok(())
    }
}
