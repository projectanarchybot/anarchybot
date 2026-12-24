-- What the bots learn by themselves: how far each quiet conversation was read for each person,
-- how many readings a day took, the lessons already proposed, and what tidying found among the
-- skills.

CREATE TABLE learning_marks (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    -- The last message read.
    seq INTEGER NOT NULL DEFAULT 0,
    -- Not read again before this, when a reading could not be made.
    not_before INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (conversation_id, person)
) STRICT, WITHOUT ROWID;

CREATE TABLE learning_days (
    person TEXT NOT NULL,
    day INTEGER NOT NULL,
    readings INTEGER NOT NULL,
    PRIMARY KEY (person, day)
) STRICT, WITHOUT ROWID;

CREATE TABLE lessons (
    person TEXT NOT NULL,
    -- The skill or the bot it is about.
    about TEXT NOT NULL,
    rule TEXT NOT NULL,
    -- The two messages that showed it.
    first TEXT NOT NULL,
    second TEXT NOT NULL
) STRICT;

CREATE INDEX lessons_by_person ON lessons (person);

-- Set to the time of the last message when the conversation is put in a folder.
ALTER TABLE conversations ADD COLUMN shelved_at INTEGER;

CREATE INDEX conversations_by_time ON conversations (updated_at);

ALTER TABLE skills ADD COLUMN used_at INTEGER;

UPDATE skills SET used_at = CAST(unixepoch('subsec') * 1000 AS INTEGER);

CREATE TABLE skill_findings (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    one TEXT NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    other TEXT REFERENCES skills (id) ON DELETE CASCADE,
    dismissed INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE UNIQUE INDEX skill_findings_once ON skill_findings (kind, one, ifnull(other, ''));

-- When the skills were last looked over.
CREATE TABLE skill_tidying (
    one INTEGER PRIMARY KEY CHECK (one = 1),
    at INTEGER NOT NULL
) STRICT;
