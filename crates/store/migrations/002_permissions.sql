-- What an agent may do, what it did and what it asked the person for.

ALTER TABLE agents ADD COLUMN autonomy TEXT NOT NULL DEFAULT 'ask';
ALTER TABLE agents ADD COLUMN tool_files INTEGER NOT NULL DEFAULT 1;
ALTER TABLE agents ADD COLUMN tool_commands INTEGER NOT NULL DEFAULT 1;
ALTER TABLE agents ADD COLUMN tool_web INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents ADD COLUMN limit_usd REAL;

-- Of the whole workspace: one row.
CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    limit_usd REAL
) STRICT;

INSERT INTO settings (id) VALUES (1);

-- One use of a tool in an answer. Never the content of files nor what a command wrote.
CREATE TABLE steps (
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    id TEXT NOT NULL,
    kind TEXT NOT NULL,
    target TEXT NOT NULL,
    status TEXT NOT NULL,
    took_ms INTEGER,
    added INTEGER,
    removed INTEGER,
    PRIMARY KEY (message, id)
) STRICT;

-- One thing the person was asked to allow.
CREATE TABLE approvals (
    id TEXT PRIMARY KEY,
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    turn INTEGER NOT NULL,
    -- With the tool and its input, exactly what is allowed.
    folder TEXT NOT NULL,
    tool TEXT NOT NULL,
    input TEXT NOT NULL,
    kind TEXT NOT NULL,
    target TEXT NOT NULL,
    command TEXT,
    reason TEXT,
    asked_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    answer TEXT,
    answered_at INTEGER,
    -- A "yes, once" lets one use pass.
    used INTEGER NOT NULL DEFAULT 0,
    -- Whether the agent knows the answer.
    told INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX approvals_by_message ON approvals (message);
CREATE INDEX approvals_by_action ON approvals (conversation_id, agent_id, tool);
CREATE INDEX approvals_waiting ON approvals (expires_at) WHERE answer IS NULL;
CREATE INDEX approvals_answered ON approvals (answered_at) WHERE answer IS NOT NULL;

-- What was spent in a month is summed from the turns that ended in it.
CREATE INDEX turns_by_month ON turns (ended_at, agent_id, cost_usd);
