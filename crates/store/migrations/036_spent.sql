-- What an answer waited and spent its time on, the routines answered together and the whole of
-- what was too long to go into a conversation.

ALTER TABLE turns ADD COLUMN queued_at INTEGER;
ALTER TABLE turns ADD COLUMN waited_ms INTEGER;
ALTER TABLE turns ADD COLUMN opened_ms INTEGER;
ALTER TABLE turns ADD COLUMN thought_ms INTEGER;
ALTER TABLE turns ADD COLUMN tools_ms INTEGER;
ALTER TABLE turns ADD COLUMN wrote_ms INTEGER;
-- The turn that answers this one too.
ALTER TABLE turns ADD COLUMN joined INTEGER;

-- Turns are put in line in more places than one.
CREATE TRIGGER turns_queued AFTER INSERT ON turns BEGIN
    UPDATE turns SET queued_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = new.id;
END;

CREATE INDEX turns_joined ON turns (joined) WHERE joined IS NOT NULL;

CREATE TABLE kept_results (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    number INTEGER NOT NULL,
    agent_id TEXT NOT NULL,
    -- Whose answer it was made for: nobody else's may read it.
    asker TEXT NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (conversation_id, number)
) STRICT, WITHOUT ROWID;
