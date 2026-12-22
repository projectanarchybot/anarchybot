-- What the person is told about when away: by their browsers and by a Telegram bot.

-- What each way tells.
CREATE TABLE notice_ways (
    way TEXT PRIMARY KEY,
    requests INTEGER NOT NULL,
    answers INTEGER NOT NULL,
    routines INTEGER NOT NULL,
    spending INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

INSERT INTO notice_ways VALUES ('push', 1, 1, 1, 1), ('telegram', 1, 1, 1, 1);

-- Whether a notice carries the beginning of what was said.
ALTER TABLE settings ADD COLUMN notice_text INTEGER NOT NULL DEFAULT 0;
-- The key that proves to the push services who sends, encrypted with the key of the vault.
ALTER TABLE settings ADD COLUMN vapid_nonce BLOB;
ALTER TABLE settings ADD COLUMN vapid_key BLOB;

-- One for each browser session, and gone with it.
CREATE TABLE push_subscriptions (
    browser_id TEXT PRIMARY KEY REFERENCES browsers (id) ON DELETE CASCADE,
    endpoint TEXT NOT NULL UNIQUE,
    -- The keys of the browser, as it gives them: base64.
    p256dh TEXT NOT NULL,
    auth TEXT NOT NULL,
    language TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The bot, and the one chat tied to it. A row exists while it is connected.
CREATE TABLE telegram (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    nonce BLOB NOT NULL,
    token BLOB NOT NULL,
    bot TEXT NOT NULL,
    chat_id INTEGER,
    user_id INTEGER,
    language TEXT NOT NULL
) STRICT;

-- Which conversation each message of the bot is about.
CREATE TABLE telegram_messages (
    message_id INTEGER PRIMARY KEY,
    conversation_id TEXT,
    -- The request its buttons answer, until it is settled.
    approval_id TEXT,
    -- A later notice of the same conversation takes its place.
    replaceable INTEGER NOT NULL
) STRICT;
