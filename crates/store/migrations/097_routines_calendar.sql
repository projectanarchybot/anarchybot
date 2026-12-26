-- What a routine does when the run before has not ended, the times that wait for that, who called
-- its address, and the folders a person keeps routines and automations in.

-- JSON of what is done. NULL: the time waits and runs when the run before ends.
ALTER TABLE routines ADD COLUMN overlap TEXT;
-- The latest skip was for the run before still going, not for the runs of a day.
ALTER TABLE routines ADD COLUMN skipped_busy INTEGER NOT NULL DEFAULT 0;

-- A time of the clock that waits, one for each bot, however many were lost meanwhile.
CREATE TABLE routine_waiting (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (routine_id, agent_id)
) STRICT, WITHOUT ROWID;

-- What became of each call to the address of a routine. Never what was sent.
CREATE TABLE routine_calls (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    outcome TEXT NOT NULL,
    -- The id the caller gave a call that proved who it was.
    delivery TEXT
) STRICT;

CREATE INDEX routine_calls_by_routine ON routine_calls (routine_id, at);

-- Folders are of one person, and change nobody's access.
CREATE TABLE list_folders (
    id TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    -- Which list it is of: routines or automations.
    list TEXT NOT NULL,
    name TEXT NOT NULL,
    position INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX list_folders_of_person ON list_folders (person, list, position);

CREATE TABLE list_folder_items (
    person TEXT NOT NULL,
    item TEXT NOT NULL,
    folder_id TEXT NOT NULL REFERENCES list_folders (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (person, item)
) STRICT, WITHOUT ROWID;

CREATE INDEX list_folder_items_of_folder ON list_folder_items (folder_id, position);

CREATE TRIGGER routine_out_of_folders AFTER DELETE ON routines BEGIN
    DELETE FROM list_folder_items WHERE item = old.id;
END;

CREATE TRIGGER automation_out_of_folders AFTER DELETE ON automations BEGIN
    DELETE FROM list_folder_items WHERE item = old.id;
END;
