-- Other tools beside Claude Code and Codex, spoken to by the Agent Client Protocol.

CREATE TABLE acp_tools (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    -- Of one of the person: the program and its words, as a JSON list. None: one of our list.
    command TEXT,
    -- Of one of our list: the version installed. Empty while there is none.
    version TEXT NOT NULL DEFAULT '',
    signed_in INTEGER NOT NULL DEFAULT 0,
    -- It changed something without asking first: from then on it runs only where it is held.
    unasked INTEGER NOT NULL DEFAULT 0,
    -- The models it said it offers, as a JSON list.
    models TEXT NOT NULL DEFAULT '[]',
    -- The release after the one installed, as JSON, and when one was last looked for.
    newer TEXT,
    looked_at INTEGER
) STRICT, WITHOUT ROWID;

-- A service that has no Responses API, only Chat Completions, which is translated for it.
ALTER TABLE providers ADD COLUMN chat_only INTEGER NOT NULL DEFAULT 0;

-- What a new bot answers with: both or neither.
ALTER TABLE settings ADD COLUMN new_engine TEXT;
ALTER TABLE settings ADD COLUMN new_model TEXT;
