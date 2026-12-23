-- The app of the files: folders of a person over the files that exist, what each one changed in
-- them, and the words that are searched. No file is kept a second time.

CREATE TABLE shelf_folders (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    name TEXT NOT NULL,
    parent TEXT REFERENCES shelf_folders (id) ON DELETE CASCADE,
    at INTEGER NOT NULL
) STRICT;

-- Where each person put a file. A file in no folder has no row.
CREATE TABLE shelf_places (
    person_id TEXT NOT NULL,
    file_id TEXT NOT NULL,
    folder_id TEXT NOT NULL REFERENCES shelf_folders (id) ON DELETE CASCADE,
    PRIMARY KEY (person_id, file_id)
) STRICT, WITHOUT ROWID;

-- The documents kept from a file of a conversation, which are not listed a second time.
CREATE TABLE shelf_copies (
    item_id TEXT PRIMARY KEY,
    file_id TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- Every change to the content of a file. A cell of a sheet keeps what was there, a text keeps it
-- whole, so that both can be taken back.
CREATE TABLE shelf_changes (
    seq INTEGER PRIMARY KEY,
    file_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    person_id TEXT,
    agent_id TEXT,
    -- The tab of a sheet, and the cell; NULL for the whole text.
    tab INTEGER NOT NULL DEFAULT 0,
    cell TEXT,
    before TEXT NOT NULL,
    after TEXT NOT NULL,
    undone INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX shelf_changes_of ON shelf_changes (file_id, seq);

-- The names and the text already taken out of the files of conversations. Documents have their
-- own index.
CREATE VIRTUAL TABLE shelf_words USING fts5(
    file_id UNINDEXED,
    name,
    text,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '1 2 3'
);

INSERT INTO shelf_words (file_id, name, text)
    SELECT id, name, coalesce(heard, '') FROM attachments;

CREATE TRIGGER shelf_indexed AFTER INSERT ON attachments BEGIN
    INSERT INTO shelf_words (file_id, name, text) VALUES (new.id, new.name, coalesce(new.heard, ''));
END;

CREATE TRIGGER shelf_forgotten AFTER DELETE ON attachments BEGIN
    DELETE FROM shelf_words WHERE file_id = old.id;
    DELETE FROM shelf_places WHERE file_id = old.id;
    DELETE FROM shelf_changes WHERE file_id = old.id;
END;

CREATE TRIGGER shelf_document_forgotten AFTER DELETE ON documents BEGIN
    DELETE FROM shelf_words WHERE file_id = old.item_id;
    DELETE FROM shelf_places WHERE file_id = old.item_id;
    DELETE FROM shelf_changes WHERE file_id = old.item_id;
    DELETE FROM shelf_copies WHERE item_id = old.item_id;
END;

-- The largest file the owner lets in, in bytes. NULL is the one of the program.
ALTER TABLE settings ADD COLUMN largest_file INTEGER;

-- What is being sent in pieces, so that it goes on after the server starts again. The bytes are in
-- the folder of what arrives.
CREATE TABLE uploads (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    -- NULL for a document, which belongs to no conversation.
    conversation_id TEXT,
    name TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    at INTEGER NOT NULL
) STRICT;
