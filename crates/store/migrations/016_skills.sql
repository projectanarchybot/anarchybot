-- The ways of working the team knows: each skill with its versions, the agents that use it, and
-- what an agent suggests while the person has not said yes. Agents belong to the whole team, so
-- skills do too.

CREATE TABLE skills (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    -- The name without case, so that it is used once and an agent asks for it in any case.
    name_key TEXT NOT NULL UNIQUE,
    -- One line that says what it is for.
    about TEXT NOT NULL,
    text TEXT NOT NULL,
    icon TEXT NOT NULL,
    color TEXT NOT NULL,
    version INTEGER NOT NULL,
    -- Who wrote this version. Absent: the person.
    agent_id TEXT REFERENCES agents (id),
    changed_at INTEGER NOT NULL,
    -- Turns in which an agent read it.
    uses INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

-- A skill as it was before a change.
CREATE TABLE skill_versions (
    skill_id TEXT NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    name TEXT NOT NULL,
    about TEXT NOT NULL,
    text TEXT NOT NULL,
    icon TEXT NOT NULL,
    color TEXT NOT NULL,
    agent_id TEXT REFERENCES agents (id),
    changed_at INTEGER NOT NULL,
    PRIMARY KEY (skill_id, version)
) STRICT, WITHOUT ROWID;

CREATE TABLE skill_agents (
    skill_id TEXT NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    PRIMARY KEY (skill_id, agent_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX skill_agents_by_agent ON skill_agents (agent_id);

CREATE TABLE skill_proposals (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    at INTEGER NOT NULL,
    -- The skill it changes. Absent for a new one.
    skill_id TEXT REFERENCES skills (id) ON DELETE CASCADE,
    -- The version the skill was at, 0 for a new one.
    base_version INTEGER NOT NULL,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL,
    about TEXT NOT NULL,
    text TEXT NOT NULL,
    reason TEXT NOT NULL
) STRICT, WITHOUT ROWID;
