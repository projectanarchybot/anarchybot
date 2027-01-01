-- Who entered, and what was refused. Kept a while, and then gone.
CREATE TABLE entries (
    seq INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    person_id TEXT NOT NULL,
    -- Who did it, when it was done to another.
    done_by TEXT,
    kind TEXT NOT NULL,
    -- The browser and system, as the browser itself says them.
    device TEXT NOT NULL DEFAULT '',
    -- From where, as this server sees it: '', 'here', 'home' or 'away'.
    place TEXT NOT NULL DEFAULT '',
    -- The browser that entered, while it can still be sent away.
    browser_id TEXT,
    times INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE INDEX entries_by_time ON entries (at);

-- When an account that asked to be erased goes, and when it went: a copy brought back from before
-- must not bring the person with it.
ALTER TABLE people ADD COLUMN leaves_at INTEGER;
ALTER TABLE people ADD COLUMN erased_at INTEGER;
-- What stood still because its person asked to leave, to go on if they stay.
ALTER TABLE routines ADD COLUMN stopped_leaving INTEGER NOT NULL DEFAULT 0;
ALTER TABLE automations ADD COLUMN stopped_leaving INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_desks ADD COLUMN stopped_leaving INTEGER NOT NULL DEFAULT 0;
ALTER TABLE flow_forms ADD COLUMN stopped_leaving INTEGER NOT NULL DEFAULT 0;
-- After how many days the sound of what the person recorded goes. None keeps it.
ALTER TABLE people ADD COLUMN audio_days INTEGER;
