-- MCP servers outside, whose tools some agents use.

CREATE TABLE connectors (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    address TEXT NOT NULL,
    -- The key, sealed by the vault. Both or neither.
    nonce BLOB,
    value BLOB,
    enabled INTEGER NOT NULL,
    -- What was seen the last time it was asked.
    tools INTEGER,
    error TEXT
) STRICT, WITHOUT ROWID;

CREATE TABLE agent_connectors (
    agent_id TEXT NOT NULL REFERENCES agents (id),
    connector_id TEXT NOT NULL REFERENCES connectors (id) ON DELETE CASCADE,
    PRIMARY KEY (agent_id, connector_id)
) STRICT, WITHOUT ROWID;
