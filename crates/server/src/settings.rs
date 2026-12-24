//! What the settings screen shows.

use anarchy_core::{AccountStatus, CoreError, NoticeStatus, Who, now};
use anarchy_store::{AgentId, Browser, Connector, Provider, Role, SecretSummary};

use crate::{
    App, named,
    wire::{
        Account, AccountChoices, AccountInfo, BackupReport, BotInfo, BrowserSession, ChatInfo,
        ConnectorInfo, EngineInfo, NoticeInfo, NumberInfo, NumberSetup, ProviderInfo, SecretInfo,
        Settings, Template, TerminalSwitch,
    },
};

/// What this person may see. The tools are asked again how they stand when `ask_again`.
pub(crate) async fn read(
    app: &App,
    who: &Who,
    here: bool,
    ask_again: bool,
) -> Result<Settings, CoreError> {
    if who.role != Role::Owner {
        return read_shared(app, who).await;
    }
    let asking = &who.browser;
    let (accounts, providers, choices, limits, connectors, secrets, browsers, spending, notices) =
        tokio::try_join!(
            app.core.account_statuses(ask_again),
            app.core.providers(),
            app.core.choices(),
            app.core.limit_choices(),
            app.core.connectors(),
            app.core.secrets(),
            app.core.browsers(),
            app.core.spending(None),
            app.core.notices(asking, &who.person),
        )?;
    let unused = app.core.bot_limits(&who.person).await?.unused;
    let sessions = browsers.into_iter().map(|browser| session(browser, who));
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
        secrets: secrets
            .into_iter()
            .map(|one| secret(one, &unused))
            .collect(),
        backup: app.backups.report(&app.core, &app.home).await?,
        sessions: sessions.collect(),
        notices: notice_info(notices, true),
        terminal: TerminalSwitch {
            on: app.terminals.is_on(here),
            needs_code: app.access.is_public() || !here,
        },
        limit_usd: spending.limit_usd,
        day_limit_usd: limits.day_usd,
        kept_percent: limits.kept_percent,
        spare: limits.spare,
        spare_at: limits.spare_at,
        link_cards: app.core.link_cards().await?,
    })
}

/// Who is not the owner gets what the team is made of, by name, and what is theirs alone:
/// their sessions and their own subscription to the notices.
async fn read_shared(app: &App, who: &Who) -> Result<Settings, CoreError> {
    let (accounts, connectors, browsers, notices) = tokio::try_join!(
        app.core.account_statuses(false),
        app.core.connectors(),
        app.core.browsers(),
        app.core.notices(&who.browser, &who.person),
    )?;
    let engines = accounts.iter().filter(|status| status.account.chosen);
    let mine = browsers
        .into_iter()
        .filter(|browser| browser.person_id == who.person);
    let notices = notice_info(notices, false);
    Ok(Settings {
        engines: engines
            .map(|status| EngineInfo {
                key_end: None,
                ..engine(status)
            })
            .collect(),
        accounts: Vec::new(),
        providers: Vec::new(),
        choices: AccountChoices {
            auto_switch: false,
            auto_wait: false,
        },
        connectors: connectors.into_iter().map(named_connector).collect(),
        secrets: Vec::new(),
        backup: BackupReport {
            daily: false,
            at: None,
            bytes: None,
            days: Vec::new(),
            folder: String::new(),
            copies: Vec::new(),
            failed: false,
        },
        sessions: mine.map(|browser| session(browser, who)).collect(),
        notices,
        terminal: TerminalSwitch {
            on: false,
            needs_code: false,
        },
        limit_usd: None,
        day_limit_usd: None,
        kept_percent: 0,
        spare: None,
        spare_at: 0,
        link_cards: false,
    })
}

fn session(browser: Browser, who: &Who) -> BrowserSession {
    BrowserSession {
        current: browser.id == who.browser,
        id: browser.id,
        name: browser.name,
        at: browser.seen_at,
        by: (!browser.person_id.is_owner()).then_some(browser.person_id),
        extension: browser.extension,
    }
}

/// What a person is told of the ways: of the number, only the owner is told what is typed at the
/// service.
fn notice_info(status: NoticeStatus, owner: bool) -> NoticeInfo {
    NoticeInfo {
        preferences: status.preferences,
        push_key: status.push_key,
        subscribed: status.subscribed,
        bot: status.telegram.map(|telegram| BotInfo {
            name: telegram.bot,
            chat: ChatInfo {
                tied: telegram.tied,
                code: telegram.code,
                error: telegram.error,
            },
        }),
        number: status.whatsapp.map(|whatsapp| NumberInfo {
            number: whatsapp.number,
            chat: ChatInfo {
                tied: whatsapp.tied,
                code: whatsapp.code,
                error: whatsapp.error,
            },
            setup: owner.then(|| NumberSetup {
                address: whatsapp.address,
                check: whatsapp.check,
                templates: whatsapp
                    .templates
                    .map(|(name, text)| Template { name, text }),
            }),
        }),
    }
}

/// What an account answers with: a key kept here goes before the sign-in of the tool.
fn way_in(status: &AccountStatus) -> Option<Account> {
    if status.account.id.is_included() {
        Some(Account::Included)
    } else if status.account.key.is_some() {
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
        by_key: connector
            .by_key
            .and_then(|by_key| serde_json::from_str(&by_key).ok()),
    }
}

/// What is told of a connector to who does not look after it: its name, and nothing of where it
/// leads nor of what may be read there.
fn named_connector(one: Connector) -> ConnectorInfo {
    ConnectorInfo {
        address: String::new(),
        error: None,
        signed_in: false,
        by_key: None,
        ..connector(one)
    }
}

fn secret(mut secret: SecretSummary, unused: &[AgentId]) -> SecretInfo {
    named::out_of_sight(&mut secret.agent_ids, unused);
    SecretInfo {
        id: secret.id,
        name: secret.name,
        end: secret.tail,
        agent_ids: secret.agent_ids,
    }
}

#[cfg(test)]
mod tests {
    use anarchy_store::ConnectorId;

    use super::*;

    #[test]
    fn only_the_owner_is_told_where_a_connector_leads() {
        let kept = Connector {
            id: ConnectorId::random(),
            name: "Loja".to_owned(),
            address: "https://api.example.com".to_owned(),
            key: None,
            on: true,
            tools: Some(1),
            error: None,
            signed_in: false,
            by_key: Some(r#"{"reads":[{"name":"n","path":"/n","brings":"b"}]}"#.to_owned()),
        };
        assert!(connector(kept.clone()).by_key.is_some());

        let told = named_connector(kept);

        assert_eq!((told.address.as_str(), told.by_key), ("", None));
    }
}
