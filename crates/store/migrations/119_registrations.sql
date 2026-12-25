-- What was registered at a service that asks for it before anyone uses it: the client of the
-- house at a company, the bot of a chat service, the access of a person to their password vault.
-- Beside it, the account of Google behind the e-mail and the calendar a person linked there, and
-- the place of a chat service where a conversation is being asked.

CREATE TABLE registrations (
    -- Which service: google, github, slack, discord, onepassword, bitwarden or protonpass.
    provider TEXT NOT NULL,
    -- Whose: '' for the house's.
    owner TEXT NOT NULL,
    -- What may be shown of it: the id of a client, the name of a bot or of a vault.
    shown TEXT NOT NULL,
    -- JSON list of the bots that may use a password vault.
    agents TEXT NOT NULL,
    -- What is secret of it, sealed together by the vault.
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    PRIMARY KEY (provider, owner)
) STRICT, WITHOUT ROWID;

CREATE TABLE google_logins (
    person_id TEXT PRIMARY KEY,
    email TEXT NOT NULL,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL
) STRICT, WITHOUT ROWID;

-- An account or a calendar that signs in with the person's Google login, and keeps no password.
ALTER TABLE mail_accounts ADD COLUMN google INTEGER NOT NULL DEFAULT 0;
ALTER TABLE calendar_sources ADD COLUMN google INTEGER NOT NULL DEFAULT 0;

-- Where the answer goes, when it was asked in a channel or a thread: '' for the person's own chat.
ALTER TABLE chat_awaiting ADD COLUMN place TEXT NOT NULL DEFAULT '';

INSERT INTO notice_ways (way, requests, answers, routines, spending, reminders)
    SELECT 'slack', requests, answers, routines, spending, reminders
    FROM notice_ways WHERE way = 'telegram';
INSERT INTO notice_ways (way, requests, answers, routines, spending, reminders)
    SELECT 'discord', requests, answers, routines, spending, reminders
    FROM notice_ways WHERE way = 'telegram';
