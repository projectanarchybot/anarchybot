-- What the bots know of each person: whose each memory is, what it is about and where it came
-- from, what was before, the documents kept, and the conversations that keep nothing.

-- Absent: everybody's.
ALTER TABLE memory_notes ADD COLUMN owner TEXT;
ALTER TABLE memory_notes ADD COLUMN subject TEXT NOT NULL DEFAULT 'other';
ALTER TABLE memory_notes ADD COLUMN origin TEXT NOT NULL DEFAULT 'guess';
ALTER TABLE memory_notes ADD COLUMN confirmed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE memory_notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
-- Told to every bot, not only to the one that kept it.
ALTER TABLE memory_notes ADD COLUMN everyone INTEGER NOT NULL DEFAULT 0;
-- When it was last found, confirmed or changed: what is not used is archived.
ALTER TABLE memory_notes ADD COLUMN used_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE memory_notes ADD COLUMN archived_at INTEGER;

ALTER TABLE memory_proposals ADD COLUMN owner TEXT;
ALTER TABLE memory_proposals ADD COLUMN subject TEXT NOT NULL DEFAULT 'other';
ALTER TABLE memory_proposals ADD COLUMN origin TEXT NOT NULL DEFAULT 'guess';

-- What existed gets the most honest values there are. A bot wrote it, so it is a guess, confirmed
-- when the bot could not keep it without the person's yes (as it asks today: who allowed it then
-- is not recorded).
UPDATE memory_notes SET used_at = at,
    confirmed = (SELECT autonomy <> 'act' FROM agents WHERE agents.id = memory_notes.agent_id);

-- Whose it is: the only person there ever was, or else the only one who wrote in the conversation
-- it came from. Nobody can be told: everybody's, as it was.
CREATE TEMP TABLE sole AS
    SELECT NOT EXISTS (SELECT 1 FROM people WHERE role <> 'owner') AS alone;
CREATE TEMP TABLE authors AS
    SELECT conversation_id, min(ifnull(person_id, 'owner')) AS person FROM messages
    WHERE agent_id IS NULL AND conversation_id IN (
        SELECT conversation_id FROM memory_notes UNION SELECT conversation_id FROM memory_proposals)
    GROUP BY conversation_id HAVING count(DISTINCT ifnull(person_id, 'owner')) = 1;
UPDATE memory_notes SET owner = iif((SELECT alone FROM sole), 'owner',
    (SELECT person FROM authors WHERE authors.conversation_id = memory_notes.conversation_id));
UPDATE memory_proposals SET owner = iif((SELECT alone FROM sole), 'owner',
    (SELECT person FROM authors WHERE authors.conversation_id = memory_proposals.conversation_id))
    WHERE title IS NULL;
DROP TABLE sole;
DROP TABLE authors;

-- A note now changes its words when corrected.
CREATE TRIGGER memory_notes_reindexed AFTER UPDATE OF text ON memory_notes
WHEN old.text <> new.text BEGIN
    INSERT INTO memory_note_words (memory_note_words, rowid, text)
        VALUES ('delete', old.seq, old.text);
    INSERT INTO memory_note_words (rowid, text) VALUES (new.seq, new.text);
END;

-- A memory as it was before it was corrected or replaced, and between when.
CREATE TABLE memory_former (
    seq INTEGER PRIMARY KEY,
    note_id TEXT NOT NULL REFERENCES memory_notes (id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    since INTEGER NOT NULL,
    until INTEGER NOT NULL
) STRICT;

CREATE INDEX memory_former_by_note ON memory_former (note_id);

-- What the tidying of the memory found, for the person to say. One dismissed stays, so that it is
-- not asked again.
CREATE TABLE memory_findings (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- What was compared: `note:<id>`, or `rule:<agent>:<sentence>` for the instructions of a bot.
    one TEXT NOT NULL,
    other TEXT NOT NULL,
    -- The one sentence that would take the place of both, when they say the same.
    suggestion TEXT NOT NULL,
    at INTEGER NOT NULL,
    dismissed INTEGER NOT NULL DEFAULT 0,
    UNIQUE (owner, one, other)
) STRICT, WITHOUT ROWID;

-- When the memory of each person was last tidied, and whether they turned it off.
CREATE TABLE memory_tidying (
    person TEXT PRIMARY KEY,
    at INTEGER NOT NULL DEFAULT 0,
    off INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

-- The files the person keeps, each with its thing of kind `document`, and the text taken from it.
CREATE TABLE documents (
    seq INTEGER PRIMARY KEY,
    item_id TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    extension TEXT NOT NULL,
    kind TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

-- Documents removed whose file is still to be deleted.
CREATE TABLE documents_gone (
    item_id TEXT PRIMARY KEY,
    extension TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE VIRTUAL TABLE document_words USING fts5(
    name,
    text,
    content = 'documents',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '1 2 3'
);

CREATE TRIGGER documents_indexed AFTER INSERT ON documents BEGIN
    INSERT INTO document_words (rowid, name, text) VALUES (new.seq, new.name, new.text);
END;

CREATE TRIGGER documents_unindexed AFTER DELETE ON documents BEGIN
    INSERT INTO document_words (document_words, rowid, name, text)
        VALUES ('delete', old.seq, old.name, old.text);
    INSERT OR REPLACE INTO documents_gone VALUES (old.item_id, old.extension);
END;

CREATE TRIGGER items_documents_removed AFTER DELETE ON items BEGIN
    DELETE FROM documents WHERE item_id = old.id;
END;

-- The words each index has, to correct a mistyped one. Views of the indexes: nothing is written.
CREATE VIRTUAL TABLE message_vocabulary USING fts5vocab(message_words, 'row');
CREATE VIRTUAL TABLE memory_note_vocabulary USING fts5vocab(memory_note_words, 'row');
CREATE VIRTUAL TABLE memory_page_vocabulary USING fts5vocab(memory_page_words, 'row');
CREATE VIRTUAL TABLE item_vocabulary USING fts5vocab(item_words, 'row');
CREATE VIRTUAL TABLE document_vocabulary USING fts5vocab(document_words, 'row');

-- A conversation that keeps nothing, and whose it is. Its messages are never indexed.
ALTER TABLE conversations ADD COLUMN unkept_of TEXT;
CREATE INDEX conversations_unkept ON conversations (updated_at) WHERE unkept_of IS NOT NULL;

DROP TRIGGER messages_indexed;
DROP TRIGGER messages_reindexed;
DROP TRIGGER messages_unindexed;

CREATE VIEW unkept AS SELECT id FROM conversations WHERE unkept_of IS NOT NULL;

CREATE TRIGGER messages_indexed AFTER INSERT ON messages
WHEN new.conversation_id NOT IN unkept BEGIN
    INSERT INTO message_words (rowid, text) VALUES (new.seq, new.text);
END;

CREATE TRIGGER messages_unindexed AFTER DELETE ON messages
WHEN old.conversation_id NOT IN unkept
    AND (SELECT old.seq <= done OR old.seq > last FROM search_fill) BEGIN
    INSERT INTO message_words (message_words, rowid, text)
        VALUES ('delete', old.seq, old.text);
END;

CREATE TRIGGER messages_reindexed AFTER UPDATE OF text ON messages
WHEN old.conversation_id NOT IN unkept
    AND (SELECT old.seq <= done OR old.seq > last FROM search_fill) BEGIN
    INSERT INTO message_words (message_words, rowid, text) VALUES ('delete', old.seq, old.text);
    INSERT INTO message_words (rowid, text) VALUES (new.seq, new.text);
END;
