//! What the settings screen shows.

use anarchy_core::{CoreError, EngineStatus, NoticeStatus};
use anarchy_store::{BrowserId, Connector, SecretSummary};

use crate::{
    App,
    wire::{
        Account, BotInfo, BrowserSession, ConnectorInfo, EngineInfo, NoticeInfo, SecretInfo,
        Settings, TerminalSwitch,
    },
};

/// The tools are asked again how they stand when `ask_again`.
pub(crate) async fn read(
    app: &App,
    asking: &BrowserId,
    ask_again: bool,
) -> Result<Settings, CoreError> {
    let (engines, connectors, secrets, browsers, spending, notices) = tokio::try_join!(
        app.core.engine_statuses(ask_again),
        app.core.connectors(),
        app.core.secrets(),
        app.core.browsers(),
        app.core.spending(),
        app.core.notices(asking),
    )?;
    let sessions = browsers.into_iter().map(|browser| BrowserSession {
        current: browser.id == *asking,
        id: browser.id,
        name: browser.name,
        at: browser.seen_at,
    });
    Ok(Settings {
        engines: engines.into_iter().map(engine).collect(),
        connectors: connectors.into_iter().map(connector).collect(),
        secrets: secrets.into_iter().map(secret).collect(),
        backup: app.backups.report(&app.home).await?,
        sessions: sessions.collect(),
        notices: notice_info(notices),
        terminal: TerminalSwitch {
            on: app.terminals.is_on(),
            needs_code: app.access.is_public(),
        },
        limit_usd: spending.limit_usd,
    })
}

fn notice_info(status: NoticeStatus) -> NoticeInfo {
    NoticeInfo {
        preferences: status.preferences,
        push_key: status.push_key,
        subscribed: status.subscribed,
        bot: status.telegram.map(|telegram| BotInfo {
            name: telegram.bot,
            tied: telegram.tied,
            code: telegram.code,
            error: telegram.error,
        }),
    }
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

/// The key stays in the server.
fn connector(connector: Connector) -> ConnectorInfo {
    ConnectorInfo {
        id: connector.id,
        name: connector.name,
        address: connector.address,
        on: connector.on,
        tools: connector.tools,
        error: connector.error,
        signed_in: connector.signed_in,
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
