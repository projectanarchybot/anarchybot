-- What the person switched off (an account, a service or a tool, by its id), whether sure forms of
-- asking are done without a bot, and a silence that lasts until a moment.
CREATE TABLE turned_off (id TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;

ALTER TABLE settings ADD COLUMN sure_forms INTEGER NOT NULL DEFAULT 1;
ALTER TABLE people ADD COLUMN silent_until INTEGER;
-- Runs of a routine before this moment are skipped.
ALTER TABLE routines ADD COLUMN skip_until INTEGER;
