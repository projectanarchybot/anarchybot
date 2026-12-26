-- What a routine may decide besides its times, the other bots it may have, and flows that wait.

-- JSON of what is done with a run lost while the server was off. NULL: as it always was.
ALTER TABLE routines ADD COLUMN missed TEXT;
-- It is told what it said the last time, and says only what changed.
ALTER TABLE routines ADD COLUMN remember INTEGER NOT NULL DEFAULT 0;
-- The end of the last answer that told something, of the first bot.
ALTER TABLE routines ADD COLUMN last_told TEXT;
-- The most runs a day, and how many there were on the latest day, in the zone of the routine.
ALTER TABLE routines ADD COLUMN per_day INTEGER;
ALTER TABLE routines ADD COLUMN ran_day TEXT;
ALTER TABLE routines ADD COLUMN ran INTEGER NOT NULL DEFAULT 0;
-- The latest day on which a run was skipped for being over that, noted once a day.
ALTER TABLE routines ADD COLUMN skipped_day TEXT;
ALTER TABLE routines ADD COLUMN skipped_at INTEGER;

-- The bots of a routine after the first, each in a conversation of its own.
CREATE TABLE routine_bots (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    position INTEGER NOT NULL,
    -- Where it writes, when the routine always writes in the same one.
    conversation_id TEXT REFERENCES conversations (id) ON DELETE SET NULL,
    last_told TEXT,
    failures INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (routine_id, agent_id)
) STRICT, WITHOUT ROWID;

-- Whose run it was, for a routine of several bots.
ALTER TABLE quiet_runs ADD COLUMN agent_id TEXT;

-- One that is paused is begun by nothing by itself.
ALTER TABLE flows ADD COLUMN paused INTEGER NOT NULL DEFAULT 0;
