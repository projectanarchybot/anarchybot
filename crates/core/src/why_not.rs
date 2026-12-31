//! Why a connected app does not work, for the person to be told in words with what to do.

use std::time::Duration;

use anarchy_store::{Connector, ConnectorError, ConnectorId, PersonId, StoreError};
use anarchy_tools::{Address, Reached};
use serde::Serialize;

use crate::{Core, CoreError};

const PATIENCE: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WhyNot {
    Working,
    NoName,
    Closed,
    Slow,
    Certificate,
    Unreachable,
    Key,
    SignIn,
    Missing,
    Failing,
    /// Something answers there, and it is not an app that can be connected.
    NotAnApp,
    Program,
}

/// What is wrong, when the connector itself says enough.
fn known(connector: &Connector) -> Option<WhyNot> {
    match connector.error {
        None => Some(WhyNot::Working),
        Some(ConnectorError::SignIn | ConnectorError::SignInAgain) => Some(WhyNot::SignIn),
        _ if connector.program.is_some() => Some(WhyNot::Program),
        Some(ConnectorError::Refused) => Some(WhyNot::Key),
        Some(ConnectorError::Offline) => None,
    }
}

/// What asking its address once says. `by_key` is a service read by its key, whose address alone
/// answers nothing of use.
fn told_by(reached: Reached, by_key: bool) -> WhyNot {
    match reached {
        Reached::NoName => WhyNot::NoName,
        Reached::Closed => WhyNot::Closed,
        Reached::Slow => WhyNot::Slow,
        Reached::Certificate => WhyNot::Certificate,
        Reached::Unreachable => WhyNot::Unreachable,
        Reached::Status(401 | 403) => WhyNot::Key,
        Reached::Status(500..) => WhyNot::Failing,
        Reached::Status(_) if by_key => WhyNot::Failing,
        Reached::Status(404 | 410) => WhyNot::Missing,
        Reached::Status(_) => WhyNot::NotAnApp,
    }
}

impl Core {
    /// Why a connector does not work, or, given `typed`, why nothing was kept of one that was
    /// being written: only who may add connectors is to ask for that.
    ///
    /// # Errors
    ///
    /// Fails when nothing was typed and the person has no such connector.
    pub async fn why_not_connected(
        &self,
        person: PersonId,
        id: ConnectorId,
        typed: Option<String>,
    ) -> Result<WhyNot, CoreError> {
        let (address, by_key) = match typed {
            Some(typed) => (typed, false),
            None => {
                let connectors = self.inner.store.connectors().await?;
                let connector = connectors
                    .into_iter()
                    .find(|one| one.id == id && one.reached_by(&person))
                    .ok_or(StoreError::NotFound("connector"))?;
                if let Some(why) = known(&connector) {
                    return Ok(why);
                }
                (connector.address, connector.by_key.is_some())
            }
        };
        let Ok(address) = Address::parse(address.trim()) else {
            return Ok(WhyNot::NoName);
        };
        // Asked with the same client the connector uses, behind the same wall.
        let reached = self.inner.connectors.http.reached(&address, PATIENCE).await;
        Ok(told_by(reached, by_key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_is_no_app_is_told_apart_from_no_answer() {
        assert_eq!(told_by(Reached::Status(200), false), WhyNot::NotAnApp);
        assert_eq!(told_by(Reached::Status(404), false), WhyNot::Missing);
        assert_eq!(told_by(Reached::Status(404), true), WhyNot::Failing);
        assert_eq!(told_by(Reached::Status(502), false), WhyNot::Failing);
        assert_eq!(told_by(Reached::Status(401), false), WhyNot::Key);
        assert_eq!(told_by(Reached::Closed, false), WhyNot::Closed);
    }
}
