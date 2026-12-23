-- What a person lets each bot do without asking, the rules they wrote in their own words and what
-- the bots did outside their folders.

-- Only what someone chose: without a row, the level of the bot says it all.
CREATE TABLE trust (
    agent_id TEXT PRIMARY KEY REFERENCES agents (id),
    -- JSON: the level of each area, the sites and what each app may do.
    data TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE rules (
    id TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX rules_by_person ON rules (person, at);

-- What a bot did outside its folder for a person, and what takes it back.
CREATE TABLE deeds (
    seq INTEGER PRIMARY KEY,
    person TEXT NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    -- Why it went ahead: a yes of the person, a routine or by itself.
    way TEXT NOT NULL,
    -- JSON of what takes it back. NULL: it does not come back.
    back TEXT,
    at INTEGER NOT NULL,
    undone_at INTEGER
) STRICT;

CREATE INDEX deeds_by_person ON deeds (person, at);

-- A yes for the rest of one request goes with the turn that asked.
CREATE INDEX approvals_of_requests ON approvals (turn) WHERE answer = 'turn';
