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
