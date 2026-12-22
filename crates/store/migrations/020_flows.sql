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

-- Folders the person keeps conversations in. One level: a folder holds no folders.
CREATE TABLE conversation_folders (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    name TEXT NOT NULL
) STRICT;

-- Removing a folder leaves its conversations loose.
ALTER TABLE conversations ADD COLUMN folder_id TEXT
    REFERENCES conversation_folders (id) ON DELETE SET NULL;

CREATE INDEX conversations_by_folder ON conversations (folder_id) WHERE folder_id IS NOT NULL;
