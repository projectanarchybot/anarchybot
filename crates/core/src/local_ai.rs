//! An AI running on the same computer as the server, found where the known programs listen and
//! offered once: nobody types where it is. Only this machine is ever asked.

use std::time::Duration;

use anarchy_tools::{Address, check_service};
use serde::Serialize;
use tokio::{task::JoinSet, time::timeout};

use crate::{Core, CoreError};

const PATIENCE: Duration = Duration::from_secs(2);

/// Where each known program listens unless told otherwise.
pub(crate) const KNOWN: [(&str, &str); 6] = [
    ("Ollama", "http://127.0.0.1:11434/v1"),
    ("LM Studio", "http://127.0.0.1:1234/v1"),
    ("llama.cpp", "http://127.0.0.1:8080/v1"),
    ("Jan", "http://127.0.0.1:1337/v1"),
    ("GPT4All", "http://127.0.0.1:4891/v1"),
    ("KoboldCpp", "http://127.0.0.1:5001/v1"),
];

/// One that answered, with what adding it takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalAi {
    pub name: String,
    pub address: String,
    pub models: Vec<String>,
}

/// Whether two addresses of this machine are the same place, however its name is written.
fn same_place(one: &str, other: &str) -> bool {
    let written = |address: &str| {
        let address = address.trim().trim_end_matches('/');
        address.replace("://localhost:", "://127.0.0.1:")
    };
    written(one) == written(other)
}

impl Core {
    /// The programs of AI found on this machine that are not used yet and were not put aside.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn local_ai(&self) -> Result<Vec<LocalAi>, CoreError> {
        let inner = &self.inner;
        let used = inner.store.providers().await?;
        let put_aside = inner.store.local_ai_dismissed().await?;
        let mut asked = JoinSet::new();
        for (at, (name, address)) in inner.local_ai.iter().enumerate() {
            let taken = used.iter().any(|one| same_place(&one.address, address));
            if taken || put_aside.contains(address) {
                continue;
            }
            let Ok(parsed) = Address::parse(address) else {
                continue;
            };
            let http = inner.connectors.http.clone();
            let (name, address) = (name.clone(), address.clone());
            asked.spawn(async move {
                let answered = timeout(PATIENCE, check_service(&http, &parsed, None)).await;
                let models = answered.ok()?.ok()?.models;
                (!models.is_empty()).then_some((
                    at,
                    LocalAi {
                        name,
                        address,
                        models,
                    },
                ))
            });
        }
        let mut found: Vec<(usize, LocalAi)> =
            asked.join_all().await.into_iter().flatten().collect();
        found.sort_by_key(|(at, _)| *at);
        Ok(found.into_iter().map(|(_, one)| one).collect())
    }

    /// Does not offer this one again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn dismiss_local_ai(&self, address: String) -> Result<(), CoreError> {
        let known = self.inner.local_ai.iter().any(|(_, one)| *one == address);
        if !known {
            return Err(CoreError::Invalid("there is no such program"));
        }
        Ok(self.inner.store.dismiss_local_ai(address).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_already_added_is_known_however_this_machine_is_written() {
        assert!(same_place("http://localhost:11434/v1/", KNOWN[0].1));
        assert!(!same_place("http://192.168.0.2:11434/v1", KNOWN[0].1));
    }

    #[test]
    fn only_this_machine_is_asked() {
        for (name, address) in KNOWN {
            assert!(address.starts_with("http://127.0.0.1:"), "{name}");
        }
    }
}
