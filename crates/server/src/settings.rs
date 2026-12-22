//! What the settings screen shows.

use anarchy_core::{CoreError, EngineStatus};
use anarchy_store::{BrowserId, SecretSummary};

use crate::{
    App,
    wire::{Account, BrowserSession, EngineInfo, SecretInfo, Settings},
};

/// The tools are asked again how they stand when `ask_again`.
pub(crate) async fn read(
    app: &App,
    asking: &BrowserId,
    ask_again: bool,
) -> Result<Settings, CoreError> {
    let (engines, secrets, browsers, spending) = tokio::try_join!(
        app.core.engine_statuses(ask_again),
        app.core.secrets(),
        app.core.browsers(),
        app.core.spending(),
    )?;
    let sessions = browsers.into_iter().map(|browser| BrowserSession {
        current: browser.id == *asking,
        id: browser.id,
        name: browser.name,
        at: browser.seen_at,
    });
    Ok(Settings {
        engines: engines.into_iter().map(engine).collect(),
        connectors: [],
        secrets: secrets.into_iter().map(secret).collect(),
        backup: app.backups.report(&app.home).await?,
        sessions: sessions.collect(),
        limit_usd: spending.limit_usd,
    })
}

fn engine(status: EngineStatus) -> EngineInfo {
    let account = if status.key_end.is_some() {
        Some(Account::Key)
    } else {
        status.signed_in.then_some(Account::Login)
    };
    EngineInfo {
        engine: status.engine,
        installed: status.installed,
        version: status.version,
        account,
        key_end: status.key_end.filter(|end| !end.is_empty()),
    }
}

fn secret(secret: SecretSummary) -> SecretInfo {
    SecretInfo {
        id: secret.id,
        name: secret.name,
        end: secret.tail,
        agent_ids: secret.agent_ids,
    }
}
