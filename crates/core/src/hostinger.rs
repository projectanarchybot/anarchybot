//! The VPS by its provider, Hostinger, through its official API (developers.hostinger.com) and
//! the key the person keeps in the vault under that name. Only looking, restarting and copying
//! the machine are ever asked, though such a key can do everything in the account.

use std::time::Duration;

use anarchy_tools::Address;
use serde::Deserialize;

use crate::{CoreError, Inner};

/// Where the API is. Only a test takes another.
pub(crate) const API: &str = "https://developers.hostinger.com";
/// The name of the secret in the vault.
const SECRET: &str = "Hostinger";
const ANSWERS_WITHIN: Duration = Duration::from_secs(15);
const LARGEST_ANSWER: usize = 512 * 1024;

/// What the bot says of any of it, so that the person knows what they put in the vault.
pub(crate) const REACH: &str = "This key can do everything in the Hostinger account (buying and \
    erasing included), not only the VPS. Say so.";

const NO_KEY: CoreError = CoreError::Invalid(
    "no key of Hostinger: the person adds it in the vault, under the name Hostinger",
);
const REFUSED: CoreError = CoreError::Invalid("Hostinger did not take the key");
const NO_ANSWER: CoreError = CoreError::Invalid("Hostinger did not answer");

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Machine {
    pub(crate) id: u64,
    pub(crate) hostname: String,
    pub(crate) state: String,
    subscription_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Subscription {
    id: String,
    status: String,
    expires_at: Option<String>,
    next_billing_at: Option<String>,
    #[serde(default)]
    is_auto_renewed: bool,
}

#[derive(Debug, Deserialize)]
struct Snapshot {
    created_at: String,
}

impl Inner {
    async fn hostinger_key(&self) -> Result<String, CoreError> {
        let (id, sealed) = self.store.secret_named(SECRET).await?.ok_or(NO_KEY)?;
        let vault = self.accounts.vault()?;
        let value = vault.unseal(&format!("secret:{id}"), &sealed)?;
        Ok(value.expose().to_owned())
    }

    /// One question, answered with JSON. `None` when there is no such thing.
    async fn hostinger<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        post: bool,
    ) -> Result<Option<T>, CoreError> {
        let key = self.hostinger_key().await?;
        let address = Address::parse(&format!("{}{path}", self.hostinger_api));
        let address = address.map_err(|_| NO_ANSWER)?;
        let answered = if post {
            self.connectors
                .http
                .post_with_key(&address, &key, LARGEST_ANSWER, ANSWERS_WITHIN)
                .await
        } else {
            self.connectors
                .http
                .look_with_key(&address, Some(&key), LARGEST_ANSWER, ANSWERS_WITHIN)
                .await
        };
        match answered {
            Some((200..=299, body)) => {
                Ok(Some(serde_json::from_slice(&body).map_err(|_| NO_ANSWER)?))
            }
            Some((404, _)) => Ok(None),
            Some((401 | 403, _)) => Err(REFUSED),
            _ => Err(NO_ANSWER),
        }
    }

    pub(crate) async fn machines(&self) -> Result<Vec<Machine>, CoreError> {
        let machines = self
            .hostinger("/api/vps/v1/virtual-machines", false)
            .await?;
        Ok(machines.unwrap_or_default())
    }

    /// The one named, or the only one.
    pub(crate) async fn machine(&self, which: Option<&str>) -> Result<Machine, CoreError> {
        let machines = self.machines().await?;
        let named = which.map(str::trim).filter(|which| !which.is_empty());
        let mut found = machines
            .into_iter()
            .filter(|one| named.is_none_or(|named| one.hostname.eq_ignore_ascii_case(named)));
        match (found.next(), found.next()) {
            (Some(one), None) => Ok(one),
            _ => Err(CoreError::Invalid(
                "say which machine, by the name settings_find tells",
            )),
        }
    }

    pub(crate) async fn restart_machine(&self, id: u64) -> Result<(), CoreError> {
        let path = format!("/api/vps/v1/virtual-machines/{id}/restart");
        let taken: Option<serde_json::Value> = self.hostinger(&path, true).await?;
        taken.map(drop).ok_or(NO_ANSWER)
    }

    /// It takes the place of the copy the machine had.
    pub(crate) async fn copy_machine(&self, id: u64) -> Result<(), CoreError> {
        let path = format!("/api/vps/v1/virtual-machines/{id}/snapshot");
        let taken: Option<serde_json::Value> = self.hostinger(&path, true).await?;
        taken.map(drop).ok_or(NO_ANSWER)
    }

    /// Each machine with its state, its copy and when it ends.
    pub(crate) async fn told_machines(&self) -> Result<String, CoreError> {
        let machines = self.machines().await?;
        // The billing is of the same key; one that may not read it still looks at the machines.
        let plans: Vec<Subscription> = self
            .hostinger("/api/billing/v1/subscriptions", false)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut told = Vec::new();
        for machine in &machines {
            let mut line = format!("{}: {}", machine.hostname, machine.state);
            let path = format!("/api/vps/v1/virtual-machines/{}/snapshot", machine.id);
            let copy: Option<Snapshot> = self.hostinger(&path, false).await.ok().flatten();
            line += &match copy {
                Some(copy) => format!(", copy of {}", copy.created_at),
                None => ", no copy of the machine".to_owned(),
            };
            let plan = plans
                .iter()
                .find(|plan| Some(&plan.id) == machine.subscription_id.as_ref());
            if let Some(plan) = plan {
                let renews = plan
                    .next_billing_at
                    .as_ref()
                    .filter(|_| plan.is_auto_renewed);
                match (renews, &plan.expires_at) {
                    (Some(at), _) => line += &format!(", renews by itself on {at}"),
                    (None, Some(at)) => line += &format!(", ends on {at}"),
                    (None, None) => line += &format!(", plan {}", plan.status),
                }
            }
            told.push(line);
        }
        told.push(REACH.to_owned());
        Ok(told.join("\n"))
    }
}
