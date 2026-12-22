-- A cost worked out from the tokens is told apart from one the engine reported.
ALTER TABLE turns ADD COLUMN cost_estimated INTEGER NOT NULL DEFAULT 0;

-- Still everything the sum of a month reads.
DROP INDEX turns_by_month;
CREATE INDEX turns_by_month ON turns (ended_at, agent_id, cost_usd, cost_estimated);

-- Tells the servers of one computer apart, for their cookies. It stays with the data.
ALTER TABLE settings ADD COLUMN server_id TEXT NOT NULL DEFAULT '';
UPDATE settings SET server_id = lower(hex(randomblob(6)));
