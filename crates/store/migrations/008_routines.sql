-- What the team does without being asked, by the clock or when an address is called.

-- The name of the routine that wrote a message in the place of the person.
ALTER TABLE messages ADD COLUMN routine TEXT;

CREATE TABLE routines (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    name TEXT NOT NULL,
    task TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    -- Set when it turned itself off.
    off_reason TEXT,
    -- JSON of when it runs.
    schedule TEXT NOT NULL,
    -- The time zone the times of the clock are in.
    zone TEXT NOT NULL,
    place TEXT NOT NULL,
    -- Where it writes, once it wrote, when always in the same one.
    conversation_id TEXT REFERENCES conversations (id) ON DELETE SET NULL,
    next_at INTEGER,
    -- The secret of the address that calls it, encrypted with the key of the vault: it is needed
    -- whole to check a signature.
    secret_nonce BLOB,
    secret BLOB,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX routines_by_next ON routines (next_at) WHERE next_at IS NOT NULL;
CREATE INDEX routines_by_project ON routines (project_id, created_at);

-- The times a routine ran. How each one went is told by the turns of its conversation.
CREATE TABLE routine_runs (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    -- The turn that was in line for the message.
    turn INTEGER NOT NULL
) STRICT;

CREATE INDEX routine_runs_by_routine ON routine_runs (routine_id);
CREATE INDEX routine_runs_by_message ON routine_runs (message);

-- Calls already taken, by the id the caller gave them.
CREATE TABLE routine_deliveries (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    delivery TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (routine_id, delivery)
) STRICT, WITHOUT ROWID;
