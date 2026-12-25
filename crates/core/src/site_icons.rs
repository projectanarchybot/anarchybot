//! The picture of the site of a connector added by its address, fetched once. Only pictures made
//! of dots are kept: a vector could carry a program.

use std::{sync::Arc, time::Duration};

use anarchy_store::{ConnectorId, PersonId};
use anarchy_tools::Address;

use crate::{Core, CoreError, Event, Inner, log};

/// Bytes of the largest picture kept.
const LARGEST: usize = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);

impl Core {
    /// The picture of a connector `person` sees, and its kind.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connector_icon(
        &self,
        id: ConnectorId,
        person: PersonId,
    ) -> Result<Option<(String, Vec<u8>)>, CoreError> {
        Ok(self.inner.store.connector_icon(id, person).await?)
    }
}

impl Inner {
    /// Looks for the picture in the background: without one, the screen shows its own.
    pub(crate) fn fetch_icon(self: &Arc<Self>, id: ConnectorId, written: String) {
        let inner = Arc::clone(self);
        self.connectors.spawn(async move {
            let Some((kind, picture)) = inner.icon_of(&written).await else {
                return;
            };
            match inner.store.put_connector_icon(id, kind, picture).await {
                Ok(()) => inner.tell(Event::Connectors),
                Err(error) => log("could not keep the picture of a connector", &error),
            }
        });
    }

    /// The picture of the site an address is of, or of the site above it, as `mcp.` of one.
    async fn icon_of(&self, written: &str) -> Option<(&'static str, Vec<u8>)> {
        let address = Address::parse(written).ok()?;
        // The one of the tests is spoken to as it is; any other only as one of the web.
        let tested = self.connectors.keyed_origin.as_deref();
        let tested = tested.is_some_and(|origin| written.starts_with(origin));
        let http = match tested {
            true => &self.connectors.http,
            false if address.is_encrypted() && address.is_of_the_web() => &self.connectors.public,
            false => return None,
        };
        let scheme = written.split("://").next()?;
        let host = match address.port() {
            Some(port) => format!("{}:{port}", address.host()),
            None => address.host().to_owned(),
        };
        let above = host
            .split_once('.')
            .map(|(_, above)| above)
            .filter(|above| above.contains('.') && !tested);
        for host in [Some(host.as_str()), above].into_iter().flatten() {
            let icon = Address::parse(&format!("{scheme}://{host}/favicon.ico")).ok()?;
            let answer = http.look(&icon, LARGEST + 1, PATIENCE).await;
            let picture = answer.filter(|(status, body)| *status == 200 && body.len() <= LARGEST);
            if let Some((_, picture)) = picture
                && let Some(kind) = kind(&picture)
            {
                return Some((kind, picture));
            }
        }
        None
    }
}

/// The kind of a picture, told by how it begins and never by what was said of it.
fn kind(picture: &[u8]) -> Option<&'static str> {
    match picture {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0, 0, 1, 0, ..] => Some("image/x-icon"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::kind;

    #[test]
    fn only_pictures_made_of_dots_are_taken() {
        assert_eq!(kind(b"\x89PNG\r\n\x1a\n..."), Some("image/png"));
        assert_eq!(kind(b"RIFF\x10\0\0\0WEBPVP8 "), Some("image/webp"));
        for not in [
            b"<svg xmlns=\"x\">".as_slice(),
            b"<!doctype html>",
            b"RIFF\0\0\0\0WAVE",
            b"",
        ] {
            assert_eq!(kind(not), None);
        }
    }
}
