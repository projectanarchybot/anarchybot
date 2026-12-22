-- Browsers that may enter. Only the hash of each token is kept.
CREATE TABLE browsers (
    id TEXT PRIMARY KEY,
    token_hash BLOB NOT NULL UNIQUE,
    -- Browser and system, from the fixed words the server knows.
    name TEXT NOT NULL,
    seen_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- Values are encrypted with the key of the vault, which is not in the database.
CREATE TABLE secrets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    -- The last characters of the value, to tell one from another.
    tail TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE secret_agents (
    secret_id TEXT NOT NULL REFERENCES secrets (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    PRIMARY KEY (secret_id, agent_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE api_keys (
    engine TEXT PRIMARY KEY,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    tail TEXT NOT NULL
) STRICT, WITHOUT ROWID;

ALTER TABLE projects ADD COLUMN used_at INTEGER NOT NULL DEFAULT 0;

-- The end of the last turn of an agent is asked for at every look at the team.
CREATE INDEX turns_by_end ON turns (agent_id, ended_at);
