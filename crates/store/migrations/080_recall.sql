-- What goes with a message without anyone asking, and notes that end.

-- What was already put before a bot in a conversation, so that it is not put there twice. Its
-- session holds it: a new session is given it again.
CREATE TABLE given (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    -- A note or a page with when it last changed, or a skill.
    item TEXT NOT NULL,
    PRIMARY KEY (conversation_id, agent_id, item)
) STRICT, WITHOUT ROWID;

-- The last day a note holds, `YYYY-MM-DD`. NULL: it does not end. After it the note is put away
-- with the others, by the tidying of each person.
ALTER TABLE memory_notes ADD COLUMN until TEXT;
ALTER TABLE memory_proposals ADD COLUMN until TEXT;
