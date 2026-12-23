-- Each person of the house may tie a chat of their own, by Telegram or by WhatsApp.

CREATE TABLE chats (
    -- How they are reached: a way of the notices that is a chat.
    way TEXT NOT NULL,
    person_id TEXT NOT NULL,
    -- The chat, and who in it may speak, as the service names them.
    chat TEXT NOT NULL,
    user TEXT NOT NULL,
    language TEXT NOT NULL,
    -- The next message begins a conversation of its own.
    fresh INTEGER NOT NULL DEFAULT 0,
    -- When they last wrote: some services only take free text for a while after it.
    heard_at INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (way, person_id),
    UNIQUE (way, chat)
) STRICT, WITHOUT ROWID;

INSERT INTO chats (way, person_id, chat, user, language)
    SELECT 'telegram', 'owner', chat_id, user_id, language FROM telegram
    WHERE chat_id IS NOT NULL AND user_id IS NOT NULL;

-- Which conversation each message of a chat is about, the oldest first.
CREATE TABLE chat_messages (
    seq INTEGER PRIMARY KEY,
    way TEXT NOT NULL,
    chat TEXT NOT NULL,
    message_id TEXT NOT NULL,
    conversation_id TEXT,
    -- The request its buttons answer, until it is settled.
    approval_id TEXT,
    -- A later notice of the same conversation takes its place.
    replaceable INTEGER NOT NULL,
    UNIQUE (way, chat, message_id)
) STRICT;

INSERT INTO chat_messages (way, chat, message_id, conversation_id, approval_id, replaceable)
    SELECT 'telegram', t.chat_id, m.message_id, m.conversation_id, m.approval_id, m.replaceable
    FROM telegram_messages m JOIN telegram t ON t.chat_id IS NOT NULL
    ORDER BY m.message_id;

DROP TABLE telegram_messages;
ALTER TABLE telegram DROP COLUMN chat_id;
ALTER TABLE telegram DROP COLUMN user_id;

-- Conversations written to from a chat, whose answers go there, kept until they end.
CREATE TABLE chat_awaiting (
    way TEXT NOT NULL,
    person_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    -- What they spoke is answered by voice too.
    voice INTEGER NOT NULL,
    PRIMARY KEY (way, person_id, conversation_id)
) STRICT, WITHOUT ROWID;

-- What already arrived from a chat: the same message is never done twice.
CREATE TABLE chat_seen (
    way TEXT NOT NULL,
    key TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (way, key)
) STRICT, WITHOUT ROWID;

-- The number of the business on WhatsApp. A row exists while it is connected.
CREATE TABLE whatsapp (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- Its keys, sealed together.
    nonce BLOB NOT NULL,
    keys BLOB NOT NULL,
    -- How the service names the number, and the number people write to.
    phone_id TEXT NOT NULL,
    number TEXT NOT NULL,
    language TEXT NOT NULL
) STRICT;

INSERT INTO notice_ways (way, requests, answers, routines, spending, reminders)
    SELECT 'whatsapp', requests, answers, routines, spending, reminders
    FROM notice_ways WHERE way = 'telegram';
