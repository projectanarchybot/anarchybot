//! Leaving a list with one request, as RFC 8058 has it: only to an encrypted address of the web,
//! only one request, and only with a yes.

use std::sync::Arc;

use anarchy_store::PersonId;
use anarchy_tools::{Address, FetchError, Reach};

use super::reading::Reference;
use crate::{Core, CoreError, Inner};

/// What leaving a list would ask, of whom.
pub(super) struct Leaving {
    pub(super) address: Address,
    /// What the person is shown.
    pub(super) shown: String,
}

impl Inner {
    pub(super) async fn leaving(
        self: &Arc<Self>,
        person: PersonId,
        id: &str,
    ) -> Result<Leaving, CoreError> {
        let reference = Reference::parse(id)?;
        let (account, headers) = self.mail_headers(person, &reference).await?;
        let none = CoreError::Invalid("this list cannot be left with one click");
        let url = headers.one_click.ok_or(none)?;
        // The address was written by a stranger: it may only be of the web, unless the server of
        // the account itself is of this machine.
        let at_home = Address::parse(&format!("http://{}", account.imap.host))
            .is_ok_and(|host| host.reach() == Reach::Machine);
        let address = Address::parse(&url).ok().filter(|address| {
            let near = at_home && address.reach() == Reach::Machine;
            (address.is_private() && (address.reach() == Reach::World || near))
                && self.mail.fetcher.allows(address)
        });
        let address = address.ok_or(CoreError::Invalid("this address cannot be used"))?;
        let shown = format!(
            "Unsubscribe from: {}\nSends one request to: {}",
            headers.from.written(),
            address.text()
        );
        Ok(Leaving { address, shown })
    }

    pub(super) async fn leave(&self, leaving: &Leaving) -> Result<(), CoreError> {
        let headers = [("content-type", "application/x-www-form-urlencoded")];
        let answer = self
            .mail
            .fetcher
            .send(
                "POST",
                &leaving.address,
                &headers,
                "List-Unsubscribe=One-Click",
                None,
            )
            .await;
        match answer {
            Ok(answer) if answer.status != 404 => Ok(()),
            Ok(_) | Err(FetchError::Refused | FetchError::Changed | FetchError::Unreadable) => {
                Err(CoreError::Invalid("the list did not take the request"))
            }
            Err(FetchError::Forbidden) => Err(CoreError::Invalid("this address cannot be used")),
            Err(FetchError::Unreachable) => Err(CoreError::Offline),
        }
    }
}

impl Core {
    /// Leaves the list a message came from, as the person pressed to.
    ///
    /// # Errors
    ///
    /// Fails when the list cannot be left so, or does not take the request.
    pub async fn unsubscribe_mail(&self, person: PersonId, id: &str) -> Result<(), CoreError> {
        let leaving = self.inner.leaving(person, id).await?;
        self.inner.leave(&leaving).await
    }
}
