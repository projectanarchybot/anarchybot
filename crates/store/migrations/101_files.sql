-- The app of the files: favourites and what was opened lately, who else sees or changes a file or a
-- folder, the common folder of a project and the links that give a file to who has no account.

-- What each person marked of a file or a folder of theirs, or lent to them. A row with neither
-- mark is taken away.
CREATE TABLE shelf_marks (
    person_id TEXT NOT NULL,
    thing_id TEXT NOT NULL,
    folder INTEGER NOT NULL,
    favourite_at INTEGER,
    opened_at INTEGER,
    PRIMARY KEY (person_id, thing_id)
) STRICT, WITHOUT ROWID;

-- Who else reaches a file or a folder: one person or one bot on each row.
CREATE TABLE shelf_access (
    thing_id TEXT NOT NULL,
    folder INTEGER NOT NULL,
    person_id TEXT,
    agent_id TEXT,
    changes INTEGER NOT NULL,
    CHECK ((person_id IS NULL) <> (agent_id IS NULL))
) STRICT;

CREATE UNIQUE INDEX shelf_access_of_person ON shelf_access (thing_id, person_id)
    WHERE person_id IS NOT NULL;
CREATE UNIQUE INDEX shelf_access_of_bot ON shelf_access (thing_id, agent_id)
    WHERE agent_id IS NOT NULL;
CREATE INDEX shelf_access_by_person ON shelf_access (person_id) WHERE person_id IS NOT NULL;
CREATE INDEX shelf_access_by_bot ON shelf_access (agent_id) WHERE agent_id IS NOT NULL;

-- A folder of a project that every bot of it may put in and take from. `owner` is whose it is, as
-- of a conversation: NULL is everybody's.
ALTER TABLE shelf_folders ADD COLUMN project_id TEXT;
ALTER TABLE shelf_folders ADD COLUMN owner TEXT;

CREATE UNIQUE INDEX shelf_folders_common ON shelf_folders (project_id, ifnull(owner, ''))
    WHERE project_id IS NOT NULL;

-- The files of the common folders. A file keeps its own place among the folders of each person.
CREATE TABLE common_files (
    folder_id TEXT NOT NULL REFERENCES shelf_folders (id) ON DELETE CASCADE,
    file_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (folder_id, file_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX common_files_by_file ON common_files (file_id);

-- The link of a person to a file or a folder. Who holds it is found by the hash; the token itself
-- is kept only sealed, to be copied again by who made it.
CREATE TABLE shelf_links (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    thing_id TEXT NOT NULL,
    folder INTEGER NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    token_nonce BLOB NOT NULL,
    token_sealed BLOB NOT NULL,
    salt TEXT NOT NULL,
    password TEXT,
    -- NULL: it lasts until it is turned off.
    until INTEGER,
    opened INTEGER NOT NULL DEFAULT 0,
    opened_at INTEGER,
    UNIQUE (person_id, thing_id)
) STRICT;

-- What goes with a file or a folder that is gone, however it went.
CREATE TRIGGER attachments_unshared AFTER DELETE ON attachments BEGIN
    DELETE FROM shelf_marks WHERE thing_id = old.id;
    DELETE FROM shelf_access WHERE thing_id = old.id;
    DELETE FROM shelf_links WHERE thing_id = old.id;
    DELETE FROM common_files WHERE file_id = old.id;
END;

CREATE TRIGGER documents_unshared AFTER DELETE ON documents BEGIN
    DELETE FROM shelf_marks WHERE thing_id = old.item_id;
    DELETE FROM shelf_access WHERE thing_id = old.item_id;
    DELETE FROM shelf_links WHERE thing_id = old.item_id;
    DELETE FROM common_files WHERE file_id = old.item_id;
END;

CREATE TRIGGER shelf_folders_unshared AFTER DELETE ON shelf_folders BEGIN
    DELETE FROM shelf_marks WHERE thing_id = old.id;
    DELETE FROM shelf_access WHERE thing_id = old.id;
    DELETE FROM shelf_links WHERE thing_id = old.id;
END;
