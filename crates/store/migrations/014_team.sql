-- Agents that ask one another.

-- Whether it may ask, whom (ids as JSON; none means anyone of the team), how long a chain of
-- requests may grow, and who answers when the one asked cannot.
ALTER TABLE agents ADD COLUMN delegates INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents ADD COLUMN calls TEXT NOT NULL DEFAULT '[]';
ALTER TABLE agents ADD COLUMN depth INTEGER NOT NULL DEFAULT 3;
ALTER TABLE agents ADD COLUMN fallback TEXT;

-- A turn a teammate asked for, and one waiting for a teammate, which holds no place in the
-- conversation.
ALTER TABLE turns ADD COLUMN asked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE turns ADD COLUMN aside INTEGER NOT NULL DEFAULT 0;

-- One agent answers at a time in each conversation, counting out those waiting for a teammate,
-- and no agent answers twice at once there. What a teammate asked waits apart from what the
-- person did.
DROP INDEX turns_running;
DROP INDEX turns_queued;
CREATE UNIQUE INDEX turns_running ON turns (conversation_id, agent_id) WHERE state = 'running';
CREATE UNIQUE INDEX turns_speaking ON turns (conversation_id) WHERE state = 'running' AND aside = 0;
CREATE UNIQUE INDEX turns_queued ON turns (conversation_id, agent_id)
    WHERE state = 'queued' AND asked = 0;

-- One request of an agent to another. It goes with the turn that answers it.
CREATE TABLE handoffs (
    turn INTEGER PRIMARY KEY REFERENCES turns (id) ON DELETE CASCADE,
    from_turn INTEGER NOT NULL,
    from_agent TEXT NOT NULL REFERENCES agents (id),
    task TEXT NOT NULL,
    -- Who was asked first and could not answer.
    instead_of TEXT REFERENCES agents (id),
    -- JSON of what the turn may do at most.
    ceiling TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- Asked for by a turn that waits, and not the taking up again of one.
    waited INTEGER NOT NULL DEFAULT 1,
    -- The first message of the answer.
    message INTEGER REFERENCES messages (seq) ON DELETE SET NULL,
    -- The whole answer, cut, for the one who waits.
    answer TEXT,
    delivered INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX handoffs_by_asker ON handoffs (from_turn);
CREATE INDEX handoffs_by_time ON handoffs (at);
CREATE INDEX handoffs_by_message ON handoffs (message);

-- What assembling a team cost: no agent and no conversation yet.
CREATE TABLE assemblies (
    ended_at INTEGER NOT NULL,
    cost_usd REAL,
    cost_estimated INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE VIEW spent (started_at, ended_at, agent_id, cost_usd, cost_estimated) AS
    SELECT started_at, ended_at, agent_id, cost_usd, cost_estimated FROM turns
    UNION ALL
    SELECT ended_at, ended_at, NULL, cost_usd, cost_estimated FROM assemblies;
