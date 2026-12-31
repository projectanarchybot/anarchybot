//! Telling another system of the person that something of theirs ended. The database queues each
//! call as the thing ends; here they are sent, signed, tried again with growing waits and always
//! with the same id, through the wall that keeps requests out of the inside of the network.

use std::{sync::Arc, time::Duration};

use anarchy_store::{PersonId, TellCall, Told};
use anarchy_tools::{Address, Fetcher};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::Sha256;
use tokio::time::sleep;

use crate::{Core, CoreError, Inner, log, now, vault::Secret, vault::hex};

/// How often what is due is looked for.
const LOOKED_EVERY: Duration = Duration::from_secs(2);
/// The waits between one try and the next, after which the call is given up.
const WAITS: [i64; 5] = [60, 5 * 60, 30 * 60, 2 * 60 * 60, 12 * 60 * 60];
const LONGEST_LINK: usize = 2_000;

/// What the person has the other system told of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TellOf {
    pub routines: bool,
    pub flows: bool,
    pub requests: bool,
}

/// What is set up, as its person sees it: never the link, which may carry a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telling {
    pub host: String,
    pub of: TellOf,
}

fn link_id(person: &PersonId) -> String {
    format!("tell-link:{person}")
}

fn key_id(person: &PersonId) -> String {
    format!("tell-key:{person}")
}

/// When to try once more after `tries` that failed: absent when it is given up.
fn next_after(tries: u32, at: i64) -> Option<i64> {
    let wait = WAITS.get(usize::try_from(tries).ok()?)?;
    Some(at + wait * 1000)
}

fn signed(key: &str, body: &str) -> Result<String, CoreError> {
    let mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(|_| CoreError::Crypto)?;
    let proof = mac.chain_update(body.as_bytes()).finalize().into_bytes();
    Ok(format!("sha256={}", hex(&proof)))
}

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telling(&self, person: PersonId) -> Result<Option<Telling>, CoreError> {
        let told = self.inner.store.told(person).await?;
        Ok(told.map(|told| Telling {
            host: told.host,
            of: TellOf {
                routines: told.routines,
                flows: told.flows,
                requests: told.requests,
            },
        }))
    }

    /// Sets up the other system of a person. Without a link, the one kept stays. Gives back the
    /// key that signs the calls when it is a new one, which is the one time it is shown.
    ///
    /// # Errors
    ///
    /// Fails when the link cannot be used, or nothing can be sealed.
    pub async fn put_telling(
        &self,
        person: PersonId,
        link: Option<Secret>,
        of: TellOf,
        new_key: bool,
    ) -> Result<Option<Secret>, CoreError> {
        let inner = &self.inner;
        let kept = inner.store.told(person.clone()).await?;
        let vault = inner.accounts.vault()?;
        let typed = link
            .as_ref()
            .map(|link| link.expose().trim())
            .filter(|link| !link.is_empty());
        let (host, link) = match (typed, &kept) {
            (Some(typed), _) => {
                let refused = CoreError::Invalid("this link cannot be used");
                if typed.len() > LONGEST_LINK {
                    return Err(refused);
                }
                let Ok(address) = Address::parse(typed) else {
                    return Err(refused);
                };
                let encrypted = address.is_encrypted() || inner.is_tested(typed);
                if !encrypted || !inner.may_watch(&address, typed) {
                    return Err(refused);
                }
                let sealed = vault.seal(&link_id(&person), &Secret::new(typed.to_owned()))?;
                (address.host().to_owned(), sealed)
            }
            (None, Some(kept)) => (kept.host.clone(), kept.link.clone()),
            (None, None) => return Err(CoreError::Invalid("paste the link of the other system")),
        };
        let fresh = (new_key || kept.is_none())
            .then(Secret::random)
            .transpose()?;
        let key = match (&fresh, kept) {
            (Some(fresh), _) => vault.seal(&key_id(&person), fresh)?,
            (None, Some(kept)) => kept.key,
            (None, None) => return Err(CoreError::Crypto),
        };
        let told = Told {
            person,
            host,
            link,
            key,
            routines: of.routines,
            flows: of.flows,
            requests: of.requests,
        };
        inner.store.put_told(told).await?;
        Ok(fresh)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_telling(&self, person: PersonId) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_told(person).await?)
    }

    /// The last calls to the other system of a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tell_calls(&self, person: PersonId) -> Result<Vec<TellCall>, CoreError> {
        let mut calls = self.inner.store.tell_calls(person).await?;
        let mask = self.inner.store.mask();
        for call in &mut calls {
            mask.hide(&mut call.name);
        }
        Ok(calls)
    }

    /// Sends again a call that ended, with its own id.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such call.
    pub async fn tell_again(&self, person: PersonId, id: String) -> Result<(), CoreError> {
        Ok(self.inner.store.send_again(person, id, now()).await?)
    }
}

impl Inner {
    /// Sends each call whose time came.
    async fn send_due(&self) -> Result<(), CoreError> {
        for (call, told) in self.store.due_calls(now()).await? {
            let sent = self.send_call(&call, &told).await;
            let next = match sent {
                true => None,
                false => next_after(call.tries, now()),
            };
            self.store.tried_call(call.id, sent, next).await?;
        }
        Ok(())
    }

    /// One try. Whether the other side took it: only a success counts, and nothing is followed.
    async fn send_call(&self, call: &TellCall, told: &Told) -> bool {
        let tried = async {
            let vault = self.accounts.vault()?;
            let link = vault.unseal(&link_id(&told.person), &told.link)?;
            let key = vault.unseal(&key_id(&told.person), &told.key)?;
            let address = Address::parse(link.expose())
                .map_err(|_| CoreError::Invalid("this link cannot be used"))?;
            let mut name = call.name.clone();
            self.store.mask().hide(&mut name);
            let body = json!({
                "id": call.id,
                "event": call.kind,
                "name": name,
                "result": call.result,
                "at": call.at,
            })
            .to_string();
            let signature = signed(key.expose(), &body)?;
            let headers = [
                ("content-type", "application/json"),
                ("x-anarchy-id", call.id.as_str()),
                ("x-anarchy-signature", signature.as_str()),
            ];
            let fetcher = match self.is_tested(link.expose()) {
                true => Fetcher::new(false).map_err(|_| CoreError::Crypto)?,
                false => self.web.clone(),
            };
            let answered = fetcher
                .without_redirects()
                .send("POST", &address, &headers, &body, None)
                .await;
            Ok::<_, CoreError>(answered.is_ok_and(|answer| (200..300).contains(&answer.status)))
        };
        // Nothing of the link is written down, which the error might carry.
        tried.await.unwrap_or(false)
    }
}

/// Sends what is due, for as long as the server runs.
pub(crate) async fn keep_telling(inner: Arc<Inner>) {
    loop {
        if let Err(error) = inner.send_due().await {
            log("could not tell another system", &error);
        }
        sleep(LOOKED_EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_try_waits_longer_and_the_last_gives_up() {
        let waits: Vec<_> = (0..6).map(|tries| next_after(tries, 1_000)).collect();
        assert_eq!(
            waits,
            [
                Some(61_000),
                Some(301_000),
                Some(1_801_000),
                Some(7_201_000),
                Some(43_201_000),
                None
            ]
        );
    }
}
