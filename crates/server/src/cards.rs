//! What the bot prepares for the server: what the server tells of itself when asked, and what one
//! touch on a card does, by the same functions the buttons of the screen call.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Weak},
};

use anarchy_core::{Card, CardEnd, CoreError, Deed, House, HouseState, Who};

use crate::{App, care, fixing, space, updating::By};

/// The server as the core asks about it. Held weakly: the server holds the core.
pub(crate) struct ServerHouse(pub(crate) Weak<App>);

impl std::fmt::Debug for ServerHouse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ServerHouse")
            .finish_non_exhaustive()
    }
}

impl House for ServerHouse {
    fn state(&self) -> Pin<Box<dyn Future<Output = Result<HouseState, CoreError>> + Send + '_>> {
        Box::pin(async move {
            let app = self.0.upgrade().ok_or(CoreError::Busy)?;
            state(&app).await
        })
    }
}

async fn state(app: &App) -> Result<HouseState, CoreError> {
    let program = app.program.report(&app.core).await?;
    let copy = app.backups.kept().await?.pop();
    let (folders, old) = (app.folders.clone(), care::left_over(app).await?);
    // Walking the folders takes a while, and is done only when somebody asks.
    let measured = tokio::task::spawn_blocking(move || {
        let disk = space::disk(&folders.data)?;
        Ok::<_, std::io::Error>((disk, folders.measure(&old, &[])?))
    });
    let ((used, total), measured) = measured
        .await
        .map_err(|_| CoreError::Busy)?
        .map_err(anarchy_store::StoreError::from)?;
    Ok(HouseState {
        version: program.version.to_owned(),
        latest: program.latest,
        contained: program.contained,
        copied_at: copy.map(|copy| copy.at),
        copy_failed: app.backups.failed().await,
        free: total.saturating_sub(used),
        total,
        cleanable: measured.cleanable,
    })
}

/// What `who` said to a card. Nothing is done but by a yes of who may, once.
pub(crate) async fn answer(
    app: &Arc<App>,
    who: &Who,
    id: String,
    yes: bool,
) -> Result<(), CoreError> {
    if let Some(card) = app.core.take_card(&who.person, id, yes).await? {
        carry_out(app, who, card).await?;
    }
    Ok(())
}

async fn carry_out(app: &Arc<App>, who: &Who, card: Card) -> Result<(), CoreError> {
    match card.deed {
        Deed::Update => {
            let latest = app.program.report(&app.core).await?.latest;
            // What the card names has to be what would be taken.
            let end = if latest.as_deref() != Some(card.of.as_str()) {
                CardEnd::Old
            } else if app.update_program(By::Person, Some(who.person.clone())) {
                CardEnd::Done
            } else {
                CardEnd::Failed
            };
            app.core.end_card(card.id, end).await;
        }
        Deed::Restart => {
            // Said before the server goes away.
            app.core.end_card(card.id, CardEnd::Done).await;
            app.restart_as(false, false, Some(who.person.clone()));
        }
        Deed::Repair => {
            fixing::begin(app);
            app.core.end_card(card.id, CardEnd::Done).await;
        }
        Deed::Copy | Deed::FreeSpace => {
            let app = Arc::clone(app);
            app.clone().spawn(async move {
                let done = match card.deed {
                    Deed::Copy => {
                        app.backups.make(&app.core, &app.history).await;
                        app.copies.wake();
                        !app.backups.failed().await
                    }
                    _ => care::clean(&app).await.is_ok(),
                };
                let end = match done {
                    true => CardEnd::Done,
                    false => CardEnd::Failed,
                };
                app.core.end_card(card.id, end).await;
            });
        }
        Deed::Install | Deed::MachineRestart | Deed::MachineCopy => app.core.carry_card(card),
    }
    Ok(())
}
