-- What somebody reported of an answer, while it waits to go to who makes anarchy too. It goes with
-- the message it is about, and is gone once delivered.
CREATE TABLE reports_out (
    -- Random, one for each report: sent twice, it counts once.
    id TEXT PRIMARY KEY,
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    -- Who reported: never sent, kept to take it away with them.
    person TEXT NOT NULL,
    app TEXT NOT NULL,
    reason TEXT NOT NULL,
    note TEXT NOT NULL,
    -- Whether the answer of the bot goes with it.
    answer INTEGER NOT NULL,
    at INTEGER NOT NULL,
    tries INTEGER NOT NULL,
    next_at INTEGER NOT NULL
) STRICT;

CREATE INDEX reports_out_message ON reports_out (message);

-- How many each person sent off on the last day they did.
CREATE TABLE reports_out_days (
    person TEXT PRIMARY KEY,
    day INTEGER NOT NULL,
    count INTEGER NOT NULL
) STRICT;
