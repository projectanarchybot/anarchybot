//! Secrets the person keeps for the tools of some agents.

use anarchy_store::{AgentId, SecretId, SecretSummary};

use crate::{Core, CoreError, vault::Secret};

const LONGEST_SECRET_NAME: usize = 80;
const LONGEST_SECRET: usize = 10_000;

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn secrets(&self) -> Result<Vec<SecretSummary>, CoreError> {
        Ok(self.inner.store.secrets().await?)
    }

    /// Creates or changes a secret. Without a value, keeps the one it has.
    ///
    /// # Errors
    ///
    /// Fails when the name or value cannot be used, or an agent does not exist.
    pub async fn put_secret(
        &self,
        id: SecretId,
        name: &str,
        value: Option<Secret>,
        agent_ids: Vec<AgentId>,
    ) -> Result<(), CoreError> {
        let name = name.trim().to_owned();
        if !(1..=LONGEST_SECRET_NAME).contains(&name.chars().count())
            || name.contains(char::is_control)
        {
            return Err(CoreError::Invalid("this name cannot be used"));
        }
        let sealed = match value {
            Some(value) if (1..=LONGEST_SECRET).contains(&value.expose().len()) => {
                let vault = self.inner.accounts.vault()?;
                Some(vault.seal(&format!("secret:{id}"), &value)?)
            }
            Some(_) => return Err(CoreError::Invalid("this value cannot be used")),
            None => None,
        };
        self.inner
            .store
            .put_secret(id, name, sealed, agent_ids)
            .await?;
        self.inner.cover_kept().await;
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_secret(&self, id: SecretId) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_secret(id).await?)
    }
}
