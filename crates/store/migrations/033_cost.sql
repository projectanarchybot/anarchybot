-- What a session was told it is when it began (rules and what is kept in memory), sent again to
-- the letter while it is resumed, and the latest of what it was told of since, when that differs.
ALTER TABLE sessions ADD COLUMN rules TEXT;
ALTER TABLE sessions ADD COLUMN memory TEXT;
ALTER TABLE sessions ADD COLUMN heard_rules TEXT;
ALTER TABLE sessions ADD COLUMN heard_memory TEXT;
-- When it was last used: after the service forgot the beginning, a new text costs nothing.
ALTER TABLE sessions ADD COLUMN used_at INTEGER NOT NULL DEFAULT 0;

-- What the person erased while a turn ran must not be kept by it.
ALTER TABLE turns ADD COLUMN forgot INTEGER NOT NULL DEFAULT 0;

-- When a conversation that rests is to be summarized, before the service forgets its beginning.
ALTER TABLE sessions ADD COLUMN quiet_at INTEGER;
CREATE INDEX sessions_to_summarize ON sessions (quiet_at) WHERE quiet_at IS NOT NULL;

-- The notes a session left of itself and the last message they cover. The session is then begun
-- anew, which an empty `session` says, and they stay for as long as the row does.
ALTER TABLE sessions ADD COLUMN summary TEXT;
ALTER TABLE sessions ADD COLUMN summary_upto INTEGER NOT NULL DEFAULT 0;

-- How much a bot thinks before it answers: 'fast', 'balanced' or 'careful'.
ALTER TABLE agents ADD COLUMN care TEXT NOT NULL DEFAULT 'balanced';
