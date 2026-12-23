-- What keeps the server well looked after.

-- Other programs that ask the bots with a key. Only the hash of each key is kept: it is shown
-- once, when it is made.
CREATE TABLE app_keys (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    -- Who made it, in whose name it asks.
    person_id TEXT NOT NULL,
    -- The bots it may ask, as a JSON list of ids.
    bots TEXT NOT NULL,
    until INTEGER
) STRICT, WITHOUT ROWID;

-- What each one asked, and what was refused.
CREATE TABLE app_asks (
    seq INTEGER PRIMARY KEY,
    key_id TEXT NOT NULL REFERENCES app_keys (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    text TEXT NOT NULL,
    -- Absent when it was refused before any bot was asked.
    conversation_id TEXT REFERENCES conversations (id),
    refused INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX app_asks_of_key ON app_asks (key_id, seq);
CREATE INDEX app_asks_of_conversation ON app_asks (conversation_id);

-- A conversation that only an app wrote in is not among those of the person.
ALTER TABLE conversations ADD COLUMN app_key TEXT;
-- The name of the app that wrote a message.
ALTER TABLE messages ADD COLUMN app TEXT;

-- Moments worth a name when going back: just before something was deleted.
CREATE TABLE restore_points (
    seq INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    -- What was about to be deleted, by name.
    name TEXT NOT NULL
) STRICT;

CREATE TRIGGER restore_point_of_conversation AFTER UPDATE OF removed_at ON conversations
WHEN new.removed_at IS NOT NULL AND old.removed_at IS NULL AND old.title <> ''
    AND old.unkept_of IS NULL AND old.app_key IS NULL
BEGIN
    INSERT INTO restore_points (at, name) VALUES (new.removed_at - 1, old.title);
END;

CREATE TRIGGER restore_point_of_bot AFTER UPDATE OF removed_at ON agents
WHEN new.removed_at IS NOT NULL AND old.removed_at IS NULL
BEGIN
    INSERT INTO restore_points (at, name) VALUES (new.removed_at - 1, old.name);
END;

CREATE TRIGGER restore_points_kept AFTER INSERT ON restore_points
BEGIN
    DELETE FROM restore_points WHERE seq <= new.seq - 20;
END;

-- How often each linked app was used in a month, and the most the person wants it to be.
ALTER TABLE connectors ADD COLUMN monthly_limit INTEGER;
CREATE TABLE connector_uses (
    connector_id TEXT NOT NULL REFERENCES connectors (id) ON DELETE CASCADE,
    month TEXT NOT NULL,
    calls INTEGER NOT NULL,
    PRIMARY KEY (connector_id, month)
) STRICT, WITHOUT ROWID;

-- Whether the program keeps the tools of the accounts in day by itself.
ALTER TABLE settings ADD COLUMN tools_in_day INTEGER NOT NULL DEFAULT 1;
-- The version of each of those tools this program downloaded, and the one that failed its trial.
CREATE TABLE engine_versions (
    engine TEXT PRIMARY KEY NOT NULL,
    version TEXT NOT NULL,
    changed_at INTEGER,
    failed TEXT
) STRICT, WITHOUT ROWID;
