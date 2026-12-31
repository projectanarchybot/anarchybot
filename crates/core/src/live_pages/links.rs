//! The link to look at a page from outside. Its token has 256 random bits and is kept only as a
//! hash.

use anarchy_store::{
    AttachmentKind, Block, Body, LinkRow, LivePage, LivePageId, PersonId, StoreError,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use crate::{
    Core, CoreError, Event,
    link_password::{self, Typed},
    now,
    vault::{Secret, digest},
};

pub(crate) const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a link may last, in days.
pub(crate) const LASTS: [u32; 3] = [1, 7, 30];
/// The biggest picture a copy takes along.
const LARGEST_PICTURE: i64 = 1024 * 1024;

/// What opening a link gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Visit {
    /// The copy of the page, or what the link of files holds, as JSON.
    Opened(String),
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
            Some(password) => Some(link_password::sealed(password).await?),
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

    /// The hash a link is kept by, when there is one still good for this token: of a page, or of
    /// files.
    ///
    /// # Errors
    ///
    /// Fails as for a link that never was when there is none.
    pub async fn link_of(&self, token: &str) -> Result<String, CoreError> {
        let kept = digest(token);
        let store = &self.inner.store;
        match store.opened_link(kept.clone(), now()).await {
            Err(StoreError::NotFound(_)) => drop(store.linked(kept.clone(), now()).await?),
            page => drop(page?),
        }
        Ok(kept)
    }

    /// Opens the link kept by `kept`, with the password that was typed.
    ///
    /// # Errors
    ///
    /// Fails as for a link that never was when it is off or past its date.
    pub async fn visit(&self, kept: String, password: Option<Secret>) -> Result<Visit, CoreError> {
        let link = match self.inner.store.opened_link(kept.clone(), now()).await {
            Err(StoreError::NotFound(_)) => return self.visit_files(kept, password).await,
            link => link?,
        };
        let typed = link_password::typed(password, &link.salt, link.password.as_deref()).await?;
        Ok(match typed {
            Typed::Right => Visit::Opened(link.copy),
            Typed::Missing => Visit::Asks,
            Typed::Wrong => Visit::Wrong,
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
