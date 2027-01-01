//! What the server asks of the network: the tools of connectors, which are MCP servers, a web
//! request that uses secrets the agent never sees, the notices to push services, the chats on
//! Telegram, WhatsApp, Slack and Discord and the programs of password vaults. It knows nothing of
//! where any of it is kept.

pub mod archive;
mod caldav;
mod card;
mod charges;
mod chat;
mod copies;
mod discord;
mod dns;
mod download;
mod fetch;
mod http;
mod keyed;
mod mail;
mod mcp;
mod model_services;
mod oauth;
mod pass;
mod ports;
mod program;
mod push;
mod scrub;
mod secret_request;
mod service;
mod slack;
mod socket;
mod sse;
mod telegram;
pub mod text;
mod translate;
pub mod unseen;
mod vault_programs;
mod vaults;
mod wall;
mod whatsapp;

pub use anarchy_engine::{OfferedTool, ToolReply};
pub use caldav::{Dav, DavCollection, DavResource};
pub use card::{LinkCard, link_card};
pub use chat::{
    Button, ChatError, Inbound, Messenger, OutFile, Said, SentFile, fits, pieces, within_limit,
};
pub use copies::{Carried, Carrier, Kept, Place, PlaceError, StorageService, find_bucket};
pub use discord::{DISCORD_API, Discord, DiscordLine};
pub use download::{DownloadError, Wanted, download, read};
pub use fetch::{FetchError, Fetched, Fetcher, Login};
pub use http::{Address, BadAddress, Http, Reached, provider, web_encryption};
pub use keyed::{ByKey, KeyedProblem, KeyedRead, KeyedServer};
pub use mail::{
    Counted, Criterion, Endpoint, Envelope, Folder, Imap, MailError, Message as MailBytes,
    Part as MailPart, Password, Selected, SignIn, Token, calendar_addresses, found_servers,
    keeps_sent, known_servers, submit,
};
pub use mcp::{McpError, McpServer, McpTool};
pub use model_services::{
    Balance, CatalogueModel, deepseek_balance, deepseek_models, minimax_models, openrouter_balance,
    openrouter_key, openrouter_models, openrouter_page,
};
pub use oauth::{
    Asked, AuthServer, Challenge, Client, Granted, Oauth, OauthError, Pkce, Protected,
    authorize_url, decode_query, random_token,
};
pub use pass::{bridge, drop_hop_by_hop, send_over};
pub use ports::listening;
pub use program::{ProgramServer, Waits};
pub use push::{BadSubscription, Delivery, PushError, PushMessage, Subscription, VapidKey};
pub use scrub::Scrubber;
pub use secret_request::{REQUEST_TOOL, SecretRequest, request_tool};
pub use service::{Service, ServiceProblem, check_service, usable_model};
pub use slack::{SLACK_API, Slack, SlackLine};
pub use telegram::{Bot, GroupSaid, Heard, TELEGRAM_API};
pub use translate::Translator;
pub use vaults::{VaultError, VaultKey, VaultLogin, Vaults};
pub use wall::Reach;
pub use wall::is_public;
pub use whatsapp::{
    Cloud, NumberAccount, Review, SetupError, WHATSAPP_API, is_phone_id, read_notification,
    signed_by,
};
