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

-- Flows: steps in order, one agent in each.
CREATE TABLE flows (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE flow_steps (
    flow_id TEXT NOT NULL REFERENCES flows (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    task TEXT NOT NULL,
    -- Whether the person is asked before it begins.
    wait INTEGER NOT NULL,
    PRIMARY KEY (flow_id, position)
) STRICT, WITHOUT ROWID;

-- One run of a flow, in one conversation. It keeps the name and the steps as they were when it
-- began, so that changing or removing the flow does not change what is running.
CREATE TABLE flow_runs (
    id TEXT PRIMARY KEY,
    flow_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    name TEXT NOT NULL,
    -- The message that asked for it.
    request INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    -- Set when a routine started it.
    routine_id TEXT,
    state TEXT NOT NULL,
    step INTEGER NOT NULL,
    started_at INTEGER NOT NULL,
    ended_at INTEGER
) STRICT;

CREATE INDEX flow_runs_running ON flow_runs (flow_id) WHERE state = 'running';
CREATE INDEX flow_runs_by_conversation ON flow_runs (conversation_id);

CREATE TABLE flow_run_steps (
    run_id TEXT NOT NULL REFERENCES flow_runs (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    task TEXT NOT NULL,
    wait INTEGER NOT NULL,
    -- What the person added when letting it go on.
    added TEXT,
    PRIMARY KEY (run_id, position)
) STRICT, WITHOUT ROWID;

-- A turn that is a step of a run. It waits in line by itself: it never joins what else was
-- asked of the agent.
ALTER TABLE turns ADD COLUMN run TEXT REFERENCES flow_runs (id) ON DELETE SET NULL;
ALTER TABLE turns ADD COLUMN run_step INTEGER;
CREATE INDEX turns_by_run ON turns (run, run_step) WHERE run IS NOT NULL;
DROP INDEX turns_queued;
CREATE UNIQUE INDEX turns_queued ON turns (conversation_id, agent_id)
    WHERE state = 'queued' AND asked = 0 AND run IS NULL;

-- A routine may run a flow instead of asking one agent. `agent_id` is then the first of its
-- steps.
ALTER TABLE routines ADD COLUMN flow_id TEXT;
ALTER TABLE routine_runs ADD COLUMN run TEXT REFERENCES flow_runs (id) ON DELETE SET NULL;

-- Whether the person was told of a request. One a flow makes is told once the change that made
-- it is saved.
ALTER TABLE approvals ADD COLUMN announced INTEGER NOT NULL DEFAULT 1;
