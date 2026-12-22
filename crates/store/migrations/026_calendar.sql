-- The calendars of a person: where each comes from, a copy of what it holds, and the address of
-- our own that a phone subscribes to.

-- Whether an agent reaches the calendar of whoever asks. The main assistant does without it.
ALTER TABLE agents ADD COLUMN tool_calendar INTEGER NOT NULL DEFAULT 0;

CREATE TABLE calendar_sources (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    -- What may be shown of the address. The address itself may carry a secret, and is sealed.
    host TEXT NOT NULL,
    address_nonce BLOB NOT NULL,
    address BLOB NOT NULL,
    -- Who signs in, '' for nobody.
    user TEXT NOT NULL,
    password_nonce BLOB,
    password BLOB,
    -- What the server said the whole calendar was at, when it was last read.
    mark TEXT,
    -- How far ahead it was last read.
    through INTEGER,
    error TEXT
) STRICT, WITHOUT ROWID;

CREATE INDEX calendar_sources_by_person ON calendar_sources (person_id);

-- One event of a calendar, with its exceptions, as iCalendar text. Repeating ones are only
-- expanded when read, so the span of all its occurrences is kept to find it by.
CREATE TABLE calendar_objects (
    -- How an event is told apart, shorter than the name the server gives it.
    seq INTEGER PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES calendar_sources (id) ON DELETE CASCADE,
    href TEXT NOT NULL,
    etag TEXT NOT NULL,
    text TEXT NOT NULL,
    first_at INTEGER NOT NULL,
    -- NULL: it repeats without end.
    last_at INTEGER,
    UNIQUE (source_id, href)
) STRICT;

CREATE INDEX calendar_objects_by_span ON calendar_objects (source_id, first_at, last_at);

-- Only the hash of the secret of each address, which is told once.
CREATE TABLE calendar_feeds (
    person_id TEXT PRIMARY KEY,
    hash BLOB NOT NULL UNIQUE
) STRICT, WITHOUT ROWID;
