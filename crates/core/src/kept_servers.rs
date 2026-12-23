//! The other servers a person goes to from this one. Only a name and where it is are kept: this
//! server asks nothing of them.

use anarchy_store::{KeptServer, PersonId};
use anarchy_tools::Address;

use crate::{Core, CoreError, now};

const LONGEST_SERVER_NAME: usize = 40;

/// Where another server is, as the browser is sent there: the scheme and the place, with nothing
/// after it. Without a scheme, an address of the house is plain and any other is encrypted; plain
/// is taken for no other.
fn server_address(written: &str) -> Result<String, CoreError> {
    const WRONG: CoreError = CoreError::Invalid("this address cannot be used");
    let written = written.trim().trim_end_matches('/');
    let parse = |text: &str| Address::parse(text).map_err(|_| WRONG);
    let (scheme, place) = match written.split_once("://") {
        Some(parts) => parts,
        None => {
            let near = parse(&format!("http://{written}"))?.may_carry_a_key();
            (if near { "http" } else { "https" }, written)
        }
    };
    let place = place.to_ascii_lowercase();
    let address = format!("{}://{place}", scheme.to_ascii_lowercase());
    let parsed = parse(&address)?;
    // A host and at most a port, and nothing else: no path, parameter or port that is not one.
    let read = match parsed.port() {
        Some(port) => format!("{}:{port}", parsed.host()),
        None => parsed.host().to_owned(),
    };
    if read == place && parsed.may_carry_a_key() {
        Ok(address)
    } else {
        Err(WRONG)
    }
}

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept_servers(&self, person: PersonId) -> Result<Vec<KeptServer>, CoreError> {
        Ok(self.inner.store.kept_servers(person).await?)
    }

    /// Keeps another server, or changes the one of this id.
    ///
    /// # Errors
    ///
    /// Fails when the name or the address cannot be used, or the person can keep no more.
    pub async fn keep_server(
        &self,
        person: PersonId,
        id: Option<String>,
        name: &str,
        address: &str,
    ) -> Result<(), CoreError> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > LONGEST_SERVER_NAME {
            return Err(CoreError::Invalid("give it a short name"));
        }
        let server = KeptServer {
            id: id.unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()),
            name,
            address: server_address(address)?,
        };
        Ok(self.inner.store.keep_server(person, server, now()).await?)
    }

    /// # Errors
    ///
    /// Fails when the person has no such server.
    pub async fn forget_server(&self, person: PersonId, id: String) -> Result<(), CoreError> {
        Ok(self.inner.store.forget_server(person, id).await?)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn only_an_address_of_the_house_goes_without_encryption() -> Result<()> {
        for (written, kept) in [
            (" Shop.Example.com/ ", "https://shop.example.com"),
            ("192.168.0.20:4317", "http://192.168.0.20:4317"),
            ("nas.local", "http://nas.local"),
            ("https://192.168.0.20", "https://192.168.0.20"),
            ("HTTP://localhost:4317", "http://localhost:4317"),
        ] {
            assert_eq!(server_address(written)?, kept, "{written}");
        }
        for written in [
            "http://shop.example.com",
            "javascript:alert(1)",
            "ftp://nas.local",
            "https://bia:secret@shop.example.com",
            "https://shop.example.com/?key=1",
            "https://shop.example.com#key",
            "shop.example.com\\@evil.example.com",
            "two words.example.com",
            "nas:alert(1)",
            "",
        ] {
            assert!(server_address(written).is_err(), "{written}");
        }
        Ok(())
    }
}
