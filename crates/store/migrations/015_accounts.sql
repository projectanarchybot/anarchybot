-- Several accounts of one tool. The one there was before is the first of each, named after it.
CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    engine TEXT NOT NULL,
    -- Empty while the person has given it none.
    name TEXT NOT NULL,
    -- A key used instead of a sign-in of the tool.
    nonce BLOB,
    value BLOB,
    tail TEXT NOT NULL DEFAULT '',
    -- The one in use.
    chosen INTEGER NOT NULL DEFAULT 0,
    -- When a usage limit was last reached, and when the tool said it comes back.
    limited_at INTEGER,
    resets_at INTEGER
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX accounts_chosen ON accounts (engine) WHERE chosen;

INSERT INTO accounts (id, engine, name, chosen)
    VALUES ('claude', 'claude', '', 1), ('codex', 'codex', '', 1);
UPDATE accounts SET (nonce, value, tail) =
    (SELECT nonce, value, tail FROM api_keys WHERE api_keys.engine = accounts.id)
    WHERE id IN (SELECT engine FROM api_keys);
DROP TABLE api_keys;

-- Services that speak the Responses API of OpenAI, on this machine or elsewhere.
CREATE TABLE providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    address TEXT NOT NULL,
    nonce BLOB,
    value BLOB,
    tail TEXT NOT NULL DEFAULT '',
    -- A JSON list of the names of its models.
    models TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- What is done when a usage limit is reached.
ALTER TABLE settings ADD COLUMN auto_switch INTEGER NOT NULL DEFAULT 0;
ALTER TABLE settings ADD COLUMN auto_wait INTEGER NOT NULL DEFAULT 0;

-- A session of a tool belongs to the account, or the service, that made it.
ALTER TABLE sessions ADD COLUMN account TEXT NOT NULL DEFAULT '';
UPDATE sessions SET account = engine;

ALTER TABLE turns ADD COLUMN account TEXT;
-- When the usage limit that cut it comes back.
ALTER TABLE turns ADD COLUMN resets_at INTEGER;
-- Its cost is not known, which is not the same as none.
ALTER TABLE turns ADD COLUMN unpriced INTEGER NOT NULL DEFAULT 0;
CREATE INDEX turns_paused ON turns (resets_at) WHERE state = 'paused';

-- Where the session of an answer is not the one of the answer before, and why.
ALTER TABLE messages ADD COLUMN switched_to TEXT;
ALTER TABLE messages ADD COLUMN switched_why TEXT;
