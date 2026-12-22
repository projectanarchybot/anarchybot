-- Who the server chose for a message that named nobody, and why.
ALTER TABLE messages ADD COLUMN answered_by TEXT REFERENCES agents (id);
ALTER TABLE messages ADD COLUMN answered_why TEXT;
-- Who took in, in the middle of an answer, what the person said.
ALTER TABLE messages ADD COLUMN read_by TEXT REFERENCES agents (id);
-- The session of that agent holds it, so it is not told again.
ALTER TABLE messages ADD COLUMN heard INTEGER NOT NULL DEFAULT 0;

-- What was said to an agent while it answers. A row lives only as long as that turn runs.
CREATE TABLE steers (
    message INTEGER PRIMARY KEY REFERENCES messages (seq) ON DELETE CASCADE,
    turn INTEGER NOT NULL REFERENCES turns (id) ON DELETE CASCADE,
    -- Given to the tool, which may not have read it yet.
    handed INTEGER NOT NULL DEFAULT 0,
    read INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX steers_by_turn ON steers (turn);
