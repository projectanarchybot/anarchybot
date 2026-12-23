-- Looking after the bots: paused until an hour or retired (kept, with what they said, and brought
-- back on request), hidden from the lists of a person, a mission held, and tasks done in a row.

ALTER TABLE agents ADD COLUMN paused_until INTEGER;
ALTER TABLE agents ADD COLUMN retired_at INTEGER;
ALTER TABLE flow_runs ADD COLUMN paused INTEGER NOT NULL DEFAULT 0;
-- Set on a turn that found it had nothing to add to what another bot already answered.
ALTER TABLE turns ADD COLUMN silent INTEGER NOT NULL DEFAULT 0;

CREATE TABLE hidden_bots (
    person TEXT NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    PRIMARY KEY (person, agent_id)
) STRICT, WITHOUT ROWID;

-- Cards of the board that begin one after the other, in this order.
CREATE TABLE board_line (
    item TEXT PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    project TEXT NOT NULL,
    place INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
