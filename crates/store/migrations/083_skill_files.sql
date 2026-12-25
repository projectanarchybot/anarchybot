-- The files a skill goes with, and what was asked that it answered.

CREATE TABLE skill_blobs (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    bytes BLOB NOT NULL,
    at INTEGER NOT NULL
) STRICT;

-- The ids of the files, in their order, as a JSON list.
ALTER TABLE skills ADD COLUMN files TEXT NOT NULL DEFAULT '[]';
ALTER TABLE skill_versions ADD COLUMN files TEXT NOT NULL DEFAULT '[]';

CREATE TABLE skill_examples (
    id TEXT PRIMARY KEY,
    skill_id TEXT NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    -- NULL: of everybody.
    owner TEXT,
    title TEXT NOT NULL,
    request TEXT NOT NULL,
    conversation_id TEXT REFERENCES conversations (id) ON DELETE CASCADE,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX skill_examples_of ON skill_examples (skill_id, at);
