-- A task that is a row under an answer that split one request in several.
CREATE TABLE split_rows (
    item TEXT PRIMARY KEY REFERENCES items (id) ON DELETE CASCADE,
    -- The answer the row is under.
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    -- What its bot may do at most: no more than who split could. NULL when it is itself.
    ceiling TEXT,
    -- What only the person can say, while the row waits for it.
    asks TEXT
) STRICT;
CREATE INDEX split_rows_message ON split_rows (message);

-- A turn of a bot that is not in the conversation: asked once in a group, or called into a call.
CREATE TABLE visits (
    turn INTEGER PRIMARY KEY REFERENCES turns (id) ON DELETE CASCADE,
    -- The first message it is told: nothing said before it.
    since INTEGER NOT NULL,
    -- It is asked once: it has nothing but the question, and the web.
    once INTEGER NOT NULL
) STRICT;
