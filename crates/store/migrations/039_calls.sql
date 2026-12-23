-- The live calls with a bot. What was said is the messages between the first and the last.

CREATE TABLE calls (
    id TEXT PRIMARY KEY NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    person_id TEXT,
    started_at INTEGER NOT NULL,
    -- Absent while it goes on.
    ended_at INTEGER,
    why TEXT,
    summary TEXT,
    -- A JSON list of what was made during it.
    arranged TEXT NOT NULL DEFAULT '[]',
    first_message TEXT,
    last_message TEXT
) STRICT;

CREATE INDEX calls_by_conversation ON calls (conversation_id, started_at);
