-- Times are Unix milliseconds. Values that come from a Rust enum have no CHECK here: SQLite cannot
-- change one without rebuilding the table, and the enum already refuses what it does not know.

CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE agents (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    role TEXT NOT NULL,
    instructions TEXT NOT NULL,
    engine TEXT NOT NULL,
    model TEXT NOT NULL,
    folder TEXT,
    shape TEXT NOT NULL,
    color TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    -- Kept after removal, because old messages still need a name.
    removed_at INTEGER
) STRICT;

CREATE UNIQUE INDEX agents_by_name ON agents (name) WHERE removed_at IS NULL;

CREATE TABLE conversations (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id),
    title TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX conversations_by_use ON conversations (project_id, updated_at DESC);

CREATE TABLE participants (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    position INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, agent_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE messages (
    -- The order of the conversation. Never used twice, even after the last message is deleted:
    -- `seen` below depends on it.
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    -- NULL when the person wrote it.
    agent_id TEXT REFERENCES agents (id),
    at INTEGER NOT NULL,
    text TEXT NOT NULL
) STRICT;

CREATE INDEX messages_by_conversation ON messages (conversation_id, seq);

-- One answer of one agent, from the moment it is asked for.
CREATE TABLE turns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    state TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    -- The message being written.
    answer INTEGER UNIQUE REFERENCES messages (seq) ON DELETE SET NULL,
    -- The last message the agent knew when it began.
    seen INTEGER,
    started_at INTEGER,
    ended_at INTEGER,
    failure TEXT,
    failure_message TEXT,
    input_tokens INTEGER,
    cached_input_tokens INTEGER,
    output_tokens INTEGER,
    cost_usd REAL
) STRICT;

CREATE INDEX turns_by_agent ON turns (conversation_id, agent_id, id);
-- One agent answers at a time in each conversation, and waits in line only once.
CREATE UNIQUE INDEX turns_running ON turns (conversation_id) WHERE state = 'running';
CREATE UNIQUE INDEX turns_queued ON turns (conversation_id, agent_id) WHERE state = 'queued';

-- Where each command line tool left off, so that it only receives what is new.
CREATE TABLE sessions (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    engine TEXT NOT NULL,
    session TEXT NOT NULL,
    seen INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, agent_id)
) STRICT, WITHOUT ROWID;
