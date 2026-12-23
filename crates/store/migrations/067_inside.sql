-- What is inside a conversation.

-- Messages pinned in a conversation, shared by who takes part in it. One goes with its message.
CREATE TABLE pins (
    message INTEGER PRIMARY KEY REFERENCES messages (seq) ON DELETE CASCADE,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    -- Who pinned it.
    person_id TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX pins_of_conversation ON pins (conversation_id, message);

-- The skills and apps a message asks for, as a JSON list, for that message alone.
ALTER TABLE messages ADD COLUMN uses TEXT;

-- An answer to a question apart, put in the conversation afterwards.
ALTER TABLE messages ADD COLUMN apart INTEGER NOT NULL DEFAULT 0;

-- How much of what the bot can read at once was taken when the turn ended, and how much that is.
ALTER TABLE turns ADD COLUMN context_tokens INTEGER;
ALTER TABLE turns ADD COLUMN window_tokens INTEGER;
CREATE INDEX turns_that_told_their_room ON turns (conversation_id, id) WHERE window_tokens > 0;

-- The person asked for a summary of this session: written when no turn runs in the conversation.
ALTER TABLE sessions ADD COLUMN asked_summary INTEGER NOT NULL DEFAULT 0;
CREATE INDEX sessions_asked_to_summarize ON sessions (conversation_id) WHERE asked_summary = 1;

-- A question apart is of a bot and of no turn: it is counted with what else is of none.
ALTER TABLE assemblies ADD COLUMN agent_id TEXT;
DROP VIEW spent;
CREATE VIEW spent (started_at, ended_at, agent_id, cost_usd, cost_estimated) AS
    SELECT started_at, ended_at, agent_id, cost_usd, cost_estimated FROM turns
    UNION ALL
    SELECT ended_at, ended_at, agent_id, cost_usd, cost_estimated FROM assemblies;

-- What a person is told of a bot. Without a row, everything. A request is told whatever it says.
CREATE TABLE notice_choices (
    person_id TEXT NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    about TEXT NOT NULL CHECK (about IN ('waiting', 'nothing')),
    PRIMARY KEY (person_id, agent_id)
) STRICT, WITHOUT ROWID;

-- The folders a bot is kept to. Without a row it works as its level says.
CREATE TABLE agent_folders (
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    PRIMARY KEY (agent_id, path)
) STRICT, WITHOUT ROWID;

CREATE TABLE bot_tables (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- The name without capitals, so that two of a bot do not differ by them.
    name_key TEXT NOT NULL,
    -- A JSON list of names and kinds.
    columns TEXT NOT NULL,
    -- The number of the next row, which is never used twice.
    next_row INTEGER NOT NULL DEFAULT 1,
    changed_at INTEGER NOT NULL,
    UNIQUE (agent_id, name_key)
) STRICT;

CREATE TABLE bot_rows (
    table_id TEXT NOT NULL REFERENCES bot_tables (id) ON DELETE CASCADE,
    id INTEGER NOT NULL,
    -- A JSON list, one value for each column.
    cells TEXT NOT NULL,
    PRIMARY KEY (table_id, id)
) STRICT, WITHOUT ROWID;

-- Where in a conversation a bot was given another model.
CREATE TABLE model_changes (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    model TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX model_changes_of_conversation ON model_changes (conversation_id, at);
