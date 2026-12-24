-- Offering help: how much a person lets the main bot look for them, what it offered, what they
-- said no to, and what makes a week a good one for them. Since when a source has been broken is
-- told beside what broke.
CREATE TABLE offering (
    person_id TEXT PRIMARY KEY REFERENCES people (id) ON DELETE CASCADE,
    pace TEXT NOT NULL DEFAULT 'normal' CHECK (pace IN ('calm', 'normal', 'active')),
    -- The routine that looks, which the switch turns on and off.
    routine_id TEXT REFERENCES routines (id) ON DELETE SET NULL,
    good TEXT NOT NULL DEFAULT '[]'
) STRICT;

CREATE TABLE offers (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    subject TEXT NOT NULL,
    title TEXT NOT NULL,
    detail TEXT NOT NULL,
    button TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'taken', 'refused')),
    shows_at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL,
    -- The day of the person it was made on, which is what a day may hold.
    day TEXT NOT NULL,
    made_at INTEGER NOT NULL,
    -- Nothing says when a later one begins to show but the clock.
    announced INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX offers_of ON offers (person_id, subject);
CREATE INDEX offers_to_announce ON offers (shows_at) WHERE announced = 0;

-- What a person said no to, which stays quiet for a time that grows.
CREATE TABLE offer_refusals (
    person_id TEXT NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    subject TEXT NOT NULL,
    times INTEGER NOT NULL,
    until INTEGER NOT NULL,
    PRIMARY KEY (person_id, subject)
) STRICT, WITHOUT ROWID;

ALTER TABLE calendar_sources ADD COLUMN error_at INTEGER;
ALTER TABLE mail_accounts ADD COLUMN error_at INTEGER;
