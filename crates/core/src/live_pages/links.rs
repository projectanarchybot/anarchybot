//! The link to look at a page from outside. Its token has 256 random bits and is kept only as a
//! hash; the password only as what PBKDF2 makes of it.

use std::num::NonZeroU32;

use anarchy_store::{
    AttachmentKind, Block, Body, LinkRow, LivePage, LivePageId, PersonId, StoreError,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::pbkdf2;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    Core, CoreError, Event, now,
    vault::{Secret, from_hex, hex},
};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a link may last, in days.
const LASTS: [u32; 3] = [1, 7, 30];
const LONGEST_PASSWORD: usize = 200;
/// Slow enough to make guessing dear, quick enough for who knows it.
const ROUNDS: NonZeroU32 = NonZeroU32::MIN.saturating_add(199_999);
const HASH: pbkdf2::Algorithm = pbkdf2::PBKDF2_HMAC_SHA256;
const HASH_BYTES: usize = 32;
/// The biggest picture a copy takes along.
const LARGEST_PICTURE: i64 = 1024 * 1024;

/// What opening a link gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Visit {
    /// The copy of the page, as JSON.
    Page(String),
    /// It has a password, and none was given.
    Asks,
    Wrong,
}

impl Core {
    /// Makes the link of a page of `person`, or changes the one it has. `password` absent leaves
    /// what there was, and empty takes it away. Answers with the token of a new link, which is not
    /// told again.
    ///
    /// # Errors
    ///
    /// Fails when the page is not theirs, or the password or the days are not allowed.
    pub async fn link_page(
        &self,
        person: PersonId,
        id: LivePageId,
        password: Option<Secret>,
        days: u32,
    ) -> Result<Option<String>, CoreError> {
        if !LASTS.contains(&days) {
            return Err(CoreError::Invalid("a link lasts 1, 7 or 30 days"));
        }
        let password = match password {
            Some(password) => Some(sealed(password).await?),
            None => None,
        };
        let until = now() + i64::from(days) * DAY_MS;
        let store = &self.inner.store;
        let page = store.live_page(Some(person.clone()), id.clone()).await?;
        let token = if page.link.is_some() {
            store.change_link(person, id, until, password).await?;
            None
        } else {
            let token = Secret::random()?;
            let (salt, password) = password.unwrap_or_default();
            let link = LinkRow {
                token: digest(token.expose()),
                salt,
                password,
                until,
                copy: self.copy_of(&page).await?.to_string(),
            };
            store.put_link(person, id, link).await?;
            Some(token.expose().to_owned())
        };
        self.inner.tell(Event::Pages);
        Ok(token)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unlink_page(&self, person: PersonId, id: LivePageId) -> Result<(), CoreError> {
        self.inner.store.remove_link(person, id).await?;
        self.inner.tell(Event::Pages);
        Ok(())
    }

    /// The hash a link is kept by, when there is one still good for this token.
    ///
    /// # Errors
    ///
    /// Fails as for a page that is not there when there is none.
    pub async fn link_of(&self, token: &str) -> Result<String, CoreError> {
        let kept = digest(token);
        self.inner.store.opened_link(kept.clone(), now()).await?;
        Ok(kept)
    }

    /// Opens the link kept by `kept`, with the password that was typed.
    ///
    /// # Errors
    ///
    /// Fails as for a page that is not there when the link is off or past its date.
    pub async fn visit(&self, kept: String, password: Option<Secret>) -> Result<Visit, CoreError> {
        let link = self.inner.store.opened_link(kept, now()).await?;
        let Some(hash) = link.password else {
            return Ok(Visit::Page(link.copy));
        };
        let Some(password) = password.filter(|typed| !typed.expose().is_empty()) else {
            return Ok(Visit::Asks);
        };
        let salt = from_hex(&link.salt).ok_or(CoreError::Crypto)?;
        let hash = from_hex(&hash).ok_or(CoreError::Crypto)?;
        let right = tokio::task::spawn_blocking(move || {
            let typed = password.expose().as_bytes();
            pbkdf2::verify(HASH, ROUNDS, &salt, typed, &hash).is_ok()
        });
        let right = right.await.map_err(|_| CoreError::Crypto)?;
        Ok(if right {
            Visit::Page(link.copy)
        } else {
            Visit::Wrong
        })
    }

    /// The page as whoever has the link sees it: as it is now, with no button, no name of anyone
    /// and nothing that leads back here.
    async fn copy_of(&self, page: &LivePage) -> Result<Value, CoreError> {
        let mut blocks = Vec::with_capacity(page.blocks.len());
        for block in &page.blocks {
            match &block.body {
                Body::Button { .. } => {}
                Body::Image { file, alt } => {
                    let picture = self.picture(page, file.as_str()).await?;
                    let body = match picture {
                        Some(data) => json!({"kind": "image", "data": data, "alt": alt}),
                        None => json!({"kind": "text", "text": alt}),
                    };
                    blocks.push(json!({"id": block.id, "body": body}));
                }
                _ => blocks.push(as_json(block)?),
            }
        }
        Ok(json!({
            "title": page.title,
            "icon": page.icon,
            "changedAt": page.changed_at,
            "blocks": blocks,
        }))
    }

    /// A picture of a page inside an address of its own, when it is there and not too big.
    async fn picture(&self, page: &LivePage, file: &str) -> Result<Option<String>, CoreError> {
        let Some(conversation_id) = &page.conversation_id else {
            return Ok(None);
        };
        let store = &self.inner.store;
        let found = store.conversation_with_files(conversation_id.clone()).await;
        let files = match found {
            Ok((_, files)) => files,
            Err(StoreError::Removed | StoreError::NotFound(_)) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let attachment = files.iter().find(|one| {
            one.id.as_str() == file
                && one.kind == AttachmentKind::Image
                && one.bytes <= LARGEST_PICTURE
        });
        let Some(attachment) = attachment else {
            return Ok(None);
        };
        let folder = self.inner.files.of(conversation_id);
        let bytes = tokio::fs::read(folder.join(attachment.file_name())).await?;
        let kind = match attachment.extension.as_str() {
            "jpg" => "jpeg",
            other => other,
        };
        let data = STANDARD.encode(bytes);
        Ok(Some(format!("data:image/{kind};base64,{data}")))
    }
}

fn as_json(block: &Block) -> Result<Value, CoreError> {
    serde_json::to_value(block).map_err(|_| CoreError::Invalid("the page could not be copied"))
}

/// The salt and hash of a password, as they are kept. An empty one is no password.
async fn sealed(password: Secret) -> Result<(String, Option<String>), CoreError> {
    if password.expose().is_empty() {
        return Ok((String::new(), None));
    }
    if password.expose().len() > LONGEST_PASSWORD {
        return Err(CoreError::Invalid("the password is too long"));
    }
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|_| CoreError::Crypto)?;
    let hash = tokio::task::spawn_blocking(move || {
        let mut hash = [0; HASH_BYTES];
        let typed = password.expose().as_bytes();
        pbkdf2::derive(HASH, ROUNDS, &salt, typed, &mut hash);
        hex(&hash)
    });
    let hash = hash.await.map_err(|_| CoreError::Crypto)?;
    Ok((hex(&salt), Some(hash)))
}

fn digest(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}
