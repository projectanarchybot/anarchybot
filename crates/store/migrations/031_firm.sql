-- A turn cut by the server going down goes on by itself: how many times it did, and when the
-- first of the chain began.
ALTER TABLE turns ADD COLUMN resumes INTEGER NOT NULL DEFAULT 0;
ALTER TABLE turns ADD COLUMN cut_since INTEGER;

-- A turn that waits for a service to come back: since when, and how many times it tried.
ALTER TABLE turns ADD COLUMN down_since INTEGER;
ALTER TABLE turns ADD COLUMN down_tries INTEGER NOT NULL DEFAULT 0;

-- A queued turn may not start before `resets_at`, so that several never come back at once.
CREATE INDEX turns_apart ON turns (resets_at)
    WHERE state IN ('queued', 'running') AND resets_at IS NOT NULL;

-- What the person allowed: 1 it was started, 2 it was cut before it was seen to end and the bot
-- is yet to be told, the negated id of the turn that was told so, 0 nothing to say.
ALTER TABLE approvals ADD COLUMN unfinished INTEGER NOT NULL DEFAULT 0;

-- How often the checks on the answers found something. Never any text.
CREATE TABLE checks (
    day TEXT NOT NULL,
    found TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (day, found)
) STRICT, WITHOUT ROWID;
