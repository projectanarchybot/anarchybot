-- The store: the account of a service is the house's or one person's, and each bot has its own
-- level of it.

-- The connectors are built again, for a name to be unique for its owner only: two people may each
-- link the same service, and neither learns of it from a name that is taken. What hangs on them
-- goes aside first, for dropping a table takes along whatever cascades from it.
CREATE TEMP TABLE kept_connectors AS SELECT * FROM connectors;
CREATE TEMP TABLE kept_agent_connectors AS SELECT * FROM agent_connectors;
CREATE TEMP TABLE kept_connector_logins AS SELECT * FROM connector_logins;
CREATE TEMP TABLE kept_connector_uses AS SELECT * FROM connector_uses;
DROP TABLE agent_connectors;
DROP TABLE connector_logins;
DROP TABLE connector_uses;
DROP TABLE connectors;

CREATE TABLE connectors (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    address TEXT NOT NULL,
    -- The key, sealed by the vault. Both or neither.
    nonce BLOB,
    value BLOB,
    enabled INTEGER NOT NULL,
    -- What was seen the last time it was asked.
    tools INTEGER,
    error TEXT,
    monthly_limit INTEGER,
    by_key TEXT,
    -- Whose account it is; none, the house's.
    owner TEXT REFERENCES people (id),
    -- Its key in the list of the store; none, added by its address.
    service TEXT,
    -- The picture of the site of one added by its address, and its kind.
    icon BLOB,
    icon_kind TEXT
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX connector_names ON connectors (name, ifnull(owner, ''));
CREATE UNIQUE INDEX connector_services ON connectors (service, ifnull(owner, ''))
    WHERE service IS NOT NULL;

CREATE TABLE agent_connectors (
    agent_id TEXT NOT NULL REFERENCES agents (id),
    connector_id TEXT NOT NULL REFERENCES connectors (id) ON DELETE CASCADE,
    -- What the bot may do with it; none, whatever it may do with everything else, which is
    -- what every bot had before there were levels.
    level TEXT,
    PRIMARY KEY (agent_id, connector_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE connector_logins (
    connector_id TEXT PRIMARY KEY REFERENCES connectors (id) ON DELETE CASCADE,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    -- Whether it holds tokens, for what the screen shows without opening it.
    signed_in INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE connector_uses (
    connector_id TEXT NOT NULL REFERENCES connectors (id) ON DELETE CASCADE,
    month TEXT NOT NULL,
    calls INTEGER NOT NULL,
    PRIMARY KEY (connector_id, month)
) STRICT, WITHOUT ROWID;

INSERT INTO connectors
    (id, name, address, nonce, value, enabled, tools, error, monthly_limit, by_key)
    SELECT id, name, address, nonce, value, enabled, tools, error, monthly_limit, by_key
    FROM temp.kept_connectors;
INSERT INTO agent_connectors (agent_id, connector_id)
    SELECT agent_id, connector_id FROM temp.kept_agent_connectors;
INSERT INTO connector_logins SELECT * FROM temp.kept_connector_logins;
INSERT INTO connector_uses SELECT * FROM temp.kept_connector_uses;
DROP TABLE temp.kept_connectors;
DROP TABLE temp.kept_agent_connectors;
DROP TABLE temp.kept_connector_logins;
DROP TABLE temp.kept_connector_uses;
