-- Saved groups of agents: a shortcut to start a conversation with them.
CREATE TABLE groups (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    position INTEGER NOT NULL
) STRICT;

CREATE TABLE group_agents (
    group_id TEXT NOT NULL REFERENCES groups (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    position INTEGER NOT NULL,
    PRIMARY KEY (group_id, agent_id)
) STRICT, WITHOUT ROWID;
