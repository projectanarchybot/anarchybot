//! Connectors of the second kind: a service that is only looked at, by its key.

use anarchy_store::{Connector, ConnectorId};
use anarchy_tools::{ByKey, KeyedProblem, KeyedServer};
use zeroize::Zeroizing;

use crate::{
    Core, CoreError, Inner,
    connectors::{address, key_id},
    vault::Secret,
};

impl Inner {
    /// The service at an address, held to the web over https: its key never goes in the open,
    /// into this machine nor into a private network.
    pub(crate) fn keyed_server(
        &self,
        written: &str,
        by_key: ByKey,
        key: Option<&Secret>,
    ) -> Result<KeyedServer, CoreError> {
        by_key.check().map_err(CoreError::Invalid)?;
        let parsed = address(written)?;
        let tested = self.connectors.keyed_origin.as_deref();
        let http = if tested.is_some_and(|origin| written.starts_with(origin)) {
            &self.connectors.http
        } else if parsed.is_encrypted() && parsed.is_of_the_web() && !written.contains('?') {
            &self.connectors.public
        } else {
            return Err(CoreError::Invalid(
                "a service read by its key has an https address of the web",
            ));
        };
        let key = key.ok_or(CoreError::Invalid("this service needs its key"))?;
        let key = Zeroizing::new(key.expose().to_owned());
        Ok(KeyedServer::new(http.clone(), parsed, by_key, key))
    }
}

impl Core {
    /// Reads, once and keeping nothing, what needs no value of a service read by its key, and
    /// says of each why it brought nothing, if it did not. Without a key, the one kept for the
    /// connector `id` at this same address is used.
    ///
    /// # Errors
    ///
    /// Fails when the address, the key or what may be read cannot be used.
    pub async fn test_connector(
        &self,
        id: Option<ConnectorId>,
        written: &str,
        key: Option<Secret>,
        by_key: ByKey,
    ) -> Result<Vec<(String, Option<KeyedProblem>)>, CoreError> {
        let written = written.trim();
        let typed = key.filter(|key| !key.expose().is_empty());
        let key = match (typed, id) {
            (Some(key), _) => Some(key),
            (None, Some(id)) => self.kept_key(&id, written).await?,
            (None, None) => None,
        };
        let server = self.inner.keyed_server(written, by_key, key.as_ref())?;
        Ok(server.check().await)
    }

    /// The key of a connector, only for the address it was typed for.
    async fn kept_key(&self, id: &ConnectorId, address: &str) -> Result<Option<Secret>, CoreError> {
        let connectors = self.inner.store.connectors().await?;
        let kept = |one: &Connector| one.id == *id && one.address == address;
        let sealed = connectors.into_iter().find(kept).and_then(|one| one.key);
        match sealed {
            Some(sealed) => Ok(Some(
                self.inner.accounts.vault()?.unseal(&key_id(id), &sealed)?,
            )),
            None => Ok(None),
        }
    }
}
