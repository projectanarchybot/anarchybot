-- What a bot changed of the program for a person, and the notices held during their quiet hours.

CREATE TABLE adjustments (
    id TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    -- The answer it is shown under.
    message INTEGER NOT NULL,
    -- What was changed, or the kind of row shown without a change.
    setting TEXT NOT NULL,
    -- Which one, when there are many, and what it is called.
    target TEXT,
    name TEXT,
    -- JSON texts of the value before and after. Absent where nothing was changed.
    before TEXT,
    after TEXT,
    -- JSON of all that a removal took away, to put it back.
    kept TEXT,
    -- The browser, when what was changed is of the device.
    browser TEXT,
    at INTEGER NOT NULL,
    undone_at INTEGER
) STRICT, WITHOUT ROWID;

CREATE INDEX adjustments_by_message ON adjustments (message);
CREATE INDEX adjustments_by_time ON adjustments (at);

-- How many notices of one way wait for the quiet hours of a person to end.
CREATE TABLE held_notices (
    person TEXT NOT NULL,
    way TEXT NOT NULL,
    count INTEGER NOT NULL,
    until INTEGER NOT NULL,
    PRIMARY KEY (person, way)
) STRICT, WITHOUT ROWID;
