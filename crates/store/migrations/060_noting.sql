-- Taking notes of a meeting of people. What is heard of it is kept here as words only until it is
-- summed up, and what comes of it stays as the record of a meeting, with its summary in `noted`.

ALTER TABLE meetings ADD COLUMN noted TEXT;

-- One per person in a conversation. It is the record to be, so it has its id.
CREATE TABLE notings (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    title TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    -- How much sound was heard, in milliseconds.
    heard_ms INTEGER NOT NULL DEFAULT 0,
    UNIQUE (conversation_id, person_id)
) STRICT;

-- What was said, piece by piece in the order the device recorded them.
CREATE TABLE noting_pieces (
    noting_id TEXT NOT NULL REFERENCES notings (id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (noting_id, number)
) STRICT, WITHOUT ROWID;
