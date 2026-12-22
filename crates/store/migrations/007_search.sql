-- Words of the messages, without case or accents. The text itself stays only in `messages`.
CREATE VIRTUAL TABLE message_words USING fts5(
    text,
    content = 'messages',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '1 2 3'
);

-- The messages written before the index existed are put in it later, a piece at a time, so that the
-- server starts at once. Those after `done` and up to `last` are not in it yet.
CREATE TABLE search_fill (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    done INTEGER NOT NULL,
    last INTEGER NOT NULL
) STRICT;

INSERT INTO search_fill SELECT 1, 0, ifnull(max(seq), 0) FROM messages;

-- A number of a message is never used twice, so a new one is always after `last`.
CREATE TRIGGER messages_indexed AFTER INSERT ON messages BEGIN
    INSERT INTO message_words (rowid, text) VALUES (new.seq, new.text);
END;

-- The index must only be told to forget what it has.
CREATE TRIGGER messages_reindexed AFTER UPDATE OF text ON messages
WHEN (SELECT old.seq <= done OR old.seq > last FROM search_fill)
BEGIN
    INSERT INTO message_words (message_words, rowid, text) VALUES ('delete', old.seq, old.text);
    INSERT INTO message_words (rowid, text) VALUES (new.seq, new.text);
END;

CREATE TRIGGER messages_unindexed AFTER DELETE ON messages
WHEN (SELECT old.seq <= done OR old.seq > last FROM search_fill)
BEGIN
    INSERT INTO message_words (message_words, rowid, text) VALUES ('delete', old.seq, old.text);
END;
