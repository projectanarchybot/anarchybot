-- More ways for an automation to begin, one run for many events, a look at what already happened
-- and taking one run back.

-- JSON of the day or hour by which the event has to come, for one that tells of what did not.
ALTER TABLE automations ADD COLUMN missing TEXT;
-- How long what comes is waited for, to run once with all of it.
ALTER TABLE automations ADD COLUMN gather TEXT;
-- The latest of those days that was already looked at.
ALTER TABLE automations ADD COLUMN missed_through INTEGER;

-- When the person took the run back, which is done once.
ALTER TABLE automation_runs ADD COLUMN undone_at INTEGER;

-- The turn that did it, so that all a run did is found.
ALTER TABLE deeds ADD COLUMN turn INTEGER;
CREATE INDEX deeds_by_turn ON deeds (turn) WHERE turn IS NOT NULL;

-- What happened while somebody listened, whatever the conditions said of it: what a look at the
-- past reads of the events that are kept nowhere else.
CREATE TABLE event_log (
    seq INTEGER PRIMARY KEY,
    event TEXT NOT NULL,
    -- NULL: everybody's. Empty: nobody's.
    owner TEXT,
    -- Of a call to an address, the automation it was to.
    automation TEXT REFERENCES automations (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    -- What tells it from the others.
    key TEXT,
    data TEXT NOT NULL
) STRICT;

CREATE INDEX event_log_by_event ON event_log (event, at);
CREATE INDEX event_log_by_time ON event_log (at);
CREATE UNIQUE INDEX event_log_once ON event_log (event, ifnull(owner, ''), key) WHERE key IS NOT NULL;

-- Places a person marked by name. Where the phone said it was is never kept: only on which side
-- of each place it last settled.
CREATE TABLE places (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    name TEXT NOT NULL,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    -- NULL until the phone says something.
    inside INTEGER,
    -- When the other side was first seen, until it settles or is left again.
    crossing_since INTEGER
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX places_by_name ON places (person_id, name COLLATE NOCASE);

-- A message the person moved back to the inbox: it comes there again, and is not news.
CREATE TABLE mail_returned (
    account_id TEXT NOT NULL REFERENCES mail_accounts (id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    PRIMARY KEY (account_id, message_id)
) STRICT, WITHOUT ROWID;
