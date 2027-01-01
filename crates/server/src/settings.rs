//! What the settings screen shows.

use std::{fmt::Write, sync::Arc};

use axum::{
    Extension,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

use anarchy_core::{
    AccountStatus, BotStatus, CoreError, NoticeStatus, NumberProblem, NumberState, Who, now,
};
use anarchy_platform::program;
use anarchy_store::{
    AccountId, AgentId, Autonomy, Browser, Connector, ConnectorId, Provider, Role, SecretSummary,
    ServiceLevel,
};
use qrcodegen::{QrCode, QrCodeEcc};

use crate::{
    App, named, tools,
    wire::{
        Account, AccountChoices, AccountInfo, BackupReport, BotInfo, BotLevel, BrowserSession,
        ChatInfo, ConnectorInfo, EngineInfo, LinkInfo, NoticeInfo, NumberInfo, NumberSetup,
        PhoneLink, ProviderInfo, SecretInfo, Settings, TerminalSwitch,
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
    let (
        accounts,
        providers,
        choices,
        limits,
        connectors,
        registrations,
        google,
        secrets,
        browsers,
        spending,
        notices,
    ) = tokio::try_join!(
        app.core.account_statuses(ask_again),
        app.core.providers(),
        app.core.choices(),
        app.core.limit_choices(),
        app.core.connectors(),
        app.core.registration_statuses(&who.person, true),
        app.core.google_apps(&who.person),
        app.core.secrets(),
        app.core.browsers(),
        app.core.spending(None),
        app.core.notices(asking, &who.person),
    )?;
    let unused = app.core.bot_limits(&who.person).await?.unused;
    let sessions = browsers.into_iter().map(|browser| session(browser, who));
    let engines = accounts.iter().filter(|status| status.account.chosen);
    let at = now();
    let window = here && program::has_screen();
    let connectors = apps(app, who, connectors, &unused).await?;
    Ok(Settings {
        registrations,
        vault_page: app.core.vault_page(&who.person),
        google,
        entry: app.core.entry_offers(),
        engines: engines.map(engine).collect(),
        accounts: accounts
            .into_iter()
            .map(|status| account(status, at, window))
            .collect(),
        providers: providers.into_iter().map(provider).collect(),
        choices: AccountChoices {
            auto_switch: choices.auto_switch,
            auto_wait: choices.auto_wait,
        },
        connectors,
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
        store: app.core.store_changes(),
        programs: Some(app.programs.asked(here)),
    })
}

/// Who is not the owner gets what the team is made of, by name, and what is theirs alone:
/// their sessions and their own subscription to the notices.
async fn read_shared(app: &App, who: &Who) -> Result<Settings, CoreError> {
    let admin = who.role >= Role::Admin;
    let (accounts, connectors, registrations, google, browsers, notices) = tokio::try_join!(
        app.core.account_statuses(false),
        app.core.connectors(),
        app.core.registration_statuses(&who.person, admin),
        app.core.google_apps(&who.person),
        app.core.browsers(),
        app.core.notices(&who.browser, &who.person),
    )?;
    let unused = app.core.bot_limits(&who.person).await?.unused;
    let connectors = apps(app, who, connectors, &unused).await?;
    let engines = accounts.iter().filter(|status| status.account.chosen);
    let mine = browsers
        .into_iter()
        .filter(|browser| browser.person_id == who.person);
    let notices = notice_info(notices, false);
    Ok(Settings {
        registrations,
        vault_page: app.core.vault_page(&who.person),
        google,
        entry: app.core.entry_offers(),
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
        connectors,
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
        store: app.core.store_changes(),
        programs: None,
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
        anywhere: browser.anywhere,
    }
}

/// What a person is told of the ways: of the number, only the owner is told what is typed at the
/// service.
fn notice_info(status: NoticeStatus, owner: bool) -> NoticeInfo {
    NoticeInfo {
        preferences: status.preferences,
        push_key: status.push_key,
        subscribed: status.subscribed,
        bot: status.telegram.map(telegram_info),
        link: status.telegram_link.filter(|_| owner).map(|link| LinkInfo {
            phone: link.open.as_deref().and_then(phone_link),
            failed: link.failed,
        }),
        slack_bot: status.slack.map(bot_info),
        discord_bot: status.discord.map(bot_info),
        number: status.whatsapp.map(|whatsapp| NumberInfo {
            number: whatsapp.number,
            chat: ChatInfo {
                tied: whatsapp.tied,
                code: whatsapp.code,
                error: whatsapp.error,
            },
            setup: owner.then(|| number_setup(whatsapp.setup)),
        }),
    }
}

fn number_setup(state: NumberState) -> NumberSetup {
    let problem = match state {
        NumberState::Configuring => return NumberSetup::Configuring,
        NumberState::Ready => return NumberSetup::Ready,
        NumberState::Failed(problem) => problem,
    };
    let (problem, permission) = match problem {
        NumberProblem::NoAddress => ("noAddress", None),
        NumberProblem::Key => ("key", None),
        NumberProblem::Account => ("account", None),
        NumberProblem::Permission(name) => ("permission", Some(name)),
        NumberProblem::Rejected => ("rejected", None),
        NumberProblem::Unreachable => ("unreachable", None),
        NumberProblem::Failed => ("failed", None),
    };
    NumberSetup::Failed {
        problem,
        permission,
    }
}

/// The chat of Telegram opens with the code already typed, from a picture the phone reads.
fn telegram_info(bot: BotStatus) -> BotInfo {
    let phone = bot
        .code
        .as_deref()
        .filter(|_| !bot.tied)
        .and_then(|code| phone_link(&format!("https://t.me/{}?start={code}", bot.bot)));
    BotInfo {
        phone,
        ..bot_info(bot)
    }
}

pub(crate) fn phone_link(open: &str) -> Option<PhoneLink> {
    let drawn = QrCode::encode_text(open, QrCodeEcc::Medium).ok()?;
    let side = drawn.size();
    let mut path = String::new();
    for y in 0..side {
        for x in (0..side).filter(|&x| drawn.get_module(x, y)) {
            // Writing to a string does not fail.
            let _ = write!(path, "M{x} {y}h1v1h-1z");
        }
    }
    Some(PhoneLink {
        open: open.to_owned(),
        side,
        path,
    })
}

fn bot_info(bot: BotStatus) -> BotInfo {
    BotInfo {
        phone: None,
        open: bot.open,
        wait: bot.wait,
        name: bot.bot,
        chat: ChatInfo {
            tied: bot.tied,
            code: bot.code,
            error: bot.error,
        },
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
        broken: status.broken,
        account: way_in(status),
        key_end: key_end(status),
    }
}

/// A window to sign in with is offered to the first account of each tool alone, which is the one
/// its own command signs in.
fn account(status: AccountStatus, at: i64, window: bool) -> AccountInfo {
    let first = status.account.id == AccountId::first(status.account.engine);
    AccountInfo {
        window: window && first && status.command.is_some(),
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

/// The picture of the site of a connector `who` sees. Kept a day by the browser.
pub(crate) async fn connector_icon(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(id): Path<ConnectorId>,
) -> Response {
    match app.core.connector_icon(id, who.person).await {
        Ok(Some((kind, picture))) => (
            [
                (header::CONTENT_TYPE, kind),
                (header::CACHE_CONTROL, "private, max-age=86400".to_owned()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            ],
            picture,
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The connectors `who` sees, the house's and their own, each with the bots of theirs that use
/// it.
async fn apps(
    app: &App,
    who: &Who,
    connectors: Vec<Connector>,
    unused: &[AgentId],
) -> Result<Vec<ConnectorInfo>, CoreError> {
    let (bots, agents) = tokio::try_join!(app.core.connector_bots(), app.core.agents())?;
    let used = |id: &ConnectorId| {
        bots.iter()
            .filter(|(of, bot, _)| of == id && !unused.contains(bot))
            .filter_map(|(_, bot, level)| {
                let agent = agents.iter().find(|one| one.id == *bot)?;
                Some(BotLevel {
                    agent_id: bot.clone(),
                    level: Some(level.unwrap_or_else(|| followed(agent.profile.autonomy))),
                })
            })
            .collect()
    };
    Ok(connectors
        .into_iter()
        .filter(|one| one.reached_by(&who.person))
        .map(|one| {
            let bots = used(&one.id);
            let listing = app.core.store_listing(&one);
            ConnectorInfo {
                bots,
                listing,
                ..connector(one, who)
            }
        })
        .collect())
}

/// How a bot that was given no level of its own stands: as the level of the bot says.
fn followed(autonomy: Autonomy) -> ServiceLevel {
    match autonomy {
        Autonomy::Read => ServiceLevel::Reads,
        Autonomy::Careful | Autonomy::Ask => ServiceLevel::Asks,
        Autonomy::Act => ServiceLevel::Does,
    }
}

/// The key stays in the server. Where a connector leads and what may be read there is told to the
/// owner alone, and how it stands to who may do something about it: the owner, who runs the house,
/// and whoever's it is.
fn connector(connector: Connector, who: &Who) -> ConnectorInfo {
    let owner = who.role == Role::Owner;
    let mine = connector.owner.as_ref() == Some(&who.person);
    let looks_after = mine || connector.owner.is_none() && who.role >= Role::Admin;
    ConnectorInfo {
        id: connector.id,
        name: connector.name,
        address: if owner {
            connector.address
        } else {
            String::new()
        },
        on: connector.on,
        tools: connector.tools,
        error: connector.error.filter(|_| looks_after),
        signed_in: connector.signed_in && looks_after,
        by_key: connector
            .by_key
            .filter(|_| owner)
            .and_then(|by_key| serde_json::from_str(&by_key).ok()),
        service: connector.service,
        command: connector
            .program
            .filter(|_| owner)
            .and_then(|words| serde_json::from_str::<Vec<String>>(&words).ok())
            .map(|words| tools::written(&words)),
        mine,
        icon: connector.icon,
        bots: Vec::new(),
        listing: None,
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
    use anarchy_store::{BrowserId, ConnectorId, PersonId};

    use super::*;

    fn asking(person: PersonId, role: Role) -> Who {
        Who {
            person,
            role,
            browser: BrowserId::random(),
            answers: true,
        }
    }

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
            owner: None,
            service: None,
            icon: false,
            program: None,
        };
        let owner = asking(PersonId::owner(), Role::Owner);
        assert!(connector(kept.clone(), &owner).by_key.is_some());

        let told = connector(kept, &asking(PersonId::random(), Role::Member));

        assert_eq!((told.address.as_str(), told.by_key), ("", None));
    }
}
