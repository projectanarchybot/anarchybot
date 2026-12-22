//! What the settings screen shows.

use anarchy_core::{AccountStatus, CoreError, NoticeStatus, now};
use anarchy_store::{BrowserId, Connector, Provider, SecretSummary};

use crate::{
    App,
    wire::{
        Account, AccountChoices, AccountInfo, BotInfo, BrowserSession, ConnectorInfo, EngineInfo,
        NoticeInfo, ProviderInfo, SecretInfo, Settings, TerminalSwitch,
    },
};

/// The tools are asked again how they stand when `ask_again`.
pub(crate) async fn read(
    app: &App,
    asking: &BrowserId,
    ask_again: bool,
) -> Result<Settings, CoreError> {
    let (accounts, providers, choices, connectors, secrets, browsers, spending, notices) = tokio::try_join!(
        app.core.account_statuses(ask_again),
        app.core.providers(),
        app.core.choices(),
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
    let engines = accounts.iter().filter(|status| status.account.chosen);
    let at = now();
    Ok(Settings {
        engines: engines.map(engine).collect(),
        accounts: accounts
            .into_iter()
            .map(|status| account(status, at))
            .collect(),
        providers: providers.into_iter().map(provider).collect(),
        choices: AccountChoices {
            auto_switch: choices.auto_switch,
            auto_wait: choices.auto_wait,
        },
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

/// What an account answers with: a key kept here goes before the sign-in of the tool.
fn way_in(status: &AccountStatus) -> Option<Account> {
    if status.account.key.is_some() {
        Some(Account::Key)
    } else {
        status.signed_in.then_some(Account::Login)
    }
}

/// The end of a key that is long enough to show some of it.
fn key_end(status: &AccountStatus) -> Option<String> {
    let key = status.account.key.as_ref()?;
    Some(key.tail.clone()).filter(|end| !end.is_empty())
}

/// How an engine stands, with the account it has in use.
fn engine(status: &AccountStatus) -> EngineInfo {
    EngineInfo {
        engine: status.account.engine,
        installed: status.installed,
        version: status.version.clone(),
        account: way_in(status),
        key_end: key_end(status),
    }
}

fn account(status: AccountStatus, at: i64) -> AccountInfo {
    AccountInfo {
        account: way_in(&status),
        key_end: key_end(&status),
        resets_at: status.account.resets_at.filter(|resets_at| *resets_at > at),
        id: status.account.id,
        engine: status.account.engine,
        name: status.account.name,
        chosen: status.account.chosen,
        command: status.command,
    }
}

fn provider(provider: Provider) -> ProviderInfo {
    ProviderInfo {
        id: provider.id,
        name: provider.name,
        address: provider.address,
        key_end: provider.key.map(|key| key.tail),
        models: provider.models,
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
