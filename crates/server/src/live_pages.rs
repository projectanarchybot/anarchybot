//! What a tab asks of the pages.

use anarchy_core::CoreError;

use crate::{
    public,
    session::Session,
    wire::{Command, Payload, ShownPage},
};

impl Session {
    pub(crate) async fn pages(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        // Where people of other machines reach the program, when they do.
        let outside = self
            .app
            .access
            .is_public()
            .then(|| self.app.access.address());
        match command {
            Command::LivePages => {
                let pages = core.live_pages(person).await?;
                return Ok(Some(Payload::LivePages(pages)));
            }
            Command::LivePage { id } => {
                let shown = ShownPage {
                    page: core.live_page(person, id).await?,
                    linkable: outside.is_some(),
                };
                return Ok(Some(Payload::LivePage(Box::new(shown))));
            }
            Command::MadeBy { agent_id } => {
                let made = core.made_by(person, agent_id).await?;
                return Ok(Some(Payload::Made(made)));
            }
            Command::TickPage {
                id,
                block,
                item,
                done,
            } => core.tick_page(person, id, (block, item, done)).await?,
            Command::KeepPage { id } => core.keep_page(person, id).await?,
            Command::SharePage { id, everybody } => {
                core.share_page(person, id, everybody).await?;
            }
            Command::RestorePage { id } => core.restore_page(person, id).await?,
            Command::RemovePage { id } => core.remove_page(person, id).await?,
            Command::LinkPage { id, password, days } => {
                let Some(outside) = outside else {
                    return Err(CoreError::Invalid("the program is only on this machine"));
                };
                let token = core.link_page(person, id, password, days).await?;
                let link = token.map(|token| format!("{outside}{}/{token}", public::PUBLIC));
                return Ok(link.map(Payload::Link));
            }
            Command::UnlinkPage { id } => core.unlink_page(person, id).await?,
            // Only those of the pages come here.
            _ => {}
        }
        Ok(None)
    }
}
