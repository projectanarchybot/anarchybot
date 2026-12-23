-- What the conversation keeps beside its messages: pieces quoted, signs given, pieces taken to a
-- side subject, the next thing to ask and the cards of links.

CREATE TABLE quotes (
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    place INTEGER NOT NULL,
    -- The id of the message quoted, which may be gone since.
    quoted TEXT NOT NULL,
    piece TEXT NOT NULL,
    PRIMARY KEY (message, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE reactions (
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    person TEXT NOT NULL,
    sign TEXT NOT NULL,
    -- The message of the person it went to the bot with; NULL while it waits.
    told INTEGER REFERENCES messages (seq) ON DELETE SET NULL,
    PRIMARY KEY (message, person)
) STRICT, WITHOUT ROWID;

CREATE TABLE trips (
    id INTEGER PRIMARY KEY,
    parent TEXT NOT NULL REFERENCES conversations (id),
    child TEXT NOT NULL REFERENCES conversations (id),
    -- 'left' or 'back'.
    kind TEXT NOT NULL,
    -- The line sits under this message of the parent.
    after INTEGER NOT NULL,
    at INTEGER NOT NULL,
    summary TEXT NOT NULL,
    -- What was brought back, told to the bot with the next message of the person.
    text TEXT NOT NULL,
    told INTEGER REFERENCES messages (seq) ON DELETE SET NULL
) STRICT;

CREATE INDEX trips_by_parent ON trips (parent, id);

ALTER TABLE messages ADD COLUMN next_ask TEXT;

-- 0 named by its first line, 1 named by the person, 2 named by what it is about.
ALTER TABLE conversations ADD COLUMN titled INTEGER NOT NULL DEFAULT 0;

CREATE TABLE link_cards (
    url TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- Counted as a PDF arrives, when its pages can be told apart.
ALTER TABLE attachments ADD COLUMN pages INTEGER;

ALTER TABLE settings ADD COLUMN link_cards INTEGER NOT NULL DEFAULT 1;

CREATE TRIGGER arrangement_without_unread AFTER UPDATE OF removed_at ON conversations
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM arrangement WHERE kind = 'unread' AND id = new.id;
END;
